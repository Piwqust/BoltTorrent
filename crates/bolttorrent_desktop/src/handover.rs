//! The next BoltTorrent stands where this one stood, after an update or a new build.
//!
//! The one that leaves writes down what is open in its window (`Note`, `handover.json` in the data folder),
//! and the next one opens on that. Its window does not even go: with the engine closed and the data folder let go
//! of (`bolttorrent_services::handover`) it stays, a still picture, while the files change and the next one starts. That
//! one puts its window right behind it, fills it, and only then lets it go (`app::come_in`). On Linux, where a program
//! has no say in where a window is, it opens over it when it is ready (`app::come_over`). What takes longer than a moment is said on it in one line (`views::update::veil`).
//!
//! Nothing here runs two engines at once, and nothing depends on it: without a note, or with an old one, a
//! start is a plain start.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::model::{DetailsTab, Filter};

/// A note older than this is of another day: whoever starts BoltTorrent then opens it afresh.
const FRESH_SECS: u64 = 10 * 60;

/// What the next BoltTorrent has to know.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// Who wrote it, and when.
    pub pid: u32,
    pub at_unix: u64,
    /// The main window, where it stands on (not off screen).
    pub window: Option<Stood>,
    /// The button round which the light of the update has gathered in that window: left, top, width and height in
    /// points of it (`views::update::wipe`).
    pub light: Option<[f32; 4]>,
    pub open: Open,
}

/// How a window stood, in the screen's own pixels (on a Mac and on Linux in points; on Wayland only its size is known).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stood {
    /// What the system knows it by: its handle, on a Mac and on X11 its number; nothing on Wayland.
    pub hwnd: u64,
    /// Left, top, right, bottom, with the frame nobody sees.
    pub rect: [i32; 4],
    pub how: How,
    /// It had the keys.
    pub front: bool,
}

#[cfg(windows)]
impl Stood {
    /// In the tray, and let go of there: BoltTorrent runs without it (`mini::let_go`).
    pub const NOWHERE: Stood = Stood { hwnd: 0, rect: [0; 4], how: How::Away, front: false };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    Normal,
    Maximized,
    /// Its place is the desktop's to give, and another window has it only when this one has gone (Linux).
    Tiled,
    /// A button in the taskbar alone.
    Minimized,
    /// In the tray.
    Away,
}

impl How {
    /// There is something of it to see.
    pub fn seen(self) -> bool {
        matches!(self, How::Normal | How::Maximized | How::Tiled)
    }
}

/// What was open in the window besides what window.json keeps (the tab and the torrent picked, the layout).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Open {
    pub stats: bool,
    /// The words in the list's search box.
    pub search: String,
    /// Air's, the downloads' and the one list's.
    pub filters: [Filter; 3],
    pub picked: Vec<String>,
    pub panel_tab: DetailsTab,
    /// The torrent of the drawer.
    pub drawer: Option<String>,
    pub side: bool,
    pub pane_folded: bool,
    /// The section of Settings (`SettingsSection::key`).
    pub settings: Option<String>,
    pub logs: bool,
    pub rss: bool,
    /// What the add dialog was asking about, and whether for Air.
    pub adding: Vec<(bool, String)>,
    /// What was not sent to the main server yet, likewise (issue #224).
    pub to_server: Vec<(bool, String)>,
    /// Whether the main server's page was open; None: there was no main server.
    pub main_page: Option<bool>,
    /// How far each part was scrolled (`Resume::scrolls`).
    pub scrolls: BTreeMap<String, [f32; 2]>,
}

pub fn file(data_dir: &Path) -> PathBuf {
    data_dir.join("handover.json")
}

impl Note {
    pub fn write(&self, file: &Path) -> anyhow::Result<()> {
        bolttorrent_core::store::write_atomic(file, &serde_json::to_vec(self)?)
    }

    /// The note left for this start, once.
    pub fn take(file: &Path, now_unix: u64) -> Option<Note> {
        let text = std::fs::read(file).ok()?;
        let _ = std::fs::remove_file(file);
        let note: Note = serde_json::from_slice(&text).ok()?;
        (now_unix.abs_diff(note.at_unix) <= FRESH_SECS).then_some(note)
    }
}

pub use standing::*;

/// The next one has a picture of this window by now: nothing in it moves any more.
#[cfg(windows)]
pub fn still() -> bool {
    false
}

/// The window that stays while everything behind it has gone.
mod standing {
    use std::{
        ffi::OsString,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::{Duration, Instant},
    };

    use bolttorrent_services::handover;

    /// How long the window stands with nobody coming: files another program holds are waited for as well
    /// (`bolttorrent_setup::run`, five seconds).
    const LONGEST: Duration = Duration::from_secs(40);
    /// The same after this one has started the program again itself.
    const ONCE_MORE: Duration = Duration::from_secs(15);

    /// What a live window needs for it (a global).
    #[derive(Clone)]
    pub struct MakeWay {
        /// Closes the engine, every port and every task, and lets go of the data folder.
        pub close: Arc<dyn Fn() + Send + Sync>,
        /// The command line of the next one, if this one has to start it.
        pub again: Vec<OsString>,
    }

    impl gpui_kit::Global for MakeWay {}

    static STANDING: AtomicBool = AtomicBool::new(false);
    static CLOSED: AtomicBool = AtomicBool::new(false);

    /// The engine is closed or closing, and the window is only a picture.
    pub fn standing() -> bool {
        STANDING.load(Ordering::Relaxed)
    }

    /// Waits until everything behind the picture is saved and closed. False: not in this time.
    pub fn closed_within(wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while !CLOSED.load(Ordering::Acquire) {
            if Instant::now() >= until {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        true
    }

    impl MakeWay {
        /// Lets go of everything and waits for the next one, off the window's thread. Ends when the window
        /// may go.
        pub fn stand(self) -> async_channel::Receiver<()> {
            STANDING.store(true, Ordering::Relaxed);
            let (done, ends) = async_channel::bounded(1);
            let work = move || {
                (self.close)();
                CLOSED.store(true, Ordering::Release);
                handover::let_go();
                if !handover::wait_taken_over(LONGEST) {
                    // Whoever wanted to change the files has gone, or could not: BoltTorrent does not stay closed.
                    self.start_again();
                    handover::wait_taken_over(ONCE_MORE);
                }
                let _ = done.try_send(());
            };
            if let Err(e) = std::thread::Builder::new().name("bolttorrent-stand".into()).spawn(work) {
                // The end of the channel ends the window: it quits as it always did.
                tracing::warn!("Could not leave the window standing: {e}");
                STANDING.store(false, Ordering::Relaxed);
            }
            ends
        }

        #[cfg(target_os = "macos")]
        fn start_again(&self) {
            // By the place it was started from: a new app stands there by now, or the old one again.
            if let Some(app) = bolttorrent_services::mac::bundle().filter(|app| app.exists()) {
                let mut open = std::process::Command::new("/usr/bin/open");
                let _ = open.arg("-n").arg(app).arg("--args").args(&self.again).spawn();
            }
        }

        #[cfg(target_os = "linux")]
        fn start_again(&self) {
            if let Err(e) = bolttorrent_services::update::linux::start_again(&self.again) {
                tracing::warn!("Could not start again: {e}");
            }
        }

        #[cfg(windows)]
        fn start_again(&self) {
            use std::os::windows::process::CommandExt as _;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // The name it was started by: a new file has it by now, or the old one again.
            let Some(exe) = std::env::current_exe().ok().filter(|exe| exe.exists()) else { return };
            let _ = std::process::Command::new(exe).args(&self.again).creation_flags(CREATE_NO_WINDOW).spawn();
        }
    }
}

#[cfg(unix)]
pub use shown::*;

/// The picture the next one asks for (`sys::look_at_the_last`).
#[cfg(unix)]
mod shown {
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        time::Duration,
    };

    use bolttorrent_services::handover;

    use crate::sys::Look;

    static STILL: AtomicBool = AtomicBool::new(false);

    pub fn still() -> bool {
        STILL.load(Ordering::Relaxed)
    }

    /// Takes `look` when the next one asks for it, off the window's thread. That thread hears of it first, by a sign it
    /// answers: from then on nothing may move in the window.
    pub fn shows_itself(look: Look) -> async_channel::Receiver<mpsc::Sender<()>> {
        /// As long as the window stands (`standing::LONGEST`).
        const LONGEST: Duration = Duration::from_secs(60);
        /// Until what was drawn last is on the screen.
        const DRAWN: Duration = Duration::from_millis(25);
        let (tell, told) = async_channel::bounded(1);
        let work = move || {
            handover::when_asked(LONGEST, || {
                // On Linux the picture is of a frame that is drawn for it, and all of the light is in its button by then.
                let mac = cfg!(target_os = "macos");
                STILL.store(mac, Ordering::Relaxed);
                let (done, wait) = mpsc::channel();
                if tell.try_send(done).is_ok() {
                    let _ = wait.recv_timeout(Duration::from_millis(if mac { 100 } else { 600 }));
                }
                STILL.store(true, Ordering::Relaxed);
                if mac {
                    std::thread::sleep(DRAWN);
                }
                let p = look()?;
                Some(handover::Seen { px: p.px, w: p.w, h: p.h, over: p.over })
            });
        };
        if let Err(e) = std::thread::Builder::new().name("bolttorrent-look".into()).spawn(work) {
            tracing::warn!("The next one gets no picture of the window: {e}");
        }
        told
    }

    /// What the window's thread has to do about the name of its window.
    #[cfg(target_os = "linux")]
    pub enum Name {
        /// The next one asks for it.
        Tell(mpsc::Sender<Option<String>>),
        TakeBack,
    }

    /// The next one asks what the desktop calls this window: the window's thread is told, and answers.
    #[cfg(target_os = "linux")]
    pub fn names_itself() -> async_channel::Receiver<Name> {
        const LONGEST: Duration = Duration::from_secs(60);
        let (tell, told) = async_channel::bounded(2);
        let work = move || {
            let ask = || {
                let (to, name) = mpsc::channel();
                tell.try_send(Name::Tell(to)).ok()?;
                name.recv_timeout(Duration::from_millis(250)).ok().flatten()
            };
            handover::when_asked_for_name(LONGEST, ask, || {
                let _ = tell.try_send(Name::TakeBack);
            });
        };
        if let Err(e) = std::thread::Builder::new().name("bolttorrent-name".into()).spawn(work) {
            tracing::warn!("The next one does not learn the window's name: {e}");
        }
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_for_the_next_start_alone() {
        let dir = std::env::temp_dir().join(format!("sb-handover-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = file(&dir);
        assert_eq!(Note::take(&file, 1000), None);
        let note = Note {
            pid: 7,
            at_unix: 1000,
            window: Some(Stood { hwnd: 1, rect: [-8, -8, 1928, 1048], how: How::Maximized, front: true }),
            light: Some([1070., 9., 107.5, 35.]),
            open: Open {
                search: "arch".into(),
                filters: [Filter::All, Filter::Active, Filter::Done],
                settings: Some("vpn".into()),
                scrolls: BTreeMap::from([("list".to_owned(), [0., -120.5])]),
                ..Open::default()
            },
        };
        note.write(&file).unwrap();
        assert_eq!(Note::take(&file, 1030), Some(note.clone()));
        assert_eq!(Note::take(&file, 1030), None, "once");

        note.write(&file).unwrap();
        assert_eq!(Note::take(&file, 1000 + 3600), None, "an hour later it is another start");
        assert!(!file.exists());
        std::fs::write(&file, "{\"pid\": 1, \"at_unix\": 1000, \"open\": {\"stats\": true, \"later\": 1}}").unwrap();
        let read = Note::take(&file, 1000).expect("one of another version is read as far as it goes");
        assert!(read.open.stats && read.window.is_none() && read.light.is_none());
        std::fs::write(&file, "\0\0\0").unwrap();
        assert_eq!(Note::take(&file, 1000), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
