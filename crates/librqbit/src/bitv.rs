use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use anyhow::Context;
use bitvec::{boxed::BitBox, order::Msb0, slice::BitSlice, vec::BitVec};
use parking_lot::Mutex;
use tokio::{sync::Notify, time::Instant};
use tracing::debug_span;

use crate::{chunk_tracker::Unread, on_demand::OnDemand, spawn_utils::BlockingSpawner};

mod saved;
pub(crate) use saved::{behind_filename, part_filename, read_part, remove_if_there, replace, write_whole};
use saved::{Saved, SavedFile};

/// Brings the data written so far from the system's cache to the disk itself
/// (`TorrentStorage::data_flusher`). It waits for the disk.
pub type DataFlusher = Arc<dyn Fn() -> anyhow::Result<()> + Send + Sync>;

pub trait BitV: Send + Sync {
    /// Runs `flusher` before this bitfield is saved, each time. Without it a power cut could
    /// leave a saved bitfield that vouches for pieces which never reached the disk. While
    /// `flusher` fails, the last bitfield saved stays.
    fn flush_data_first(&mut self, _flusher: DataFlusher) {}
    fn as_slice(&self) -> &BitSlice<u8, Msb0>;
    fn as_slice_mut(&mut self) -> &mut BitSlice<u8, Msb0>;
    fn into_dyn(self) -> Box<dyn BitV>;
    fn as_bytes(&self) -> &[u8];
    /// Saves the bitfield, in the background. `flush_async`: on a slow disk it may wait a
    /// little and go together with the next one.
    fn flush(&mut self, flush_async: bool) -> anyhow::Result<()>;
    /// BoltTorrent (issue #32): these pieces wait for their check. The claimed ones are no longer
    /// in the bitfield; they are saved as before, and the unknown ones are saved as such.
    fn set_unread(&mut self, unread: Option<&Unread>) {
        for piece in unread.iter().flat_map(|u| u.claimed.iter_ones()) {
            self.as_slice_mut().set(piece, false);
        }
    }
    /// The piece was read: from now on it is what the bitfield says.
    fn settled(&mut self, _piece: usize) {}
    /// BoltTorrent (issue #190): whether it is marked on the disk that the saved bitfield may lack pieces.
    fn is_marked_behind(&self) -> bool {
        false
    }
    /// Such a mark is there from an earlier run, and stays until `catch_up`.
    fn stay_behind(&mut self) {}
    /// What the mark of an earlier run says is in the bitfield now: it is saved, and the mark goes.
    fn catch_up(&mut self) {}
}

pub type BoxBitV = Box<dyn BitV>;

/// The bitfields on their way to the disk, for `BitVFactory::finish_flushing`.
#[derive(Default)]
pub(crate) struct PendingFlushes {
    count: AtomicUsize,
    done: Notify,
    closing: AtomicBool,
    closing_now: Notify,
}

impl PendingFlushes {
    fn is_closing(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    fn start(self: &Arc<Self>) -> PendingFlush {
        self.count.fetch_add(1, Ordering::SeqCst);
        PendingFlush(self.clone())
    }

    /// Nothing waits for a better moment any more; returns when all are on the disk.
    pub(crate) async fn finish(&self) {
        self.closing.store(true, Ordering::SeqCst);
        self.closing_now.notify_waiters();
        Self::until(&self.done, || self.count.load(Ordering::SeqCst) == 0).await;
    }

    async fn closing(&self) {
        Self::until(&self.closing_now, || self.closing.load(Ordering::SeqCst)).await;
    }

    async fn until(changed: &Notify, met: impl Fn() -> bool) {
        loop {
            let notified = changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if met() {
                return;
            }
            notified.await;
        }
    }
}

struct PendingFlush(Arc<PendingFlushes>);

impl Drop for PendingFlush {
    fn drop(&mut self) {
        if self.0.count.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.done.notify_waiters();
        }
    }
}

struct DiskFlushRequest {
    saved: Saved,
    data: Option<DataFlusher>,
    can_wait: bool,
    _pending: PendingFlush,
}

const SLOW_FLUSH: Duration = Duration::from_secs(1);
/// Issue #190: how often at most the pieces are noted that wait for a slow flush (`Flusher::note`).
const BETWEEN_NOTES: Duration = Duration::from_secs(5);

/// How long the data is not flushed after a flush that took so long. While Windows flushes a file nobody writes to it,
/// so the download stands still: for a quarter of the time at most, as long as the disk is quick.
///
/// A hard disk needs seconds for it, and Windows has written most of the data by itself when the next one is far
/// enough. Measured on one with 3 GiB at 50 MiB/s (issue #105): with a flush every 10 s it stood still for 22 of 78 s,
/// with 30 s between them for 5 of 65. A power cut costs the pieces of that time: they are fetched again.
fn rest_after(flush: Duration) -> Duration {
    if flush < SLOW_FLUSH { flush * 3 } else { Duration::from_secs(30) }
}

pub struct DiskBackedBitV {
    bv: BitBox<u8, Msb0>,
    flusher: Arc<Flusher>,
    data: Option<DataFlusher>,
    /// Changed since the last flush.
    changed: bool,
    /// The pieces that wait for their check (issue #32).
    unread: Option<Unread>,
}

impl Drop for DiskBackedBitV {
    fn drop(&mut self) {
        if self.changed && self.flusher.send(self.request(false)).is_err() {
            tracing::warn!("error flushing bitv on drop: flusher task is dead")
        }
    }
}

// NOTE on mmap. rqbit used it for a while, but it has issues on slow disks.
// We want writes to bitv to be instant in RAM. However when disk is slow, occasionally
// the writes stall which blocks the executor.
// Thus this separate "thread" of flushing was implemented.
impl DiskBackedBitV {
    fn request(&self, can_wait: bool) -> DiskFlushRequest {
        DiskFlushRequest {
            saved: Saved::new(&self.bv, self.unread.as_ref()),
            data: self.data.clone(),
            can_wait,
            _pending: self.flusher.pending.start(),
        }
    }

    pub(crate) async fn new(
        filename: PathBuf,
        spawner: BlockingSpawner,
        pending: Arc<PendingFlushes>,
    ) -> anyhow::Result<Self> {
        let buf = tokio::fs::read(&filename)
            .await
            .with_context(|| format!("error reading {filename:?}"))?;
        let bv = BitVec::from_vec(buf).into_boxed_bitslice();

        // blocking file to avoid double-buffering and double-memcpy
        let file = spawner
            .block_in_place_with_semaphore(|| SavedFile::open(filename.clone()))
            .await
            .with_context(|| format!("error opening {filename:?}"))?;
        Ok(Self::over(filename, file, bv, None, spawner, pending))
    }

    /// BoltTorrent (issue #32): the pieces of a torrent that has some to read yet, saved so
    /// before this returns.
    pub(crate) async fn with_unread(
        filename: PathBuf,
        unread: Unread,
        spawner: BlockingSpawner,
        pending: Arc<PendingFlushes>,
    ) -> anyhow::Result<Self> {
        let have = BitVec::repeat(false, unread.claimed.len()).into_boxed_bitslice();
        let file = spawner
            .block_in_place_with_semaphore(|| {
                SavedFile::create(filename.clone(), &Saved::new(&have, Some(&unread)))
            })
            .await?;
        Ok(Self::over(filename, file, have, Some(unread), spawner, pending))
    }

    fn over(
        filename: PathBuf,
        file: SavedFile,
        bv: BitBox<u8, Msb0>,
        unread: Option<Unread>,
        spawner: BlockingSpawner,
        pending: Arc<PendingFlushes>,
    ) -> Self {
        let keeper = Keeper { filename, file, rested: Instant::now(), failing: false, slow: true };
        let flusher = Arc::new(Flusher {
            next: Mutex::new(None),
            news: Notify::new(),
            at_work: OnDemand::default(),
            keeper: Mutex::new(Some(keeper)),
            dead: AtomicBool::new(false),
            lacks: AtomicBool::new(false),
            marked: AtomicBool::new(false),
            to_mark: AtomicBool::new(false),
            stays_behind: AtomicBool::new(false),
            spawner,
            pending,
            rt: tokio::runtime::Handle::current(),
        });
        Self {
            bv,
            flusher,
            data: None,
            changed: false,
            unread,
        }
    }
}

/// What saves the pieces of one torrent. A task does it, while there is something to save (`crate::on_demand`).
struct Flusher {
    /// What is to be saved next: the last request has the pieces of all before it.
    next: Mutex<Option<DiskFlushRequest>>,
    news: Notify,
    at_work: OnDemand,
    /// With whoever is at work.
    keeper: Mutex<Option<Keeper>>,
    /// The file could not be written: nothing is saved any more.
    dead: AtomicBool,
    /// Issue #190: the bitfield changed since the last request.
    lacks: AtomicBool,
    /// `<hash>.behind` is there, or about to be.
    marked: AtomicBool,
    /// It is to be made: one of `pending`.
    to_mark: AtomicBool,
    /// `BitV::stay_behind`.
    stays_behind: AtomicBool,
    spawner: BlockingSpawner,
    pending: Arc<PendingFlushes>,
    /// The last request comes from wherever the torrent is dropped.
    rt: tokio::runtime::Handle,
}

struct Keeper {
    filename: PathBuf,
    file: SavedFile,
    /// No flush of the data before this, unless it cannot wait.
    rested: Instant,
    /// The data could not be flushed the last time.
    failing: bool,
    /// It took long the last time, or nobody knows yet.
    slow: bool,
}

impl Flusher {
    fn send(self: &Arc<Self>, mut request: DiskFlushRequest) -> anyhow::Result<()> {
        {
            let mut next = self.next.lock();
            // Under the lock: whoever gives up empties it after it has said so.
            anyhow::ensure!(!self.dead.load(Ordering::SeqCst), "flusher task is dead");
            request.can_wait &= next.as_ref().is_none_or(|n| n.can_wait);
            *next = Some(request);
            // With the request in its place, as `is_all_saved` looks.
            self.lacks.store(false, Ordering::SeqCst);
        }
        self.wake();
        Ok(())
    }

    fn wake(self: &Arc<Self>) {
        if self.at_work.call() {
            let _in = self.rt.enter();
            let flusher = self.clone();
            librqbit_core::spawn_utils::spawn(debug_span!("diskbitv-flusher"), "diskbitv-flusher", async move {
                flusher.work().await;
                Ok::<_, anyhow::Error>(())
            });
        } else {
            self.news.notify_one();
        }
    }

    /// The bitfield is about to change. The first time since all of it was saved that is noted on the disk, by the
    /// task that saves: whoever changes it holds the torrent.
    fn falls_behind(self: &Arc<Self>) {
        self.lacks.store(true, Ordering::SeqCst);
        self.ask_for_mark();
    }

    /// No piece is in the bitfield that is neither on the disk nor being written there: none has come since the last
    /// request, and no request waits for its turn.
    fn is_all_saved(&self) -> bool {
        let next = self.next.lock();
        next.is_none() && !self.lacks.load(Ordering::SeqCst)
    }

    fn ask_for_mark(self: &Arc<Self>) {
        if self.marked.load(Ordering::SeqCst) || self.marked.swap(true, Ordering::SeqCst) {
            return;
        }
        std::mem::forget(self.pending.start());
        self.to_mark.store(true, Ordering::SeqCst);
        if self.dead.load(Ordering::SeqCst) {
            self.take_mark();
        } else {
            self.wake();
        }
    }

    /// Whether the mark is to be made; it is pending as long as this is there.
    fn take_mark(&self) -> Option<PendingFlush> {
        self.to_mark.swap(false, Ordering::SeqCst).then(|| PendingFlush(self.pending.clone()))
    }

    async fn mark(&self, bitv: &std::path::Path) {
        let Some(_pending) = self.take_mark() else { return };
        let path = behind_filename(bitv);
        let made = || std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path).map(drop);
        if let Err(e) = self.spawner.block_in_place_with_semaphore(made).await {
            tracing::warn!(?path, "it is not noted that pieces are not saved yet: {e:#}");
        }
    }

    /// The pieces are not saved yet, and that may last: they are written down as they are, for the next start to
    /// read them if this run saves them no more.
    async fn note(&self, bitv: &std::path::Path, saved: &Saved) {
        // What an earlier run has noted is not to be written over before it is read.
        if self.stays_behind.load(Ordering::SeqCst) || !self.marked.load(Ordering::SeqCst) {
            return;
        }
        let path = behind_filename(bitv);
        if let Err(e) = self.spawner.block_in_place_with_semaphore(|| replace(&path, saved.here())).await {
            tracing::debug!(?path, "the pieces not saved yet are not noted: {e:#}");
        }
    }

    /// All that is in the bitfield is saved.
    async fn unmark(self: &Arc<Self>, bitv: &std::path::Path) {
        let stays = self.stays_behind.load(Ordering::SeqCst) || !self.is_all_saved();
        if stays || !self.marked.load(Ordering::SeqCst) {
            return;
        }
        let path = behind_filename(bitv);
        if let Err(e) = self.spawner.block_in_place_with_semaphore(|| remove_if_there(&path)).await {
            tracing::warn!("{e:#}");
        }
        self.marked.store(false, Ordering::SeqCst);
        // A piece that came meanwhile took the mark for one that stays.
        if !self.is_all_saved() {
            self.ask_for_mark();
        }
    }

    async fn work(self: Arc<Self>) {
        let Some(mut keeper) = self.keeper.lock().take() else { return };
        loop {
            let next = self.next.lock().take();
            self.mark(&keeper.filename).await;
            let Some(request) = next else {
                *self.keeper.lock() = Some(keeper);
                if self.at_work.rest() {
                    return;
                }
                match self.keeper.lock().take() {
                    Some(k) => keeper = k,
                    None => return,
                }
                continue;
            };
            if let Err(e) = self.save(&mut keeper, request).await {
                let filename = &keeper.filename;
                tracing::error!(?filename, "error writing to bitv: {e:#}");
                if let Err(e) = keeper.file.remove() {
                    tracing::error!(?filename, "error removing bitv: {e:#}");
                }
                self.dead.store(true, Ordering::SeqCst);
                self.next.lock().take();
                self.take_mark();
                return;
            }
        }
    }

    async fn save(self: &Arc<Self>, keeper: &mut Keeper, mut req: DiskFlushRequest) -> anyhow::Result<()> {
        let mut noted: Option<Instant> = None;
        loop {
            if keeper.slow && noted.is_none_or(|noted| noted.elapsed() >= BETWEEN_NOTES) {
                self.note(&keeper.filename, &req.saved).await;
                noted = Some(Instant::now());
            }
            if !req.can_wait {
                break;
            }
            tokio::select! {
                biased;
                _ = self.news.notified() => {
                    // It rests for half a minute: a mark that is asked for does not wait for that.
                    self.mark(&keeper.filename).await;
                    if let Some(next) = self.next.lock().take() {
                        req = next;
                    }
                }
                _ = tokio::time::sleep_until(keeper.rested) => break,
                _ = self.pending.closing() => break,
            }
        }
        if let Some(next) = self.next.lock().take() {
            req = next;
        }
        if let Some(data) = req.data.take() {
            let started = Instant::now();
            // Waits for the disk: not in the way of reads and writes, which share
            // the spawner's places.
            let flushed = tokio::task::spawn_blocking(move || data())
                .await
                .context("the flusher of the data stopped")
                .and_then(|r| r);
            if let Err(e) = flushed {
                if !std::mem::replace(&mut keeper.failing, true) {
                    let filename = &keeper.filename;
                    tracing::warn!(?filename, "the checked pieces are not saved: {e:#}");
                }
                self.note(&keeper.filename, &req.saved).await;
                return Ok(());
            }
            keeper.failing = false;
            keeper.slow = started.elapsed() >= SLOW_FLUSH;
            keeper.rested = Instant::now() + rest_after(started.elapsed());
        }
        let file = &mut keeper.file;
        self.spawner.block_in_place_with_semaphore(|| file.write(&req.saved)).await?;
        // While it downloads on, the next pieces would make the mark again.
        if !req.can_wait || self.pending.is_closing() {
            self.unmark(&keeper.filename).await;
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl BitV for BitBox<u8, Msb0> {
    fn as_slice(&self) -> &BitSlice<u8, Msb0> {
        self.as_bitslice()
    }

    fn as_slice_mut(&mut self) -> &mut BitSlice<u8, Msb0> {
        self.as_mut_bitslice()
    }

    fn as_bytes(&self) -> &[u8] {
        self.as_raw_slice()
    }

    fn flush(&mut self, _flush_async: bool) -> anyhow::Result<()> {
        Ok(())
    }

    fn into_dyn(self) -> Box<dyn BitV> {
        Box::new(self)
    }
}

impl BitV for DiskBackedBitV {
    fn as_slice(&self) -> &BitSlice<u8, Msb0> {
        self.bv.as_bitslice()
    }

    fn as_slice_mut(&mut self) -> &mut BitSlice<u8, Msb0> {
        self.changed = true;
        self.flusher.falls_behind();
        self.bv.as_mut_bitslice()
    }

    fn as_bytes(&self) -> &[u8] {
        self.bv.as_raw_slice()
    }

    fn flush(&mut self, flush_async: bool) -> anyhow::Result<()> {
        self.flusher.send(self.request(flush_async))?;
        self.changed = false;
        Ok(())
    }

    fn flush_data_first(&mut self, flusher: DataFlusher) {
        self.data = Some(flusher);
    }

    fn set_unread(&mut self, unread: Option<&Unread>) {
        for piece in unread.iter().flat_map(|u| u.claimed.iter_ones()) {
            self.bv.set(piece, false);
        }
        self.unread = unread.cloned();
    }

    fn settled(&mut self, piece: usize) {
        if let Some(unread) = &mut self.unread {
            unread.settled(piece);
            self.changed = true;
        }
    }

    fn is_marked_behind(&self) -> bool {
        self.flusher.marked.load(Ordering::SeqCst)
    }

    fn stay_behind(&mut self) {
        self.flusher.marked.store(true, Ordering::SeqCst);
        self.flusher.stays_behind.store(true, Ordering::SeqCst);
    }

    fn catch_up(&mut self) {
        self.flusher.marked.store(true, Ordering::SeqCst);
        self.flusher.stays_behind.store(false, Ordering::SeqCst);
        if let Err(e) = self.flush(false) {
            tracing::warn!("error saving the bitfield: {e:#}");
        }
    }

    fn into_dyn(self) -> Box<dyn BitV> {
        Box::new(self)
    }
}

impl BitV for Box<dyn BitV> {
    fn as_slice(&self) -> &BitSlice<u8, Msb0> {
        (**self).as_slice()
    }

    fn as_slice_mut(&mut self) -> &mut BitSlice<u8, Msb0> {
        (**self).as_slice_mut()
    }

    fn as_bytes(&self) -> &[u8] {
        (**self).as_bytes()
    }

    fn flush(&mut self, flush_async: bool) -> anyhow::Result<()> {
        (**self).flush(flush_async)
    }

    fn flush_data_first(&mut self, flusher: DataFlusher) {
        (**self).flush_data_first(flusher)
    }

    fn set_unread(&mut self, unread: Option<&Unread>) {
        (**self).set_unread(unread)
    }

    fn settled(&mut self, piece: usize) {
        (**self).settled(piece)
    }

    fn is_marked_behind(&self) -> bool {
        (**self).is_marked_behind()
    }

    fn stay_behind(&mut self) {
        (**self).stay_behind()
    }

    fn catch_up(&mut self) {
        (**self).catch_up()
    }

    fn into_dyn(self) -> Box<dyn BitV> {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_disk_is_asked_seldom() {
        assert_eq!(rest_after(Duration::from_millis(20)), Duration::from_millis(60));
        assert_eq!(rest_after(Duration::from_millis(900)), Duration::from_millis(2700));
        assert_eq!(rest_after(Duration::from_secs(4)), Duration::from_secs(30));
    }

    // The data of the pieces must be on the disk before the bitfield that vouches for them:
    // otherwise a power cut leaves a file with holes that counts as checked.
    #[tokio::test]
    async fn the_data_reaches_the_disk_before_the_bitfield() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.bitv");
        std::fs::write(&file, [0u8; 2]).unwrap();
        let pending = Arc::new(PendingFlushes::default());
        let spawner = BlockingSpawner::new(1);
        let mut bitv = DiskBackedBitV::new(file.clone(), spawner, pending.clone())
            .await
            .unwrap();
        let fails = Arc::new(AtomicBool::new(false));
        // What the saved bitfield held each time the data was flushed.
        let seen = Arc::new(parking_lot::Mutex::new(Vec::new()));
        bitv.flush_data_first(Arc::new({
            let (file, fails, seen) = (file.clone(), fails.clone(), seen.clone());
            move || {
                seen.lock().push(std::fs::read(&file).unwrap());
                anyhow::ensure!(!fails.load(Ordering::SeqCst), "the disk is gone");
                Ok(())
            }
        }));

        bitv.as_slice_mut().set(0, true);
        bitv.flush(false).unwrap();
        pending.finish().await;
        assert_eq!(*seen.lock(), [vec![0, 0]]);
        assert_eq!(std::fs::read(&file).unwrap(), [0x80, 0]);

        // While the data cannot be flushed, the last bitfield stays.
        fails.store(true, Ordering::SeqCst);
        bitv.as_slice_mut().set(1, true);
        bitv.flush(false).unwrap();
        pending.finish().await;
        assert_eq!(std::fs::read(&file).unwrap(), [0x80, 0]);

        // The end of the torrent saves what is left, the data first again.
        fails.store(false, Ordering::SeqCst);
        bitv.as_slice_mut().set(2, true);
        drop(bitv);
        pending.finish().await;
        assert_eq!(seen.lock().len(), 3);
        assert_eq!(std::fs::read(&file).unwrap(), [0xE0, 0]);
    }

    // Issue #190: from the first piece that is not saved to the last save the disk says so, and while the data cannot
    // be flushed it has the pieces, which nobody vouches for.
    #[tokio::test]
    async fn a_bitfield_behind_the_files_is_marked() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.bitv");
        let mark = behind_filename(&file);
        std::fs::write(&file, [0u8; 2]).unwrap();
        let until = async |what: &str, met: &dyn Fn() -> bool| {
            for _ in 0..500 {
                if met() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("{what}");
        };
        let open = async || {
            let pending = Arc::new(PendingFlushes::default());
            let bitv = DiskBackedBitV::new(file.clone(), BlockingSpawner::new(1), pending.clone()).await.unwrap();
            (bitv, pending)
        };
        let (mut bitv, pending) = open().await;
        let fails = Arc::new(AtomicBool::new(false));
        bitv.flush_data_first(Arc::new({
            let fails = fails.clone();
            move || {
                anyhow::ensure!(!fails.load(Ordering::SeqCst), "the disk is gone");
                Ok(())
            }
        }));
        assert!(!mark.exists() && !bitv.is_marked_behind());
        bitv.as_slice_mut().set(0, true);
        until("the first piece marks it", &|| mark.exists()).await;
        bitv.flush(true).unwrap();
        until("it is saved", &|| std::fs::read(&file).unwrap() == [0x80, 0]).await;
        assert!(mark.exists(), "more is to come");
        bitv.flush(false).unwrap();
        until("a pause ends it", &|| !mark.exists()).await;

        fails.store(true, Ordering::SeqCst);
        bitv.as_slice_mut().set(1, true);
        drop(bitv);
        pending.finish().await;
        assert_eq!(std::fs::read(&file).unwrap(), [0x80, 0]);
        assert_eq!(std::fs::read(&mark).unwrap(), [0xC0, 0]);

        // The next run: nothing it saves takes the mark away before it has read it.
        let (mut bitv, pending) = open().await;
        bitv.stay_behind();
        bitv.as_slice_mut().set(0, false);
        bitv.flush(false).unwrap();
        until("it is saved", &|| std::fs::read(&file).unwrap() == [0, 0]).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(std::fs::read(&mark).unwrap(), [0xC0, 0]);
        bitv.catch_up();
        pending.finish().await;
        assert!(!mark.exists());
        // A piece after that marks it again; the end of the program saves it.
        bitv.as_slice_mut().set(9, true);
        bitv.flush(true).unwrap();
        pending.finish().await;
        assert!(!mark.exists());
        assert_eq!(std::fs::read(&file).unwrap(), [0, 0x40]);
    }

    // A pause and a resume at once, on a slow drive: the save for the pause ends while the pieces of the resume wait
    // for theirs. The mark is there until those are saved too.
    #[tokio::test]
    async fn the_mark_stays_for_a_save_that_waits() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.bitv");
        let mark = behind_filename(&file);
        std::fs::write(&file, [0u8; 2]).unwrap();
        let pending = Arc::new(PendingFlushes::default());
        let mut bitv = DiskBackedBitV::new(file.clone(), BlockingSpawner::new(1), pending.clone()).await.unwrap();
        let (going, flushed) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        bitv.flush_data_first(Arc::new({
            let (going, flushed) = (going.clone(), flushed.clone());
            move || {
                going.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(1100));
                flushed.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        }));
        bitv.as_slice_mut().set(0, true);
        bitv.flush(false).unwrap();
        while going.load(Ordering::SeqCst) == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        bitv.as_slice_mut().set(1, true);
        bitv.flush(true).unwrap();
        // The second one waits half a minute after a flush as slow as that.
        while std::fs::read(&file).unwrap() == [0, 0] {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!((std::fs::read(&file).unwrap(), flushed.load(Ordering::SeqCst)), (vec![0x80, 0], 1));
        assert!(mark.exists(), "a piece is not saved yet");
        assert_eq!(std::fs::read(&mark).unwrap(), [0xC0, 0], "and it is noted, as the drive is slow");
        drop(bitv);
        pending.finish().await;
        assert_eq!(std::fs::read(&file).unwrap(), [0xC0, 0]);
        assert!(!mark.exists());
    }

    // A slow disk is not flushed all the time, and the end of the session does not wait.
    #[tokio::test]
    async fn a_slow_flush_is_followed_by_a_rest() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.bitv");
        std::fs::write(&file, [0u8; 4]).unwrap();
        let pending = Arc::new(PendingFlushes::default());
        let mut bitv = DiskBackedBitV::new(file.clone(), BlockingSpawner::new(1), pending.clone())
            .await
            .unwrap();
        let flushes = Arc::new(AtomicUsize::new(0));
        bitv.flush_data_first(Arc::new({
            let flushes = flushes.clone();
            move || {
                flushes.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_secs(1));
                Ok(())
            }
        }));
        let began = std::time::Instant::now();
        for bit in 0..20 {
            bitv.as_slice_mut().set(bit, true);
            bitv.flush(true).unwrap();
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let so_far = flushes.load(Ordering::SeqCst);
        // Two seconds; a busy computer may take so long for them that the rest is over.
        if began.elapsed() < Duration::from_millis(3500) {
            assert_eq!(so_far, 1, "one second, then three of rest");
        }
        let started = std::time::Instant::now();
        pending.finish().await;
        // One flush of a second, not the rest before it too.
        assert!(started.elapsed() < Duration::from_secs(3));
        assert!((2..=so_far + 1).contains(&flushes.load(Ordering::SeqCst)));
        assert_eq!(std::fs::read(&file).unwrap(), [0xff, 0xff, 0xf0, 0]);
    }
}
