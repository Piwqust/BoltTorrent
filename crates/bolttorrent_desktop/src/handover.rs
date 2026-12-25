//! The next BoltTorrent stands where this one stood, after an update or a new build.
//!
//! The one that leaves writes down what is open in its window (`Note`, `handover.json` in the data folder),
//! and the next one opens on that. On Windows its window does not even go: with the engine closed and the
//! data folder let go of (`bolttorrent_services::handover`) it stays, a still picture, while the files change and
//! the next one starts. That one puts its window right behind it, fills it, and only then lets it go
//! (`app::come_in`). What takes longer than a moment is said on it in one line (`views::update::veil`).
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
    /// The main window, where it can be told (Windows; not off screen).
    pub window: Option<Stood>,
    pub open: Open,
}

/// How a window stood, in the screen's own pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stood {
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
    /// A button in the taskbar alone.
    Minimized,
    /// In the tray.
    Away,
}

#[cfg(windows)]
impl How {
    /// There is something of it to see.
    pub fn seen(self) -> bool {
        matches!(self, How::Normal | How::Maximized)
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
    /// How far each part was scrolled (`AppModel::scrolls`).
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

#[cfg(windows)]
pub use standing::*;

/// Only Windows leaves a window standing.
#[cfg(not(windows))]
pub fn standing() -> bool {
    false
}

/// The window that stays while everything behind it has gone.
#[cfg(windows)]
mod standing {
    use std::{
        ffi::OsString,
        os::windows::process::CommandExt as _,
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

        fn start_again(&self) {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            // The name it was started by: a new file has it by now, or the old one again.
            let Some(exe) = std::env::current_exe().ok().filter(|exe| exe.exists()) else { return };
            let _ = std::process::Command::new(exe).args(&self.again).creation_flags(CREATE_NO_WINDOW).spawn();
        }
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
        assert!(read.open.stats && read.window.is_none());
        std::fs::write(&file, "\0\0\0").unwrap();
        assert_eq!(Note::take(&file, 1000), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
