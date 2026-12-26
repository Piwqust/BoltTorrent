//! What is installed now: the Settings > Apps entry, the record the setup leaves in the install
//! folder (`install.json`), and the options as Windows has them (shortcuts, the Run entry, the
//! handlers).

use std::path::{Path, PathBuf};

use bolttorrent_winint::{self as winint};
use serde::{Deserialize, Serialize};

use crate::{
    payload::FileEntry,
    sys::{System, is_under},
};

/// HKCU\Software\<this>: the Settings > Apps entry.
pub const UNINSTALL_KEY: &str = "Microsoft\\Windows\\CurrentVersion\\Uninstall\\BoltTorrent";
pub const APP_EXE: &str = "bolttorrent.exe";
/// BoltTorrent's first window, a program of its own that came along until 2.8: an update takes it away.
pub const OLD_WINDOW_EXE: &str = "bolttorrent-classic.exe";
/// The copy of the setup kept in the install folder: Settings > Apps runs it to uninstall,
/// change or repair.
pub const SETUP_EXE: &str = "bolttorrent-setup.exe";
pub const RECORD: &str = "install.json";
/// What tools\deploy.ps1 installed before the setup existed.
pub const LEGACY_UNINSTALL: &str = "uninstall.ps1";
pub const SHORTCUT: &str = "BoltTorrent.lnk";
/// Text files the release puts next to the exes (the payload carries them; uninstall removes
/// them even from a folder without a record). The «with icons» licence covers the icons drawn in
/// the setup's own window (the copy of the setup lives in the install folder too).
pub const DOCS: [&str; 4] = [
    "LICENSE",
    "NOTICE",
    "THIRD-PARTY-NOTICES.md",
    "LICENSE-with-icons.txt",
];
/// The icon licence of the releases before round 16 (their icons were Phosphor): still the setup's
/// own file, so uninstall removes it from a folder that has been updated since.
pub const OLD_ICON_LICENCE: &str = "LICENSE-phosphor-icons.txt";

/// The choices on the «Options» page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    pub desktop_shortcut: bool,
    /// Start with Windows (the app's own setting: `"<exe>" --minimized` under the Run key).
    pub autostart: bool,
    /// Open .torrent files.
    pub torrent: bool,
    /// Open magnet links.
    pub magnet: bool,
}

impl Default for Options {
    /// A first install, as the owner picked (round 12): start with Windows on (the client seeds
    /// while it runs and waits in the tray), no desktop shortcut (the Start menu one is always
    /// there), the handlers on (a torrent client is expected to open torrents; uninstall gives
    /// them back).
    fn default() -> Self {
        Options {
            desktop_shortcut: false,
            autostart: true,
            torrent: true,
            magnet: true,
        }
    }
}

impl Options {
    pub fn assoc(&self) -> winint::Assoc {
        winint::Assoc {
            torrent: self.torrent,
            magnet: self.magnet,
        }
    }
}

/// `install.json`: what this setup put in the folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub version: String,
    #[serde(default)]
    pub built: Option<u64>,
    pub files: Vec<FileEntry>,
    pub options: Options,
    /// yyyymmdd of the first install.
    #[serde(default)]
    pub installed: String,
    /// The sandbox (`--root`) this install lives in: an update the app starts stays in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sandbox: Option<PathBuf>,
}

/// An installed BoltTorrent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub dir: PathBuf,
    /// From the record, else from the Apps entry; none when neither says.
    pub version: Option<String>,
    pub built: Option<u64>,
    pub record: Option<Record>,
    /// Installed by tools\deploy.ps1 (its uninstall.ps1 is the Apps entry's command).
    pub by_script: bool,
    /// bolttorrent.exe is missing: only Repair or Uninstall make sense.
    pub broken: bool,
}

impl Installed {
    pub fn app_exe(&self) -> PathBuf {
        self.dir.join(APP_EXE)
    }
}

/// The folder an existing Apps entry names, else the default one.
pub fn install_dir(sys: &System) -> PathBuf {
    sys.reg()
        .get(&sys.root.at(UNINSTALL_KEY), "InstallLocation")
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| sys.paths.install.clone())
}

pub fn read_record(sys: &System, dir: &Path) -> Option<Record> {
    let bytes = sys.fs.read(&dir.join(RECORD)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// The installed BoltTorrent, if there is one: an Apps entry or a bolttorrent.exe in the folder.
pub fn detect(sys: &System) -> Option<Installed> {
    let key = sys.root.at(UNINSTALL_KEY);
    let reg = sys.reg();
    let entry = reg.exists(&key);
    let dir = install_dir(sys);
    let exe = sys.fs.exists(&dir.join(APP_EXE));
    if !entry && !exe {
        return None;
    }
    let by_script = reg
        .get(&key, "UninstallString")
        .is_some_and(|u| u.to_lowercase().contains(LEGACY_UNINSTALL));
    let record = read_record(sys, &dir);
    // tools\deploy.ps1 run after the setup replaces the exes and the entry but leaves the
    // setup's record behind: then the entry, not the record, says what is installed
    let trusted = record.as_ref().filter(|_| !by_script);
    let version = trusted
        .map(|r| r.version.clone())
        .or_else(|| reg.get(&key, "DisplayVersion"))
        .filter(|v| !v.is_empty());
    let built = match trusted {
        Some(r) => r.built,
        None if by_script => None,
        None => reg
            .get(&key, "BoltTorrentBuild")
            .and_then(|b| b.trim().parse().ok()),
    };
    Some(Installed {
        dir,
        version,
        built,
        record,
        by_script,
        broken: !exe,
    })
}

/// The options as Windows has them for this install.
pub fn current_options(sys: &System, inst: &Installed) -> Options {
    let exe = inst.app_exe();
    let desktop = sys.paths.desktop.join(SHORTCUT);
    let desktop_shortcut = sys.fs.exists(&desktop)
        && sys
            .shell
            .read_shortcut(&desktop)
            .is_none_or(|s| is_under(&s.target, &inst.dir));
    let autostart = winint::autostart_command(&sys.root)
        .is_some_and(|c| c.to_lowercase().contains(&exe.display().to_string().to_lowercase()))
        && winint::autostart(&sys.root);
    let assoc = winint::registered(&sys.root, &exe);
    Options {
        desktop_shortcut,
        autostart,
        torrent: assoc.torrent,
        magnet: assoc.magnet,
    }
}

// ---- what the window shows about an install (read only) ------------------------------------------

/// Copies of BoltTorrent running from `dir` that a run has to close: everything started from the
/// folder except the processes told to leave alone, another setup (the installed copy waiting
/// for this relocated one holds nothing to close), and a BoltTorrent of which only the window is left
/// until the next one's is there (`bolttorrent_winint::handover`).
pub fn open_copies(sys: &System, dir: &Path) -> Vec<crate::sys::Proc> {
    sys.procs
        .running_in(dir)
        .into_iter()
        .filter(|p| !sys.ignore_pids.contains(&p.pid))
        .filter(|p| {
            !p.exe
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case(SETUP_EXE))
        })
        .filter(|p| !sys.procs.has_let_go(p.pid))
        .collect()
}

/// The user's data folder (`%APPDATA%\bolttorrent`): what uninstall leaves, or moves to the Recycle
/// Bin when asked; the window says how much that is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DataSummary {
    /// Bytes of every file in the folder and below.
    pub bytes: u64,
    /// Torrents in `seeds.json`, when it can be read.
    pub seeds: Option<usize>,
}

/// The folder the list lives in when `config.toml` names one of its own (`data_dir`). Uninstall never
/// touches it: it may be a folder with other things in it.
pub fn data_elsewhere(sys: &System) -> Option<PathBuf> {
    let bytes = sys.fs.read(&sys.paths.data.join("config.toml")).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let table: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
    let dir = PathBuf::from(table.get("data_dir")?.as_str()?);
    let default = sys.paths.data.to_string_lossy().to_lowercase();
    let same = dir.to_string_lossy().to_lowercase().trim_end_matches('\\') == default;
    (!same && sys.fs.is_dir(&dir)).then_some(dir)
}

/// None when there is no data folder.
pub fn data_summary(sys: &System) -> Option<DataSummary> {
    let dir = &sys.paths.data;
    if !sys.fs.is_dir(dir) {
        return None;
    }
    let mut bytes = 0u64;
    let mut stack = vec![dir.clone()];
    // a folder of logs could be large; stop counting rather than hang the window
    let mut budget = 50_000usize;
    while let Some(d) = stack.pop() {
        for p in sys.fs.list(&d).unwrap_or_default() {
            budget = budget.saturating_sub(1);
            if budget == 0 {
                break;
            }
            if sys.fs.is_dir(&p) {
                stack.push(p);
            } else {
                bytes += sys.fs.len(&p).unwrap_or(0);
            }
        }
    }
    let seeds = sys
        .fs
        .read(&dir.join("seeds.json"))
        .ok()
        .and_then(|b| count_seeds(&b));
    Some(DataSummary { bytes, seeds })
}

/// `{"seeds": [...]}` as the app writes it (a bare array is counted too).
fn count_seeds(bytes: &[u8]) -> Option<usize> {
    // a file saved by an editor may start with a UTF-8 byte order mark
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    v.get("seeds").unwrap_or(&v).as_array().map(Vec::len)
}

/// How the pieces of an install stand: the maintenance page lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    /// Every file the record lists is there with its size (`None`: no record to compare with,
    /// an install by tools\deploy.ps1).
    pub files: Option<bool>,
    pub start_menu: bool,
    pub apps_entry: bool,
}

pub fn status(sys: &System, inst: &Installed) -> Status {
    let fs = &*sys.fs;
    let files = if inst.broken {
        Some(false)
    } else {
        inst.record.as_ref().filter(|_| !inst.by_script).map(|r| {
            r.files.iter().all(|f| {
                let p = inst.dir.join(&f.name);
                fs.len(&p).is_ok_and(|n| n == f.size)
            })
        })
    };
    let at = sys.paths.start_menu.join(SHORTCUT);
    let start_menu = fs.exists(&at)
        && sys
            .shell
            .read_shortcut(&at)
            .is_none_or(|s| is_under(&s.target, &inst.dir));
    Status {
        files,
        start_menu,
        apps_entry: sys.reg().exists(&sys.root.at(UNINSTALL_KEY)),
    }
}

/// yyyymmdd of the first install: from the record, else from the Apps entry.
pub fn installed_on(sys: &System, inst: &Installed) -> Option<String> {
    inst.record
        .as_ref()
        .map(|r| r.installed.clone())
        .filter(|d| d.len() == 8)
        .or_else(|| {
            sys.reg()
                .get(&sys.root.at(UNINSTALL_KEY), "InstallDate")
                .filter(|d| d.len() == 8 && d.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// A program's name for a ProgId, as people know it: `qBittorrent.File.Torrent` → qBittorrent,
/// `Applications\utorrent.exe` → utorrent; else the name of the exe its open command starts.
fn program_name(sys: &System, prog_id: &str) -> Option<String> {
    let id = prog_id.trim();
    if id.is_empty() {
        return None;
    }
    if id.to_lowercase().starts_with("applications\\") {
        let file = id.rsplit('\\').next().unwrap_or(id);
        return Path::new(file)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string());
    }
    let first = id.split('.').next().unwrap_or("");
    let generic = ["torrent", "magnet", "url", "bittorrent", "file"];
    if first.len() >= 2 && !generic.contains(&first.to_lowercase().as_str()) {
        return Some(first.to_owned());
    }
    sys.reg()
        .get(
            &sys.root.classes(&format!("{id}\\shell\\open\\command")),
            "",
        )
        .and_then(|c| exe_name(&c))
}

/// `"C:\qbt\qbittorrent.exe" "%1"` → qbittorrent.
fn exe_name(command: &str) -> Option<String> {
    let c = command.trim();
    let path = match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => c.split(".exe").next().map(|s| s.trim())?,
    };
    let file = Path::new(path).file_stem()?.to_string_lossy().to_string();
    (!file.is_empty()).then_some(file)
}

/// The program that opens `.torrent` files now, when it is not the BoltTorrent of `dir` («qBittorrent
/// opens them now»). Best effort: the user's own choice and classes; programs registered for the
/// whole machine are not looked at.
pub fn torrent_opener(sys: &System, dir: &Path) -> Option<String> {
    let reg = sys.reg();
    let root = &sys.root;
    let id = reg
        .get(
            &root.at("Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.torrent\\UserChoice"),
            "ProgId",
        )
        .or_else(|| reg.get(&root.classes(".torrent"), ""))?;
    let ours = reg
        .get(&root.classes(&format!("{id}\\shell\\open\\command")), "")
        .and_then(|c| {
            let c = c.trim().trim_start_matches('"').to_owned();
            c.split('"').next().map(|p| is_under(Path::new(p), dir))
        })
        .unwrap_or(false);
    if ours || id.eq_ignore_ascii_case("BoltTorrent.torrent") {
        return None;
    }
    program_name(sys, &id)
}

/// The program BoltTorrent took `.torrent` or `magnet:` from, which uninstall gives them back to.
pub fn previous_opener(sys: &System) -> Option<String> {
    let reg = sys.reg();
    let prev = sys.root.at("BoltTorrent\\PrevAssoc");
    reg.get(&prev, ".torrent")
        .and_then(|id| program_name(sys, &id))
        .or_else(|| reg.get(&prev, "magnet.command").and_then(|c| exe_name(&c)))
}

/// yyyymmdd of today (UTC: the Apps entry only shows the day).
pub fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    // civil from days (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}{m:02}{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_is_a_date() {
        let t = today();
        assert_eq!(t.len(), 8);
        assert!(t.starts_with("20"));
    }
}
