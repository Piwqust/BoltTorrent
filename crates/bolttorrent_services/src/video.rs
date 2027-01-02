//! yt-dlp and ffmpeg for videos from pages (issue #227): found in PATH, or chosen in the window; never brought along,
//! installed or updated by BoltTorrent. `bolttorrent_core::video` says what they are asked.
//!
//! They are programs that BoltTorrent starts, so the choice is made in the window alone, as the player's is: no
//! preference of the WebAPI has it and no copy of the settings (`OWN_WINDOW`).
//!
//! A start of BoltTorrent only sees whether the files are there ([`find`]). They are run to say their versions when
//! somebody wants to know or use them ([`look`]), and once for each file as it is: the answer is remembered.

use std::{
    collections::HashMap,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::{Duration, SystemTime},
};

use bolttorrent_core::{
    Engine, VideoTools,
    child::{self, EmptyFolder, Tail},
    video::{NOT_IT, OLDEST, TOO_OLD, YTDLP_AMONG, read_version},
};

use crate::{
    RunMode,
    player::check_player,
    state::AppState,
};

/// How long a program may take to say its version: one that unpacks itself needs seconds for that.
const ANSWER: Duration = Duration::from_secs(20);

/// A file as it was when it was asked: another size or time is another program.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Asked(PathBuf, u64, Option<SystemTime>);

/// What each said to the question for its version; None: it did not run.
pub(crate) type Answers = HashMap<Asked, Option<String>>;

/// One of the two programs, as Settings shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoTool {
    /// Where it is, or the place that was chosen and has no such program. Without a version and a trouble it was not
    /// asked yet.
    pub path: Option<String>,
    pub version: Option<String>,
    pub trouble: Option<VideoToolTrouble>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoToolTrouble {
    /// What was chosen does not run, or is another program.
    NotIt,
    /// Older than what BoltTorrent can ask.
    TooOld,
    /// Downloads go into its folder, and it runs what lies beside it.
    Among,
}

impl VideoTool {
    pub fn works(&self) -> bool {
        self.path.is_some() && self.trouble.is_none()
    }

    fn usable(&self) -> Option<PathBuf> {
        self.path.as_ref().filter(|_| self.works()).map(PathBuf::from)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoToolsView {
    pub ytdlp: VideoTool,
    pub ffmpeg: VideoTool,
}

fn environment() -> Vec<(OsString, OsString)> {
    #[cfg(target_os = "linux")]
    return crate::linux::outside_env(std::env::vars_os()).into_iter().collect();
    #[cfg(not(target_os = "linux"))]
    std::env::vars_os().collect()
}

/// The places looked at: whole paths of PATH, never the current folder, and where a program is put that a window
/// started by the system does not have in its PATH.
fn places(path: Option<OsString>, home: Option<PathBuf>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = path.map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if cfg!(target_os = "macos") {
        all.extend(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].map(PathBuf::from));
    }
    if cfg!(unix) {
        all.extend(home.map(|h| h.join(".local/bin")));
    }
    all.retain(|p| p.is_absolute());
    all
}

fn in_places(name: &str, places: &[PathBuf]) -> Option<PathBuf> {
    let name = if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() };
    places.iter().map(|p| p.join(&name)).find(|p| p.is_file())
}

/// What it prints when it is asked for its version; None: it does not run.
async fn said(program: &Path, arg: &str, engine: &Engine) -> Option<String> {
    // Not where others write: Windows and the program itself look for more programs there.
    let place = EmptyFolder::new(engine.data_dir()).ok()?;
    let mut cmd = tokio::process::Command::new(program);
    let path_for = |(name, value): (OsString, OsString)| match name.eq_ignore_ascii_case("PATH") {
        true => (name, engine.path_without_downloads(&value)),
        false => (name, value),
    };
    cmd.arg(arg).env_clear().envs(environment().into_iter().map(path_for)).current_dir(place.path());
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let (mut child, family) = child::start(cmd).ok()?;
    let out = Tail::default();
    let pipe = child.stdout.take()?;
    let read = tokio::spawn({
        let out = out.clone();
        async move { out.read(pipe).await }
    });
    let ended = tokio::time::timeout(ANSWER, child.wait()).await;
    // Before the rest is read: what it has left running holds its output open.
    family.end(&mut child).await;
    let _ = read.await;
    ended.ok()?.ok()?.success().then(|| out.text())
}

/// "ffmpeg version 8.0.1-full_build-www… Copyright": the word after "version".
fn ffmpeg_version(said: &str) -> Option<String> {
    let rest = said.trim_start().strip_prefix("ffmpeg version ")?;
    let word = rest.split_whitespace().next()?.trim_start_matches('n');
    let short = word.split('-').next().filter(|s| !s.is_empty()).unwrap_or(word);
    Some(short.chars().filter(|c| !c.is_control()).take(24).collect())
}

fn judged(path: String, said: Option<String>, ytdlp: bool) -> VideoTool {
    let (version, trouble) = match said.as_deref() {
        Some(said) if ytdlp => match read_version(said) {
            Some(v) => (
                Some(said.trim().chars().take(24).collect()),
                (v < OLDEST).then_some(VideoToolTrouble::TooOld),
            ),
            None => (None, Some(VideoToolTrouble::NotIt)),
        },
        Some(said) => match ffmpeg_version(said) {
            Some(v) => (Some(v), None),
            None => (None, Some(VideoToolTrouble::NotIt)),
        },
        None => (None, Some(VideoToolTrouble::NotIt)),
    };
    VideoTool { path: Some(path), version, trouble }
}

/// Where it is, and whether it is a program that may be started. Nothing runs.
fn found(state: &AppState, name: &str, chosen: Option<String>, places: &[PathBuf]) -> VideoTool {
    let Some(path) = chosen.or_else(|| in_places(name, places).map(|p| p.display().to_string())) else {
        return VideoTool::default();
    };
    let trouble = check_player(&path).err().map(|why| {
        tracing::warn!("Videos from pages: {why}");
        VideoToolTrouble::NotIt
    });
    let among = || state.engine.downloads_go_beside(Path::new(&path));
    let trouble = trouble.or_else(|| among().then_some(VideoToolTrouble::Among));
    VideoTool { path: Some(path), version: None, trouble }
}

/// `tool` with its version, from the program itself unless this very file has said it already.
async fn asked(state: &AppState, tool: VideoTool, arg: &str, ytdlp: bool) -> VideoTool {
    let Some(path) = tool.usable() else { return tool };
    let meta = path.metadata().ok();
    let file = Asked(path.clone(), meta.as_ref().map_or(0, |m| m.len()), meta.and_then(|m| m.modified().ok()));
    let known = state.video_answers.lock().get(&file).cloned();
    let said = match known {
        Some(said) => said,
        None => {
            let said = said(&path, arg, &state.engine).await;
            state.video_answers.lock().insert(file, said.clone());
            said
        }
    };
    judged(path.display().to_string(), said, ytdlp)
}

/// Sees which of them are there, tells the engine, and runs nothing.
fn find(state: &AppState) -> VideoToolsView {
    let (ytdlp, ffmpeg) = {
        let s = state.settings.lock();
        (s.ytdlp.clone(), s.ffmpeg.clone())
    };
    // A server has no window to offer them in, and in the sandbox of Flatpak there are none of the person's programs.
    #[cfg(target_os = "linux")]
    let sandbox = bolttorrent_core::flatpak::id().is_some();
    #[cfg(not(target_os = "linux"))]
    let sandbox = false;
    let view = if state.mode == RunMode::Server || sandbox {
        VideoToolsView::default()
    } else {
        // A check looks for nothing by itself.
        let places = match state.mode {
            RunMode::Check => Vec::new(),
            _ => places(std::env::var_os("PATH"), std::env::home_dir()),
        };
        VideoToolsView { ytdlp: found(state, "yt-dlp", ytdlp, &places), ffmpeg: found(state, "ffmpeg", ffmpeg, &places) }
    };
    tell(state, &view);
    view
}

fn tell(state: &AppState, view: &VideoToolsView) {
    let refused = view.ytdlp.trouble.map(words);
    state.engine.set_video_tools(VideoTools { program: view.ytdlp.usable(), joins: view.ffmpeg.usable(), refused, env: environment() });
    *state.video_tools.lock() = view.clone();
}

/// Sees which of them are there and asks them what they are.
pub(crate) async fn look(state: &AppState) -> VideoToolsView {
    let _one = state.video_look.lock().await;
    let VideoToolsView { ytdlp, ffmpeg } = find(state);
    let (ytdlp, ffmpeg) = tokio::join!(asked(state, ytdlp, "--version", true), asked(state, ffmpeg, "-version", false));
    let view = VideoToolsView { ytdlp, ffmpeg };
    tell(state, &view);
    view
}

fn words(trouble: VideoToolTrouble) -> &'static str {
    match trouble {
        VideoToolTrouble::TooOld => TOO_OLD,
        VideoToolTrouble::Among => YTDLP_AMONG,
        VideoToolTrouble::NotIt => NOT_IT,
    }
}

/// Before a page is looked at: the program is one that can be asked.
pub(crate) async fn ready(state: &AppState) -> anyhow::Result<()> {
    look(state).await.ytdlp.trouble.map_or(Ok(()), |t| Err(anyhow::Error::msg(words(t))))
}

/// Sees at the start whether they are there, and asks when others are chosen.
pub(crate) async fn run(state: Arc<AppState>) {
    {
        let _one = state.video_look.lock().await;
        find(&state);
    }
    loop {
        state.video_wake.notified().await;
        look(&state).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_paths_are_looked_at() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
        std::fs::write(&file, "x").unwrap();
        let path = std::env::join_paths([Path::new("."), Path::new(""), Path::new("tools"), dir.path()]).unwrap();
        let all = places(Some(path), None);
        assert!(all.iter().all(|p| p.is_absolute()) && all.contains(&dir.path().to_owned()), "{all:?}");
        assert_eq!(in_places("yt-dlp", &all), Some(file));
        assert_eq!(in_places("ffmpeg", &[dir.path().to_owned()]), None);
    }

    #[test]
    fn versions_are_told() {
        let ytdlp = |said: &str| judged("p".into(), Some(said.into()), true);
        assert!(ytdlp("2026.11.04\n").works());
        assert_eq!(ytdlp("2026.11.04\n").version.as_deref(), Some("2026.11.04"));
        assert_eq!(ytdlp("2024.12.01").trouble, Some(VideoToolTrouble::TooOld));
        assert_eq!(ytdlp("Python 3.12").trouble, Some(VideoToolTrouble::NotIt));
        assert_eq!(judged("p".into(), None, true).trouble, Some(VideoToolTrouble::NotIt));
        assert_eq!(ffmpeg_version("ffmpeg version 8.0.1-full_build-www.x.dev Copyright (c)").as_deref(), Some("8.0.1"));
        assert_eq!(ffmpeg_version("ffmpeg version n7.1 Copyright").as_deref(), Some("7.1"));
        assert_eq!(ffmpeg_version("something else"), None);
        assert!(!VideoTool::default().works());
    }

    /// This very test program answers, and it is no yt-dlp; a check looks for none by itself.
    #[tokio::test(flavor = "multi_thread")]
    async fn another_program_is_told_from_it() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        assert_eq!(look(&state).await, VideoToolsView::default());
        state.settings.lock().ytdlp = Some(std::env::current_exe().unwrap().display().to_string());
        state.settings.lock().ffmpeg = Some(dir.path().join("gone.exe").display().to_string());
        let view = look(&state).await;
        assert_eq!((view.ytdlp.trouble, view.ffmpeg.trouble), (Some(VideoToolTrouble::NotIt), Some(VideoToolTrouble::NotIt)));
        assert_eq!(*state.video_tools.lock(), view);
    }

    /// Chosen or found, it is not used out of a folder that downloads go into, and is not run to see what it is.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_program_among_the_downloads_is_not_used() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        let exe = dir.path().join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        {
            let mut s = state.settings.lock();
            (s.ytdlp, s.ffmpeg) = (Some(exe.display().to_string()), Some(exe.display().to_string()));
        }
        state.engine.set_save_path(Some(dir.path().to_owned())).await.unwrap();
        let no = format!("{:#}", ready(&state).await.unwrap_err());
        assert!(no.contains("Downloads go into the folder of yt-dlp"), "{no}");
        let view = state.video_tools.lock().clone();
        assert_eq!((view.ytdlp.trouble, view.ffmpeg.trouble), (Some(VideoToolTrouble::Among), Some(VideoToolTrouble::Among)));
        assert!(state.video_answers.lock().is_empty());
        state.engine.set_save_path(Some(dir.path().join("new"))).await.unwrap();
        assert!(ready(&state).await.unwrap_err().to_string().contains("another program"), "now it is asked");
    }

    /// Starting BoltTorrent runs none of them; a question runs each once, until its file is another one.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_start_runs_no_program() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        let exe = dir.path().join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        state.settings.lock().ytdlp = Some(exe.display().to_string());
        let run = tokio::spawn(run(state.clone()));
        for _ in 0..100 {
            if state.video_tools.lock().ytdlp.path.is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(state.video_tools.lock().ytdlp.works(), "the file is there, so it is offered");
        assert!(state.video_answers.lock().is_empty(), "and it was not run");
        // The first look at a page asks it: it is no yt-dlp.
        let no = format!("{:#}", ready(&state).await.unwrap_err());
        assert!(no.contains("another program") && !state.video_tools.lock().ytdlp.works(), "{no}");
        look(&state).await;
        assert_eq!(state.video_answers.lock().len(), 1, "the answer is remembered");
        std::fs::OpenOptions::new().write(true).open(&exe).unwrap().set_len(1 << 20).unwrap();
        look(&state).await;
        assert_eq!(state.video_answers.lock().len(), 2, "another file is asked again");
        run.abort();
    }

    /// The dialog is closed while the program is still asked for its version.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_look_is_stopped_before_it_begins() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        let services = crate::Services { state: state.clone() };
        // Somebody else asks just now: this one waits for the turn.
        let turn = state.video_look.lock().await;
        let url = "https://films.example/1";
        let link = bolttorrent_core::VideoLink { url: url.into(), title: String::new(), pick: None };
        let look = tokio::spawn(async move { services.preview_any(bolttorrent_core::Source::Video(link), None, bolttorrent_core::Kind::Intake).await });
        tokio::time::sleep(Duration::from_millis(200)).await;
        state.engine.stop_looking_for_video(url);
        let no = tokio::time::timeout(Duration::from_secs(5), look).await.expect("at once").unwrap().unwrap_err();
        assert!(no.to_string().contains("stopped"), "{no:#}");
        drop(turn);
    }
}
