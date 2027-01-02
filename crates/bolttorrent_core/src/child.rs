//! Programs that are not ours and have to end with BoltTorrent: the search plugins' Python, a yt-dlp. Each is started
//! without a window, in a family of its own (a job object on Windows, a process group elsewhere), and the whole family
//! ends when it is dropped, whoever in it was started by whom.

use std::{io, path::{Path, PathBuf}, sync::Arc, time::Duration};

use parking_lot::Mutex;
use tokio::{
    io::{AsyncRead, AsyncReadExt as _},
    process::{Child, Command},
};

/// How much of an output is kept, from its end.
const KEPT: usize = 1024 * 1024;
/// How long the members of a family that was ended may take to be gone.
const GONE: Duration = Duration::from_secs(5);

/// Starts `cmd`. What it starts itself ends with it, when the second value is dropped; where that cannot be had, it is
/// not started.
pub fn start(cmd: Command) -> io::Result<(Child, Family)> {
    start_in(cmd, true)
}

/// The same for a program that may run without that: a system that refuses it a job (somebody else's, which lets
/// nobody in) gets a line in the log.
pub fn start_anyway(cmd: Command) -> io::Result<(Child, Family)> {
    start_in(cmd, false)
}

fn start_in(mut cmd: Command, must: bool) -> io::Result<(Child, Family)> {
    cmd.kill_on_drop(true);
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};
        // It does not run before it is in the job: a program that unpacks itself and starts the real one at once
        // would leave that one outside.
        cmd.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
    }
    #[cfg(unix)]
    cmd.process_group(0);
    let child = cmd.spawn()?;
    let family = Family::of(&child, must)?;
    Ok((child, family))
}

/// An empty folder of our own, made for one run of a program as its current one, and gone after it. Windows and some
/// programs look for other programs there first (yt-dlp for a deno.exe), so nobody else may ever have written into it.
pub struct EmptyFolder(PathBuf);

/// What they are made in, in the data folder: the first of these that is no file or link of somebody's.
const RUNS: [&str; 3] = ["runs", "runs-2", "runs-3"];

impl EmptyFolder {
    pub fn new(data_dir: &Path) -> io::Result<Self> {
        let mut all = None;
        for name in RUNS {
            let dir = data_dir.join(name);
            match std::fs::create_dir(&dir) {
                Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e),
                _ => {}
            }
            // Not a link to where somebody else can write.
            if std::fs::symlink_metadata(&dir)?.is_dir() {
                all = Some(dir);
                break;
            }
        }
        let all = all.ok_or_else(|| io::Error::other(format!("{} is no folder", data_dir.join(RUNS[0]).display())))?;
        let own = all.join(format!("{:016x}", rand::random::<u64>()));
        // Never one that is there already.
        std::fs::create_dir(&own)?;
        let own = Self(own);
        if std::fs::read_dir(&own.0)?.next().is_some() {
            return Err(io::Error::other(format!("{} is not empty", own.0.display())));
        }
        Ok(own)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// Those of a run that was cut off. Before any program is started.
    pub(crate) fn sweep(data_dir: &Path) {
        for all in RUNS.map(|name| data_dir.join(name)) {
            if !std::fs::symlink_metadata(&all).is_ok_and(|m| m.is_dir()) {
                continue;
            }
            for one in std::fs::read_dir(&all).into_iter().flatten().flatten() {
                let _ = std::fs::remove_dir(one.path());
            }
        }
    }
}

impl Drop for EmptyFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

#[cfg(windows)]
pub struct Family(Option<windows_sys::Win32::Foundation::HANDLE>);

// SAFETY: a job handle may be used and closed from any thread.
#[cfg(windows)]
unsafe impl Send for Family {}
#[cfg(windows)]
unsafe impl Sync for Family {}

#[cfg(windows)]
impl Family {
    fn of(child: &Child, must: bool) -> io::Result<Self> {
        let family = match Self::with_job(child) {
            Err(e) if must => return Err(e),
            Err(e) => {
                tracing::warn!("A program runs without a job, and what it starts may outlive it: {e}");
                Self(None)
            }
            Ok(family) => family,
        };
        wake(child.id().unwrap_or(0))?;
        Ok(family)
    }

    fn with_job(child: &Child) -> io::Result<Self> {
        #[cfg(test)]
        if tests::REFUSED.get() {
            return Err(io::Error::from_raw_os_error(5));
        }
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JobObjectExtendedLimitInformation, SetInformationJobObject,
        };
        let process = child.raw_handle().ok_or_else(|| io::Error::other("it ended at once"))?;
        // SAFETY: a job without a name or attributes; the limits outlive the call that reads them; the child's handle
        // is alive while `child` is.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err(io::Error::last_os_error());
            }
            let family = Self(Some(job));
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = size_of_val(&limits) as u32;
            if SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size) == 0
                || AssignProcessToJobObject(job, process) == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(family)
        }
    }

    /// Ends all of them and waits until they have let go of their files.
    pub async fn end(self, leader: &mut Child) {
        if let Some(job) = self.0 {
            // SAFETY: our own job.
            unsafe { windows_sys::Win32::System::JobObjects::TerminateJobObject(job, 1) };
        }
        let _ = leader.kill().await;
        gone(|| self.has_members()).await;
    }

    fn has_members(&self) -> bool {
        use windows_sys::Win32::System::JobObjects::{
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JobObjectBasicAccountingInformation, QueryInformationJobObject,
        };
        let Some(job) = self.0 else { return false };
        let mut now = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        let size = size_of_val(&now) as u32;
        // SAFETY: our own job; the answer is written into `now`, which is as large as said.
        let ok = unsafe {
            QueryInformationJobObject(job, JobObjectBasicAccountingInformation, (&raw mut now).cast(), size, std::ptr::null_mut())
        };
        ok != 0 && now.ActiveProcesses > 0
    }
}

/// Lets a process that was started asleep run: it has one thread by then.
#[cfg(windows)]
fn wake(pid: u32) -> io::Result<()> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next},
            Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME},
        },
    };
    let mut woken = false;
    // SAFETY: the snapshot and each thread's handle are our own and closed once; the entry has its size in it.
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
        if all == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut one = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut more = Thread32First(all, &mut one);
        while more != 0 {
            if one.th32OwnerProcessID == pid {
                let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, one.th32ThreadID);
                if !thread.is_null() {
                    woken |= ResumeThread(thread) != u32::MAX;
                    CloseHandle(thread);
                }
            }
            more = Thread32Next(all, &mut one);
        }
        CloseHandle(all);
    }
    if woken { Ok(()) } else { Err(io::Error::other("its thread was not found")) }
}

#[cfg(windows)]
impl Drop for Family {
    fn drop(&mut self) {
        if let Some(job) = self.0 {
            // SAFETY: our own handle, closed once.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(job) };
        }
    }
}

#[cfg(unix)]
pub struct Family(Option<i32>);

#[cfg(unix)]
impl Family {
    fn of(child: &Child, _must: bool) -> io::Result<Self> {
        Ok(Self(child.id().and_then(|id| i32::try_from(id).ok()).filter(|g| *g > 1)))
    }

    /// Ends all of them and waits until they have let go of their files.
    pub async fn end(mut self, leader: &mut Child) {
        let Some(group) = self.0.take() else { return };
        // SAFETY: the group this child was started as the leader of; with nobody left in it the calls only fail.
        unsafe { libc::killpg(group, libc::SIGKILL) };
        // Dead and not waited for, it is still one of the group.
        let _ = leader.wait().await;
        gone(|| unsafe { libc::killpg(group, 0) == 0 }).await;
    }
}

#[cfg(unix)]
impl Drop for Family {
    fn drop(&mut self) {
        if let Some(group) = self.0 {
            // SAFETY: as in `end`.
            unsafe { libc::killpg(group, libc::SIGKILL) };
        }
    }
}

async fn gone(left: impl Fn() -> bool) {
    let until = tokio::time::Instant::now() + GONE;
    while left() && tokio::time::Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The end of a program's output: all of it is read, so the program never waits, and a program that prints without end
/// does not fill the memory. What has come is there at any time.
#[derive(Clone, Default)]
pub struct Tail(Arc<Mutex<Vec<u8>>>);

impl Tail {
    pub async fn read(&self, mut from: impl AsyncRead + Unpin) {
        let mut buf = vec![0; 16 * 1024];
        while let Ok(n @ 1..) = from.read(&mut buf).await {
            let mut kept = self.0.lock();
            kept.extend_from_slice(&buf[..n]);
            if kept.len() > 2 * KEPT {
                let extra = kept.len() - KEPT;
                kept.drain(..extra);
            }
        }
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock()).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    thread_local! {
        /// Windows refuses the next ones a job.
        pub(super) static REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    fn shell(line: &str) -> Command {
        let mut cmd = if cfg!(windows) { Command::new("cmd") } else { Command::new("sh") };
        cmd.arg(if cfg!(windows) { "/c" } else { "-c" }).arg(line).stdout(std::process::Stdio::null());
        cmd
    }

    /// As long as it takes, and not as long as one waits for those that do not go.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_family_ends_at_once() {
        let line = if cfg!(windows) { "ping -n 60 127.0.0.1" } else { "sleep 60 & sleep 60" };
        let (mut child, family) = start(shell(line)).unwrap();
        tokio::time::sleep(Duration::from_millis(200)).await;
        let begun = std::time::Instant::now();
        family.end(&mut child).await;
        assert!(begun.elapsed() < GONE / 2, "{:?}", begun.elapsed());
        assert!(child.try_wait().unwrap().is_some());
    }

    /// A plugin runs as it did before there were jobs; a yt-dlp does not.
    #[cfg(windows)]
    #[tokio::test]
    async fn without_a_job_only_some_are_started() {
        REFUSED.set(true);
        assert!(start(shell("exit 3")).is_err());
        let (mut child, family) = start_anyway(shell("exit 3")).unwrap();
        assert_eq!(child.wait().await.unwrap().code(), Some(3));
        family.end(&mut child).await;
        REFUSED.set(false);
    }

    #[test]
    fn a_run_has_a_folder_nobody_wrote_into() {
        let dir = tempfile::tempdir().unwrap();
        let (one, two) = (EmptyFolder::new(dir.path()).unwrap(), EmptyFolder::new(dir.path()).unwrap());
        assert!(one.path() != two.path() && one.path().starts_with(dir.path()) && one.path().is_dir());
        let (was, left) = (one.path().to_owned(), two.path().to_owned());
        drop(one);
        assert!(!was.exists());
        std::mem::forget(two);
        EmptyFolder::sweep(dir.path());
        assert!(!left.exists());
        // Something else in the place of the folder for them.
        std::fs::remove_dir(dir.path().join("runs")).unwrap();
        std::fs::write(dir.path().join("runs"), "x").unwrap();
        let other = EmptyFolder::new(dir.path()).unwrap();
        assert!(other.path().is_dir() && other.path().starts_with(dir.path().join("runs-2")));
        assert_eq!(std::fs::read_to_string(dir.path().join("runs")).unwrap(), "x");
    }
}
