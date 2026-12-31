//! Issue #178: all files of a download that is in the list are left out, whatever it does at that moment
//! (`Shared::leave_all_out`), and some are chosen again.

use super::{
    drop_files::tests::{PACK, World, tree},
    *,
};
use crate::{
    disk::{SLOW_DRIVES, SlowDrive},
    share::ShareAction,
};

fn row(w: &World) -> TorrentRow {
    w.sh().publish();
    w.engine().snapshot().torrents.iter().find(|r| r.info_hash == w.hash).cloned().unwrap()
}

async fn choose(w: &World, files: &[&str]) {
    let files = files.iter().map(|f| w.index(f)).collect();
    w.engine().set_only_files(&w.hash, files).await.unwrap();
}

fn have(w: &World) -> Vec<u64> {
    w.engine().files(&w.hash).unwrap().iter().map(|f| f.have_bytes).collect()
}

/// It stands, out of its session, and looks of each second change nothing.
async fn stands(w: &World) {
    for _ in 0..3 {
        w.tick().await;
        let r = row(w);
        assert_eq!((r.state.clone(), r.pause_reason), (SeedState::Paused, Some(PauseReason::Manual)), "{:?}", r.error);
        assert!(r.no_files && !r.finished && r.finished_unix.is_none() && !r.forced && r.error.is_none());
        assert_eq!((r.selected_bytes, r.progress_bytes), (0, 0));
        assert!(torrent_handle(w.sh().session(Kind::Intake).as_ref(), &w.hash).is_none());
        assert!(w.sh().pending_moves.lock().is_empty());
        w.sh().start_share_removals();
    }
}

fn told(w: &World) -> Vec<String> {
    w.engine().events().iter().map(|e| e.text.clone()).collect()
}

/// A finished one, with a folder for finished downloads and a limit that removes with the files.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_finished_one_is_not_moved_removed_or_told_of_again() {
    let mut w = World::new(PACK).await;
    assert_eq!(row(&w).state, SeedState::Seeding);
    let (was, disk) = (w.seed(), tree(&w.root().join("dl")));
    w.sh().store.lock().settings.move_completed_to = Some(w.root().join("done"));
    let events = told(&w);

    choose(&w, &[]).await;
    {
        let sh = w.sh().clone();
        let _guard = sh.op_lock.lock().await;
        let mut store = sh.store.lock();
        let seed = store.find_mut(&w.hash).unwrap();
        seed.uploaded_total = 10_000_000;
        seed.seeding_secs = 1_000_000;
        seed.ratio_limit = Some(1.0);
        seed.seed_time_limit_mins = Some(1);
        seed.share.action = Some(ShareAction::RemoveWithFiles);
        (seed.share.ratio_global, seed.share.seed_time_global) = (false, false);
        let settings = store.settings.clone();
        let mut runs = store.find(&w.hash).unwrap().clone();
        (runs.finished_unix, runs.pause_reason) = (Some(1), None);
        assert!(crate::share::due_removal(&runs, 5000, &settings).is_some(), "with files it would go");
    }
    stands(&w).await;
    assert_eq!(have(&w), [5000, 40000, 9000], "what is here is known");
    w.sh().save().await.unwrap();
    // The next start finds it so.
    w.close().await;
    w.open().await;
    stands(&w).await;
    assert_eq!(have(&w), [5000, 40000, 9000]);
    assert_eq!(tree(&w.root().join("dl")), disk);

    assert_eq!(w.seed().share.action, Some(ShareAction::RemoveWithFiles));

    // Past its limits by now: a choice of files does not take it off the list.
    choose(&w, &["a.bin"]).await;
    w.settle().await;
    let r = row(&w);
    assert_eq!((r.state, r.pause_reason, r.finished), (SeedState::Paused, Some(PauseReason::Manual), true));
    assert_eq!(r.finished_unix, was.finished_unix);
    choose(&w, &[]).await;
    {
        let mut store = w.sh().store.lock();
        let seed = store.find_mut(&w.hash).unwrap();
        (seed.ratio_limit, seed.seed_time_limit_mins, seed.share.action) = (None, None, None);
    }
    // All of it: whole at once, nothing to say of it.
    choose(&w, &["a.bin", "b.bin", "c.bin"]).await;
    assert_eq!(w.have().await, [true; 4]);
    assert_eq!(tree(&w.root().join("dl")), disk);
    let news = told(&w);
    assert!(!news.iter().any(|e| e.contains("Download complete")), "{news:?}");
    // One look at the pieces, as after any start; what this run looked at is not read again.
    let looks = |events: &[String]| events.iter().filter(|e| *e == "File check complete").count();
    assert_eq!(looks(&news), looks(&events) + 1, "{news:?}");
    assert!(w.sh().pending_moves.lock().iter().all(|p| !p.done_event));
}

/// What it did before the files were left out it does with them again; paused by name meanwhile, it does not.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn it_comes_back_as_it_was() {
    let w = World::new(PACK).await;
    let finished = w.seed().finished_unix;
    w.engine().set_forced(&w.hash, true).await.unwrap();
    choose(&w, &[]).await;
    stands(&w).await;
    choose(&w, &["a.bin", "b.bin"]).await;
    w.settle().await;
    let r = row(&w);
    assert_eq!((r.state, r.forced, r.finished_unix), (SeedState::Seeding, true, finished));

    // Stopped at its limit.
    w.sh().store.lock().find_mut(&w.hash).unwrap().set_pause_reason(Some(PauseReason::Ratio));
    w.tick().await;
    choose(&w, &[]).await;
    stands(&w).await;
    choose(&w, &["a.bin"]).await;
    assert_eq!(w.seed().pause_reason, Some(PauseReason::Ratio));
    // With one it did not have then, it is a download again and runs.
    choose(&w, &[]).await;
    choose(&w, &["a.bin", "c.bin"]).await;
    assert_eq!((w.seed().pause_reason, w.seed().finished_unix), (None, None));
    w.settle().await;
    assert!(row(&w).finished, "it was all there");

    choose(&w, &[]).await;
    w.engine().pause_one(&w.hash, true).await.unwrap();
    stands(&w).await;
    choose(&w, &["a.bin"]).await;
    w.settle().await;
    assert_eq!((row(&w).state, row(&w).finished), (SeedState::Paused, true));
}

/// Only a part is here, and the check of it is not repeated.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_part_of_it_is_kept() {
    let mut w = World::listed(PACK, Default::default()).await;
    std::fs::create_dir_all(w.home()).unwrap();
    std::fs::write(w.home().join("b.bin"), w.data("b.bin")).unwrap();
    w.open().await;
    let had = w.have().await;
    assert!(had.contains(&true) && had.contains(&false), "{had:?}");
    let (events, of_files) = (told(&w), have(&w));
    w.engine().pause_one(&w.hash, true).await.unwrap();
    w.settle().await;
    choose(&w, &[]).await;
    stands(&w).await;
    assert_eq!(have(&w), of_files);
    choose(&w, &["a.bin", "b.bin", "c.bin"]).await;
    assert_eq!(w.have().await, had);
    assert_eq!(row(&w).state, SeedState::Paused, "paused as it was");
    assert_eq!(told(&w), events);
}

/// While it is checked, while it waits for that, and while room is taken for it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_goes_on_with_it_ends() {
    let mut w = World::listed(PACK, Default::default()).await;
    w.put_all();
    w.open().await;
    // In its session, its check not begun.
    choose(&w, &[]).await;
    stands(&w).await;
    choose(&w, &["a.bin", "b.bin", "c.bin"]).await;
    assert_eq!(w.have().await, [true; 4], "all of it was read then");
    let sh = w.sh().clone();
    sh.recheck(&w.hash).await.unwrap();
    w.tick().await;
    choose(&w, &[]).await;
    stands(&w).await;
    choose(&w, &["b.bin"]).await;
    w.settle().await;
    assert!(row(&w).finished);

    let big = [("a.bin", 300_000), ("b.bin", 300_000)];
    let mut w = World::listed(&big, Default::default()).await;
    w.engine().set_disk_options(true, None, false, false).await.unwrap();
    SLOW_DRIVES.lock().push(SlowDrive {
        under: w.root().to_owned(),
        portion: 20_000,
        takes: Duration::from_millis(150),
    });
    w.open().await;
    let lengths = |w: &World| big.map(|(n, _)| std::fs::metadata(w.home().join(n)).map_or(0, |m| m.len()));
    for _ in 0..600 {
        w.tick().await;
        if matches!(row(&w).state, SeedState::Reserving { .. }) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(matches!(row(&w).state, SeedState::Reserving { .. }));
    choose(&w, &[]).await;
    stands(&w).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let there = lengths(&w);
    assert!(there[0] > 0 && there[1] < 300_000, "{there:?}");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(lengths(&w), there, "nothing goes on behind it");
    SLOW_DRIVES.lock().retain(|d| d.under != w.root());
    choose(&w, &["a.bin", "b.bin"]).await;
    w.settle().await;
    assert_eq!((row(&w).state, lengths(&w)), (SeedState::Downloading, [300_000; 2]));
}

/// Its files lie there: they can be moved and removed with it, as any others.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn its_files_are_moved_and_removed_with_it() {
    let w = World::new(PACK).await;
    choose(&w, &[]).await;
    w.engine().move_storage(&w.hash, w.root().join("there")).await.unwrap();
    stands(&w).await;
    assert_eq!(tree(&w.root().join("there")), ["Pack/", "Pack/a.bin", "Pack/b.bin", "Pack/c.bin"]);
    choose(&w, &["a.bin", "b.bin", "c.bin"]).await;
    assert_eq!(w.have().await, [true; 4]);
    choose(&w, &[]).await;
    w.sh().store.lock().settings.adding.remove_mode = crate::adding::RemoveMode::Delete;
    w.engine().remove(&w.hash, true).await.unwrap();
    assert!(!w.root().join("there/Pack").exists());
}

/// A torrent of the person's own files gives all of them, as ever.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn air_keeps_its_rule() {
    let w = World::listed(PACK, Default::default()).await;
    w.sh().store.lock().find_mut(&w.hash).unwrap().kind = Kind::Air;
    assert!(w.engine().set_only_files(&w.hash, Vec::new()).await.is_err());
    assert!(w.engine().set_file_priority(&w.hash, vec![0, 1, 2], FilePriority::Skip).await.is_err());
    assert_eq!(w.seed().only_files, None);
}

/// Left out before its session looked at it after a start: what is here is known by its saved pieces.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_is_here_is_known_before_it_is_opened() {
    let mut w = World::listed(PACK, Default::default()).await;
    std::fs::create_dir_all(w.home()).unwrap();
    std::fs::write(w.home().join("b.bin"), w.data("b.bin")).unwrap();
    w.open().await;
    w.settle().await;
    let had = have(&w);
    assert!(had[1] > 0);
    w.close().await;
    w.engine_again();
    choose(&w, &[]).await;
    assert_eq!(have(&w), had);
    w.close().await;
}
