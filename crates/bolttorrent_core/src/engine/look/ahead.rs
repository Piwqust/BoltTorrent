//! Issue #205: the folders a `Look` will read whole are listed ahead of it, several at once for each drive. A list
//! of names is many short reads scattered over the disk: asked for one at a time, a pool, an SSD and a disk another
//! program keeps busy stand idle most of the time, and a single hard disk takes several waiting ones in a better
//! order.
//!
//! The look goes on as it did, in its order, and decides everything. It takes a folder that was listed already,
//! waits for one that is being listed, and lists any other itself: the first downloads of a batch do not wait for
//! the last ones, and without a single thread here it works as before. Nor does it ever wait for a folder it does
//! not need, so that a share that hangs holds up what is on it, as it always did.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use parking_lot::Condvar;

use super::*;

/// How many folders of a drive are listed at once, the one the look itself is at counted. Measured on 2026-12-31 on
/// a single hard disk (7200 rpm, NTFS), folders not read since the start of the computer: 4 at once were slower than
/// one, 8 about the same, 16 and 32 faster. On a pool of four disks (issue #205) 16 were several times as fast.
const AT_ONCE: usize = 16;
/// The threads of all drives together.
const MOST_THREADS: usize = 32;

/// The threads that list folders now, by the root of their drive.
static AT_WORK: Mutex<Vec<(PathBuf, usize)>> = Mutex::new(Vec::new());

/// The place of one thread in `AT_WORK`.
struct Place(PathBuf);

impl Place {
    /// None when the drive or the program has enough of them. Nobody waits for one: a share that hangs may keep
    /// its own for minutes.
    fn take(drive: &Path) -> Option<Self> {
        let mut at_work = AT_WORK.lock();
        // The tests of this program run side by side.
        if !has_room(&at_work, drive, if cfg!(test) { 1024 } else { MOST_THREADS }) {
            return None;
        }
        match at_work.iter_mut().find(|(d, _)| d == drive) {
            Some((_, n)) => *n += 1,
            None => at_work.push((drive.to_owned(), 1)),
        }
        Some(Self(drive.to_owned()))
    }
}

fn has_room(at_work: &[(PathBuf, usize)], drive: &Path, most: usize) -> bool {
    let here = at_work.iter().find(|(d, _)| d == drive).map_or(0, |(_, n)| *n);
    here < AT_ONCE - 1 && at_work.iter().map(|(_, n)| n).sum::<usize>() < most
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut at_work = AT_WORK.lock();
        if let Some((_, n)) = at_work.iter_mut().find(|(d, _)| *d == self.0) {
            *n -= 1;
        }
        at_work.retain(|(_, n)| *n > 0);
    }
}

enum Folder {
    Waits,
    /// A thread is at it.
    Busy,
    /// As `list` says it.
    Read(Option<Arc<Listing>>),
}

struct Folders {
    /// Those the look has not asked for yet.
    all: Mutex<HashMap<PathBuf, Folder>>,
    /// One of them is `Busy` no more.
    news: Condvar,
    over: AtomicBool,
    with_lengths: bool,
    /// Nobody waits for what the look finds any more.
    is_left: Box<dyn Fn() -> bool + Send + Sync>,
}

/// The folders of one look. Its threads end when it is dropped, each after the folder it is at.
pub(super) struct Ahead(Arc<Folders>);

impl Drop for Ahead {
    fn drop(&mut self) {
        self.0.over.store(true, Ordering::Release);
    }
}

/// A folder a thread is at. It is never left `Busy`, whatever becomes of the thread.
struct Reading<'a> {
    folders: &'a Folders,
    dir: &'a Path,
    read: Option<Option<Arc<Listing>>>,
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        let mut all = self.folders.all.lock();
        match self.read.take() {
            Some(read) => all.insert(self.dir.to_owned(), Folder::Read(read)),
            None => all.remove(self.dir),
        };
        drop(all);
        self.folders.news.notify_all();
    }
}

impl Folders {
    /// Takes the folder for a thread, if the look has not come to it yet.
    fn begin<'a>(&'a self, dir: &'a Path) -> Option<Reading<'a>> {
        let mut all = self.all.lock();
        let folder = all.get_mut(dir).filter(|folder| matches!(folder, Folder::Waits))?;
        *folder = Folder::Busy;
        Some(Reading { folders: self, dir, read: None })
    }

    fn work(&self, dirs: &[PathBuf], next: &AtomicUsize) {
        while !self.over.load(Ordering::Acquire) && !(self.is_left)() {
            let Some(dir) = dirs.get(next.fetch_add(1, Ordering::Relaxed)) else { return };
            if let Some(mut reading) = self.begin(dir) {
                reading.read = Some(list(dir, self.with_lengths));
            }
        }
    }
}

impl Ahead {
    /// Begins to list these folders, each drive's in their order, until `is_left`.
    pub(super) fn begin(
        drives: Vec<(PathBuf, Vec<PathBuf>)>,
        with_lengths: bool,
        is_left: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        let all = drives.iter().flat_map(|(_, dirs)| dirs).map(|dir| (dir.clone(), Folder::Waits)).collect();
        let folders = Arc::new(Folders {
            all: Mutex::new(all),
            news: Condvar::new(),
            over: AtomicBool::new(false),
            with_lengths,
            is_left: Box::new(is_left),
        });
        for (drive, dirs) in drives {
            // The look itself is at one of them.
            let threads = dirs.len().saturating_sub(1).min(AT_ONCE - 1);
            let work = Arc::new((dirs, AtomicUsize::new(0)));
            for _ in 0..threads {
                let Some(place) = Place::take(&drive) else { break };
                let (folders, work) = (folders.clone(), work.clone());
                let thread = std::thread::Builder::new().name("folders".into()).stack_size(256 * 1024);
                let begun = thread.spawn(move || {
                    let _place = place;
                    folders.work(&work.0, &work.1);
                });
                if begun.is_err() {
                    // The look lists what no thread does.
                    break;
                }
            }
        }
        Self(folders)
    }

    /// What is in the folder, waited for when a thread is at it. None: the look lists it itself, and no thread
    /// will.
    pub(super) fn take(&self, dir: &Path) -> Option<Option<Arc<Listing>>> {
        let mut all = self.0.all.lock();
        while matches!(all.get(dir), Some(Folder::Busy)) {
            self.0.news.wait(&mut all);
        }
        match all.remove(dir) {
            Some(Folder::Read(read)) => Some(read),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{attach::slow, look::tests::meta_of};

    /// A drive of its own for a test, with a download "in" of `n` folders, two files in each.
    struct Drive {
        dir: tempfile::TempDir,
        meta: Metainfo,
    }

    impl Drive {
        fn new(n: usize) -> Self {
            let dir = tempfile::tempdir().unwrap();
            crate::disk::MORE_DRIVES.lock().push(dir.path().to_owned());
            slow::watch(dir.path());
            let files: Vec<String> = (0..n).flat_map(|i| ["a", "b"].map(|f| format!("d{i:03}/{f}"))).collect();
            for file in &files {
                let path = dir.path().join("in").join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, b"x").unwrap();
            }
            let meta = meta_of(&files.iter().map(String::as_str).collect::<Vec<_>>());
            Self { dir, meta }
        }

        fn folder(&self, i: usize) -> PathBuf {
            self.dir.path().join("in").join(format!("d{i:03}"))
        }

        fn planned(&self) -> Look {
            let mut look = Look::default();
            look.plan(&self.dir.path().join("in"), &self.meta);
            look
        }

        fn threads(&self) -> usize {
            AT_WORK.lock().iter().find(|(d, _)| d == self.dir.path()).map_or(0, |(_, n)| *n)
        }

        fn listed(&self) -> usize {
            slow::listed(self.dir.path()).len()
        }

        fn until(&self, what: &str, is_so: impl Fn(&Self) -> bool) {
            let end = Instant::now() + Duration::from_secs(20);
            while !is_so(self) {
                assert!(Instant::now() < end, "{what}: {} listed, {} threads", self.listed(), self.threads());
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    impl Drop for Drive {
        fn drop(&mut self) {
            crate::disk::MORE_DRIVES.lock().retain(|d| d != self.dir.path());
        }
    }

    /// Issue #205: folders that are slow to answer hold up neither the listing of the others nor the files that lie
    /// elsewhere, and the look lists nothing a second time.
    #[test]
    fn several_folders_are_listed_at_once() {
        let drive = Drive::new(12);
        let slow: Vec<_> = (6..12).map(|i| slow::busy(&drive.folder(i))).collect();
        let mut look = drive.planned();
        look.begin(|| false);
        // The folder of the download and all in it, six of them unanswered.
        drive.until("all are asked for", |d| d.listed() == 13);
        drive.until("six threads wait", |d| d.threads() == 6);
        let mut first = drive.meta.clone();
        first.files.truncate(12);
        let folder = drive.dir.path().join("in");
        assert!(look.files(&folder, &first).unwrap().iter().all(|p| p.there[0]));
        drop(slow);
        assert!(look.files(&folder, &drive.meta).unwrap().iter().all(|p| p.there[0]));
        assert_eq!(drive.listed(), 13);
        drive.until("the threads are gone", |d| d.threads() == 0);
    }

    /// Nobody waits any more, by a word or because the look is over: each thread ends after the folder it is at.
    #[test]
    fn the_threads_end_with_the_look() {
        for by_word in [false, true] {
            let drive = Drive::new(60);
            let slow: Vec<_> = (0..60).map(|i| slow::busy(&drive.folder(i))).collect();
            let left = Arc::new(AtomicBool::new(false));
            let mut look = Some(drive.planned());
            let is_left = left.clone();
            look.as_mut().unwrap().begin(move || is_left.load(Ordering::Acquire));
            // The folder of the download itself answers.
            drive.until("each thread is at a folder", |d| d.listed() == AT_ONCE);
            assert_eq!(drive.threads(), AT_ONCE - 1);
            if by_word {
                left.store(true, Ordering::Release);
            } else {
                look = None;
            }
            drop(slow);
            drive.until("the threads are gone", |d| d.threads() == 0);
            assert_eq!(drive.listed(), AT_ONCE, "by a word: {by_word}");
            drop(look);
        }
    }

    #[test]
    fn the_threads_are_bounded_for_a_drive_and_for_the_program() {
        let at_work = |n: &[usize]| -> Vec<(PathBuf, usize)> {
            n.iter().enumerate().map(|(i, n)| (PathBuf::from(format!("{i}")), *n)).collect()
        };
        let has_room = |n: &[usize], drive: &str| has_room(&at_work(n), Path::new(drive), MOST_THREADS);
        assert!(has_room(&[], "0") && has_room(&[14], "0") && has_room(&[15], "1"));
        assert!(!has_room(&[15], "0"));
        assert!(has_room(&[15, 15, 1], "2") && !has_room(&[15, 15, 2], "2") && !has_room(&[15, 15, 2], "3"));
    }
}
