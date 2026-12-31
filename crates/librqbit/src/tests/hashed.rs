//! BoltTorrent (issue #72): a piece hashed once is not read for its hash again after a restart, while
//! its files are as they were (`torrent_state/hashed.rs`). Sessions one after another over the same
//! folder of saved pieces, on real files, with every read of a piece counted.
#![allow(clippy::cast_possible_truncation)]

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use librqbit_core::{hash_id::Id20, lengths::ValidPieceIndex};

use super::robust::{PIECE, add_peer, seeder, session_with, wait_for};
use crate::{
    AddTorrent, AddTorrentOptions, CreateTorrentOptions, Session, SessionPersistenceConfig,
    TorrentFormat,
    storage::{
        BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage,
        filesystem::FilesystemStorageFactory,
    },
    torrent_state::{ManagedTorrentHandle, ManagedTorrentShared, TorrentMetadata, TorrentStateLive},
};

const HOUR: Duration = Duration::from_secs(3600);

/// The offsets in the torrent anybody read from, and the most bytes at once from each.
type Reads = Arc<parking_lot::Mutex<BTreeMap<u64, usize>>>;

/// How often the storage was asked what of a file is on the disk.
type Looks = Arc<std::sync::atomic::AtomicUsize>;

#[derive(Clone)]
struct Counted(Reads, Looks);

impl StorageFactory for Counted {
    type Storage = CountedFiles;

    fn create(&self, shared: &ManagedTorrentShared, meta: &TorrentMetadata) -> anyhow::Result<CountedFiles> {
        Ok(CountedFiles {
            reads: self.0.clone(),
            looks: self.1.clone(),
            offsets: meta.file_infos.iter().map(|f| f.offset_in_torrent).collect(),
            inner: Box::new(FilesystemStorageFactory::default().create(shared, meta)?),
        })
    }

    fn is_type_id(&self, type_id: std::any::TypeId) -> bool {
        FilesystemStorageFactory::default().is_type_id(type_id)
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

struct CountedFiles {
    reads: Reads,
    looks: Looks,
    offsets: Vec<u64>,
    inner: Box<dyn TorrentStorage>,
}

impl TorrentStorage for CountedFiles {
    fn init(&mut self, shared: &ManagedTorrentShared, meta: &TorrentMetadata) -> anyhow::Result<()> {
        self.inner.init(shared, meta)
    }
    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        let mut reads = self.reads.lock();
        let most = reads.entry(self.offsets[file_id] + offset).or_default();
        *most = buf.len().max(*most);
        drop(reads);
        self.inner.pread_exact(file_id, offset, buf)
    }
    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        self.inner.pwrite_all(file_id, offset, buf)
    }
    fn remove_file(&self, file_id: usize, filename: &Path) -> anyhow::Result<()> {
        self.inner.remove_file(file_id, filename)
    }
    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        self.inner.remove_directory_if_empty(path)
    }
    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        self.inner.ensure_file_length(file_id, length)
    }
    fn length_on_disk(&self, file_id: usize) -> anyhow::Result<Option<u64>> {
        self.looks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.length_on_disk(file_id)
    }
    fn look_on_disk(&self, file_id: usize) -> anyhow::Result<Option<crate::storage::OnDisk>> {
        self.looks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.inner.look_on_disk(file_id)
    }
    fn file_stamp(&self, file_id: usize) -> Option<crate::storage::FileStamp> {
        self.inner.file_stamp(file_id)
    }
    fn file_place(&self, file_id: usize) -> u64 {
        self.inner.file_place(file_id)
    }
    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(CountedFiles {
            reads: self.reads.clone(),
            looks: self.looks.clone(),
            offsets: self.offsets.clone(),
            inner: self.inner.take()?,
        }))
    }
}

/// a.bin and b.bin, two pieces and a half each. In v1 the pieces 0 and 1 lie in a, 2 in both, 3 and
/// 4 in b; with v2 hashes each file has three of its own.
struct Case {
    root: tempfile::TempDir,
    torrent: bytes::Bytes,
    id: Id20,
    pieces: u32,
}

/// One run of the program.
struct Run {
    session: Arc<Session>,
    handle: ManagedTorrentHandle,
    live: Arc<TorrentStateLive>,
    reads: Reads,
    looks: Looks,
}

impl Case {
    async fn new(format: TorrentFormat) -> Self {
        let pieces = if format == TorrentFormat::V1 { 5 } else { 6 };
        Self::of(format, &[("a.bin", 5 * PIECE / 2), ("b.bin", 5 * PIECE / 2)], pieces).await
    }

    async fn of(format: TorrentFormat, files: &[(&str, usize)], pieces: u32) -> Self {
        let root = tempfile::tempdir().unwrap();
        let data = root.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        for ((name, len), byte) in files.iter().zip(1u8..) {
            std::fs::write(data.join(name), vec![byte; *len]).unwrap();
        }
        let options = CreateTorrentOptions {
            piece_length: Some(PIECE as u32),
            format,
            ..Default::default()
        };
        let spawner = crate::spawn_utils::BlockingSpawner::new(1);
        let made = crate::create_torrent(&data, options, &spawner).await.unwrap();
        let case = Self {
            torrent: made.as_bytes().unwrap(),
            id: made.info_hash(),
            pieces,
            root,
        };
        files.iter().for_each(|(f, _)| case.set_time(f, SystemTime::now() - HOUR));
        case
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.path().join("data").join(name)
    }

    fn set_time(&self, name: &str, time: SystemTime) {
        let file = std::fs::OpenOptions::new().write(true).open(self.file(name)).unwrap();
        file.set_modified(time).unwrap();
    }

    /// Changes a byte, as another program would.
    fn damage(&self, name: &str, at: usize) {
        let mut bytes = std::fs::read(self.file(name)).unwrap();
        bytes[at] ^= 0xff;
        std::fs::write(self.file(name), bytes).unwrap();
    }

    /// The same with the time it had: nobody can see it from outside.
    fn damage_unseen(&self, name: &str, at: usize) {
        let time = std::fs::metadata(self.file(name)).unwrap().modified().unwrap();
        self.damage(name, at);
        self.set_time(name, time);
    }

    fn saved(&self, ending: &str) -> PathBuf {
        self.root.path().join("state").join(format!("{:?}.{ending}", self.id))
    }

    async fn session(&self) -> Arc<Session> {
        session_with(&self.root.path().join("default"), |o| {
            o.listen = None;
            o.fastresume = true;
            o.disable_persistence_restore = true;
            o.persistence = Some(SessionPersistenceConfig::Json {
                folder: Some(self.root.path().join("state")),
            });
        })
        .await
    }

    /// A start with the option on.
    async fn run(&self) -> Run {
        self.run_in(self.session().await).await
    }

    async fn run_in(&self, session: Arc<Session>) -> Run {
        let (reads, looks) = (Reads::default(), Looks::default());
        let options = AddTorrentOptions {
            overwrite: true,
            output_folder: Some(self.root.path().join("data").to_str().unwrap().to_owned()),
            storage_factory: Some(Counted(reads.clone(), looks.clone()).boxed()),
            verify_on_upload: true,
            ..Default::default()
        };
        let added = session.add_torrent(AddTorrent::from_bytes(self.torrent.clone()), Some(options));
        let handle = added.await.unwrap().into_handle().unwrap();
        let live = handle.live_wait_initializing(Duration::from_secs(20)).await.unwrap();
        Run { session, handle, live, reads, looks }
    }

    /// A bitfield with every piece and nothing known of any hash, as an older version left it.
    async fn as_before(&self) {
        let session = self.session().await;
        let mut every = vec![0xff_u8; self.pieces.div_ceil(8) as usize];
        *every.last_mut().unwrap() <<= every.len() as u32 * 8 - self.pieces;
        session.store_fastresume(self.id, every.into_boxed_slice()).await.unwrap();
        session.stop().await;
        assert!(!self.saved("hashed").exists());
    }
}

impl Run {
    fn piece(&self, piece: u32) -> ValidPieceIndex {
        self.handle.with_metadata(|m| m.lengths().validate_piece_index(piece).unwrap()).unwrap()
    }

    /// Which of these pieces were read when a peer wanted a block of each. A damaged one is `Err`.
    fn upload(&self, pieces: impl IntoIterator<Item = u32>) -> Result<Vec<u32>, u32> {
        let mut read = Vec::new();
        for piece in pieces {
            self.reads.lock().clear();
            let valid = self.piece(piece);
            self.live.verify_before_upload(valid, None).map_err(|_| piece)?;
            if !self.reads.lock().is_empty() {
                read.push(piece);
            }
        }
        Ok(read)
    }

    async fn stop(self) {
        self.session.stop().await;
    }
}

/// Issue #205: a start with saved pieces asks once about each file, and not again before it takes them on trust.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_start_looks_at_each_file_once() {
    let case = Case::new(TorrentFormat::V1).await;
    case.as_before().await;
    let run = case.run().await;
    assert_eq!(run.handle.unverified_pieces(), case.pieces);
    assert_eq!(run.looks.load(std::sync::atomic::Ordering::SeqCst), 2);
    run.stop().await;
}

/// The pieces hashed for an upload are not read again after a restart; the others are, once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_piece_hashed_before_a_restart_is_not_read_again() {
    for format in [TorrentFormat::V1, TorrentFormat::V2, TorrentFormat::Hybrid] {
        let case = Case::new(format).await;
        case.as_before().await;
        let run = case.run().await;
        assert!(run.reads.lock().is_empty(), "{format:?}: a start reads nothing");
        assert_eq!(run.handle.unverified_pieces(), case.pieces, "{format:?}");
        assert_eq!(run.upload([0, 2]), Ok(vec![0, 2]), "{format:?}");
        assert!(!case.saved("hashed").exists(), "not for each piece");
        run.stop().await;
        assert!(case.saved("hashed").exists());

        let run = case.run().await;
        assert!(run.reads.lock().is_empty(), "{format:?}");
        // Nothing is taken before somebody wants it: the files are looked at then.
        assert_eq!(run.handle.unverified_pieces(), case.pieces, "{format:?}");
        assert_eq!(run.upload([0, 2, 0]), Ok(vec![]), "{format:?}");
        assert_eq!(run.handle.unverified_pieces(), case.pieces - 2, "{format:?}");
        assert_eq!(run.upload([1, 0]), Ok(vec![1]), "{format:?}");
        run.stop().await;

        let run = case.run().await;
        assert_eq!(run.upload(0..case.pieces).unwrap(), (3..case.pieces).collect::<Vec<_>>(), "{format:?}");
        assert_eq!(run.handle.unverified_pieces(), 0);
        run.stop().await;
    }
}

/// What happens to the files between two runs, and which pieces are read for their hash after it.
/// A full check has hashed them all.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pieces_of_a_file_that_changed_are_hashed_again() {
    type Change = (&'static str, fn(&Case), Result<Vec<u32>, u32>);
    let changes: [Change; 5] = [
        ("nothing", |_| {}, Ok(vec![])),
        ("the time of a", |c| c.set_time("a.bin", SystemTime::now()), Ok(vec![0, 1, 2])),
        ("the time of b", |c| c.set_time("b.bin", SystemTime::now()), Ok(vec![2, 3, 4])),
        ("a damaged", |c| c.damage("a.bin", 5), Err(0)),
        // The damage is in b, the piece asked for first lies in both.
        ("b damaged", |c| c.damage("b.bin", 5), Err(2)),
    ];
    for (what, change, read) in changes {
        let case = Case::new(TorrentFormat::V1).await;
        let run = case.run().await;
        assert_eq!(run.handle.unverified_pieces(), 0, "{what}: a full check");
        assert!(case.saved("hashed").exists(), "{what}: saved when the check ends");
        run.stop().await;
        change(&case);
        let run = case.run().await;
        assert_eq!(run.upload(0..5), read, "{what}");
        if read.is_err() {
            // A failed hash: nothing of the torrent counts as hashed, in this run or the next.
            assert!(!case.saved("hashed").exists(), "{what}");
            assert_eq!(run.upload([3]), Ok(vec![3]), "{what}");
        }
        run.stop().await;
    }

    // Longer (issue #100): taken on trust, and its own pieces are hashed before their upload.
    let case = Case::new(TorrentFormat::V1).await;
    case.run().await.stop().await;
    std::fs::write(case.file("b.bin"), vec![2u8; 5 * PIECE / 2 + 1]).unwrap();
    let run = case.run().await;
    assert!(run.reads.lock().is_empty(), "a start reads nothing");
    assert_eq!(run.upload(0..5), Ok(vec![2, 3, 4]));
    run.stop().await;
    // Shorter: not taken on trust at all.
    std::fs::write(case.file("b.bin"), vec![2u8; 5 * PIECE / 2 - 1]).unwrap();
    let run = case.run().await;
    assert!(!run.reads.lock().is_empty());
    assert_eq!(run.handle.unverified_pieces(), 0);
    run.stop().await;
}

/// The files are looked at when a piece is wanted, not only at the start, and a pause costs no second
/// read.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_files_are_looked_at_when_a_piece_is_wanted() {
    let case = Case::new(TorrentFormat::V1).await;
    case.run().await.stop().await;
    let mut run = case.run().await;
    assert_eq!(run.upload([0, 3]), Ok(vec![]));
    let resume = async |run: &mut Run| {
        run.session.pause(&run.handle).await.unwrap();
        assert_eq!(run.handle.unverified_pieces(), 5, "a pause withdraws the trust");
        run.session.unpause(&run.handle).await.unwrap();
        let live = run.handle.live_wait_initializing(Duration::from_secs(5)).await;
        run.live = live.unwrap();
    };
    resume(&mut run).await;
    assert_eq!(run.upload([0, 3, 4]), Ok(vec![]), "and a look gives it back");
    // Damaged after the start, before anybody wanted the piece.
    case.damage("a.bin", PIECE + 5);
    assert_eq!(run.upload([1]), Err(1));
    run.stop().await;

    let case = Case::new(TorrentFormat::V1).await;
    case.run().await.stop().await;
    let mut run = case.run().await;
    assert_eq!(run.upload([0]), Ok(vec![]));
    run.session.pause(&run.handle).await.unwrap();
    case.damage("a.bin", 5);
    run.session.unpause(&run.handle).await.unwrap();
    run.live = run.handle.live_wait_initializing(Duration::from_secs(5)).await.unwrap();
    assert_eq!(run.upload([0]), Err(0), "damaged while it was paused");
    run.stop().await;
}

/// A peer gets its blocks from the disk, each read once: no piece is read whole for its hash. While the
/// program runs the hashes are saved too, for the case that it does not get to its end.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_peer_costs_no_more_reads_than_it_gets_blocks() {
    const PIECE: usize = 4 * 16384;
    const PIECES: usize = 12;
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let file = data.join("data.bin");
    super::test_util::create_new_file_with_random_content(&file, PIECES * PIECE);
    let times = std::fs::OpenOptions::new().write(true).open(&file).unwrap();
    times.set_modified(SystemTime::now() - HOUR).unwrap();
    let options = CreateTorrentOptions { piece_length: Some(PIECE as u32), ..Default::default() };
    let spawner = crate::spawn_utils::BlockingSpawner::new(1);
    let made = crate::create_torrent(&file, options, &spawner).await.unwrap();
    let (torrent, id) = (made.as_bytes().unwrap(), made.info_hash());
    let state = dir.path().join("state");
    let hashed = state.join(format!("{id:?}.hashed"));
    // The first run hashes each piece for the peer, the second none. A read at a place nobody asked
    // for is one of a hash.
    for (run, reads_of_hashes) in [(0, true), (1, false)] {
        let session = session_with(&data, |o| {
            o.fastresume = true;
            o.disable_persistence_restore = true;
            o.persistence = Some(SessionPersistenceConfig::Json { folder: Some(state.clone()) });
        })
        .await;
        if run == 0 {
            let every = vec![0xff, 0xf0].into_boxed_slice();
            session.store_fastresume(id, every).await.unwrap();
        }
        let reads = Reads::default();
        let options = AddTorrentOptions {
            overwrite: true,
            output_folder: Some(data.to_str().unwrap().to_owned()),
            storage_factory: Some(Counted(reads.clone(), Looks::default()).boxed()),
            verify_on_upload: true,
            ..Default::default()
        };
        let added = session.add_torrent(AddTorrent::from_bytes(torrent.clone()), Some(options));
        let handle = added.await.unwrap().into_handle().unwrap();
        handle.wait_until_initialized().await.unwrap();
        assert_eq!(handle.unverified_pieces() as usize, PIECES);
        let out = dir.path().join(format!("out{run}"));
        let peer = session_with(&out, |o| o.listen = None).await;
        let download = super::robust::leech(&peer, &torrent, &out, None).await;
        add_peer(&download, ([127, 0, 0, 1], session.listen_addr().unwrap().port()).into());
        wait_for("the peer has it", Duration::from_secs(60), || download.stats().finished).await;
        assert_eq!(handle.unverified_pieces(), 0);
        assert_eq!(std::fs::read(out.join("data.bin")).unwrap(), std::fs::read(&file).unwrap());
        let longest = reads.lock().values().copied().max().unwrap();
        assert_eq!(longest > 16384, reads_of_hashes, "run {run}: {longest} bytes in one read");
        assert_eq!(reads.lock().len(), 4 * PIECES);
        if run == 0 {
            assert!(!hashed.exists());
            session.save_hashed(1).await;
            assert!(hashed.exists(), "saved while it runs");
        }
        peer.stop().await;
        session.stop().await;
    }
}

/// Everything after which nothing may count as hashed: a recheck or a removal, new pieces from
/// outside ("Mark as complete", another folder), an error.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_withdraws_trust_takes_the_saved_hashes_with_it() {
    let every = || vec![0b1111_1000u8].into_boxed_slice();
    // Also when nobody had asked for a piece, and what is saved was not loaded yet.
    let whats = ["removed", "cleared", "stored", "error", "damaged piece"];
    for (what, is_asked) in whats.into_iter().flat_map(|w| [(w, true), (w, false)]) {
        let case = Case::new(TorrentFormat::V1).await;
        case.run().await.stop().await;
        assert!(case.saved("hashed").exists());
        let run = case.run().await;
        if is_asked {
            assert_eq!(run.upload([0]), Ok(vec![]));
        }
        let session = run.session.clone();
        match what {
            "removed" => session.delete(case.id.into(), false).await.unwrap(),
            "error" => {
                let _ = run.live.on_fatal_error(anyhow::anyhow!("the disk says no"));
            }
            "damaged piece" => {
                run.live.revoke_damaged_piece(run.piece(4));
            }
            _ => {
                session.forget_keep_fastresume(case.id.into()).await.unwrap();
                assert!(case.saved("hashed").exists(), "it only left the session");
                if what == "cleared" {
                    session.clear_fastresume(case.id).await.unwrap();
                } else {
                    session.store_fastresume(case.id, every()).await.unwrap();
                }
            }
        }
        assert!(!case.saved("hashed").exists(), "{what}");
        session.stop().await;
        assert!(!case.saved("hashed").exists(), "{what}: nothing brings it back");

        if what == "stored" {
            let run = case.run().await;
            assert_eq!(run.upload(0..5), Ok((0..5).collect()), "{what}");
            run.stop().await;
        }
    }
}

/// Runs in which nobody asked for a piece leave what is saved as it is.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hashes_nobody_asked_for_stay_saved() {
    let case = Case::new(TorrentFormat::V1).await;
    case.run().await.stop().await;
    let saved = std::fs::read(case.saved("hashed")).unwrap();
    let run = case.run().await;
    run.session.pause(&run.handle).await.unwrap();
    run.stop().await;
    let run = case.run().await;
    run.session.forget_keep_fastresume(case.id.into()).await.unwrap();
    let run = case.run_in(run.session).await;
    assert!(std::fs::read(case.saved("hashed")).unwrap() == saved);
    assert_eq!(run.upload(0..5), Ok(vec![]));
    run.stop().await;
}

/// The saved file missing, damaged or of another torrent: every piece is hashed, once, as if there
/// had never been one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_file_of_hashes_costs_only_the_hashes() {
    let other = Case::new(TorrentFormat::Hybrid).await;
    other.run().await.stop().await;
    let of_another = std::fs::read(other.saved("hashed")).unwrap();
    let case = Case::new(TorrentFormat::V1).await;
    case.run().await.stop().await;
    let good = std::fs::read(case.saved("hashed")).unwrap();
    let map = std::fs::read(case.saved("bitv")).unwrap();
    let zeros = vec![0; good.len()];
    let half = good[..good.len() / 2].to_vec();
    for bad in [None, Some(Vec::new()), Some(zeros), Some(half), Some(of_another)] {
        std::fs::write(case.saved("bitv"), &map).unwrap();
        match &bad {
            Some(bytes) => std::fs::write(case.saved("hashed"), bytes).unwrap(),
            None => std::fs::remove_file(case.saved("hashed")).unwrap(),
        }
        let run = case.run().await;
        assert_eq!(run.upload([0]), Ok(vec![0]), "{bad:?}");
        assert!(!case.saved("hashed").exists(), "{bad:?}: told of once");
        assert_eq!(run.upload(0..5), Ok((1..5).collect()), "{bad:?}");
        run.stop().await;
        let run = case.run().await;
        assert_eq!(run.upload(0..5), Ok(vec![]), "{bad:?}: a good one took its place");
        run.stop().await;
    }
}

/// The power goes between the two files: whichever of them is the older one, no piece counts as
/// hashed that is not.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_power_cut_between_the_two_files_vouches_for_nothing_wrong() {
    // The bitfield is the older one: it lacks pieces that are known to be hashed. They are missing.
    let case = Case::new(TorrentFormat::V1).await;
    case.run().await.stop().await;
    std::fs::write(case.saved("bitv"), [0b1110_0000]).unwrap();
    // A save that was cut off leaves its half beside.
    std::fs::write(case.saved("hashed.tmp"), [1, 2, 3]).unwrap();
    let run = case.run().await;
    assert_eq!(run.handle.unverified_pieces(), 3);
    assert_eq!(run.handle.have_pieces().unwrap().0, [0b1110_0000]);
    assert_eq!(run.upload(0..3), Ok(vec![]));
    run.stop().await;

    // The hashes are the older ones: a piece hashed since, and the bitfield written.
    let case = Case::new(TorrentFormat::V1).await;
    case.as_before().await;
    let run = case.run().await;
    assert_eq!(run.upload([0]), Ok(vec![0]));
    run.stop().await;
    let older = std::fs::read(case.saved("hashed")).unwrap();
    let run = case.run().await;
    assert_eq!(run.upload([0, 1]), Ok(vec![1]));
    run.stop().await;
    std::fs::write(case.saved("hashed"), older).unwrap();
    let run = case.run().await;
    assert_eq!(run.upload([0, 1]), Ok(vec![1]));
    run.stop().await;

    // A damaged piece loses its hash before its bit: with the bit still there it is hashed.
    let case = Case::new(TorrentFormat::V1).await;
    case.run().await.stop().await;
    let map = std::fs::read(case.saved("bitv")).unwrap();
    let run = case.run().await;
    case.damage("a.bin", 5);
    assert_eq!(run.upload([0]), Err(0));
    run.stop().await;
    std::fs::write(case.saved("bitv"), map).unwrap();
    let run = case.run().await;
    assert_eq!(run.upload([0]), Err(0));
    run.stop().await;
}

/// Each piece of a download was hashed when it came. After the next start none is read for that
/// again, unless another program wrote to the file meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_finished_download_is_not_hashed_again() {
    const COUNT: usize = 64;
    for is_disturbed in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (seeds, _seed, torrent) = seeder(&dir.path().join("seed"), COUNT).await;
        let out = dir.path().join("out");
        let state = dir.path().join("state");
        let session = || {
            session_with(&out, |o| {
                o.listen = None;
                o.fastresume = true;
                o.disable_persistence_restore = true;
                o.persistence = Some(SessionPersistenceConfig::Json { folder: Some(state.clone()) });
            })
        };
        let reads = Reads::default();
        let add = async |session: &Arc<Session>| {
            let options = AddTorrentOptions {
                overwrite: true,
                output_folder: Some(out.to_str().unwrap().to_owned()),
                storage_factory: Some(Counted(reads.clone(), Looks::default()).boxed()),
                verify_on_upload: true,
                ..Default::default()
            };
            let added = session.add_torrent(AddTorrent::from_bytes(torrent.clone()), Some(options));
            let handle = added.await.unwrap().into_handle().unwrap();
            let live = handle.live_wait_initializing(Duration::from_secs(20)).await.unwrap();
            (handle, live)
        };
        let first = session().await;
        let (handle, live) = add(&first).await;
        add_peer(&handle, ([127, 0, 0, 1], seeds.listen_addr().unwrap().port()).into());
        wait_for("the download", Duration::from_secs(60), || handle.stats().finished).await;
        if is_disturbed {
            // The clock moves on in steps: not in the one of our last write.
            tokio::time::sleep(Duration::from_millis(50)).await;
            let file = std::fs::OpenOptions::new().write(true).open(out.join("data.bin")).unwrap();
            let same = std::fs::read(out.join("data.bin")).unwrap()[0];
            crate::storage::filesystem::OurFileExt::pwrite_all(&file, 0, &[same]).unwrap();
        }
        drop(live);
        first.stop().await;

        let next = session().await;
        let (handle, live) = add(&next).await;
        assert_eq!(handle.unverified_pieces() as usize, COUNT);
        reads.lock().clear();
        for piece in 0..COUNT as u32 {
            let piece = handle.with_metadata(|m| m.lengths().validate_piece_index(piece).unwrap()).unwrap();
            live.verify_before_upload(piece, None).unwrap();
        }
        let read = if is_disturbed { COUNT } else { 0 };
        assert_eq!(reads.lock().len(), read, "disturbed: {is_disturbed}");
        next.stop().await;
        seeds.stop().await;
    }
}

/// A torrent that only seeds (Air) keeps nothing of this.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_torrent_that_only_seeds_saves_no_hashes() {
    let case = Case::new(TorrentFormat::V1).await;
    let session = case.session().await;
    let options = AddTorrentOptions {
        overwrite: true,
        seed_only: true,
        output_folder: Some(case.root.path().join("data").to_str().unwrap().to_owned()),
        storage_factory: Some(crate::storage::readonly::ReadOnlyStorageFactory::default().boxed()),
        ..Default::default()
    };
    let added = session.add_torrent(AddTorrent::from_bytes(case.torrent.clone()), Some(options));
    let handle = added.await.unwrap().into_handle().unwrap();
    handle.live_wait_initializing(Duration::from_secs(20)).await.unwrap();
    session.stop().await;
    assert!(case.saved("bitv").exists() && !case.saved("hashed").exists());
}

/// Issue #172: 92 pieces taken on trust, with the switch "Check only a few pieces of each torrent" on:
/// eight of them are its sample. 0 to 29 lie in a.bin, 30 in a and b, 31 to 60 in b, 61 to 91 in c.
async fn sampled() -> (Case, Run) {
    let files = [("a.bin", 61 * PIECE / 2), ("b.bin", 61 * PIECE / 2), ("c.bin", 31 * PIECE)];
    let case = Case::of(TorrentFormat::V1, &files, 92).await;
    case.as_before().await;
    let run = case.run().await;
    run.session.set_trust_after_sample(true);
    (case, run)
}

fn list(pieces: std::ops::Range<u32>) -> Vec<u32> {
    pieces.collect()
}

/// Enough right pieces of the torrent, and one of each file, and the rest goes unread. It counts as
/// hashed for nobody: not in this run, not in the next, and not once the switch is off.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn after_a_sample_the_other_pieces_go_unread() {
    let (case, run) = sampled().await;
    assert_eq!(run.upload(0..30), Ok(list(0..8)));
    assert_eq!(run.handle.unverified_pieces(), 92 - 8, "sent is not hashed");
    assert_eq!(run.upload(30..61), Ok(vec![30]), "nothing of b was hashed before it");
    assert_eq!(run.upload([91, 61, 70]), Ok(vec![91]));
    assert_eq!(run.handle.unverified_pieces(), 92 - 10);
    // A pause asks again, and a look at the files is the answer.
    run.session.pause(&run.handle).await.unwrap();
    assert_eq!(run.handle.unverified_pieces(), 92);
    run.stop().await;

    // The sample is remembered, and nothing else is.
    let run = case.run().await;
    run.session.set_trust_after_sample(true);
    assert_eq!(run.upload([0, 9, 45, 80]), Ok(vec![]));
    run.session.set_trust_after_sample(false);
    assert_eq!(run.handle.unverified_pieces(), 92);
    assert_eq!(run.upload([0, 9, 45, 80, 91]), Ok(vec![9, 45, 80]), "as without the switch");
    run.stop().await;

    // Off, as it is unless somebody turns it on: each piece is read once.
    let case = Case::of(TorrentFormat::V1, &[("a.bin", 20 * PIECE)], 20).await;
    case.as_before().await;
    let run = case.run().await;
    assert_eq!(run.upload(0..20), Ok(list(0..20)));
    run.stop().await;
}

/// One damaged piece, among the first or later, and none goes unread any more, however many are right.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_piece_ends_the_trust_in_a_sample() {
    let (case, run) = sampled().await;
    case.damage_unseen("a.bin", 4 * PIECE + 5);
    assert_eq!(run.upload(0..8), Err(4));
    assert_eq!(run.handle.take_upload_check_failures()[0].piece, 4);
    assert_eq!(run.upload(5..30), Ok(list(5..30)));
    run.stop().await;

    let (case, run) = sampled().await;
    // In the piece 45, the first one anybody wants of b.
    case.damage_unseen("b.bin", 15 * PIECE);
    assert_eq!(run.upload(0..12), Ok(list(0..8)));
    assert_eq!(run.upload([45]), Err(45));
    assert!(!case.saved("hashed").exists());
    assert_eq!(run.upload(0..20), Ok(list(0..20)), "those that went unread too");
    run.stop().await;
}

/// A file changed after its sample is hashed again before anything of it goes, also what went unread
/// before. The other files keep their trust.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_changed_after_its_sample_is_hashed_again() {
    for longer in [false, true] {
        let (case, run) = sampled().await;
        assert_eq!(run.upload(31..45), Ok(list(31..39)));
        assert_eq!(run.upload(0..4), Ok(vec![0]));
        if longer {
            let time = std::fs::metadata(case.file("a.bin")).unwrap().modified().unwrap();
            let bytes = [std::fs::read(case.file("a.bin")).unwrap(), vec![7]].concat();
            std::fs::write(case.file("a.bin"), bytes).unwrap();
            case.set_time("a.bin", time);
        } else {
            case.set_time("a.bin", SystemTime::now() - 2 * HOUR);
        }
        assert_eq!(run.upload([10]), Ok(vec![10]), "longer: {longer}");
        assert_eq!(run.upload([2, 0, 11]), Ok(vec![]), "a new sample of the file as it is");
        assert_eq!(run.upload([40, 31]), Ok(vec![]), "b is as it was");
        // Written to a moment ago: it cannot be told again, and every piece of it is read.
        case.set_time("a.bin", SystemTime::now());
        assert_eq!(run.upload([12, 2, 13]), Ok(vec![12, 2, 13]), "longer: {longer}");
        // Damaged as well, where nothing was looked at yet.
        case.damage("b.bin", 25 * PIECE);
        assert_eq!(run.upload([55]), Err(55), "longer: {longer}");
        run.stop().await;
    }
}
