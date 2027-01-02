//! Issue #201: the last chosen files are deleted and the download stays in the list with none chosen, and files of
//! such a one are deleted.

use super::*;

/// Pieces: 0 a b | 1 b | 2 b c | 3 c d | 4 d | 5 d e | 6 e.
const FIVE: &[(&str, usize)] = &[("a", 5000), ("b", 40000), ("c", 9000), ("d", 40000), ("e", 9000)];

const NOT_OURS: &str = "may be a file of yours";

/// Piece 0 has 11384 bytes of b.
const HEAD_OF_B: usize = PIECE - 5000;

impl World {
    /// The whole torrent is in the list, and only these files were ever chosen.
    pub(super) async fn with_only(rels: &[&str]) -> Self {
        let w = Self::listed(PACK, Make::default()).await;
        let files = rels.iter().map(|rel| w.index(rel)).collect();
        w.sh().edit_seed(&w.hash, |s| {
            s.only_files = Some(files);
            Ok(())
        })
        .await
        .unwrap();
        fs::create_dir_all(w.home()).unwrap();
        w
    }

    pub(super) fn put(&self, rel: &str, data: &[u8]) -> PathBuf {
        let path = self.home().join(rel);
        fs::write(&path, data).unwrap();
        path
    }

    pub(super) async fn tick_files(&self, rels: &[&str]) {
        let files = rels.iter().map(|rel| self.index(rel)).collect();
        self.engine().set_only_files(&self.hash, files).await.unwrap();
    }

    pub(super) fn here(&self) -> Vec<u64> {
        self.engine().files(&self.hash).unwrap().iter().map(|f| f.have_bytes).collect()
    }

    /// It stands in the list with no file chosen, out of its session, and nothing is wrong with it.
    pub(super) async fn stands_empty(&self) {
        self.tick().await;
        self.sh().publish();
        let row = self.engine().snapshot().torrents.iter().find(|r| r.info_hash == self.hash).cloned().unwrap();
        assert!(row.no_files && !row.finished && row.finished_unix.is_none(), "{row:?}");
        assert_eq!((row.state.clone(), row.pause_reason), (SeedState::Paused, Some(PauseReason::Manual)));
        assert!(row.error.is_none(), "{:?}", row.error);
        assert!(torrent_handle(self.session.as_ref(), &self.hash).is_none());
        self.no_record();
    }

    /// Every file is as it was before.
    pub(super) fn whole(&self, rels: &[&str]) {
        for rel in rels {
            assert!(fs::read(self.home().join(rel)).unwrap() == self.data(rel), "{rel}");
        }
    }
}

/// All of it goes, with the folder made for it. The torrent keeps what it was told, a start changes nothing, and a file
/// ticked again downloads.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn all_files_go_and_the_torrent_stays() {
    let mut w = World::new(PACK).await;
    w.sh().edit_seed(&w.hash, |s| {
        s.category = Some("Films".into());
        Ok(())
    })
    .await
    .unwrap();
    let asked = w.engine().file_deletion(&w.hash, vec![0, 1, 2]).await.unwrap();
    assert!(asked.none_chosen && asked.kept_bytes == 0 && asked.freed_bytes > 0, "{asked:?}");
    let one = w.engine().file_deletion(&w.hash, vec![1]).await.unwrap();
    assert!(!one.none_chosen);
    let done = w.delete(&["a.bin", "b.bin", "c.bin"]).await.unwrap();
    assert_eq!(done, DeletedFiles { deleted: 3, ..Default::default() });
    for again in [false, true] {
        if again {
            w.close().await;
            w.open().await;
        }
        w.stands_empty().await;
        assert_eq!(tree(&w.root().join("dl")), [""; 0], "again: {again}");
        assert_eq!((w.seed().category.as_deref(), w.here()), (Some("Films"), vec![0; 3]));
        assert!(w.engine().files(&w.hash).unwrap().iter().all(|f| f.deleted && !f.included));
    }
    let error = w.refused(&["b.bin"]).await;
    assert!(error.contains("deleted already"), "{error}");

    w.tick_files(&["b.bin"]).await;
    let stats = w.settle().await.stats();
    assert!(!stats.finished && matches!(stats.state, TorrentStatsState::Live), "{stats:?}");
    let seed = w.seed();
    assert!(!seed.paused && seed.finished_unix.is_none(), "it goes on as it did, and has nothing");
    assert_eq!(seed.deleted_files.keys().copied().collect::<Vec<_>>(), [0, 2]);
    assert_eq!(w.have().await, [false; 4]);
    w.close().await;
}

/// The chosen ones go and others on the disk stay: those stay to the last byte, nothing hidden is left, and chosen
/// again they are as finished as they were.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unticked_files_stay_when_the_last_chosen_go() {
    let mut w = World::new(FIVE).await;
    let finished = w.seed().finished_unix;
    w.tick_files(&["b", "c"]).await;
    w.settle().await;
    let done = w.delete(&["b", "c"]).await.unwrap();
    assert_eq!(done.deleted, 2);
    w.stands_empty().await;
    assert_eq!(tree(&w.home()), ["a", "d", "e"]);
    w.whole(&["a", "d", "e"]);
    let have = w.here();
    assert!(have[0] > 0 && have[1] == 0 && have[2] == 0 && have[3] > 0 && have[4] == 9000, "{have:?}");

    // Those can go now, one after another or together.
    let asked = w.engine().file_deletion(&w.hash, vec![w.index("d")]).await.unwrap();
    assert!(asked.none_chosen && asked.kept_bytes == 0);
    assert_eq!(w.delete(&["d"]).await.unwrap().deleted, 1);
    w.stands_empty().await;
    assert_eq!(tree(&w.home()), ["a", "e"]);
    w.tick_files(&["a", "e"]).await;
    assert!(w.settle().await.stats().finished, "what they shared is not downloaded for them");
    w.whole(&["a", "e"]);
    // Pieces 0 and 5 went with b and d.
    assert_eq!(w.have().await, [false, false, false, false, false, false, true]);
    assert_eq!(w.true_pieces(), [false, false, false, false, false, false, true]);
    assert!(finished.is_some());
    w.close().await;
}

/// With none chosen: one goes, the others come back as they were, finished when they were.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_goes_while_none_is_chosen() {
    let mut w = World::new(PACK).await;
    let finished = w.seed().finished_unix;
    w.tick_files(&[]).await;
    assert_eq!(w.delete(&["b.bin"]).await.unwrap().deleted, 1);
    w.stands_empty().await;
    assert_eq!(tree(&w.home()), ["a.bin", "c.bin"]);
    assert_eq!(w.here(), [5000, 0, 9000]);
    w.close().await;
    w.open().await;
    w.stands_empty().await;
    w.tick_files(&["a.bin", "c.bin"]).await;
    assert!(w.settle().await.stats().finished);
    assert_eq!(w.seed().finished_unix, finished);
    w.whole(&["a.bin", "c.bin"]);
    assert_eq!(w.have().await, [false, false, false, true]);
    // With b too it is a download again.
    w.tick_files(&["a.bin", "b.bin", "c.bin"]).await;
    assert!(!w.settle().await.stats().finished);
    w.whole(&["a.bin", "c.bin"]);
    w.close().await;
}

/// Issue #202, point 3: the saved map has bytes of files that are gone from the disk. They stop nobody.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unticked_files_that_are_gone_stop_nothing() {
    for none in [false, true] {
        let mut w = World::new(FIVE).await;
        w.tick_files(if none { &[] } else { &["a", "c", "e"] }).await;
        if !none {
            w.settle().await;
        }
        w.close().await;
        fs::remove_file(w.home().join("b")).unwrap();
        w.open().await;
        assert!(w.here()[1] > 0 || !none, "the list still counts it");
        let both = vec![w.index("b"), w.index("d")];
        let asked = loop {
            match w.engine().file_deletion(&w.hash, both.clone()).await {
                Err(e) if format!("{e:#}").contains("are being checked") => w.tick().await,
                said => break said.unwrap(),
            }
        };
        assert_eq!((asked.on_disk, &asked.not_there[..]), (1, &both[..1]), "none: {none}");
        let done = w.engine().delete_files_told(&w.hash, asked).await.unwrap();
        assert_eq!((done.deleted, done.were_gone, done.kept.len()), (1, 1, 0), "none: {none}");
        w.whole(&["a", "c", "e"]);
        assert!(!w.home().join("d").exists());
        if none {
            w.stands_empty().await;
        } else {
            assert!(w.settle().await.stats().finished);
        }
        w.close().await;
    }
}

/// The power goes at each step: before the files go nothing has happened, after it the next start finishes it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_power_cut_while_the_last_files_go() {
    let step = async |step: At, none: bool| {
        let mut w = World::new(PACK).await;
        if none {
            w.tick_files(&[]).await;
        }
        w.copy_at(step, |_| ());
        w.delete(&["a.bin", "b.bin", "c.bin"]).await.unwrap();
        w.power_cut().await;
        w.open().await;
        let gone = !matches!(step, At::SidesWritten | At::BeforeDelete);
        if gone {
            w.stands_empty().await;
            assert_eq!(tree(&w.root().join("dl")), [""; 0], "{step:?} {none}");
            assert_eq!(w.seed().deleted_files.len(), 3);
        } else {
            w.whole(&["a.bin", "b.bin", "c.bin"]);
            assert_eq!(tree(&w.home()), ["a.bin", "b.bin", "c.bin"], "{step:?} {none}");
            assert!(w.seed().deleted_files.is_empty() && w.seed().has_no_files() == none);
            w.tick_files(&["a.bin", "b.bin", "c.bin"]).await;
            assert!(w.settle().await.stats().finished, "{step:?} {none}");
            assert_eq!(w.have().await, [true; 4]);
        }
        w.no_record();
        w.close().await;
    };
    for none in [false, true] {
        let steps = [At::SidesWritten, At::BeforeDelete, At::AfterDelete, At::PiecesSaved, At::ListSaved];
        futures::future::join_all(steps.map(|at| step(at, none))).await;
    }
}

/// It goes between two files. The one that is there stays in the torrent, chosen and to the last byte.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_power_cut_between_the_last_files() {
    let mut w = World::new(PACK).await;
    w.copy_at(At::BeforeDelete, |dl| fs::remove_file(dl.join("Pack/b.bin")).unwrap());
    w.delete(&["a.bin", "b.bin", "c.bin"]).await.unwrap();
    w.power_cut().await;
    w.open().await;
    w.no_record();
    assert_eq!(w.seed().only_files, Some(vec![0, 2]));
    assert!(w.settle().await.stats().finished);
    w.whole(&["a.bin", "c.bin"]);
    assert_eq!(w.have().await, w.true_pieces());
    w.close().await;
}

/// One that cannot be deleted stays, is told of, and stays chosen: it is not lost out of sight.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_of_the_last_files_that_cannot_go_stays_chosen() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let mut w = World::new(PACK).await;
    let (path, held) = (w.home().join("c.bin"), Arc::new(Mutex::new(None)));
    let hold = held.clone();
    HOOKS.lock().push((
        w.hash.clone(),
        Arc::new(move |at| {
            if at == At::BeforeDelete {
                // Read and write are shared, deleting is not.
                *hold.lock() = Some(fs::OpenOptions::new().read(true).share_mode(3).open(&path).unwrap());
            }
        }),
    ));
    let done = w.delete(&["a.bin", "b.bin", "c.bin"]).await.unwrap();
    assert_eq!((done.deleted, done.kept.len()), (2, 1), "{done:?}");
    held.lock().take();
    HOOKS.lock().retain(|(hash, _)| *hash != w.hash);
    assert_eq!(w.seed().only_files, Some(vec![2]));
    assert!(w.settle().await.stats().finished);
    w.whole(&["c.bin"]);
    w.no_record();
    assert_eq!(w.delete(&["c.bin"]).await.unwrap().deleted, 1);
    w.stands_empty().await;
    w.close().await;
}

/// Cut off, and the drive is away at the next start: nothing else may touch it, and nothing opens one with no file
/// chosen. What is done with it next finishes that first, once the drive is back.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_deletion_of_one_without_files_waits_for_its_drive() {
    for none in [false, true] {
        let mut w = World::new(PACK).await;
        if none {
            w.tick_files(&[]).await;
        }
        w.copy_at(At::AfterDelete, |_| ());
        w.delete(&["a.bin", "b.bin", "c.bin"]).await.unwrap();
        w.power_cut().await;
        let path = record::path_of(&w.root().join("state"), &w.hash);
        let on = |drive: &str| {
            let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            let was = record["files"][0]["volume"].to_string();
            record["files"][0]["volume"] = serde_json::from_str(drive).unwrap();
            fs::write(&path, record.to_string()).unwrap();
            was
        };
        let drive = on("1");
        w.open().await;
        let error = w.engine().set_only_files(&w.hash, vec![1]).await.unwrap_err();
        assert!(format!("{error:#}").contains("is not finished"), "{error:#}");
        assert!(w.seed().deleted_files.is_empty());
        on(&drive);
        if none {
            w.tick_files(&["b.bin"]).await;
            assert_eq!(w.seed().only_files, Some(vec![1]));
        } else {
            // All it had went with that, so its session does not get it: "0 of 0" would be a finished one.
            w.engine().recheck(&w.hash).await.unwrap();
            w.stands_empty().await;
            w.tick_files(&["b.bin"]).await;
        }
        assert!(!w.settle().await.stats().finished, "none: {none}");
        assert_eq!(w.seed().deleted_files.len(), 2);
        w.no_record();
        w.close().await;
    }
}

/// With none chosen as with some: another torrent's file stays, one in another folder goes there, and out of the
/// Recycle Bin they are taken as they are.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn whose_and_where_the_files_are_counts_as_ever() {
    let mut w = World::new(PACK).await;
    w.close().await;
    w.engine_again();
    let apart = w.root().join("inc").join("Pack");
    fs::create_dir_all(&apart).unwrap();
    fs::rename(w.home().join("b.bin"), apart.join("b.bin")).unwrap();
    w.sh()
        .edit_seed(&w.hash, |s| {
            s.split = Some(crate::store::Split { folder: apart.clone(), files: [1].into() });
            Ok(())
        })
        .await
        .unwrap();
    w.open().await;
    w.settle().await;
    w.tick_files(&[]).await;

    // Another torrent with a file of that name there, in Air's list and in a download.
    let (torrent, _) = a_torrent(w.root(), "a", 5000).await;
    let of = crate::preflight::Metainfo::parse(&fs::read(&torrent).unwrap()).unwrap().info_hash;
    for kind in [Kind::Air, Kind::Intake] {
        let other = Seed {
            info_hash: of.clone(),
            name: "Original".into(),
            folder: w.home(),
            torrent_file: torrent.clone(),
            kind,
            ..Seed::default()
        };
        w.sh().store.lock().seeds.push(other);
        let error = w.refused(&["a.bin"]).await;
        assert!(error.contains("a.bin is a file of \"Original\" too"), "{error}");
        w.sh().store.lock().seeds.pop();
    }

    w.sh().store.lock().settings.adding.remove_mode = RemoveMode::RecycleBin;
    let bins = [(w.home(), w.root().join("bin")), (apart.clone(), w.root().join("bin2"))];
    for (at, bin) in &bins {
        adding::TEST_BINS.lock().push((at.clone(), Some(bin.clone())));
    }
    assert_eq!(w.delete(&["a.bin", "b.bin", "c.bin"]).await.unwrap().deleted, 3);
    adding::TEST_BINS.lock().retain(|(at, _)| bins.iter().all(|(b, _)| b != at));
    w.stands_empty().await;
    assert!(!w.home().exists() && !apart.exists(), "both folders were made for it");
    assert!(w.seed().split.is_none());

    w.put_all();
    w.tick_files(&["a.bin", "b.bin", "c.bin"]).await;
    assert_eq!(w.have().await, [true; 4]);
    w.whole(&["a.bin", "b.bin", "c.bin"]);
    w.close().await;
}

/// Files nobody has read yet (issue #32): what was saved of them says nothing once some are gone, and all are read
/// when they are chosen again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_was_not_read_is_read_later() {
    let mut w = World::new(PACK).await;
    w.tick_files(&[]).await;
    let id: Id20 = w.hash.parse().unwrap();
    let saved = record::pieces_path(&w.sh().data_dir, id);
    assert!(saved.exists());
    fs::rename(&saved, saved.with_extension("part")).unwrap();
    assert_eq!(w.delete(&["b.bin"]).await.unwrap().deleted, 1);
    assert!(!saved.exists() && !saved.with_extension("part").exists());
    w.stands_empty().await;
    w.tick_files(&["a.bin", "c.bin"]).await;
    assert_eq!(w.have().await, [false, false, false, true]);
    w.whole(&["a.bin", "c.bin"]);
    w.close().await;
}

/// Added with no file chosen into a folder with files of these names: they are not the torrent's.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_it_never_had_is_not_deleted() {
    let mut w = World::listed(PACK, Make::default()).await;
    w.put_all();
    w.sh().edit_seed(&w.hash, |s| {
        s.only_files = Some(Vec::new());
        s.set_pause_reason(None);
        Ok(())
    })
    .await
    .unwrap();
    w.open().await;
    let error = w.refused(&["a.bin", "b.bin"]).await;
    assert!(error.contains(NOT_OURS), "{error}");
    // One was chosen for a while: that one, and the pieces it has.
    w.tick_files(&["c.bin"]).await;
    w.engine().set_paused(&w.hash, false).await.unwrap();
    w.settle().await;
    w.tick_files(&[]).await;
    assert_eq!(w.delete(&["c.bin"]).await.unwrap().deleted, 1);
    w.whole(&["a.bin", "b.bin"]);
    w.close().await;
}

/// While it is moved nothing of it is deleted; one unfinished and running goes as a whole one does.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_unfinished_one_goes_too() {
    let mut w = World::listed(PACK, Make::default()).await;
    w.put_all();
    fs::remove_file(w.home().join("a.bin")).unwrap();
    w.open().await;
    w.settle().await;
    w.sh().moving.lock().insert(w.hash.clone(), w.home());
    let error = w.engine().delete_files(&w.hash, vec![0, 1, 2], false).await.unwrap_err();
    assert!(format!("{error:#}").contains("moved"), "{error:#}");
    w.sh().moving.lock().remove(&w.hash);
    w.whole(&["b.bin", "c.bin"]);
    let done = w.delete(&["a.bin", "b.bin", "c.bin"]).await.unwrap();
    // The one that was missing may have been begun again by then.
    assert_eq!((done.deleted + done.were_gone, done.kept.len()), (3, 0), "{done:?}");
    w.stands_empty().await;
    assert!(!w.home().exists());
    w.close().await;
}

/// Of b the torrent has the part it shares with a. Whether there is more in the file tells whose it is.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_that_only_begins_as_the_torrents_is_not_deleted() {
    for mine in [true, false] {
        let mut w = World::with_only(&["a.bin"]).await;
        w.put("a.bin", w.data("a.bin"));
        let mut data = w.data("b.bin")[..HEAD_OF_B].to_vec();
        data.extend(if mine { noise(99, 20000) } else { vec![0; 20000] });
        let path = w.put("b.bin", &data);
        w.open().await;
        assert_eq!(w.have().await, [true, false, false, false]);
        if mine {
            let error = w.refused(&["b.bin"]).await;
            assert!(error.contains(NOT_OURS), "a.bin is chosen: {error}");
        }
        w.tick_files(&[]).await;
        if mine {
            let error = w.refused(&["a.bin", "b.bin"]).await;
            assert!(error.contains(NOT_OURS), "{error}");
            assert!(fs::read(&path).unwrap() == data);
            assert_eq!(w.delete(&["a.bin"]).await.unwrap().deleted, 1);
        } else {
            assert_eq!(w.delete(&["a.bin", "b.bin"]).await.unwrap().deleted, 2);
        }
        assert_eq!(path.exists(), mine);
        w.close().await;
    }
}

/// The part b shares with a is in the folder for parts, and the file named b is somebody's.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_whose_part_is_kept_elsewhere_is_not_deleted() {
    let mut w = World::with_only(&["a.bin"]).await;
    w.put("a.bin", w.data("a.bin"));
    let path = w.put("b.bin", b"my own notes");
    let b = w.index("b.bin");
    let (ends, folder) = (w.layout.kept_ends(b), disk::parts_beside(&w.root().join("dl")));
    let part = disk::part_path(&folder, &w.hash, b);
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    let data = w.data("b.bin");
    fs::write(&part, [&data[..ends.head as usize], &data[data.len() - ends.tail as usize..]].concat()).unwrap();
    w.sh().edit_seed(&w.hash, |s| {
        s.parts = Some(crate::store::Parts { folder: folder.clone(), files: [(b, ends)].into(), ..Default::default() });
        Ok(())
    })
    .await
    .unwrap();
    w.open().await;
    assert!(w.have().await[0]);
    for none in [false, true] {
        if none {
            w.tick_files(&[]).await;
        }
        let error = w.refused(&["b.bin"]).await;
        assert!(error.contains(NOT_OURS), "none: {none}: {error}");
    }
    assert_eq!(fs::read(&path).unwrap(), b"my own notes");
    w.close().await;
}

/// It was chosen, but nobody has ever looked at the files: they were there before the torrent.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn files_of_one_that_was_never_checked_are_not_deleted() {
    let mut w = World::listed(PACK, Make::default()).await;
    fs::create_dir_all(w.home()).unwrap();
    let path = w.put("b.bin", b"my own notes");
    w.tick_files(&[]).await;
    let error = w.refused(&["b.bin"]).await;
    assert!(error.contains(NOT_OURS), "{error}");
    assert_eq!(fs::read(&path).unwrap(), b"my own notes");
    w.close().await;
}

/// A check of chosen files reads what its session has, and one with none chosen is in none: that is said at once, where
/// the check would wait for ever. With a file chosen again it is made.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_check_of_its_files_is_refused_and_does_not_wait() {
    let mut w = World::new(PACK).await;
    w.tick_files(&[]).await;
    let soon = Duration::from_secs(30);
    let asked = tokio::time::timeout(soon, w.engine().check_files(&w.hash, vec![1])).await.expect("it ends");
    assert!(format!("{:#}", asked.unwrap_err()).contains("No files are chosen"));
    assert!(w.engine().start_file_check(&w.hash, vec![1], false).await.is_err());
    assert!(w.engine().files(&w.hash).unwrap().iter().all(|f| f.check.is_none()), "nothing waits");
    w.tick_files(&["a.bin"]).await;
    w.settle().await;
    let asked = w.engine().check_files(&w.hash, vec![1]);
    let (asked, ()) = tokio::time::timeout(soon, async { tokio::join!(asked, w.tick()) }).await.expect("it ends");
    assert_eq!(asked.unwrap().good(), 1);
    w.close().await;
}

/// One call with the last chosen file and one that was never chosen: neither goes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_was_never_chosen_does_not_go_along() {
    let mut w = World::with_only(&["a.bin", "b.bin"]).await;
    w.put("a.bin", w.data("a.bin"));
    w.put("b.bin", w.data("b.bin"));
    let path = w.put("c.bin", b"my own notes");
    w.open().await;
    w.settle().await;
    let error = w.refused(&["a.bin", "b.bin", "c.bin"]).await;
    assert!(error.contains(NOT_OURS), "{error}");
    assert_eq!(fs::read(&path).unwrap(), b"my own notes");
    assert_eq!(w.delete(&["a.bin", "b.bin"]).await.unwrap().deleted, 2);
    assert_eq!(tree(&w.home()), ["c.bin"], "and the folder stays for it");
    w.close().await;
}

/// Ticked and checked, and not a byte of it is the torrent's: that is told by name, and it goes only with a yes to that.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_ticked_file_that_is_somebodys_is_told_of() {
    let mut w = World::listed(PACK, Make::default()).await;
    fs::create_dir_all(w.home()).unwrap();
    w.put("a.bin", w.data("a.bin"));
    w.put("c.bin", w.data("c.bin"));
    let path = w.put("b.bin", b"my own notes");
    w.open().await;
    w.settle().await;
    for none in [false, true] {
        if none {
            w.tick_files(&[]).await;
        }
        let asked = w.engine().file_deletion(&w.hash, vec![0, 1, 2]).await.unwrap();
        assert_eq!(asked.not_known, [0, 1], "a.bin has no piece without b: none: {none}");
        let error = w.refused(&["b.bin"]).await;
        assert!(error.contains(NOT_OURS), "{error}");
        let untold = FileDeletion { not_known: vec![0], ..asked.clone() };
        let error = w.engine().delete_files_told(&w.hash, untold).await.unwrap_err();
        assert!(format!("{error:#}").contains(NOT_OURS), "{error:#}");
        // The download gives it its length, as it is to write there.
        assert!(fs::read(&path).unwrap().starts_with(b"my own notes"));
    }
    let asked = w.engine().file_deletion(&w.hash, vec![0, 1, 2]).await.unwrap();
    assert_eq!(w.engine().delete_files_told(&w.hash, asked).await.unwrap().deleted, 3);
    w.stands_empty().await;
    w.close().await;
}

/// It was whole when it was left out, and somebody put another file there since.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_put_in_place_of_a_whole_one_is_told_of() {
    let mut w = World::new(PACK).await;
    w.tick_files(&[]).await;
    assert!(w.engine().file_deletion(&w.hash, vec![0, 1, 2]).await.unwrap().not_known.is_empty());
    let path = w.put("b.bin", b"my own notes");
    assert_eq!(w.engine().file_deletion(&w.hash, vec![0, 1, 2]).await.unwrap().not_known, [1]);
    let error = w.refused(&["b.bin"]).await;
    assert!(error.contains(NOT_OURS), "{error}");
    assert_eq!(fs::read(&path).unwrap(), b"my own notes");
    w.close().await;
}

/// Left out before a piece of its own was whole: the bytes that came are not known for sure, and nobody is stopped by them.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_came_of_an_unfinished_file_goes_with_a_yes() {
    let mut w = World::with_only(&["a.bin"]).await;
    w.put("a.bin", w.data("a.bin"));
    let path = w.put("b.bin", &w.data("b.bin")[..HEAD_OF_B + 8000]);
    w.open().await;
    w.settle().await;
    let asked = w.engine().file_deletion(&w.hash, vec![1]).await.unwrap();
    assert_eq!((asked.on_disk, &asked.not_known[..]), (1, &[1][..]));
    assert_eq!(w.engine().delete_files_told(&w.hash, asked).await.unwrap().deleted, 1);
    assert!(!path.exists());
    w.close().await;
}
