//! "Run external program" on torrent added and on torrent finished, with qBittorrent's
//! parameters: %N name, %L category, %G tags, %F content path, %R root path, %D save path,
//! %C number of files, %Z size, %T current tracker, %I info hash v1, %J info hash v2, %K torrent
//! ID, and BoltTorrent's older %H (the info hash).
//!
//! The command line is split into the program and its arguments first and the values go in
//! after, so a value stays inside its argument whatever it holds (spaces, quotes, `&`); putting
//! quotes around a parameter, as qBittorrent's help advises, works the same.
//!
//! In the program's own path %D is the folder that was chosen for the torrent, without the torrent's
//! own folder in it, and nothing that comes from the torrent is allowed there (issue #183).

use bolttorrent_core::TorrentRow;
use parking_lot::Mutex;

use crate::{
    notify::{check_program, check_started, has_param, localize, split_command},
    recent::Recent,
};

/// What the parameters stand for, for one torrent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Values {
    pub name: String,
    pub category: String,
    /// Separated by commas, as qBittorrent writes them.
    pub tags: String,
    pub content_path: String,
    pub root_path: String,
    pub save_path: String,
    /// The folder that was chosen for it: `save_path` without the torrent's own folder, whose name is
    /// its author's. %D in the program's path. Empty: not known.
    pub base_path: String,
    pub files: usize,
    pub size: u64,
    pub tracker: String,
    pub hash_v1: String,
    pub hash_v2: String,
    pub id: String,
}

impl Values {
    /// From the snapshot's row and what the engine knows of the files and trackers.
    pub fn of(engine: &bolttorrent_core::Engine, row: &TorrentRow) -> Self {
        let pv = engine.program_values(&row.info_hash);
        let base_path = match &pv {
            Ok(pv) if pv.root_path.is_some() => row.folder.parent(),
            Ok(_) => Some(row.folder.as_path()),
            Err(_) => None,
        };
        let base_path = base_path.map(|p| p.display().to_string()).unwrap_or_default();
        let pv = pv.unwrap_or_default();
        let save = row.folder.display().to_string();
        let hash = row.info_hash.to_ascii_lowercase();
        // BoltTorrent's torrents are v1 (or hybrid, known by their v1 hash): v2 is "-"
        let (v1, v2) = if hash.len() == 64 {
            ("-".to_owned(), hash.clone())
        } else {
            (hash.clone(), "-".to_owned())
        };
        let id = if hash.len() == 64 {
            hash[..40].to_owned()
        } else {
            hash.clone()
        };
        Self {
            name: row.name.clone(),
            category: row.category.clone().unwrap_or_default(),
            tags: row.tags.join(","),
            content_path: if pv.content_path.as_os_str().is_empty() {
                save.clone()
            } else {
                pv.content_path.display().to_string()
            },
            root_path: pv
                .root_path
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
            save_path: save,
            base_path,
            files: pv.files,
            size: row.total_bytes,
            tracker: pv.tracker.unwrap_or_default(),
            hash_v1: v1,
            hash_v2: v2,
            id,
        }
    }
}

/// `s` with the parameters replaced in one pass: a value that itself holds "%N" stays as it is;
/// an unknown `%X` and a lone `%` stay too.
pub fn fill(s: &str, v: &Values) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let value: Option<String> = match after.as_bytes().first() {
            Some(b'N') => Some(v.name.clone()),
            Some(b'L') => Some(v.category.clone()),
            Some(b'G') => Some(v.tags.clone()),
            Some(b'F') => Some(v.content_path.clone()),
            Some(b'R') => Some(v.root_path.clone()),
            Some(b'D') => Some(v.save_path.clone()),
            Some(b'C') => Some(v.files.to_string()),
            Some(b'Z') => Some(v.size.to_string()),
            Some(b'T') => Some(v.tracker.clone()),
            Some(b'I') => Some(v.hash_v1.clone()),
            Some(b'J') => Some(v.hash_v2.clone()),
            Some(b'K') | Some(b'H') => Some(v.id.clone()),
            _ => None,
        };
        match value {
            Some(val) => {
                out.push_str(&val);
                rest = &after[1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The command lines that were not started in this run and were told of.
pub struct Refused(Mutex<Recent<String, ()>>);

impl Default for Refused {
    fn default() -> Self {
        // There are two at a time: more come only while somebody tries what works.
        Self(Mutex::new(Recent::new(50)))
    }
}

impl Refused {
    /// A command line that `check` refuses (one saved before the rule, or written into the file by
    /// hand), or whose program came with a torrent, is not started. The first time each such line comes up it is written into
    /// the journal as the torrent's error, with the reason and how to rewrite it; later times only
    /// into the log. True when it was refused.
    pub(crate) fn refuses(
        &self,
        engine: &bolttorrent_core::Engine,
        hash: &str,
        template: &str,
        v: &Values,
    ) -> bool {
        let judged = check(template, v).and_then(|line| match line {
            Some((program, _)) if is_in_folder(template) => not_brought(engine, &program),
            _ => Ok(()),
        });
        let Err(why) = judged else {
            return false;
        };
        tracing::warn!("Did not start the program {template:?}: {why}");
        let line = template.trim();
        let mut told = self.0.lock();
        if told.get(line).is_none() {
            told.put(line.to_owned(), ());
            drop(told);
            let head = localize(
                "The program set in Settings was not started",
                "Программа из настроек не запущена",
            );
            engine.note_torrent_problem(hash, &format!("{head}: {why}"));
        }
        true
    }
}

/// The program and its arguments with the parameters filled in.
pub fn build(template: &str, v: &Values) -> Option<(String, Vec<String>)> {
    let mut parts = split_command(template.trim()).into_iter();
    let program = parts.next().filter(|p| !p.is_empty())?;
    let of_program = Values { save_path: v.base_path.clone(), ..v.clone() };
    Some((fill(&program, &of_program), parts.map(|a| fill(&a, v)).collect()))
}

/// The program's path begins with, or holds, the folder of the torrent.
fn is_in_folder(template: &str) -> bool {
    split_command(template.trim()).first().is_some_and(|p| has_param(p, &['D']))
}

/// `build`, once the line has been judged as it is written and the program as it is started: "%L.exe"
/// is `cmd.exe` in a category of that name.
fn check(template: &str, v: &Values) -> Result<Option<(String, Vec<String>)>, String> {
    check_program(template)?;
    if is_in_folder(template) && v.base_path.is_empty() {
        let why = localize("the folder of this torrent is not known", "папка этой раздачи неизвестна");
        return Err(format!("{}: {why}", template.trim()));
    }
    let Some((program, args)) = build(template, v) else {
        return Ok(None);
    };
    check_started(template, &program)?;
    Ok(Some((program, args)))
}

/// Refuses a program that is a file of a torrent in the list. Asked only where the line says %D:
/// torrents put their files there, and one named "tools" may bring a "tools\done.exe".
pub(crate) fn not_brought(engine: &bolttorrent_core::Engine, program: &str) -> Result<(), String> {
    // Windows starts "done.bat.exe" for "done.bat", if there is one, and "done.exe" for "done".
    if cfg!(windows) && !program.to_ascii_lowercase().ends_with(".exe") {
        not_brought(engine, &format!("{program}.exe"))?;
    }
    match engine.brought_by(std::path::Path::new(program)) {
        Ok(None) => Ok(()),
        Ok(Some(by)) => {
            let why = localize(
                "this file came with a torrent, so BoltTorrent does not start it. \
                 Keep your program outside the folders of downloads",
                "этот файл пришёл с раздачей, и BoltTorrent его не запускает. \
                 Держите свою программу вне папок с загрузками",
            );
            Err(format!("{program}: {why} ({by})"))
        }
        Err(e) => Err(format!("{program}: {e:#}")),
    }
}

/// Starts the program and does not wait for it. Without `console` a console program gets no
/// window (qBittorrent's "Show console window" off); a program with a window of its own shows
/// it either way. The values also come as environment variables (BOLTTORRENT_NAME,
/// BOLTTORRENT_FOLDER = the save path, BOLTTORRENT_HASH, BOLTTORRENT_CONTENT, BOLTTORRENT_CATEGORY,
/// BOLTTORRENT_TAGS).
pub fn run(template: &str, v: &Values, console: bool) -> std::io::Result<()> {
    let Some((program, args)) = check(template, v).map_err(std::io::Error::other)? else {
        return Err(std::io::Error::other("The command line is empty"));
    };
    let mut cmd = std::process::Command::new(&program);
    // An app is a folder: `open` starts it. With `--args` an app gets arguments as they are; a
    // lone file or folder is opened in it, which is what people mean by "IINA.app" "%F".
    if cfg!(target_os = "macos") && program.trim_end_matches('/').ends_with(".app") {
        cmd = std::process::Command::new("/usr/bin/open");
        cmd.arg("-a").arg(&program);
        if !matches!(args.as_slice(), [] | [_]) || args.iter().any(|a| !a.starts_with('/')) {
            cmd.arg("--args");
        }
    }
    cmd.args(args)
        .env("BOLTTORRENT_NAME", &v.name)
        .env("BOLTTORRENT_FOLDER", &v.save_path)
        .env("BOLTTORRENT_HASH", &v.id)
        .env("BOLTTORRENT_CONTENT", &v.content_path)
        .env("BOLTTORRENT_CATEGORY", &v.category)
        .env("BOLTTORRENT_TAGS", &v.tags)
        .stdin(std::process::Stdio::null());
    if !console {
        cmd.stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        cmd.creation_flags(
            CREATE_NEW_PROCESS_GROUP
                | if console {
                    CREATE_NEW_CONSOLE
                } else {
                    CREATE_NO_WINDOW
                },
        );
    }
    #[cfg(target_os = "linux")]
    return crate::linux::start(cmd);
    #[cfg(not(target_os = "linux"))]
    cmd.spawn().map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn a_refused_line_is_told_once_in_the_journal() {
        use bolttorrent_core::{Config, Engine, EventKind, SystemProbe};
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            data_dir: Some(dir.path().into()),
            ..Config::default()
        };
        let probe = std::sync::Arc::new(SystemProbe::new(config.interface.clone()));
        let engine =
            Engine::start_offline(config, probe, tokio::runtime::Handle::current()).unwrap();
        let line = "xargs notify-for-the-journal-test %N";
        let refused = Refused::default();
        let v = values();
        assert!(refused.refuses(&engine, "abc", line, &v));
        assert!(refused.refuses(&engine, "abc", line, &v));
        assert!(!refused.refuses(&engine, "abc", "notify.exe %N", &v));
        let told: Vec<_> = engine
            .events()
            .into_iter()
            .filter(|e| e.kind == EventKind::TorrentError && e.text.contains("xargs"))
            .collect();
        assert_eq!(told.len(), 1, "{told:?}");
        // the reason and how to rewrite it
        let how = if cfg!(windows) { ".cmd/.bat" } else { "BOLTTORRENT_NAME" };
        assert!(told[0].text.contains(how), "{}", told[0].text);
    }

    /// Issue #183: a torrent named "tools" brings a "done.exe" to where the line looks for the user's.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_program_that_came_with_a_torrent_is_not_started() {
        use bolttorrent_core::{AddOptions, AddRequest, EventKind, Kind, Source};
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        let engine = &state.engine;
        let bytes = b"d4:infod5:filesld6:lengthi4e4:pathl8:done.exeeee4:name5:tools12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee";
        let file = dir.path().join("t.torrent");
        std::fs::write(&file, bytes).unwrap();
        let folder = dir.path().join("in");
        std::fs::create_dir_all(folder.join("mine")).unwrap();
        let request = AddRequest {
            source: Source::File(file),
            kind: Kind::Intake,
            folder: folder.clone(),
            only_files: None,
            start_paused: true,
            ratio_limit: None,
            opts: AddOptions::default(),
        };
        let hash = engine.add_request(request).await.unwrap();
        let snap = engine.snapshot();
        let row = snap.torrents.iter().find(|t| t.info_hash == hash).unwrap();
        let v = Values::of(engine, row);
        // As an argument %D is what it always was, in the program's path the chosen folder.
        assert_eq!(v.save_path, folder.join("tools").display().to_string());
        assert_eq!(v.base_path, folder.display().to_string());

        let refuses = |line: &str| state.refused.refuses(engine, &hash, line, &v);
        for _ in 0..2 {
            assert!(refuses("\"%D/tools/done.exe\" %H"));
        }
        assert!(!refuses("\"%D/mine/done.exe\" \"%N\" \"%F\""));
        assert!(refuses("\"%D/%N/done.exe\""));
        let events = engine.events();
        let told = |what: &str| {
            events.iter().filter(|e| e.kind == EventKind::TorrentError && e.text.contains(what)).count()
        };
        assert_eq!((told("came with a torrent"), told("%N, %F, %R and %T")), (1, 1));
        // Windows takes "done" for "done.exe", and "done.bat" for "done.bat.exe" if there is one.
        assert_eq!(refuses("\"%D/tools/done\" %H"), cfg!(windows));
        assert!(!refuses("\"%D/mine/done\" %H"));
    }

    /// "%L.exe" is fine until the category is called as a shell is.
    #[test]
    fn the_program_is_judged_as_it_is_started() {
        let mut v = values();
        let line = r#""C:\Tools\%L.exe" %N"#;
        assert_eq!(check(line, &v).unwrap().unwrap().0, "C:\\Tools\\TV.exe");
        for (category, refused) in [("cmd", true), ("PowerShell", true), ("python", true), ("films", false)] {
            v.category = category.into();
            assert_eq!(check(line, &v).is_err(), refused, "{category}");
            assert!(!refused || run(line, &v, false).is_err());
        }
        // Without a folder "%D\tools" would be a folder of the drive.
        v.base_path.clear();
        assert!(check(r"%D\tools\done.exe", &v).is_err());
        assert!(check("done.exe %D", &v).is_ok());
    }

    fn values() -> Values {
        Values {
            name: "Show S01E02".into(),
            category: "TV".into(),
            tags: "hd,show".into(),
            content_path: "D:\\Down loads\\Show S01E02".into(),
            root_path: "D:\\Down loads\\Show S01E02".into(),
            save_path: "D:\\Down loads\\Show S01E02".into(),
            base_path: "D:\\Down loads".into(),
            files: 3,
            size: 1_073_741_824,
            tracker: "udp://tracker.example:1337/announce".into(),
            hash_v1: "0123456789abcdef0123456789abcdef01234567".into(),
            hash_v2: "-".into(),
            id: "0123456789abcdef0123456789abcdef01234567".into(),
        }
    }

    #[test]
    fn every_qbittorrent_parameter() {
        let v = values();
        let (p, args) = build(
            r#"notify.exe "%N" %L %G "%F" "%R" "%D" %C %Z %T %I %J %K %H"#,
            &v,
        )
        .unwrap();
        assert_eq!(p, "notify.exe");
        assert_eq!(
            args,
            [
                "Show S01E02",
                "TV",
                "hd,show",
                "D:\\Down loads\\Show S01E02",
                "D:\\Down loads\\Show S01E02",
                "D:\\Down loads\\Show S01E02",
                "3",
                "1073741824",
                "udp://tracker.example:1337/announce",
                "0123456789abcdef0123456789abcdef01234567",
                "-",
                "0123456789abcdef0123456789abcdef01234567",
                "0123456789abcdef0123456789abcdef01234567",
            ]
        );
    }

    #[test]
    fn values_stay_inside_their_argument_quoted_or_not() {
        let mut v = values();
        v.name = "Bad \" & del x %F".into();
        // unquoted %N with spaces in the name is still one argument
        let (_, args) = build("x.exe %N --dir=%D \"%N\" 100% %%N %X %", &v).unwrap();
        assert_eq!(
            args,
            [
                "Bad \" & del x %F",
                "--dir=D:\\Down loads\\Show S01E02",
                "Bad \" & del x %F",
                "100%",
                "%Bad \" & del x %F",
                "%X",
                "%"
            ]
        );
        assert!(build("   ", &v).is_none());
        // the program's own path may hold the folder that was chosen
        let (p, _) = build(r#""%D\tools\done.exe""#, &v).unwrap();
        assert_eq!(p, "D:\\Down loads\\tools\\done.exe");
    }

    #[test]
    fn shells_are_still_refused() {
        assert!(run("cmd /c echo %N", &values(), false).is_err());
        assert!(run("", &values(), false).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_script_gets_the_values_as_they_are() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let (script, out) = (dir.path().join("my script"), dir.path().join("out"));
        let text = "#!/bin/sh\nprintf '%s\\n' \"$1\" \"$BOLTTORRENT_CONTENT\" \"$APPDIR\" > \"$2.new\"\nmv \"$2.new\" \"$2\"\n";
        std::fs::write(&script, text).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let v = Values { name: "a $(touch x) `b` & \"c\"".into(), content_path: "/films/a b".into(), ..values() };
        run(&format!("\"{}\" %N \"{}\"", script.display(), out.display()), &v, false).unwrap();
        let mut said = String::new();
        for _ in 0..200 {
            said = std::fs::read_to_string(&out).unwrap_or_default();
            if !said.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(said, format!("{}\n/films/a b\n\n", v.name));
    }

    #[cfg(windows)]
    #[test]
    fn the_program_starts_hidden_and_gets_the_values() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("added.cmd");
        std::fs::write(
            &script,
            "@echo off\r\n\
             >\"%~dp0out.txt\" echo %~1\r\n\
             >>\"%~dp0out.txt\" echo %~2\r\n\
             >>\"%~dp0out.txt\" echo %BOLTTORRENT_CONTENT%\r\n\
             >>\"%~dp0out.txt\" echo %BOLTTORRENT_TAGS%\r\n",
        )
        .unwrap();
        let file = dir.path().join("out.txt");
        let template = format!("\"{}\" \"%N\" %C", script.display());
        run(&template, &values(), false).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut text = String::new();
        while std::time::Instant::now() < deadline {
            text = std::fs::read_to_string(&file).unwrap_or_default();
            if text.lines().count() >= 4 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            ["Show S01E02", "3", "D:\\Down loads\\Show S01E02", "hd,show"]
        );
    }
}
