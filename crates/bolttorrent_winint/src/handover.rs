//! One BoltTorrent gives its place to the next one without a hole on the screen (Windows).
//!
//! The one that leaves closes its engine, saves everything, lets go of the data folder and of every
//! port, and then only its window is left, a still picture. Whoever changes the program's files does it
//! now (a running exe can be renamed), and starts the next BoltTorrent, which opens its window right
//! behind that picture and says when it is there; then the old one goes. The two never run an engine at
//! once: the next one starts its own only with the locks of the data folder in its hands, and those are
//! let go of last.
//!
//! Three named events of the one that leaves, each with its process id in the name:
//!
//! * `BoltTorrent-make-way-<pid>`: set by whoever is about to change its files (`tools\deploy.ps1`);
//! * `BoltTorrent-let-go-<pid>`: set by itself, once it has nothing left but its window. The installer
//!   takes it for closed from then on;
//! * `BoltTorrent-taken-over-<pid>`: set by the next one, whose window is there.
//!
//! One that is older than this has none of them, and is waited for until it has ended.

use std::time::Duration;

#[cfg(windows)]
mod imp {
    use std::{sync::OnceLock, time::Duration};

    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0},
        System::Threading::{
            CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, OpenProcess, PROCESS_SYNCHRONIZE, SetEvent,
            WaitForMultipleObjects, WaitForSingleObject,
        },
    };

    #[derive(Clone, Copy)]
    pub enum Sign {
        MakeWay,
        LetGo,
        TakenOver,
    }

    fn name(sign: Sign, pid: u32) -> Vec<u16> {
        let what = match sign {
            Sign::MakeWay => "make-way",
            Sign::LetGo => "let-go",
            Sign::TakenOver => "taken-over",
        };
        format!("Local\\BoltTorrent-{what}-{pid}").encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// A handle that is closed with it. Only a number to this process: any thread may use it.
    struct Handle(HANDLE);
    // SAFETY: the handle of an event or a process is good in every thread of the process.
    unsafe impl Send for Handle {}
    unsafe impl Sync for Handle {}

    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.0) };
        }
    }

    fn some(h: HANDLE) -> Option<Handle> {
        (!h.is_null()).then_some(Handle(h))
    }

    fn millis(wait: Duration) -> u32 {
        // INFINITE is the number after the longest wait there is.
        wait.as_millis().min(u128::from(INFINITE - 1)) as u32
    }

    /// The events of this process: they are there from `listen` on, and others see by them that it
    /// knows how to leave like this.
    struct Own {
        let_go: Handle,
        taken_over: Handle,
    }

    static OWN: OnceLock<Option<Own>> = OnceLock::new();

    fn make(sign: Sign) -> Option<Handle> {
        some(unsafe { CreateEventW(std::ptr::null(), 1, 0, name(sign, std::process::id()).as_ptr()) })
    }

    fn own() -> Option<&'static Own> {
        OWN.get_or_init(|| Some(Own { let_go: make(Sign::LetGo)?, taken_over: make(Sign::TakenOver)? })).as_ref()
    }

    fn open(sign: Sign, pid: u32, access: u32) -> Option<Handle> {
        some(unsafe { OpenEventW(access, 0, name(sign, pid).as_ptr()) })
    }

    pub fn listen(make_way: impl FnOnce() + Send + 'static) -> bool {
        // The others first: whoever finds the event to ask with finds them too.
        if own().is_none() {
            return false;
        }
        let Some(asked) = make(Sign::MakeWay) else { return false };
        std::thread::Builder::new()
            .name("bolttorrent-make-way".into())
            .spawn(move || {
                let asked = asked;
                if unsafe { WaitForSingleObject(asked.0, INFINITE) } == WAIT_OBJECT_0 {
                    make_way();
                }
            })
            .is_ok()
    }

    pub fn ask(pid: u32) -> bool {
        open(Sign::MakeWay, pid, EVENT_MODIFY_STATE).is_some_and(|e| unsafe { SetEvent(e.0) } != 0)
    }

    pub fn let_go() -> bool {
        own().is_some_and(|own| unsafe { SetEvent(own.let_go.0) } != 0)
    }

    pub fn has_let_go(pid: u32) -> bool {
        open(Sign::LetGo, pid, PROCESS_SYNCHRONIZE)
            .is_some_and(|e| unsafe { WaitForSingleObject(e.0, 0) } == WAIT_OBJECT_0)
    }

    pub fn wait_left(pid: u32, wait: Duration) -> bool {
        let Some(process) = some(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) }) else {
            // It has ended, or was never there.
            return true;
        };
        let let_go = open(Sign::LetGo, pid, PROCESS_SYNCHRONIZE);
        let all = [Some(process.0), let_go.as_ref().map(|e| e.0)];
        let all: Vec<HANDLE> = all.into_iter().flatten().collect();
        let end = unsafe { WaitForMultipleObjects(all.len() as u32, all.as_ptr(), 0, millis(wait)) };
        (WAIT_OBJECT_0..WAIT_OBJECT_0 + all.len() as u32).contains(&end)
    }

    pub fn wait_taken_over(wait: Duration) -> bool {
        own().is_some_and(|own| unsafe { WaitForSingleObject(own.taken_over.0, millis(wait)) } == WAIT_OBJECT_0)
    }

    pub fn taken_over(pid: u32) -> bool {
        open(Sign::TakenOver, pid, EVENT_MODIFY_STATE).is_some_and(|e| unsafe { SetEvent(e.0) } != 0)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::time::Duration;

    pub fn listen(_make_way: impl FnOnce() + Send + 'static) -> bool {
        false
    }
    pub fn ask(_pid: u32) -> bool {
        false
    }
    pub fn let_go() -> bool {
        false
    }
    pub fn has_let_go(_pid: u32) -> bool {
        false
    }
    pub fn wait_left(_pid: u32, _wait: Duration) -> bool {
        false
    }
    pub fn wait_taken_over(_wait: Duration) -> bool {
        false
    }
    pub fn taken_over(_pid: u32) -> bool {
        false
    }
}

/// This BoltTorrent can leave its window standing from now on; `make_way` is called once, on a thread of its
/// own, when somebody asks it to. False: Windows gave no events, and it leaves as it always did.
pub fn listen(make_way: impl FnOnce() + Send + 'static) -> bool {
    imp::listen(make_way)
}

/// Asks the BoltTorrent with this process id to make way. False when it does not know how.
pub fn ask(pid: u32) -> bool {
    imp::ask(pid)
}

/// This process has nothing left but its window.
pub fn let_go() -> bool {
    imp::let_go()
}

/// The process runs, and has nothing left but its window.
pub fn has_let_go(pid: u32) -> bool {
    imp::has_let_go(pid)
}

/// Waits until the process has ended or has let go. False: neither, after `wait`.
pub fn wait_left(pid: u32, wait: Duration) -> bool {
    imp::wait_left(pid, wait)
}

/// Waits until the next BoltTorrent says that its window is there. False: nobody came.
pub fn wait_taken_over(wait: Duration) -> bool {
    imp::wait_taken_over(wait)
}

/// The window of this BoltTorrent is there: the one it follows may go.
pub fn taken_over(pid: u32) -> bool {
    imp::taken_over(pid)
}

#[cfg(all(test, windows))]
mod tests {
    use std::{process::Command, sync::mpsc, time::Duration};

    /// One test: the events belong to the process, and this one has them once.
    #[test]
    fn one_makes_way_for_the_next() {
        let own = std::process::id();
        let long = Duration::from_secs(10);
        assert!(!super::ask(own), "nobody listens yet");
        assert!(!super::has_let_go(own) && !super::taken_over(own));

        let (tx, rx) = mpsc::channel();
        assert!(super::listen(move || tx.send(()).unwrap()));
        assert!(rx.recv_timeout(Duration::from_millis(50)).is_err(), "not before it is asked");
        assert!(super::ask(own));
        rx.recv_timeout(long).expect("it was asked");

        assert!(!super::has_let_go(own), "asked is not done");
        assert!(!super::wait_left(own, Duration::from_millis(50)), "it runs and has let go of nothing");
        assert!(super::let_go());
        assert!(super::has_let_go(own) && super::wait_left(own, Duration::ZERO));

        assert!(!super::wait_taken_over(Duration::from_millis(50)), "nobody has come");
        assert!(super::taken_over(own));
        assert!(super::wait_taken_over(Duration::ZERO));
    }

    /// One that knows nothing of this (an older BoltTorrent) is waited for until it has ended.
    #[test]
    fn one_that_does_not_know_how_is_waited_for() {
        let mut child = Command::new("ping").args(["-n", "3", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let pid = child.id();
        assert!(!super::ask(pid) && !super::has_let_go(pid));
        assert!(!super::wait_left(pid, Duration::from_millis(50)));
        assert!(super::wait_left(pid, Duration::from_secs(30)));
        child.wait().unwrap();
        drop(child);
        assert!(super::wait_left(pid, Duration::ZERO), "gone");
    }
}
