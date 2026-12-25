//! What counts as hashed, on real files of a temporary folder and with no session. What a torrent
//! makes of it: `crate::tests::hashed`.
#![allow(clippy::cast_possible_truncation)]

use std::fs::{File, OpenOptions};

use tempfile::TempDir;

use super::*;
use crate::storage::OnDisk;

const PIECE: usize = 16384;
const HOUR: Duration = Duration::from_secs(3600);

/// a.bin and b.bin, two pieces and a half each: 0 and 1 lie in a, 2 in both, 3 and 4 in b.
struct Files {
    dir: TempDir,
    /// How long the drive takes to tell of a file, and how often it was asked.
    slow: Mutex<Duration>,
    looks: AtomicU32,
    /// Another folder than the one of the start.
    place: Mutex<u64>,
}

impl Files {
    fn new() -> Self {
        let files = Self {
            dir: tempfile::tempdir().unwrap(),
            slow: Mutex::default(),
            looks: AtomicU32::new(0),
            place: Mutex::new(1),
        };
        for (name, byte) in [("a.bin", 1), ("b.bin", 2)] {
            std::fs::write(files.dir.path().join(name), vec![byte; 5 * PIECE / 2]).unwrap();
            files.set_time(name, SystemTime::now() - HOUR);
        }
        files
    }

    fn open(&self, name: &str) -> File {
        OpenOptions::new().read(true).write(true).open(self.dir.path().join(name)).unwrap()
    }

    fn set_time(&self, name: &str, time: SystemTime) {
        self.open(name).set_modified(time).unwrap();
    }

    /// Another program writes a byte.
    fn write(&self, name: &str) {
        crate::storage::filesystem::OurFileExt::pwrite_all(&self.open(name), 7, &[9]).unwrap();
    }
}

const NAMES: [&str; 2] = ["a.bin", "b.bin"];

impl TorrentStorage for Files {
    fn file_stamp(&self, id: usize) -> Option<FileStamp> {
        self.looks.fetch_add(1, Ordering::Relaxed);
        std::thread::sleep(*self.slow.lock());
        FileStamp::of(&File::open(self.dir.path().join(NAMES[id])).ok()?)
    }
    fn look_on_disk(&self, id: usize) -> anyhow::Result<Option<OnDisk>> {
        Ok(self.file_stamp(id).map(|stamp| OnDisk { length: stamp.len, stamp: Some(stamp) }))
    }
    fn file_place(&self, _: usize) -> u64 {
        *self.place.lock()
    }
    fn pwrite_all(&self, id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        crate::storage::filesystem::OurFileExt::pwrite_all(&self.open(NAMES[id]), offset, buf)
    }
    fn pread_exact(&self, _: usize, _: u64, _: &mut [u8]) -> anyhow::Result<()> {
        unreachable!("nothing here reads")
    }
    fn init(&mut self, _: &ManagedTorrentShared, _: &TorrentMetadata) -> anyhow::Result<()> {
        unreachable!()
    }
    fn remove_file(&self, _: usize, _: &Path) -> anyhow::Result<()> {
        unreachable!()
    }
    fn remove_directory_if_empty(&self, _: &Path) -> anyhow::Result<()> {
        unreachable!()
    }
    fn ensure_file_length(&self, _: usize, _: u64) -> anyhow::Result<()> {
        unreachable!()
    }
    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        unreachable!()
    }
}

struct Case {
    files: Files,
    meta: Arc<TorrentMetadata>,
    hashed: HashedPieces,
}

const HASH: Id20 = librqbit_core::hash_id::Id([7; 20]);

impl Case {
    async fn new() -> Self {
        let files = Files::new();
        let options = crate::CreateTorrentOptions {
            piece_length: Some(PIECE as u32),
            ..Default::default()
        };
        let spawner = crate::spawn_utils::BlockingSpawner::new(1);
        let made = crate::create_torrent(files.dir.path(), options, &spawner).await.unwrap();
        let meta = Arc::new(TorrentMetadata::of(made.as_bytes().unwrap()));
        let case = Self { files, meta, hashed: Default::default() };
        case.hashed.begin(&case.meta, None);
        case
    }

    fn piece(&self, piece: u32) -> ValidPieceIndex {
        self.meta.lengths().validate_piece_index(piece).unwrap()
    }

    /// A piece is hashed, and `meanwhile` happens.
    fn hash_while(&self, piece: u32, meanwhile: impl FnOnce()) {
        let before = self.hashed.before_read(&self.files, self.piece(piece));
        meanwhile();
        self.hashed.matched(&self.files, before);
    }

    fn hash_all(&self) {
        (0..5).for_each(|p| self.hash_while(p, || {}));
        assert_eq!(self.held(), [0, 1, 2, 3, 4]);
    }

    fn held(&self) -> Vec<u32> {
        (0..5).filter(|p| self.hashed.holds(&self.files, self.piece(*p))).collect()
    }

    fn saved(&self) -> Vec<u8> {
        self.hashed.pieces.lock().is_dirty = true;
        self.hashed.to_save(HASH).unwrap().1.unwrap()
    }

    /// The next run of the program, with what the last one saved.
    fn restarted(self, saved: &[u8]) -> (Self, bool) {
        let next = Self { hashed: Default::default(), ..self };
        next.hashed.begin(&next.meta, None);
        let is_taken = next.hashed.load(&next.files, HASH, saved);
        (next, is_taken)
    }

    /// We write into the file, as a download does.
    fn own_write(&self, file: usize) {
        let writes = OwnWrites { hashed: &self.hashed, files: &self.files };
        writes.pwrite_all(file, 100, &[file as u8 + 1]).unwrap();
        // The clock of a drive moves on in steps.
        std::thread::sleep(Duration::from_millis(30));
    }
}

/// Every piece of a file that is not the one that was hashed waits for a new hash, the piece it
/// shares with its neighbour too, whenever that is found out; the pieces of the other file stay.
#[tokio::test]
async fn a_piece_counts_only_while_each_of_its_files_is_as_it_was() {
    type Change = fn(&Files);
    let changes: [(&str, Change, &[u32]); 7] = [
        ("nothing", |_| {}, &[0, 1, 2, 3, 4]),
        ("a written", |f| f.write("a.bin"), &[3, 4]),
        ("b written", |f| f.write("b.bin"), &[0, 1]),
        ("only the time", |f| f.set_time("a.bin", SystemTime::now() - HOUR * 2), &[3, 4]),
        (
            "only the length",
            |f| {
                let time = f.open("a.bin").metadata().unwrap().modified().unwrap();
                f.open("a.bin").set_len(5 * PIECE as u64).unwrap();
                f.set_time("a.bin", time);
            },
            &[3, 4],
        ),
        ("another folder", |f| *f.place.lock() = 2, &[]),
        ("longer", |f| f.open("a.bin").set_len(5 * PIECE as u64).unwrap(), &[3, 4]),
    ];
    for (what, change, held) in changes {
        // In the same run.
        let case = Case::new().await;
        case.hash_all();
        change(&case.files);
        assert_eq!(case.held(), held, "{what}");
        // And what was as it is now does not come back.
        assert_eq!(case.held(), held, "{what}");

        // Between two runs.
        let case = Case::new().await;
        case.hash_all();
        let saved = case.saved();
        change(&case.files);
        let (case, is_taken) = case.restarted(&saved);
        assert!(is_taken, "{what}");
        assert_eq!(case.held(), held, "{what}, after a restart");
    }

    // A start with the files in another place, where nobody asked for a piece, and they are back.
    let case = Case::new().await;
    case.hash_all();
    let saved = case.saved();
    *case.files.place.lock() = 2;
    let (case, _) = case.restarted(&saved);
    *case.files.place.lock() = 1;
    assert!(case.held().is_empty(), "copied there and back: the time tells nothing");
    assert!(case.hashed.is_dirty(), "and the saved file goes");
    assert!(matches!(case.hashed.to_save(HASH), Some((_, None))));
}

/// A file that is gone, or cannot be asked, is not one that was hashed; nothing is lost when it is
/// there again as it was.
#[tokio::test]
async fn a_file_that_is_away_holds_nothing() {
    let case = Case::new().await;
    case.hash_all();
    let (path, away) = (case.files.dir.path().join("a.bin"), case.files.dir.path().join("away"));
    std::fs::rename(&path, &away).unwrap();
    assert_eq!(case.held(), [3, 4]);
    std::fs::rename(&away, &path).unwrap();
    assert_eq!(case.held(), [0, 1, 2, 3, 4]);
}

/// A file written to while its piece is read: whichever bytes the hash got, it is not noted. Nor is
/// one whose time says that somebody may be writing to it now.
#[tokio::test]
async fn a_hash_is_not_noted_when_the_file_may_have_changed_under_it() {
    let case = Case::new().await;
    case.hash_while(0, || case.files.write("a.bin"));
    case.hash_while(2, || case.files.write("b.bin"));
    assert!((0..5).all(|p| !case.hashed.may_hold(case.piece(p))), "not even until the next look");
    assert!(case.held().is_empty());

    // Written to a moment ago: with a coarse clock one more write now has the same time.
    case.hash_while(1, || {});
    case.hash_while(3, || {});
    assert!(case.held().is_empty());
    std::thread::sleep(SETTLES + Duration::from_millis(100));
    case.hash_while(1, || {});
    assert_eq!(case.held(), [1], "nobody has written to it for as long as a clock may stand");

    // A clock that was wrong: the time is not here yet, and says nothing of now.
    case.files.set_time("b.bin", SystemTime::now() + HOUR);
    case.hash_while(3, || {});
    assert_eq!(case.held(), [1]);

    // Something wrong with the files, while a piece is read.
    case.hash_while(0, || assert!(case.hashed.distrust()));
    assert!(case.held().is_empty());
}

/// A download: its own writes leave the pieces hashed before them as they are, those of another
/// program do not, also when we write after it.
#[tokio::test]
async fn writes_of_ours_are_told_from_those_of_others() {
    let case = Case::new().await;
    case.own_write(0);
    case.hash_while(0, || {});
    case.own_write(0);
    case.hash_while(1, || case.own_write(0));
    case.own_write(1);
    case.hash_while(2, || {});
    assert_eq!(case.held(), [0, 1, 2]);
    let (case, _) = {
        let saved = case.saved();
        case.restarted(&saved)
    };
    assert_eq!(case.held(), [0, 1, 2]);

    // Going on after a restart: what was hashed before it stays too.
    case.own_write(0);
    assert_eq!(case.held(), [0, 1, 2]);

    case.files.write("a.bin");
    case.own_write(0);
    assert!(case.held().is_empty(), "the write of another program was hidden by ours");
    case.hash_while(0, || {
        case.files.write("a.bin");
        case.own_write(0);
    });
    assert!(case.held().is_empty());

    // A piece that is written again.
    case.hash_while(1, || {});
    assert_eq!(case.held(), [1]);
    case.hashed.forget_piece(&case.files, case.piece(1));
    assert!(case.held().is_empty());

    // Two writes at once: until both are over nobody knows whose the time is.
    case.hash_while(1, || {});
    let first = case.hashed.own_write(&case.files, 0);
    drop(case.hashed.own_write(&case.files, 0));
    assert!(case.held().is_empty() && case.hashed.may_hold(case.piece(1)));
    drop(first);
    assert_eq!(case.held(), [1]);
}

/// On a network drive a download does not wait for a look before and after each block. What was hashed
/// of the file does not count any more then, as after a write of another program.
#[tokio::test]
async fn a_drive_that_is_slow_to_tell_is_not_asked_at_each_write() {
    let case = Case::new().await;
    case.hash_all();
    *case.files.slow.lock() = Duration::from_millis(1);
    let writes = OwnWrites { hashed: &case.hashed, files: &case.files };
    let write = |times: u32| {
        let before = case.files.looks.load(Ordering::Relaxed);
        (0..times).for_each(|_| writes.pwrite_all(0, 100, &[1]).unwrap());
        case.files.looks.load(Ordering::Relaxed) - before
    };
    assert_eq!(write(20), 40);
    assert_eq!(write(200), SLOW_LOOKS - 40);
    assert_eq!(write(200), 0);
    assert_eq!(case.held(), [3, 4], "the other file is as it was");
    case.hash_while(0, || {});
    assert_eq!(case.held(), [3, 4], "written to a moment ago");
    std::thread::sleep(SETTLES + Duration::from_millis(100));
    case.hash_while(0, || {});
    assert_eq!(case.held(), [0, 3, 4]);
    write(1);
    assert_eq!(case.held(), [3, 4]);
}

/// With a clock of whole seconds a write of another program right after ours has our time: what comes
/// on such a drive is not noted.
#[tokio::test]
async fn a_download_on_a_drive_with_a_coarse_clock_is_not_noted() {
    let case = Case::new().await;
    let write = case.hashed.own_write(&case.files, 0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
    case.files.set_time("a.bin", UNIX_EPOCH + Duration::from_secs(now));
    drop(write);
    case.hash_while(0, || {});
    assert!(case.held().is_empty());
}

#[tokio::test]
async fn a_full_check_notes_the_files_that_did_not_change_under_it() {
    let have = |case: &Case| {
        let mut have = crate::chunk_tracker::no_pieces(case.meta.lengths());
        have[..5].fill(true);
        have.set(1, false);
        have
    };
    let check = |case: &Case, meanwhile: &dyn Fn(&Files)| {
        let stamps: Vec<_> = (0..2).map(|f| case.files.file_stamp(f)).collect();
        let before = Mark::before_all_read(&case.files, &stamps);
        meanwhile(&case.files);
        case.hashed.all_read(&case.files, &have(case), &before);
        case.held()
    };
    let case = Case::new().await;
    assert_eq!(check(&case, &|_| {}), [0, 2, 3, 4]);
    assert_eq!(check(&case, &|f| f.write("b.bin")), [0]);
    // b.bin was written to just now: it may be going on.
    assert_eq!(check(&case, &|_| {}), [0]);
    // A storage that knows no times.
    case.hashed.all_read(&case.files, &have(&case), &[None, None]);
    assert!(case.held().is_empty());
}

/// Whatever is wrong with the saved file: nothing counts as hashed, and nothing breaks.
#[tokio::test]
async fn a_saved_file_that_is_not_right_says_nothing() {
    let case = Case::new().await;
    case.hash_all();
    let good = case.saved();
    assert_eq!(good.len(), 8 + 20 + 8 + 2 * PER_FILE + 1 + SUM);
    let changed = |at: usize| {
        let mut bytes = good.clone();
        bytes[at] ^= 1;
        bytes
    };
    let of_another = {
        let marks = [None; 2];
        write(Id20::new([8; 20]), &marks, 5, &case.hashed.pieces.lock().hashed)
    };
    let of_more_files = write(HASH, &[None; 3], 5, &case.hashed.pieces.lock().hashed);
    let mut bad = vec![
        Vec::new(),
        vec![0; good.len()],
        good[..good.len() - 1].to_vec(),
        good[..SUM].to_vec(),
        good[..HEADER.len()].to_vec(),
        [good.clone(), vec![0]].concat(),
        of_another,
        of_more_files,
    ];
    // The version, the hash, the counts, a length, a time, a place, the pieces, the sum.
    bad.extend([6, 10, 28, 32, 40, 48, 56, good.len() - SUM - 1, good.len() - 1].map(changed));
    let mut case = case;
    for bytes in bad {
        let (next, is_taken) = case.restarted(&bytes);
        assert!(!is_taken && next.held().is_empty(), "{bytes:?}");
        case = next;
    }
    let (case, is_taken) = case.restarted(&good);
    assert!(is_taken);
    assert_eq!(case.held(), [0, 1, 2, 3, 4]);
    // Bits past the last piece, and a piece of a file nothing is known of.
    let marks = [case.hashed.file(0).unwrap().mark, None];
    let odd = write(HASH, &marks, 5, &BF::from_boxed_slice([0xff].into()));
    let (case, is_taken) = case.restarted(&odd);
    assert!(is_taken);
    assert_eq!(case.held(), [0, 1]);
    assert_eq!(case.hashed.pieces.lock().hashed.count_ones(), 2);
}

/// What was noted before a time that cannot be told from 1970 on, and the place of a file.
#[test]
fn marks_and_places() {
    for time in [UNIX_EPOCH, UNIX_EPOCH - Duration::from_nanos(700), UNIX_EPOCH + Duration::from_secs(9)] {
        let stamp = FileStamp { len: 5, modified: Some(time) };
        assert!(Mark::new(stamp, 1).unwrap().is_from(stamp));
    }
    let none = FileStamp { len: 5, modified: None };
    assert_eq!(Mark::new(none, 1), None);
    let far = UNIX_EPOCH + Duration::from_secs(u64::from(u32::MAX) * 100);
    assert_eq!(Mark::new(FileStamp { len: 5, modified: Some(far) }, 1), None);

    let place = |folder: &str, name: &str| {
        crate::storage::place_number(Path::new(folder), Path::new(name))
    };
    // Saved on people's disks: it must stay this number.
    assert_eq!(place("a", "b"), 0xe5d2_9919_0426_66b2);
    assert_ne!(place("ab", "c"), place("a", "bc"));
    assert_ne!(place("D:/x", "a.bin"), place("E:/x", "a.bin"));
}
