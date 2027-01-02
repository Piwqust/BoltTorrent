//! Programs that are not ours and have to end with BoltTorrent: the search plugins' Python, a yt-dlp. Each is started
//! without a window, in a family of its own (a job object on Windows, a process group elsewhere), and the whole family
//! ends when it is dropped, whoever in it was started by whom.

use std::{io, sync::Arc, time::Duration};

use parking_lot::Mutex;
use tokio::{
    io::{AsyncRead, AsyncReadExt as _},
    process::{Child, Command},
};

/// How much of an output is kept, from its end.
const KEPT: usize = 1024 * 1024;
/// How long the members of a family that was ended may take to be gone.
const GONE: Duration = Duration::from_secs(5);

/// Starts `cmd`. What it starts itself ends with it, when the second value is dropped.
pub fn start(mut cmd: Command) -> io::Result<(Child, Family)> {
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
    let family = Family::of(&child)?;
    Ok((child, family))
}

#[cfg(windows)]
pub struct Family(windows_sys::Win32::Foundation::HANDLE);

// SAFETY: a job handle may be used and closed from any thread.
#[cfg(windows)]
unsafe impl Send for Family {}
#[cfg(windows)]
unsafe impl Sync for Family {}

#[cfg(windows)]
impl Family {
    fn of(child: &Child) -> io::Result<Self> {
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
            let family = Self(job);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = size_of_val(&limits) as u32;
            if SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size) == 0
                || AssignProcessToJobObject(job, process) == 0
            {
                return Err(io::Error::last_os_error());
            }
            wake(child.id().unwrap_or(0))?;
            Ok(family)
        }
    }

    /// Ends all of them and waits until they have let go of their files.
    pub async fn end(self) {
        // SAFETY: our own job.
        unsafe { windows_sys::Win32::System::JobObjects::TerminateJobObject(self.0, 1) };
        gone(|| self.has_members()).await;
    }

    fn has_members(&self) -> bool {
        use windows_sys::Win32::System::JobObjects::{
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JobObjectBasicAccountingInformation, QueryInformationJobObject,
        };
        let mut now = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        let size = size_of_val(&now) as u32;
        // SAFETY: our own job; the answer is written into `now`, which is as large as said.
        let ok = unsafe {
            QueryInformationJobObject(self.0, JobObjectBasicAccountingInformation, (&raw mut now).cast(), size, std::ptr::null_mut())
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
        // SAFETY: our own handle, closed once.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(unix)]
pub struct Family(Option<i32>);

#[cfg(unix)]
impl Family {
    fn of(child: &Child) -> io::Result<Self> {
        Ok(Self(child.id().and_then(|id| i32::try_from(id).ok()).filter(|g| *g > 1)))
    }

    /// Ends all of them and waits until they have let go of their files.
    pub async fn end(mut self) {
        let Some(group) = self.0.take() else { return };
        // SAFETY: the group this child was started as the leader of; with nobody left in it the calls only fail.
        unsafe { libc::killpg(group, libc::SIGKILL) };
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
