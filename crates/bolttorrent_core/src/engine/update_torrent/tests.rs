//! The update cut off at each of its steps, on files of a temporary folder, in a session without network.

use std::fs;

use librqbit::create_torrent;

use super::*;
use crate::{
    engine::trust::tests::{PIECE, listed, put, session, set_files},
    store::{saves_fail_after, saves_work_again},
};

/// How far it got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum At {
    OldIsOut,
    PiecesSaved,
    ListSaved,
}

/// What a test does with the update of this torrent when it gets there.
struct Stop {
    hash: String,
    at: At,
    /// The data folder as a program killed at this moment leaves it goes here.
    copy: Option<(PathBuf, PathBuf)>,
}

/// The torrent is the same one in all of them, and `STOPS` goes by its hash.
static ONE_BY_ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

static STOPS: Mutex<Vec<Stop>> = Mutex::new(Vec::new());

pub(super) fn reached(hash: &str, at: At) -> anyhow::Result<()> {
    let mut stops = STOPS.lock();
    let Some(i) = stops.iter().position(|s| s.hash == hash && s.at == at) else { return Ok(()) };
    match stops.remove(i).copy {
        Some((from, to)) => copy_all(&from, &to),
        None => bail!("cut off for the test"),
    }
    Ok(())
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let to = to.join(entry.file_name());
        match entry.file_type().unwrap().is_dir() {
            true => copy_all(&entry.path(), &to),
            // The lock of the running one cannot be read.
            false => drop(fs::copy(entry.path(), to)),
        }
    }
}

/// The torrent "Set" with d.bin added, and its info hash.
async fn next(root: &Path) -> (PathBuf, String) {
    let source = root.join("made").join("Set");
    let mut files = set_files();
    files.push(("d.bin", vec![4; PIECE]));
    put(&source, &files);
    let opts = CreateTorrentOptions { piece_length: Some(PIECE as u32), ..Default::default() };
    let made = create_torrent(&source, opts, &BlockingSpawner::new(2)).await.unwrap();
    let path = root.join("next.torrent");
    fs::write(&path, made.as_bytes().unwrap()).unwrap();
    fs::remove_dir_all(root.join("made")).unwrap();
    (path, made.info_hash().as_string())
}

async fn tick(engine: &Engine, session: &Arc<Session>) {
    let _guard = engine.shared.op_lock.lock().await;
    engine.shared.collect(Kind::Intake, session);
    engine.shared.reconcile(Kind::Intake, Some(session)).await;
}

async fn until(engine: &Engine, session: &Arc<Session>, hash: &str, done: impl Fn(&ManagedTorrent) -> bool) {
    for _ in 0..1000 {
        tick(engine, session).await;
        let handle = torrent_handle(Some(session), hash);
        if handle.is_some_and(|h| matches!(h.stats().state, TorrentStatsState::Live) && done(&h)) {
            tick(engine, session).await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the torrent did not get there");
}

/// "Set" complete in its session; its hash.
async fn complete(engine: &Engine, root: &Path) -> (Arc<Session>, String) {
    let hash = listed(engine, root).await;
    let sh = &engine.shared;
    put(&sh.seed(&hash).unwrap().folder, &set_files());
    let session = session(engine, root).await;
    {
        let _guard = sh.op_lock.lock().await;
        sh.attach(&session, &sh.seed(&hash).unwrap(), Vec::new(), false).await;
    }
    until(engine, &session, &hash, |h| h.stats().finished).await;
    (session, hash)
}

/// The names of what is saved of a torrent.
fn left_of(data: &Path, hash: &str) -> Vec<String> {
    let folders = ["torrents", "session-intake", "removed"].map(|f| data.join(f));
    let files = folders.iter().filter_map(|f| fs::read_dir(f).ok()).flatten().flatten();
    let names = files.map(|e| e.file_name().into_string().unwrap().to_lowercase());
    names.filter(|n| n.contains(hash)).collect()
}

/// Issue #210: the files that stay are looked up in the list of their folder, read once for the files and once for their
/// places. One that is shorter there is not known to be whole.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_folders_are_listed_not_each_file_asked_for() {
    let _turn = ONE_BY_ONE.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let engine = offline(root);
    let (session, hash) = complete(&engine, root).await;
    let (torrent, _) = next(root).await;
    let folder = engine.shared.seed(&hash).unwrap().folder;
    crate::engine::attach::slow::watch(&folder);
    let plan = async || engine.update_plan(&hash, Source::File(torrent.clone())).await.unwrap();
    let whole = plan().await;
    assert_eq!((whole.stays.len(), whole.new.len(), whole.read_bytes), (3, 1, 0));
    // The new file, and the end of c.bin that shares its piece.
    assert_eq!(whole.fetch_bytes, PIECE as u64 + 100);
    assert_eq!(crate::engine::attach::slow::listed(&folder), [folder.clone(), folder.clone()]);
    let cut = fs::OpenOptions::new().write(true).open(folder.join("a.bin")).unwrap();
    cut.set_len(PIECE as u64).unwrap();
    drop(cut);
    let short = plan().await;
    assert_eq!(short.known_bytes + PIECE as u64, whole.known_bytes);
    assert_eq!(short.read_bytes + short.fetch_bytes, whole.fetch_bytes + PIECE as u64);
    session.stop().await;
}

/// It fails after each step before the list is saved, and when the list cannot be saved: the old torrent is in the list and
/// in its session as it was, with nothing to read again, and nothing is left of the new one.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_failure_leaves_the_old_torrent_as_it_was() {
    let _turn = ONE_BY_ONE.lock().await;
    for at in [Some(At::OldIsOut), Some(At::PiecesSaved), None] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        let sh = engine.shared.clone();
        let (session, hash) = complete(&engine, root).await;
        let (torrent, new) = next(root).await;
        let before = sh.seed(&hash).unwrap();
        let list = engine.data_dir().join("seeds.json");
        match at {
            Some(at) => STOPS.lock().push(Stop { hash: hash.clone(), at, copy: None }),
            None => saves_fail_after(&list, 0),
        }
        engine.update_torrent(&hash, Source::File(torrent.clone())).await.unwrap_err();
        saves_work_again(&list);
        assert_eq!(sh.seed(&hash).unwrap(), before, "{at:?}");
        assert_eq!(sh.store.lock().seeds.len(), 1);
        assert!(sh.verified.lock().contains_key(&hash), "{at:?}: nothing is read again");
        until(&engine, &session, &hash, |h| h.stats().finished).await;
        assert_eq!(left_of(engine.data_dir(), &new), [""; 0], "{at:?}");
        assert!(sh.metainfo(&new).is_err());

        // And then it works.
        let plan = engine.update_torrent(&hash, Source::File(torrent)).await.unwrap();
        assert_eq!((plan.stays.len(), plan.new.len(), plan.read_bytes), (3, 1, 0));
        let id = Id20::from_str(&new).unwrap();
        until(&engine, &session, &new, |h| h.stats().progress_bytes > 0).await;
        assert!(session.get(TorrentIdOrHash::Hash(id)).is_some_and(|h| !h.stats().finished));
        assert_eq!(left_of(engine.data_dir(), &hash), [""; 0]);
        assert_eq!(sh.seed(&new).unwrap().finished_unix, None);
        session.stop().await;
    }
}

/// The program is killed after each step: the next start has the old torrent or the new one, with its .torrent and its
/// pieces, and nothing of the other.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn killed_at_any_step_the_list_has_one_of_the_two() {
    let _turn = ONE_BY_ONE.lock().await;
    for at in [At::OldIsOut, At::PiecesSaved, At::ListSaved] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        let (session, hash) = complete(&engine, root).await;
        let (torrent, new) = next(root).await;
        let killed = root.join("killed").join("state");
        let copy = Some((engine.data_dir().to_owned(), killed.clone()));
        STOPS.lock().push(Stop { hash: hash.clone(), at, copy });
        engine.update_torrent(&hash, Source::File(torrent)).await.unwrap();
        session.stop().await;
        let state = engine.data_dir().to_owned();
        drop((session, engine));
        // In its own place: a data folder that was copied elsewhere knows it.
        for (i, data) in [&state, &killed].into_iter().enumerate() {
            let to = [root.join("over"), state.clone()][i].clone();
            for _ in 0..200 {
                if fs::rename(data, &to).is_ok() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            assert!(!data.exists() && to.exists(), "{} is held", data.display());
        }
        let killed = state;

        let (there, other) = if at == At::ListSaved { (&new, &hash) } else { (&hash, &new) };
        assert!(!left_of(&killed, other).is_empty(), "{at:?}: something to clear up");
        let again = offline_in(&killed);
        let seeds = again.shared.store.lock().seeds.clone();
        assert_eq!(seeds.iter().map(|s| &s.info_hash).collect::<Vec<_>>(), [there], "{at:?}");
        assert_eq!(left_of(&killed, other), [""; 0], "{at:?}");
        read_seed_metainfo(&seeds[0]).unwrap();
        let saved = drop_files::saved_pieces(&killed, Id20::from_str(there).unwrap()).unwrap();
        // Seven pieces were here; the last of them ends in d.bin now.
        let count: u32 = saved.iter().map(|b| b.count_ones()).sum();
        assert_eq!(count, if at == At::ListSaved { 6 } else { 7 }, "{at:?}");
    }
}

/// What the user set goes along, the counters too. The trackers added by hand stay, those of the old .torrent do not.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_was_set_stays() {
    let _turn = ONE_BY_ONE.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let engine = offline(root);
    let sh = engine.shared.clone();
    let hash = listed(&engine, root).await;
    put(&sh.seed(&hash).unwrap().folder, &set_files());
    let entry = |url: &str, tier| TrackerEntry { url: url.into(), tier };
    let was = sh
        .edit_seed(&hash, |s| {
            s.uploaded_total = 5_000_000;
            s.downloaded_total = 70;
            s.finished_unix = Some(9);
            s.up_limit_kib = Some(11);
            s.ratio_limit = Some(1.5);
            s.seeding_secs = 77;
            s.queue_pos = 4;
            s.sequential = true;
            s.super_seeding = true;
            s.high_files = vec![2];
            s.trackers = Some(vec![entry("udp://mine.example:1", 3)]);
            s.share.action = Some(crate::share::ShareAction::RemoveWithFiles);
            s.set_pause_reason(Some(PauseReason::Ratio));
            Ok(())
        })
        .await
        .unwrap();
    sh.telemetry.lock().put_days(&hash, vec![(1, 2)]);
    let (torrent, new) = next(root).await;
    let plan = engine.update_torrent(&hash, Source::File(torrent)).await.unwrap();
    assert_eq!(plan.info_hash, new);
    let now = sh.seed(&new).unwrap();
    let kept = Seed {
        info_hash: hash.clone(),
        torrent_file: was.torrent_file.clone(),
        total_bytes: was.total_bytes,
        finished_unix: was.finished_unix,
        looked_aside: was.looked_aside,
        only_ours: was.only_ours,
        root: was.root,
        parts: was.parts.clone(),
        trackers: was.trackers.clone(),
        share: was.share.clone(),
        pause_reason: was.pause_reason,
        paused: was.paused,
        updated: None,
        ..now.clone()
    };
    assert_eq!(kept, was);
    assert_eq!((now.finished_unix, now.pause_reason, now.updated), (None, None, Some(Updated { came: false, was_complete: true })), "it has something to fetch");
    assert_eq!(now.trackers, Some(vec![entry("udp://mine.example:1", 0)]));
    // The ratio is past its limit already: nothing deletes the new episode as soon as it is here.
    assert_eq!(now.share.action, Some(crate::share::ShareAction::Stop));
    assert_eq!(sh.telemetry.lock().remove_seed(&new), [(1, 2)]);
}

/// Limits do not wait for the update (issue #195): one set in the middle of it is the new torrent's.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_limit_set_in_the_middle_goes_along() {
    use crate::share::{LimitChoice, SeedLimits, ShareAction};
    use futures::poll;
    use std::pin::pin;
    let _turn = ONE_BY_ONE.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let engine = offline(root);
    let sh = engine.shared.clone();
    let hash = listed(&engine, root).await;
    put(&sh.seed(&hash).unwrap().folder, &set_files());
    sh.edit_seed(&hash, |s| {
        s.uploaded_total = 5_000_000;
        Ok(())
    })
    .await
    .unwrap();
    let (torrent, new) = next(root).await;
    // It has read the record when it gets there, and waits with its change behind these two.
    let seen = root.join("seen");
    let copy = Some((engine.data_dir().join("torrents"), seen.clone()));
    STOPS.lock().push(Stop { hash: hash.clone(), at: At::PiecesSaved, copy });
    let saving = sh.commits.lock().await;
    let limits = SeedLimits { ratio: LimitChoice::Own(1.0), action: Some(ShareAction::RemoveWithFiles), ..Default::default() };
    let mut speed = pin!(engine.set_torrent_limits(&hash, Some(33), None, Some(7)));
    let mut share = pin!(sh.set_share_limits(&hash, limits));
    let _ = poll!(&mut share);
    let mut update = pin!(sh.update_torrent(&hash, Source::File(torrent)));
    while !seen.exists() {
        assert!(poll!(&mut speed).is_pending() && poll!(&mut share).is_pending() && poll!(&mut update).is_pending());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    drop(saving);
    let (speed, share, update) = tokio::join!(speed, share, update);
    speed.unwrap();
    share.unwrap();
    update.unwrap();
    let now = sh.seed(&new).unwrap();
    assert_eq!((now.up_limit_kib, now.peer_limit, now.ratio_limit), (Some(33), Some(7), Some(1.0)));
    assert_eq!(now.share.action, Some(ShareAction::Stop), "past that limit already: nothing deletes the new files");
}

/// With no file chosen none is after it either, and what it had before that is remembered for the new files' indices.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn without_files_it_stays_without_files() {
    let _turn = ONE_BY_ONE.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let engine = offline(root);
    let sh = engine.shared.clone();
    let hash = listed(&engine, root).await;
    engine.set_only_files(&hash, vec![0, 2]).await.unwrap();
    engine.set_only_files(&hash, Vec::new()).await.unwrap();
    let (torrent, new) = next(root).await;
    engine.update_torrent(&hash, Source::File(torrent)).await.unwrap();
    let now = sh.seed(&new).unwrap();
    assert!(now.has_no_files() && now.paused);
    assert_eq!(now.before_none.unwrap().files, Some(vec![0, 2, 3]));
}
