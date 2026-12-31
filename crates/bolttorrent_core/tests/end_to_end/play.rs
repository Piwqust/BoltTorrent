//! Issue #174: Play is enough. A download is started for the player, a whole file plays whatever state
//! its torrent is in, and what cannot play says why.

use std::{path::Path, time::Duration};

use crate::common::{pack::Pack, *};
use bolttorrent_core::{AddRequest, Config, Engine, Kind, PauseReason, SeedState, Source};
use tokio::{io::AsyncReadExt as _, runtime::Handle};

async fn start(cfg: &Config, air: bool) -> Engine {
    let engine = Engine::start(cfg.clone(), FakeProbe::new(&cfg.interface, air), Handle::current()).unwrap();
    wait_until("Intake is up", 20, || engine.snapshot().intake_link.is_up()).await;
    engine
}

/// All of a file as a player gets it; the reason when it does not.
async fn read(engine: &Engine, hash: &str, index: usize) -> Result<Vec<u8>, String> {
    let (mut stream, len) = engine.stream(hash, index).map_err(|e| format!("{e:#}"))?;
    let mut got = Vec::new();
    match tokio::time::timeout(Duration::from_secs(20), stream.read_to_end(&mut got)).await {
        Ok(read) => read.map_err(|e| e.to_string())?,
        Err(_) => return Err("it waits".into()),
    };
    assert_eq!(got.len() as u64, len);
    Ok(got)
}

async fn ready(engine: &Engine, hash: &str, files: &[usize]) -> Result<Vec<usize>, String> {
    engine.ready_to_play(hash, files.to_vec()).await.map_err(|e| format!("{e:#}"))
}

fn paused(torrent: &Path, folder: &Path) -> AddRequest {
    AddRequest { start_paused: true, ..intake(Source::File(torrent.to_owned()), folder.to_owned()) }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn play_starts_a_paused_download_and_never_a_finished_one() {
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let tor = make_single(tmp.path(), 22, &tracker).await;
    let original = std::fs::read(&tor.source_file).unwrap();
    let source = serve(&tor, &tracker).await;
    let cfg = test_config(tmp.path());
    let engine = start(&cfg, false).await;
    let hash = engine.add_request(paused(&tor.torrent_file, &tmp.path().join("in"))).await.unwrap();
    assert_eq!(row(&engine, &hash).pause_reason, Some(PauseReason::Manual));

    assert_eq!(ready(&engine, &hash, &[0]).await, Ok(vec![0]));
    assert_eq!(row(&engine, &hash).pause_reason, None, "it is started");
    assert!(read(&engine, &hash, 0).await.unwrap() == original);
    wait_until("it is complete", 20, || row(&engine, &hash).finished).await;

    // Complete and paused, it plays and stays so: now, and after a start, when its files wait for a
    // check that does not come while it is paused.
    let stands = |engine: &Engine| {
        let r = row(engine, &hash);
        assert_eq!((r.state, r.pause_reason), (SeedState::Paused, Some(PauseReason::Manual)));
    };
    engine.set_paused(&hash, true).await.unwrap();
    assert_eq!(ready(&engine, &hash, &[0]).await, Ok(vec![0]));
    assert!(read(&engine, &hash, 0).await.unwrap() == original);
    stands(&engine);
    engine.shutdown().await;
    let engine = Engine::start(cfg.clone(), FakeProbe::new(&cfg.interface, false), Handle::current()).unwrap();
    // Its session is not up yet.
    assert_eq!(ready(&engine, &hash, &[0]).await, Ok(vec![0]));
    assert!(read(&engine, &hash, 0).await.unwrap() == original);
    wait_until("Intake is up", 20, || engine.snapshot().intake_link.is_up()).await;
    assert_eq!(ready(&engine, &hash, &[0]).await, Ok(vec![0]));
    assert!(read(&engine, &hash, 0).await.unwrap() == original);
    stands(&engine);

    // Its file is gone: that is said, and nothing is downloaded again.
    std::fs::remove_file(tmp.path().join("in").join(tor.source_file.file_name().unwrap())).unwrap();
    let why = ready(&engine, &hash, &[0]).await.unwrap_err();
    assert!(why.starts_with("File not found") || why.contains("error state"), "{why}");
    stands(&engine);
    engine.shutdown().await;
    source.stop().await;
}

/// A file on this computer needs no VPN: nothing is sent out for it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn air_plays_without_its_vpn() {
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let air = make_single(tmp.path(), 21, &tracker).await;
    let original = std::fs::read(&air.source_file).unwrap();
    let cfg = test_config(tmp.path());
    let engine = start(&cfg, true).await;
    wait_link(&engine).await;
    engine.add(&air.torrent_file, tmp.path()).await.unwrap();
    wait_until("seeding", 20, || row(&engine, &air.hash).state == SeedState::Seeding).await;
    engine.shutdown().await;

    let told = tracker.announces_for(&air.hash).len();
    let engine = start(&cfg, false).await;
    assert_eq!(row(&engine, &air.hash).state, SeedState::WaitingAdapter);
    assert_eq!(ready(&engine, &air.hash, &[0]).await, Ok(vec![0]));
    assert!(read(&engine, &air.hash, 0).await.unwrap() == original);
    assert!(engine.stream(&air.hash, 7).is_err(), "no such file");
    assert_eq!(row(&engine, &air.hash).state, SeedState::WaitingAdapter, "it is not started");
    assert_eq!(tracker.announces_for(&air.hash).len(), told, "nobody hears of it");
    // Another file lies there now: too short to be it.
    std::fs::write(&air.source_file, b"short").unwrap();
    assert!(ready(&engine, &air.hash, &[0]).await.unwrap_err().starts_with("File not found"));
    engine.shutdown().await;
}

/// Play goes no further than Resume does: the queue holds it, and so does the pause of everything.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn play_keeps_to_the_queue_and_says_why() {
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let first = make_single(tmp.path(), 23, &tracker).await;
    let second = make_single(tmp.path(), 24, &tracker).await;
    let engine = start(&test_config(tmp.path()), false).await;
    engine.set_max_active(1).await.unwrap();
    let folder = tmp.path().join("in");
    let runs = intake(Source::File(first.torrent_file.clone()), folder.clone());
    let first = engine.add_request(runs).await.unwrap();
    wait_until("the first runs", 20, || row(&engine, &first).state == SeedState::Downloading).await;
    let hash = engine.add_request(paused(&second.torrent_file, &folder)).await.unwrap();

    let why = ready(&engine, &hash, &[0]).await.unwrap_err();
    assert!(why.contains("waits in the queue"), "{why}");
    assert_eq!(row(&engine, &hash).state, SeedState::Queued, "as after Resume");
    assert_eq!(row(&engine, &first).state, SeedState::Downloading);
    // Pressed again, it says the same.
    assert_eq!(ready(&engine, &hash, &[0]).await.unwrap_err(), why);

    engine.pause_session(Some(Kind::Intake), true).await.unwrap();
    let why = ready(&engine, &hash, &[0]).await.unwrap_err();
    assert!(why.contains("All downloads are paused"), "{why}");
    assert!(engine.session_paused(Some(Kind::Intake)));
    engine.shutdown().await;
}

/// Of several files each is for itself: a whole one of a stopped download plays and starts nothing, one
/// that was left out is refused.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_whole_file_of_an_unfinished_download_plays() {
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    // Each ends with a piece: no file has a part of its neighbour.
    let files = [("a.mkv", 4 * pack::PIECE), ("b.mkv", 4 * pack::PIECE), ("c.mkv", 4 * pack::PIECE)];
    let t = Pack::make(tmp.path(), &files, &tracker).await;
    let source = t.served(&tracker).await;
    let cfg = test_config(tmp.path());
    let engine = start(&cfg, false).await;
    let one = AddRequest {
        only_files: Some(vec![0]),
        ..intake(Source::File(t.torrent.clone()), tmp.path().join("in"))
    };
    let hash = engine.add_request(one).await.unwrap();
    wait_until("the first file is here", 20, || row(&engine, &hash).finished).await;
    source.stop().await;
    engine.set_paused(&hash, true).await.unwrap();
    engine.set_only_files(&hash, vec![0, 1]).await.unwrap();
    assert!(!row(&engine, &hash).finished);

    for again in [false, true] {
        let engine = if again { start(&cfg, false).await } else { engine.clone() };
        assert_eq!(ready(&engine, &hash, &[0]).await, Ok(vec![0]), "after a start: {again}");
        assert!(read(&engine, &hash, 0).await.unwrap() == t.original("a.mkv"));
        assert_eq!(row(&engine, &hash).pause_reason, Some(PauseReason::Manual), "nothing is started for it");
        assert_eq!(engine.stream(&hash, 2).err().unwrap().to_string(), "File is not selected for download");
        // Issue #198: the whole one can be opened as a file, the others cannot.
        let on_disk = engine.whole_file(&hash, 0).expect("it is whole");
        assert!(std::fs::read(&on_disk).unwrap() == t.original("a.mkv"));
        assert_eq!((engine.whole_file(&hash, 1), engine.whole_file(&hash, 2)), (None, None));
        if again {
            // Cut short by somebody else: when in doubt, no path.
            std::fs::OpenOptions::new().write(true).open(&on_disk).unwrap().set_len(10).unwrap();
            assert_eq!(engine.whole_file(&hash, 0), None);
        }
        engine.shutdown().await;
    }
}
