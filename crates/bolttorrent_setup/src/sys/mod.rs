//! Everything the setup does to the computer goes through these traits: files (`Fs`), the
//! registry (`bolttorrent_winint::reg::Reg`, inside `Root`), shortcuts and the shell (`Shell`) and
//! processes (`Procs`). `real` is Windows; `fake` holds the test doubles and the sandbox that
//! `--root <dir>` runs in, where files stay inside the folder, the registry is a JSON file there,
//! shortcuts are small JSON files and no process is touched.

pub mod fake;
#[cfg(windows)]
pub mod real;

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use bolttorrent_winint::Root;

/// A file being written; `finish` flushes it to the disk (a power cut must not leave zeros, as
/// it did to seeds.json on 2026-12-10).
pub trait FileWrite: Write + Send {
    fn finish(self: Box<Self>) -> io::Result<()>;
}

pub trait Fs: Send + Sync {
    fn exists(&self, p: &Path) -> bool;
    fn is_dir(&self, p: &Path) -> bool;
    fn create_dir_all(&self, p: &Path) -> io::Result<()>;
    /// Creates or truncates a file.
    fn create(&self, p: &Path) -> io::Result<Box<dyn FileWrite>>;
    fn open(&self, p: &Path) -> io::Result<Box<dyn Read + Send>>;
    /// Renames a file or folder; the target must not exist.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_file(&self, p: &Path) -> io::Result<()>;
    /// Removes an empty folder.
    fn remove_dir(&self, p: &Path) -> io::Result<()>;
    fn remove_dir_all(&self, p: &Path) -> io::Result<()>;
    /// The entries of a folder (full paths).
    fn list(&self, dir: &Path) -> io::Result<Vec<PathBuf>>;
    fn len(&self, p: &Path) -> io::Result<u64>;
    /// Free bytes on the disk that holds `dir` (or its nearest existing parent).
    fn free_space(&self, dir: &Path) -> io::Result<u64>;
    /// Moves a file or folder to the Recycle Bin (the sandbox: to `<root>\RecycleBin`).
    fn trash(&self, p: &Path) -> io::Result<()>;

    fn read(&self, p: &Path) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        self.open(p)?.read_to_end(&mut out)?;
        Ok(out)
    }

    /// Writes a small file whole: into `<name>.tmp`, flushed, then renamed over the old one.
    fn write_atomic(&self, p: &Path, data: &[u8]) -> io::Result<()> {
        let tmp = with_suffix(p, ".tmp");
        let mut w = self.create(&tmp)?;
        w.write_all(data)?;
        w.finish()?;
        if self.exists(p) {
            self.remove_file(p)?;
        }
        self.rename(&tmp, p)
    }

    /// Copies a file through the trait (so tests can make it fail), flushed to the disk.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<u64> {
        let mut r = self.open(from)?;
        let mut w = self.create(to)?;
        let n = io::copy(&mut r, &mut w)?;
        w.finish()?;
        Ok(n)
    }

    /// Copies the first `len` bytes of a file.
    fn copy_prefix(&self, from: &Path, to: &Path, len: u64) -> io::Result<u64> {
        let r = self.open(from)?;
        let mut w = self.create(to)?;
        let n = io::copy(&mut r.take(len), &mut w)?;
        w.finish()?;
        Ok(n)
    }
}

/// `name` + `suffix` in the same folder: `a.exe` → `a.exe.new`.
pub fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

/// Whether `p` lies inside `dir` (paths compared without regard to case, as Windows does).
pub fn is_under(p: &Path, dir: &Path) -> bool {
    let (p, d) = (
        p.to_string_lossy().to_lowercase().replace('/', "\\"),
        dir.to_string_lossy().to_lowercase().replace('/', "\\"),
    );
    let d = d.trim_end_matches('\\');
    p.len() > d.len() + 1 && p.starts_with(d) && p.as_bytes()[d.len()] == b'\\'
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shortcut {
    pub target: PathBuf,
    #[serde(default)]
    pub args: String,
    pub workdir: PathBuf,
    pub icon: PathBuf,
    pub description: String,
    /// The AppUserModelID: a pinned shortcut and the running window share one taskbar button.
    pub app_id: Option<String>,
}

pub trait Shell: Send + Sync {
    fn write_shortcut(&self, at: &Path, s: &Shortcut) -> io::Result<()>;
    fn read_shortcut(&self, at: &Path) -> Option<Shortcut>;
    /// Tells Explorer the file associations changed.
    fn associations_changed(&self);
    /// Starts the installed app for the user.
    fn launch(&self, exe: &Path) -> io::Result<()> {
        self.launch_with(exe, "")
    }
    /// The same with a command line as it is (the caller quotes what needs quotes).
    fn launch_with(&self, exe: &Path, args: &str) -> io::Result<()>;
    /// Starts it in the tray, behind this window.
    fn launch_in_tray(&self, exe: &Path) -> io::Result<()> {
        self.launch_with(exe, "--minimized")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proc {
    pub pid: u32,
    pub exe: PathBuf,
}

pub trait Procs: Send + Sync {
    /// Processes started from files inside `dir`, not this one.
    fn running_in(&self, dir: &Path) -> Vec<Proc>;
    /// Asks one BoltTorrent to quit as the tray menu's Quit does (it saves its list and stops
    /// announcing). False when it does not listen: BoltTorrent 2.1.0, the classic window.
    fn signal_quit(&self, pid: u32) -> bool;
    /// The way to ask BoltTorrent 2.1.0: runs `<app> --do quit` hidden and waits for that helper to
    /// end. One that finds nobody to talk to is ended here: left alone it shows a message box and
    /// keeps the exe in use.
    fn ask_quit(&self, app: &Path) -> io::Result<()>;
    /// Sends WM_CLOSE to the process's top-level windows; false when it has none.
    fn close_windows(&self, pid: u32) -> bool;
    /// True when the process has ended (or was never there) within `timeout`.
    fn wait_exit(&self, pid: u32, timeout: Duration) -> bool;
    /// The same, or it has let go of everything but its window (`bolttorrent_winint::handover`): its files
    /// may be changed then.
    fn wait_left(&self, pid: u32, timeout: Duration) -> bool {
        self.wait_exit(pid, timeout)
    }
    /// It runs, and has let go of everything but its window.
    fn has_let_go(&self, _pid: u32) -> bool {
        false
    }
    fn kill(&self, pid: u32) -> io::Result<()>;
    /// Starts a program with no window; returns its process id.
    fn spawn(&self, exe: &Path, args: &[OsString]) -> io::Result<u32>;
    /// The same with a command line as it is (cmd.exe parses its own: no quoting is added).
    fn spawn_raw(&self, exe: &Path, cmdline: &str) -> io::Result<u32>;
    /// The exit code of a process `spawn` started, once it has ended.
    fn exit_code(&self, pid: u32) -> Option<u32>;
    fn own_pid(&self) -> u32;
    fn sleep(&self, d: Duration);
}

/// The one setup that may change the install in `dir` now; held until it is dropped. None when
/// another one is still at work after `wait`.
pub fn take_turn(dir: &Path, wait: Duration) -> Option<Turn> {
    #[cfg(windows)]
    {
        real::take_turn(dir, wait).map(Turn)
    }
    #[cfg(not(windows))]
    {
        let _ = (dir, wait);
        Some(Turn(()))
    }
}

#[cfg(windows)]
pub struct Turn(#[expect(dead_code, reason = "held, not read")] real::Turn);
#[cfg(not(windows))]
pub struct Turn(#[expect(dead_code, reason = "held, not read")] ());

/// The folders the setup works with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paths {
    /// `%LOCALAPPDATA%\Programs\BoltTorrent`, unless the Apps entry names another place.
    pub install: PathBuf,
    /// `...\Start Menu\Programs`.
    pub start_menu: PathBuf,
    pub desktop: PathBuf,
    /// The user's list and settings: `%APPDATA%\bolttorrent` (never touched but by an opt-in
    /// «delete my list and settings» on uninstall).
    pub data: PathBuf,
    pub temp: PathBuf,
    /// This setup exe.
    pub setup_exe: PathBuf,
    /// cmd.exe, for the last cleanup of a relocated uninstaller.
    pub cmd: PathBuf,
}

/// The computer, as the engine sees it.
#[derive(Clone)]
pub struct System {
    pub fs: Arc<dyn Fs>,
    /// HKCU\Software of the registry in use.
    pub root: Root,
    pub shell: Arc<dyn Shell>,
    pub procs: Arc<dyn Procs>,
    pub paths: Paths,
    /// Processes not to close: the installed setup that started this relocated copy and waits.
    pub ignore_pids: Vec<u32>,
    /// A sandbox (`--root`): nothing outside its folder is touched.
    pub sandbox: Option<PathBuf>,
}

impl System {
    /// This Windows user's computer.
    #[cfg(windows)]
    pub fn real() -> io::Result<System> {
        real::system()
    }

    /// Everything inside `dir`: files under it, the registry in `dir\registry.json`, shortcuts as
    /// JSON files, processes from `dir\processes.json` (for checks of «BoltTorrent is still open»).
    pub fn sandbox(dir: &Path) -> io::Result<System> {
        fake::sandbox(dir)
    }

    pub fn reg(&self) -> &dyn bolttorrent_winint::reg::Reg {
        self.root.reg()
    }
}
