//! Issue #100: a drive that does not answer holds up the command that asks it, and nothing else.

use std::sync::atomic::AtomicU64;

use super::*;
use crate::engine::trust::tests::{files_of, listed, listed_as, put};

/// The next question about a path in this folder is answered as late as a hard disk that sleeps does.
static ASLEEP: Mutex<Option<PathBuf>> = Mutex::new(None);
const WAKES_IN: Duration = Duration::from_millis(1500);

/// How many questions there were about paths in these folders.
pub(in crate::engine) static ASKED: Mutex<Vec<(PathBuf, u32)>> = Mutex::new(Vec::new());

/// The questions about paths in `folder` while `work` runs.
pub(in crate::engine) async fn questions<T>(folder: &Path, work: impl Future<Output = T>) -> (u32, T) {
    ASKED.lock().push((folder.to_owned(), 0));
    let done = work.await;
    let mut all = ASKED.lock();
    let at = all.iter().position(|(of, _)| of == folder).unwrap();
    (all.remove(at).1, done)
}

pub(super) fn wait_for_the_drive(path: &Path) {
    ASKED.lock().iter_mut().filter(|(folder, _)| path.starts_with(folder)).for_each(|(_, n)| *n += 1);
    let is_asked = ASLEEP.lock().take_if(|folder| path.starts_with(folder)).is_some();
    if is_asked {
        std::thread::sleep(WAKES_IN);
    }
}

/// The longest time other tasks stood while `command` ran with the drive of `folder` asleep.
async fn longest_stop<T>(folder: &Path, command: impl Future<Output = T>) -> (Duration, T) {
    let longest = Arc::new(AtomicU64::new(0));
    let ticks = tokio::spawn({
        let longest = longest.clone();
        async move {
            let mut last = Instant::now();
            loop {
                tokio::time::sleep(Duration::from_millis(10)).await;
                let gap = u64::try_from(last.elapsed().as_millis()).unwrap();
                longest.fetch_max(gap, Ordering::SeqCst);
                last = Instant::now();
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    *ASLEEP.lock() = Some(folder.to_owned());
    let done = command.await;
    assert!(ASLEEP.lock().is_none(), "the drive was not asked");
    tokio::time::sleep(Duration::from_millis(50)).await;
    ticks.abort();
    (Duration::from_millis(longest.load(Ordering::SeqCst)), done)
}

/// Issue #100: while a file is being opened on a drive that wakes up, the look of every second goes past
/// its download, so the numbers in the window go on.
#[tokio::test]
async fn a_file_that_opens_slowly_does_not_hold_the_look_of_every_second() {
    let dir = tempfile::tempdir().unwrap();
    let engine = offline(dir.path());
    let hash = listed(&engine, dir.path()).await;
    let session = crate::engine::trust::tests::session(&engine, dir.path()).await;
    let sh = engine.shared.clone();
    let seed = sh.seed(&hash).unwrap();
    sh.attach(&session, &seed, Vec::new(), false).await;
    let is_live = || {
        let handle = torrent_handle(Some(&session), &hash);
        handle.is_some_and(|h| matches!(h.stats().state, TorrentStatsState::Live))
    };
    for _ in 0..500 {
        sh.tick().await;
        if is_live() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(is_live());
    let layout = sh.layouts.lock().get(&hash).cloned().unwrap();
    let (held, is_held) = std::sync::mpsc::channel();
    let opens = std::thread::spawn(move || {
        layout.while_busy(|| {
            held.send(()).unwrap();
            std::thread::sleep(WAKES_IN);
        });
    });
    is_held.recv().unwrap();
    let began = Instant::now();
    sh.sync_disk_names(Some(&session)).await;
    assert!(began.elapsed() < WAKES_IN / 2, "it waited for {:?}", began.elapsed());
    opens.join().unwrap();
}

/// One thread for all tasks: whatever waits on it stops the rest.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_sleeping_drive_stops_only_the_command_that_asks_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let engine = offline(root);
    let first = listed(&engine, root).await;
    let folder = root.join("in");
    let (stop, second) = longest_stop(&folder, listed_as(&engine, root, "Other", 1)).await;
    // A stop by the drive lasts as long as its sleep. A busy computer makes short ones of its own.
    assert!(stop < WAKES_IN, "an add stopped the others for {stop:?}");

    put(&folder.join("Other"), &files_of(1));
    engine.shared.store.lock().settings.adding.remove_mode = crate::adding::RemoveMode::Delete;
    let (stop, removed) = longest_stop(&folder, async { engine.remove(&second, true).await }).await;
    removed.unwrap();
    assert!(stop < WAKES_IN, "a removal stopped the others for {stop:?}");
    assert!(!folder.join("Other").exists());
    assert!(engine.shared.seed(&first).is_ok());
}
