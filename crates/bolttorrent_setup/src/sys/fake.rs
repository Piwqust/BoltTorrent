//! Test doubles, and the sandbox `--root <dir>` runs in.
//!
//! * `TestFs`: real files (in a temp folder), with faults on demand: a locked file, a full disk
//!   in the middle of a write, a folder Windows refuses.
//! * `FakeShell`: shortcuts as small JSON files, launches written down.
//! * `FakeProcs`: pretend processes that quit when asked, close on WM_CLOSE, or refuse.
//! * the registry is `bolttorrent_winint::reg::MemReg`.

use std::{
    ffi::OsString,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering},
    },
    time::Duration,
};

use bolttorrent_winint::{Root, reg::MemReg};
use serde::{Deserialize, Serialize};

use super::{FileWrite, Fs, Paths, Proc, Procs, Shell, Shortcut, System, is_under};

// ---- files -------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Create,
    Write,
    Rename,
    Remove,
    Trash,
}

#[derive(Clone, Debug)]
struct Fault {
    op: Op,
    /// The fault hits paths whose text contains this (lower case).
    path: String,
    /// The Windows error code it fails with.
    os_error: i32,
    /// For `Write`: how many bytes go through before it fails.
    after: u64,
    /// How many more times it hits (none: until it is cleared).
    times: Option<u32>,
}

/// Real files with faults on demand.
#[derive(Default)]
pub struct TestFs {
    faults: Mutex<Vec<Fault>>,
    /// Where `trash` moves things (the sandbox's RecycleBin); none: removed for good (tests).
    trash_dir: Option<PathBuf>,
    free: Mutex<Option<u64>>,
    trashed: AtomicUsize,
}

impl TestFs {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_trash(dir: PathBuf) -> Self {
        Self {
            trash_dir: Some(dir),
            ..Self::default()
        }
    }

    /// `op` on a path containing `path` fails with Windows error `os_error` (32: in use,
    /// 112: disk full, 5: access denied).
    pub fn fail(&self, op: Op, path: &str, os_error: i32) {
        self.lock().push(Fault {
            op,
            path: path.to_lowercase(),
            os_error,
            after: 0,
            times: None,
        });
    }

    /// The same, but only the next `times` times: a scanner that lets go after a moment.
    pub fn fail_times(&self, op: Op, path: &str, os_error: i32, times: u32) {
        self.fail(op, path, os_error);
        if let Some(f) = self.lock().last_mut() {
            f.times = Some(times);
        }
    }

    /// Writing a file whose path contains `path` fails after `after` bytes (a disk that fills up).
    pub fn fail_write_after(&self, path: &str, after: u64, os_error: i32) {
        self.lock().push(Fault {
            op: Op::Write,
            path: path.to_lowercase(),
            os_error,
            after,
            times: None,
        });
    }

    pub fn clear_faults(&self) {
        self.lock().clear();
    }

    /// What `free_space` answers (none: the disk's real free space).
    pub fn set_free(&self, bytes: Option<u64>) {
        *self.free.lock().unwrap_or_else(|e| e.into_inner()) = bytes;
    }

    pub fn trashed(&self) -> usize {
        self.trashed.load(Ordering::Relaxed)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Fault>> {
        self.faults.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn fault(&self, op: Op, p: &Path) -> Option<Fault> {
        let text = p.to_string_lossy().to_lowercase();
        let mut faults = self.lock();
        let f = faults
            .iter_mut()
            .find(|f| f.op == op && text.contains(&f.path) && f.times != Some(0))?;
        f.times = f.times.map(|n| n - 1);
        Some(f.clone())
    }

    fn check(&self, op: Op, p: &Path) -> io::Result<()> {
        match self.fault(op, p) {
            Some(f) => Err(io::Error::from_raw_os_error(f.os_error)),
            None => Ok(()),
        }
    }
}

struct TestFile {
    file: std::fs::File,
    /// Bytes left before a planned failure, and its error.
    fail: Option<(u64, i32)>,
}

impl Write for TestFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some((left, code)) = self.fail.as_mut() {
            if *left == 0 {
                return Err(io::Error::from_raw_os_error(*code));
            }
            let n = (*left as usize).min(buf.len());
            let n = self.file.write(&buf[..n])?;
            *left -= n as u64;
            return Ok(n);
        }
        self.file.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl FileWrite for TestFile {
    fn finish(mut self: Box<Self>) -> io::Result<()> {
        self.file.flush()?;
        self.file.sync_all()
    }
}

impl Fs for TestFs {
    fn exists(&self, p: &Path) -> bool {
        p.exists()
    }
    fn is_dir(&self, p: &Path) -> bool {
        p.is_dir()
    }
    fn create_dir_all(&self, p: &Path) -> io::Result<()> {
        self.check(Op::Create, p)?;
        std::fs::create_dir_all(p)
    }
    fn create(&self, p: &Path) -> io::Result<Box<dyn FileWrite>> {
        self.check(Op::Create, p)?;
        let fail = self.fault(Op::Write, p).map(|f| (f.after, f.os_error));
        Ok(Box::new(TestFile {
            file: std::fs::File::create(p)?,
            fail,
        }))
    }
    fn open(&self, p: &Path) -> io::Result<Box<dyn Read + Send>> {
        Ok(Box::new(io::BufReader::new(std::fs::File::open(p)?)))
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.check(Op::Rename, from)?;
        if to.exists() {
            // ERROR_ALREADY_EXISTS: the real call is told not to replace
            return Err(io::Error::from_raw_os_error(183));
        }
        std::fs::rename(from, to)
    }
    fn remove_file(&self, p: &Path) -> io::Result<()> {
        self.check(Op::Remove, p)?;
        std::fs::remove_file(p)
    }
    fn remove_dir(&self, p: &Path) -> io::Result<()> {
        self.check(Op::Remove, p)?;
        std::fs::remove_dir(p)
    }
    fn remove_dir_all(&self, p: &Path) -> io::Result<()> {
        self.check(Op::Remove, p)?;
        std::fs::remove_dir_all(p)
    }
    fn list(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let mut out: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .collect();
        out.sort();
        Ok(out)
    }
    fn len(&self, p: &Path) -> io::Result<u64> {
        Ok(std::fs::metadata(p)?.len())
    }
    fn free_space(&self, dir: &Path) -> io::Result<u64> {
        if let Some(n) = *self.free.lock().unwrap_or_else(|e| e.into_inner()) {
            return Ok(n);
        }
        #[cfg(windows)]
        {
            super::real::free_space(dir)
        }
        #[cfg(not(windows))]
        {
            let _ = dir;
            Ok(u64::MAX / 2)
        }
    }
    fn trash(&self, p: &Path) -> io::Result<()> {
        self.check(Op::Trash, p)?;
        self.trashed.fetch_add(1, Ordering::Relaxed);
        match &self.trash_dir {
            Some(bin) => {
                std::fs::create_dir_all(bin)?;
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                let mut to = bin.join(&*name);
                let mut n = 1;
                while to.exists() {
                    n += 1;
                    to = bin.join(format!("{name} ({n})"));
                }
                std::fs::rename(p, to)
            }
            None if p.is_dir() => std::fs::remove_dir_all(p),
            None => std::fs::remove_file(p),
        }
    }
}

// ---- shell -------------------------------------------------------------------------------------

/// Shortcuts as JSON files; launches and shell notices counted.
#[derive(Default)]
pub struct FakeShell {
    pub launched: Mutex<Vec<PathBuf>>,
    /// The command line of each launch.
    pub launch_args: Mutex<Vec<String>>,
    /// The sandbox writes its launches down here instead of starting anything: one line each,
    /// the exe, a tab, the command line.
    pub launch_log: Option<PathBuf>,
    pub notices: AtomicUsize,
    pub fail_shortcuts: AtomicBool,
}

impl Shell for FakeShell {
    fn write_shortcut(&self, at: &Path, s: &Shortcut) -> io::Result<()> {
        if self.fail_shortcuts.load(Ordering::Relaxed) {
            return Err(io::Error::from_raw_os_error(5));
        }
        if let Some(dir) = at.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(
            at,
            serde_json::to_vec_pretty(s).map_err(io::Error::other)?,
        )
    }
    fn read_shortcut(&self, at: &Path) -> Option<Shortcut> {
        serde_json::from_slice(&std::fs::read(at).ok()?).ok()
    }
    fn associations_changed(&self) {
        self.notices.fetch_add(1, Ordering::Relaxed);
    }
    fn launch_with(&self, exe: &Path, args: &str) -> io::Result<()> {
        if let Some(log) = &self.launch_log {
            let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log)?;
            writeln!(f, "{}\t{args}", exe.display())?;
        }
        self.launch_args
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(args.to_owned());
        self.launched
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(exe.to_owned());
        Ok(())
    }
}

// ---- processes ---------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Behaviour {
    /// Quits on `--do quit` (the app as it is).
    QuitsWhenAsked,
    /// Ignores `--do quit` but closes on WM_CLOSE (the classic window, an old build).
    ClosesOnWmClose,
    /// Stays until it is killed (a hung app).
    Stubborn,
    /// On its way out by itself: gone after it was waited for this many times (the app that
    /// started its own update; one that finishes a file move first takes longer).
    Leaves { waits: u32 },
    /// Listens for its own process id (a BoltTorrent later than 2.1.0).
    Listens,
    /// Started its own update and lets go of everything but its window once it was waited for; the
    /// process stays until the next BoltTorrent has come.
    LeavesItsWindow { let_go: bool },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FakeProc {
    pub pid: u32,
    pub exe: PathBuf,
    pub behaviour: Behaviour,
}

/// Pretend processes; what was done to them is written down in `log`.
#[derive(Default)]
pub struct FakeProcs {
    pub procs: Mutex<Vec<FakeProc>>,
    pub log: Mutex<Vec<String>>,
    pub spawned: Mutex<Vec<(PathBuf, Vec<OsString>)>>,
    next_pid: AtomicU32,
}

impl FakeProcs {
    pub fn new(procs: Vec<FakeProc>) -> Self {
        Self {
            procs: Mutex::new(procs),
            next_pid: AtomicU32::new(9000),
            ..Self::default()
        }
    }

    pub fn add(&self, pid: u32, exe: &Path, behaviour: Behaviour) {
        self.lock().push(FakeProc {
            pid,
            exe: exe.to_owned(),
            behaviour,
        });
    }

    pub fn log(&self) -> Vec<String> {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<FakeProc>> {
        self.procs.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn note(&self, s: String) {
        self.log.lock().unwrap_or_else(|e| e.into_inner()).push(s);
    }

    fn has(&self, pid: u32) -> bool {
        self.lock().iter().any(|p| p.pid == pid)
    }
}

impl Procs for FakeProcs {
    fn running_in(&self, dir: &Path) -> Vec<Proc> {
        self.lock()
            .iter()
            .filter(|p| is_under(&p.exe, dir))
            .map(|p| Proc {
                pid: p.pid,
                exe: p.exe.clone(),
            })
            .collect()
    }
    fn signal_quit(&self, pid: u32) -> bool {
        let heard = {
            let mut procs = self.lock();
            let before = procs.len();
            procs.retain(|p| !(p.pid == pid && p.behaviour == Behaviour::Listens));
            procs.len() != before
        };
        if heard {
            self.note(format!("signal-quit {pid}"));
        }
        heard
    }
    fn ask_quit(&self, app: &Path) -> io::Result<()> {
        self.note(format!("ask-quit {}", app.display()));
        let dir = app.parent().unwrap_or(app).to_owned();
        self.lock()
            .retain(|p| !(p.behaviour == Behaviour::QuitsWhenAsked && is_under(&p.exe, &dir)));
        Ok(())
    }
    fn close_windows(&self, pid: u32) -> bool {
        self.note(format!("close {pid}"));
        let had = self.has(pid);
        self.lock()
            .retain(|p| !(p.pid == pid && p.behaviour == Behaviour::ClosesOnWmClose));
        had
    }
    fn wait_exit(&self, pid: u32, _timeout: Duration) -> bool {
        self.lock().retain_mut(|p| match &mut p.behaviour {
            Behaviour::Leaves { waits } if p.pid == pid => {
                *waits = waits.saturating_sub(1);
                *waits > 0
            }
            _ => true,
        });
        !self.has(pid)
    }
    fn wait_left(&self, pid: u32, timeout: Duration) -> bool {
        for p in self.lock().iter_mut().filter(|p| p.pid == pid) {
            if let Behaviour::LeavesItsWindow { let_go } = &mut p.behaviour {
                *let_go = true;
                return true;
            }
        }
        self.wait_exit(pid, timeout)
    }
    fn has_let_go(&self, pid: u32) -> bool {
        self.lock()
            .iter()
            .any(|p| p.pid == pid && p.behaviour == Behaviour::LeavesItsWindow { let_go: true })
    }
    fn kill(&self, pid: u32) -> io::Result<()> {
        self.note(format!("kill {pid}"));
        self.lock().retain(|p| p.pid != pid);
        Ok(())
    }
    fn spawn(&self, exe: &Path, args: &[OsString]) -> io::Result<u32> {
        self.spawned
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((exe.to_owned(), args.to_vec()));
        Ok(self.next_pid.fetch_add(1, Ordering::Relaxed))
    }
    fn spawn_raw(&self, exe: &Path, cmdline: &str) -> io::Result<u32> {
        self.spawn(exe, &[OsString::from(cmdline)])
    }
    fn exit_code(&self, _pid: u32) -> Option<u32> {
        Some(0)
    }
    fn own_pid(&self) -> u32 {
        4242
    }
    fn sleep(&self, _d: Duration) {}
}

/// The sandbox's processes: the pretend ones from `processes.json` for everything the setup
/// closes, real ones for what it starts (the relocated uninstaller, the last cleanup), so a
/// sandboxed uninstall runs its self-removal for real, inside the folder. A real program
/// started from inside the sandbox is seen and waited for too, but never asked to quit,
/// closed or stopped.
struct SandboxProcs {
    fake: FakeProcs,
    root: PathBuf,
}

impl Procs for SandboxProcs {
    fn running_in(&self, dir: &Path) -> Vec<Proc> {
        let mut out = self.fake.running_in(dir);
        #[cfg(windows)]
        if is_under(dir, &self.root) {
            out.extend(super::real::RealProcs.running_in(dir));
        }
        out
    }
    fn signal_quit(&self, pid: u32) -> bool {
        self.fake.signal_quit(pid)
    }
    fn ask_quit(&self, app: &Path) -> io::Result<()> {
        self.fake.ask_quit(app)
    }
    fn close_windows(&self, pid: u32) -> bool {
        self.fake.close_windows(pid)
    }
    fn wait_exit(&self, pid: u32, timeout: Duration) -> bool {
        if self.fake.has(pid) {
            return false;
        }
        #[cfg(windows)]
        {
            super::real::RealProcs.wait_exit(pid, timeout)
        }
        #[cfg(not(windows))]
        {
            let _ = timeout;
            true
        }
    }
    fn wait_left(&self, pid: u32, timeout: Duration) -> bool {
        if self.fake.has(pid) {
            return self.fake.wait_left(pid, timeout);
        }
        #[cfg(windows)]
        {
            super::real::RealProcs.wait_left(pid, timeout)
        }
        #[cfg(not(windows))]
        {
            self.wait_exit(pid, timeout)
        }
    }
    fn has_let_go(&self, pid: u32) -> bool {
        #[cfg(windows)]
        if super::real::RealProcs.has_let_go(pid) {
            return true;
        }
        self.fake.has_let_go(pid)
    }
    fn kill(&self, pid: u32) -> io::Result<()> {
        self.fake.kill(pid)
    }
    fn spawn(&self, exe: &Path, args: &[OsString]) -> io::Result<u32> {
        #[cfg(windows)]
        {
            super::real::RealProcs.spawn(exe, args)
        }
        #[cfg(not(windows))]
        {
            self.fake.spawn(exe, args)
        }
    }
    fn spawn_raw(&self, exe: &Path, cmdline: &str) -> io::Result<u32> {
        #[cfg(windows)]
        {
            super::real::RealProcs.spawn_raw(exe, cmdline)
        }
        #[cfg(not(windows))]
        {
            self.fake.spawn_raw(exe, cmdline)
        }
    }
    fn exit_code(&self, pid: u32) -> Option<u32> {
        #[cfg(windows)]
        {
            super::real::RealProcs.exit_code(pid)
        }
        #[cfg(not(windows))]
        {
            self.fake.exit_code(pid)
        }
    }
    fn own_pid(&self) -> u32 {
        std::process::id()
    }
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d)
    }
}

/// The folders of a sandbox in `dir`.
pub fn sandbox_paths(dir: &Path, setup_exe: PathBuf) -> Paths {
    Paths {
        install: dir.join("Programs").join("BoltTorrent"),
        start_menu: dir.join("StartMenu").join("Programs"),
        desktop: dir.join("Desktop"),
        data: dir.join("AppData").join("bolttorrent"),
        temp: dir.join("Temp"),
        setup_exe,
        cmd: PathBuf::from(
            std::env::var_os("ComSpec").unwrap_or_else(|| "C:\\Windows\\System32\\cmd.exe".into()),
        ),
    }
}

pub fn sandbox(dir: &Path) -> io::Result<System> {
    std::fs::create_dir_all(dir)?;
    let dir = std::path::absolute(dir)?;
    let reg = Arc::new(MemReg::file(&dir.join("registry.json"))?);
    let procs_file = dir.join("processes.json");
    let procs: Vec<FakeProc> = match std::fs::read(&procs_file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
        Err(_) => Vec::new(),
    };
    let paths = sandbox_paths(&dir, std::env::current_exe()?);
    std::fs::create_dir_all(&paths.temp)?;
    Ok(System {
        fs: Arc::new(TestFs::with_trash(dir.join("RecycleBin"))),
        root: Root::with(reg),
        shell: Arc::new(FakeShell {
            launch_log: Some(dir.join("launches.txt")),
            ..FakeShell::default()
        }),
        procs: Arc::new(SandboxProcs {
            fake: FakeProcs::new(procs),
            root: dir.clone(),
        }),
        paths,
        ignore_pids: Vec::new(),
        sandbox: Some(dir),
    })
}

/// A system for engine tests: a temp folder, an in-memory registry, fake shell and processes,
/// and handles on each to look at or to make fail.
#[cfg(test)]
pub struct TestSys {
    pub sys: System,
    pub fs: Arc<TestFs>,
    pub reg: Arc<MemReg>,
    pub shell: Arc<FakeShell>,
    pub procs: Arc<FakeProcs>,
    pub dir: tempfile::TempDir,
}

#[cfg(test)]
impl TestSys {
    /// `setup_exe`: the setup that "runs" (a packed one from `payload::tests::make_setup`).
    pub fn new(setup_exe: &Path) -> TestSys {
        let dir = tempfile::tempdir().expect("temp dir");
        let mut paths = sandbox_paths(dir.path(), setup_exe.to_owned());
        paths.cmd = PathBuf::from("C:\\Windows\\System32\\cmd.exe");
        std::fs::create_dir_all(&paths.temp).unwrap();
        let fs = Arc::new(TestFs::new());
        let reg = Arc::new(MemReg::new());
        let shell = Arc::new(FakeShell::default());
        let procs = Arc::new(FakeProcs::new(Vec::new()));
        let sys = System {
            fs: fs.clone(),
            root: Root::with(reg.clone()),
            shell: shell.clone(),
            procs: procs.clone(),
            paths,
            ignore_pids: Vec::new(),
            sandbox: Some(dir.path().to_owned()),
        };
        TestSys {
            sys,
            fs,
            reg,
            shell,
            procs,
            dir,
        }
    }
}
