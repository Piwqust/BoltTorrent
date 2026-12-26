//! See `commits.rs`: a slow disk, one that refuses, and what is left of a command then.
use super::*;
use crate::{
    share::{LimitChoice, SeedLimits},
    store::{saves_fail_after, saves_work_again, stalled::Stalled},
};
use std::fs;

/// A download of one 4-byte file `<name>`, whose pieces nobody has.
async fn download(engine: &Engine, root: &Path, name: &str) -> anyhow::Result<String> {
    let mut bytes = format!(
        "d8:announce22:http://old.example/ann4:infod6:lengthi4e4:name{}:{name}12:piece lengthi16384e6:pieces20:",
        name.len(),
    )
    .into_bytes();
    bytes.extend([7; 20]);
    bytes.extend(b"ee");
    let torrent = root.join(format!("{name}.torrent"));
    fs::write(&torrent, bytes)?;
    let folder = root.join("in");
    fs::create_dir_all(&folder)?;
    let opts = crate::adding::AddOptions { add_to_top: Some(true), ..Default::default() };
    engine
        .add_request(AddRequest {
            source: Source::File(torrent),
            kind: Kind::Intake,
            folder,
            only_files: None,
            start_paused: false,
            ratio_limit: None,
            opts,
        })
        .await
}

fn list_of(engine: &Engine) -> PathBuf {
    engine.data_dir().join("seeds.json")
}

/// The list in memory, all that is saved of it.
fn all_of(engine: &Engine) -> serde_json::Value {
    serde_json::to_value(&*engine.shared.store.lock()).unwrap()
}

/// Until what another task does in memory is there.
async fn until(mut is_so: impl FnMut() -> bool) {
    for _ in 0..1000 {
        if is_so() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("it never came");
}

/// Issue #87: the disk does not answer, and a command waits for it. Nobody else does: the list can be read and
/// counted in, the window gets its snapshot. The command answers once its change is there.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_command_that_waits_for_the_disk_holds_nobody_up() {
    let dir = tempfile::tempdir().unwrap();
    let engine = offline(dir.path());
    let hash = download(&engine, dir.path(), "one").await.unwrap();
    let sh = engine.shared.clone();
    let disk = Stalled::writes_of(&list_of(&engine));
    let command = tokio::spawn({
        let (sh, hash) = (sh.clone(), hash.clone());
        async move {
            let edit = |s: &mut Seed| {
                s.tags = vec!["mine".into()];
                Ok(())
            };
            sh.edit_seed(&hash, edit).await
        }
    });
    disk.wait_for_a_write();
    {
        let store = sh.store.try_lock_for(Duration::from_secs(10));
        let mut store = store.expect("the list is locked for the disk");
        store.find_mut(&hash).unwrap().uploaded_total += 5;
    }
    sh.publish();
    assert_eq!(engine.snapshot().torrents[0].uploaded_bytes, 5);
    assert!(!command.is_finished(), "its change is not on the disk yet");
    drop(disk);
    assert_eq!(command.await.unwrap().unwrap().tags, ["mine"]);
    assert_eq!(Store::load(list_of(&engine)).unwrap().seeds[0].tags, ["mine"]);
}

/// A change that has nothing to save asks nothing of the disk.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nothing_changed_waits_for_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let engine = offline(dir.path());
    let _disk = Stalled::writes_of(&list_of(&engine));
    let none = |_: &mut Store, _: i32| unreachable!("nothing to take back");
    let answer = engine.shared.commit(|_| Ok(if true { Change::Nothing(7) } else { Change::Made(0, none) }));
    let answer = tokio::time::timeout(Duration::from_secs(10), answer).await;
    assert_eq!(answer.expect("it waited for the disk").unwrap(), 7);
}

/// The disk refuses a change after a while. What was counted meanwhile stays, also in the fields beside the ones the
/// command wrote; the change goes, from the snapshot too. The command after it began only then: it never saw the change,
/// and the list on the disk has its own alone.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_refused_change_goes_and_what_was_counted_meanwhile_stays() {
    let dir = tempfile::tempdir().unwrap();
    let engine = offline(dir.path());
    let hash = download(&engine, dir.path(), "one").await.unwrap();
    let list = list_of(&engine);
    let sh = engine.shared.clone();
    sh.edit_seed(&hash, |s| {
        s.uploaded_total = 100;
        s.share.idle_secs = 1;
        s.ratio_limit = Some(2.0);
        s.stalled_secs = 3;
        Ok(())
    })
    .await
    .unwrap();

    // The disk is busy with a save for the counters.
    sh.store.lock().find_mut(&hash).unwrap().uploaded_total += 1;
    let disk = Stalled::writes_of(&list);
    let timer = tokio::spawn({
        let sh = sh.clone();
        async move { sh.save_list().await }
    });
    disk.wait_for_a_write();
    let refused = tokio::spawn({
        let (sh, hash) = (sh.clone(), hash.clone());
        async move {
            let edit = |s: &mut Seed| {
                s.clear_share_limits();
                s.set_pause_reason(Some(PauseReason::Manual));
                s.tags = vec!["refused".into()];
                s.stalled_secs = 0;
                Ok(())
            };
            sh.edit_seed(&hash, edit).await
        }
    });
    until(|| sh.seed(&hash).unwrap().paused).await;
    let after = tokio::spawn({
        let (sh, hash, list) = (sh.clone(), hash.clone(), list.clone());
        async move {
            let edit = |s: &mut Seed| {
                assert!(s.tags.is_empty() && !s.paused, "built on a change that is not saved");
                saves_work_again(&list);
                s.category = Some("after".into());
                Ok(())
            };
            sh.edit_seed(&hash, edit).await
        }
    });
    {
        // The look of a second.
        let mut store = sh.store.lock();
        let seed = store.find_mut(&hash).unwrap();
        seed.uploaded_total += 50;
        seed.seeding_secs += 9;
        seed.share.idle_secs += 9;
        seed.up_hours.add(3600, 50);
        store.air_hours.add(3600, 2, 30);
    }
    sh.publish();
    assert!(engine.snapshot().torrents[0].pause_reason.is_some());
    assert!(!refused.is_finished() && !after.is_finished());
    saves_fail_after(&list, 0);
    drop(disk);
    timer.await.unwrap().unwrap();
    let e = refused.await.unwrap().unwrap_err();
    assert!(format!("{e:#}").contains("a test said so"), "{e:#}");
    after.await.unwrap().unwrap();

    let saved = Store::load(list).unwrap();
    for seed in [sh.seed(&hash).unwrap(), saved.seeds[0].clone()] {
        assert_eq!((seed.pause_reason, seed.paused, seed.tags.len()), (None, false, 0));
        assert_eq!((seed.ratio_limit, seed.stalled_secs), (Some(2.0), 3));
        assert_eq!((seed.uploaded_total, seed.seeding_secs, seed.share.idle_secs), (151, 9, 10));
        assert_eq!(seed.up_hours.aligned(3600)[23], 50);
        assert_eq!(seed.category.as_deref(), Some("after"));
    }
    assert_eq!(saved.air_hours.aligned(3600)[23].unwrap().incoming, 2);
    assert_eq!(engine.snapshot().torrents[0].pause_reason, None, "shown as it is again");
}

/// Every command that changes more than one record or more than records, on a disk that refuses: the list, the settings
/// and the order are what they were, and the same command works once the disk does.
#[tokio::test]
async fn what_cannot_be_saved_leaves_no_trace() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let engine = offline(root);
    let (sh, list) = (engine.shared.clone(), list_of(&engine));
    let mut all = Vec::new();
    for i in 0..5 {
        all.push(download(&engine, root, &format!("t{i}")).await.unwrap());
    }
    engine.set_categories(vec![Category::new("Films", None), Category::new("Rest", None)]).await.unwrap();
    for (hash, category) in all.iter().zip(["Films", "Rest", "Films"]) {
        let edit = |s: &mut Seed| {
            s.category = Some(category.into());
            s.ratio_limit = Some(3.0);
            s.share.ratio_global = false;
            Ok(())
        };
        sh.edit_seed(hash, edit).await.unwrap();
    }
    let meta = |hash: &String| TorrentMeta {
        hash: hash.clone(),
        name: Some("Mine".into()),
        category: Some("Rest".into()),
        tags: vec!["new".into()],
    };
    let limits = SeedLimits { ratio: LimitChoice::Own(9.0), ..Default::default() };
    let some = vec![all[1].clone(), all[3].clone()];

    /// Refused, then done: the command, twice.
    macro_rules! refused_then_done {
        ($($what:literal: $command:expr;)*) => {$(
            let before = all_of(&engine);
            saves_fail_after(&list, 0);
            assert!($command.await.is_err(), "{}: nobody heard of it", $what);
            assert_eq!(all_of(&engine), before, "{}", $what);
            saves_work_again(&list);
            let done = $command.await;
            assert!(done.is_ok(), "{}: {:?}", $what, done.err());
            assert_ne!(all_of(&engine), before, "{} does nothing here", $what);
        )*};
    }
    refused_then_done! {
        "names, categories and tags": engine.set_torrents_meta(all[..2].iter().map(meta).collect());
        "a move in the queue": engine.move_in_queue(&all[3], 0);
        "the action of today kept": engine.keep_at_limit(some.clone());
        "limits of one": engine.set_share_limits(&all[4], limits);
        "the category's limits": engine.follow_category("Rest");
        "a category renamed": engine.rename_category("Films", "Movies");
        "trackers": engine.replace_tracker_prefix(None, "http://old.example/", "http://new.example/");
        "pause all": engine.pause_all(None, true);
        "resume all": engine.pause_all(None, false);
        "the session's pause": engine.pause_session(None, true);
        "the session goes on": engine.pause_session(None, false);
        "a folder for downloads": engine.set_save_path(Some(root.join("in")));
        "categories gone": engine.set_categories(vec![Category::new("Movies", None)]);
        "several removed": engine.remove_many(some.clone(), false, true);
        "and brought back": engine.bring_back(some.clone());
        "one removed": engine.remove(&all[2], false);
        "one added on top": download(&engine, root, "another");
    }
    let known: HashSet<String> = sh.metadata.lock().keys().cloned().collect();
    let listed: HashSet<String> = sh.store.lock().seeds.iter().map(|s| s.info_hash.clone()).collect();
    assert_eq!(known, listed, "the files of the listed ones are known, and of no others");
}

/// The way back of a record: exactly the fields that were changed, and a record changed twice too.
#[test]
fn the_way_back_undoes_what_was_changed() {
    let mut store = Store::default();
    store.seeds = ["a", "b"].map(|h| Seed { info_hash: h.into(), ..Seed::default() }).into();
    let before = store.seeds.clone();
    let mut was = Was::default();
    was.edit(&mut store.seeds[0], |s| {
        s.name = "new".into();
        s.only_files = Some(vec![1]);
        s.renames.insert(1, vec!["x".into()]);
        s.split = Some(crate::store::Split::default());
        s.set_share_limits(SeedLimits { ratio: LimitChoice::Own(1.0), ..Default::default() });
        s.set_pause_reason(Some(PauseReason::Session));
        Ok(())
    })
    .unwrap();
    was.edit(&mut store.seeds[0], |s| {
        s.name = "newer".into();
        Ok(())
    })
    .unwrap();
    let refused = was.edit(&mut store.seeds[1], |s| {
        s.name = "half".into();
        bail!("no")
    });
    assert!(refused.is_err());
    assert_eq!(store.seeds[1], before[1], "refused: as it was at once");
    store.seeds[1].name = "somebody else's".into();
    // The order may be another one by then.
    store.seeds.reverse();
    was.put_back(&mut store);
    assert_eq!(store.seeds[1], before[0]);
    assert_eq!(store.seeds[0].name, "somebody else's");
    let mut same = Was::default();
    same.note(before[0].clone(), &before[0]);
    assert!(same.is_empty());
}
