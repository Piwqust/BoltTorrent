//! How far a piece of work with files is, noted by whoever does it, for the rows and the list of disk
//! jobs (issue #181, `disk_jobs.rs`).

use super::*;

/// Its lock is held for a moment and nothing is taken inside it.
#[derive(Debug)]
pub(super) struct Pace {
    /// Those made first have the smaller number.
    pub(super) number: u64,
    at: Mutex<At>,
}

#[derive(Clone, Debug)]
pub(super) struct At {
    /// When it was made, and began to wait.
    pub(super) made: Instant,
    /// None while it waits for its turn.
    pub(super) began: Option<Instant>,
    /// When something of it was last done.
    pub(super) moved: Option<Instant>,
    pub(super) done: u64,
    /// 0 while it waits, or is not known.
    pub(super) total: u64,
    pub(super) file: Option<PathBuf>,
    /// The step under way is one call of the system, which tells nothing until it is over.
    pub(super) at_once: bool,
    /// Of a move: from where, and where to.
    pub(super) way: Option<(PathBuf, PathBuf)>,
    /// It ends or takes back a move that was cut off.
    recovers: bool,
}

impl Default for Pace {
    fn default() -> Self {
        static NUMBER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self {
            number: NUMBER.fetch_add(1, Ordering::Relaxed),
            at: Mutex::new(At {
                made: Instant::now(),
                began: None,
                moved: None,
                done: 0,
                total: 0,
                file: None,
                at_once: false,
                way: None,
                recovers: false,
            }),
        }
    }
}

impl Pace {
    pub(super) fn at(&self) -> At {
        self.at.lock().clone()
    }

    pub(super) fn fraction(&self) -> f32 {
        let at = self.at.lock();
        (at.done as f64 / at.total.max(1) as f64).min(1.0) as f32
    }

    pub(super) fn begin(&self) {
        self.at.lock().began.get_or_insert_with(Instant::now);
    }

    pub(super) fn has_begun(&self) -> bool {
        self.at.lock().began.is_some()
    }

    pub(super) fn recovers(&self) {
        self.at.lock().recovers = true;
    }

    pub(super) fn is_recovery(&self) -> bool {
        self.at.lock().recovers
    }

    pub(super) fn goes(&self, from: &Path, to: &Path) {
        self.at.lock().way = Some((from.to_owned(), to.to_owned()));
    }

    pub(super) fn set(&self, done: u64, total: u64) {
        let mut at = self.at.lock();
        if done != at.done {
            at.moved = Some(Instant::now());
        }
        (at.done, at.total) = (done, total);
    }

    /// This file comes next.
    pub(super) fn file(&self, file: &Path) {
        let mut at = self.at.lock();
        at.at_once = false;
        at.file = Some(file.to_owned());
    }

    pub(super) fn at_once(&self, at_once: bool) {
        self.at.lock().at_once = at_once;
    }

    /// Deletes these files or puts them into the bin (`adding::recycle`), and counts them. Returns
    /// those that stay.
    pub(super) fn delete(&self, paths: &[PathBuf], mode: crate::adding::RemoveMode, ask: bool) -> Vec<crate::adding::Kept> {
        let total = paths.len() as u64;
        self.set(0, total);
        // Told of each before it goes. The first of them is no step ahead.
        let gone = std::sync::atomic::AtomicU64::new(0);
        let next = |path: &Path| {
            self.set(gone.fetch_add(1, Ordering::Relaxed), total);
            self.file(path);
            self.at_once(true);
        };
        let kept = match mode {
            crate::adding::RemoveMode::Delete => crate::adding::delete_telling(paths, &next),
            crate::adding::RemoveMode::RecycleBin => {
                self.at_once(true);
                crate::adding::recycle_telling(paths, ask, &next)
            }
        };
        self.set(total, total);
        kept
    }
}

/// What work it is that no other state of the engine tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum What {
    /// Finished files of a download that goes on.
    MoveFiles,
    /// Files in a torrent's folder that are not part of it (discussion #222).
    MoveExtras,
    DeleteFiles,
    /// The file of a removed download from a link.
    DeleteLink,
    Rename,
    MoveParts,
}

/// Work under way with the files of a torrent.
pub(super) struct Work {
    pub(super) what: What,
    pub(super) hash: String,
    /// Of one that is in no list any more.
    pub(super) name: Option<String>,
    /// How many files it is about.
    pub(super) files: Option<usize>,
    pub(super) pace: Arc<Pace>,
}

/// Taken last, for a moment.
#[derive(Default)]
pub(super) struct Works(Mutex<Vec<Arc<Work>>>);

/// The work is under way for as long as this is held, however it ends.
pub(super) struct Working<'a> {
    all: &'a Works,
    work: Arc<Work>,
}

impl Works {
    pub(super) fn begin(&self, what: What, hash: &str, name: Option<&str>, files: Option<usize>) -> Working<'_> {
        let work = Arc::new(Work {
            what,
            hash: hash.to_owned(),
            name: name.map(str::to_owned),
            files,
            pace: Arc::default(),
        });
        work.pace.begin();
        self.0.lock().push(work.clone());
        Working { all: self, work }
    }

    pub(super) fn now(&self) -> Vec<Arc<Work>> {
        self.0.lock().clone()
    }
}

impl Working<'_> {
    pub(super) fn pace(&self) -> Arc<Pace> {
        self.work.pace.clone()
    }
}

impl Drop for Working<'_> {
    fn drop(&mut self) {
        self.all.0.lock().retain(|w| !Arc::ptr_eq(w, &self.work));
    }
}
