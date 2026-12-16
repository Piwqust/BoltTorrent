//! End-to-end tests of qBittorrent's adding options (`adding.rs`, `engine/placing.rs`): content
//! layouts, excluded file names, automatic torrent management, merging the trackers of a
//! duplicate, stop conditions, skipping the hash check, the check and the .torrent copies on
//! completion, and removing content. On loopback, like `controls.rs`.
#![cfg(windows)]

mod common;

use std::path::PathBuf;

use common::*;
use bolttorrent_core::{
    AddOptions, AddingSettings, Category, Config, ContentLayout, Engine, EventKind, Kind,
    PauseReason, SeedState, Source, StopCondition, TmmChange,
};
use tokio::runtime::Handle;

async fn start(cfg: &Config) -> Engine {
    let engine = Engine::start(
        cfg.clone(),
        FakeProbe::new(&cfg.interface, true),
        Handle::current(),
    )
    .unwrap();
    wait_link(&engine).await;
    wait_until("Intake is up", 15, || engine.snapshot().intake_link.is_up()).await;
    engine
}

fn adding(engine: &Engine) -> AddingSettings {
    engine.snapshot().settings.adding.clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn layouts_and_excluded_names_place_and_pick_the_files() {
    init_logs();
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let release = make_release(tmp.path(), &tracker.url()).await;
    let torrent = write_torrent(tmp.path(), &release);
    let engine = start(&test_config(tmp.path())).await;
    engine
        .set_adding(AddingSettings {
            excluded_names: vec!["*.TXT".into()],
            content_layout: ContentLayout::NoSubfolder,
            start_paused: true,
            ..adding(&engine)
        })
        .await
        .unwrap();

    // No folder of its own, and notes.txt is not downloaded.
    let dl = tmp.path().join("dl");
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            start_paused: true,
            ..intake(Source::File(torrent.clone()), dl.clone())
        })
        .await
        .unwrap();
    let r = row(&engine, &hash);
    assert_eq!(r.folder, dl);
    assert_eq!(r.selected_bytes, 700_000 + 1_300_000);
    let files = engine.files(&hash).unwrap();
    let notes = files
        .iter()
        .find(|f| f.path.last().is_some_and(|n| n == "notes.txt"))
        .unwrap();
    assert!(!notes.included, "excluded by *.TXT");

    // "Remove with files" takes only the torrent's files: the folder it was put straight
    // into stays, with whatever else is in it.
    std::fs::create_dir_all(dl.join("sub")).unwrap();
    std::fs::write(dl.join("a.bin"), b"partial").unwrap();
    std::fs::write(dl.join("sub").join("b.bin"), b"partial").unwrap();
    std::fs::write(dl.join("mine.doc"), b"the owner's").unwrap();
    engine.remove(&hash, true).await.unwrap();
    assert!(!dl.join("a.bin").exists() && !dl.join("sub").exists());
    assert!(dl.join("mine.doc").is_file() && dl.is_dir());

    // A single file in a folder of its own, named without the extension.
    let single = make_single(tmp.path(), 1, &tracker).await;
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            opts: AddOptions {
                layout: Some(ContentLayout::Subfolder),
                ..AddOptions::default()
            },
            ..intake(Source::File(single.torrent_file.clone()), dl.clone())
        })
        .await
        .unwrap();
    assert_eq!(row(&engine, &hash).folder, dl.join("payload-1"));
    engine.remove(&hash, false).await.unwrap();

    // The dialog chose the files itself: the masks are not applied over its choice.
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            opts: AddOptions {
                files_chosen: true,
                ..AddOptions::default()
            },
            ..intake(Source::File(torrent.clone()), tmp.path().join("dl2"))
        })
        .await
        .unwrap();
    assert_eq!(row(&engine, &hash).selected_bytes, 2_004_000);
    engine.remove(&hash, false).await.unwrap();

    // Every file excluded: refused, nothing added.
    engine
        .set_adding(AddingSettings {
            excluded_names: vec!["*".into()],
            ..adding(&engine)
        })
        .await
        .unwrap();
    let err = engine
        .add_request(intake(Source::File(torrent), tmp.path().join("dl3")))
        .await
        .unwrap_err();
    assert!(format!("{err:#}").contains("excluded"), "{err:#}");
    assert!(engine.snapshot().torrents.is_empty());
    engine.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn automatic_mode_follows_the_category_and_its_folder() {
    init_logs();
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let tor = make_single(tmp.path(), 2, &tracker).await;
    let source = serve(&tor, &tracker).await;
    let engine = start(&test_config(tmp.path())).await;
    let dl = tmp.path().join("downloads");
    engine.set_save_path(Some(dl.clone())).await.unwrap();
    let (cat_a, cat_b) = (tmp.path().join("A"), tmp.path().join("B"));
    let cats = |b: &PathBuf| {
        vec![
            Category {
                name: "A".into(),
                folder: Some(cat_a.clone()),
            },
            Category {
                name: "B".into(),
                folder: Some(b.clone()),
            },
        ]
    };
    engine.set_categories(cats(&cat_b)).await.unwrap();

    // Automatic: the folder given is ignored, the category's is used.
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            opts: AddOptions {
                auto_tmm: Some(true),
                category: Some("A".into()),
                ..AddOptions::default()
            },
            ..intake(
                Source::File(tor.torrent_file.clone()),
                tmp.path().join("ignored"),
            )
        })
        .await
        .unwrap();
    assert_eq!(row(&engine, &hash).folder, cat_a);
    assert!(row(&engine, &hash).auto_tmm);
    wait_until("downloaded", 30, || row(&engine, &hash).finished).await;
    let name = tor.source_file.file_name().unwrap();
    let data = std::fs::read(&tor.source_file).unwrap();

    // A new category moves the files (qBittorrent's default "relocate").
    engine
        .set_torrent_meta(&hash, None, Some("B".into()), Vec::new())
        .await
        .unwrap();
    assert_eq!(row(&engine, &hash).folder, cat_b);
    assert_eq!(std::fs::read(cat_b.join(name)).unwrap(), data);
    assert!(!cat_a.join(name).exists());

    // A category folder that changes switches it to manual (the default) and nothing moves.
    let b2 = tmp.path().join("B2");
    engine.set_categories(cats(&b2)).await.unwrap();
    let r = row(&engine, &hash);
    assert!(!r.auto_tmm, "switched to manual");
    assert_eq!(r.folder, cat_b);

    // Back to automatic: it moves to the category's folder now.
    engine.set_auto_tmm(&hash, true).await.unwrap();
    assert_eq!(row(&engine, &hash).folder, b2);
    assert_eq!(std::fs::read(b2.join(name)).unwrap(), data);

    // With "relocate" for a changed category folder, it follows the folder.
    engine
        .set_adding(AddingSettings {
            on_category_folder_change: TmmChange::Relocate,
            ..adding(&engine)
        })
        .await
        .unwrap();
    let b3 = tmp.path().join("B3");
    engine.set_categories(cats(&b3)).await.unwrap();
    assert_eq!(row(&engine, &hash).folder, b3);
    assert!(b3.join(name).is_file() && !b2.join(name).exists());

    // Without a category it belongs in the download folder; manual mode leaves it be.
    engine
        .set_torrent_meta(&hash, None, None, Vec::new())
        .await
        .unwrap();
    assert_eq!(row(&engine, &hash).folder, dl);
    engine.set_auto_tmm(&hash, false).await.unwrap();
    engine
        .set_torrent_meta(&hash, None, Some("A".into()), Vec::new())
        .await
        .unwrap();
    assert_eq!(row(&engine, &hash).folder, dl, "manual: the files stay");
    wait_until("seeding again", 20, || {
        let r = row(&engine, &hash);
        r.finished && r.state == SeedState::Seeding
    })
    .await;

    // Air is never managed.
    let air_root = tmp.path().join("air");
    std::fs::create_dir_all(&air_root).unwrap();
    let air = make_single(&air_root, 5, &tracker).await;
    engine.add(&air.torrent_file, &air_root).await.unwrap();
    let err = engine.set_auto_tmm(&air.hash, true).await.unwrap_err();
    assert!(format!("{err:#}").contains("Air"), "{err:#}");
    engine.shutdown().await;
    source.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_duplicate_merges_its_trackers_when_asked() {
    init_logs();
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let tor = make_single(tmp.path(), 3, &tracker).await;
    let engine = start(&test_config(tmp.path())).await;
    let folder = tmp.path().join("dl");
    let paused = |source| bolttorrent_core::AddRequest {
        start_paused: true,
        ..intake(source, folder.clone())
    };
    let hash = engine
        .add_request(paused(Source::File(tor.torrent_file.clone())))
        .await
        .unwrap();
    let extra = "http://extra.bolttorrent-test.invalid/announce";
    let magnet = format!(
        "magnet:?xt=urn:btih:{hash}&tr={}",
        url::form_urlencoded::byte_serialize(extra.as_bytes()).collect::<String>()
    );
    let err = engine
        .add_request(paused(Source::Magnet(magnet.clone())))
        .await
        .unwrap_err();
    assert!(
        format!("{err:#}").contains("already in the list"),
        "{err:#}"
    );

    engine
        .set_adding(AddingSettings {
            merge_trackers: true,
            ..adding(&engine)
        })
        .await
        .unwrap();
    let again = engine
        .add_request(paused(Source::Magnet(magnet)))
        .await
        .unwrap();
    assert_eq!(again, hash);
    let urls: Vec<String> = engine
        .trackers(&hash)
        .unwrap()
        .into_iter()
        .map(|t| t.url)
        .collect();
    assert!(
        urls.iter().any(|u| u.contains("extra.bolttorrent-test")),
        "{urls:?}"
    );
    assert_eq!(urls.len(), 2, "the torrent's own tracker stays: {urls:?}");
    assert_eq!(engine.snapshot().torrents.len(), 1);
    engine.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_conditions_and_skipping_the_check() {
    init_logs();
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let tor = make_single(tmp.path(), 4, &tracker).await;
    let engine = start(&test_config(tmp.path())).await;
    let name = tor.source_file.file_name().unwrap();
    let data = std::fs::read(&tor.source_file).unwrap();

    // "Files checked": the files on disk are checked, then it stops.
    let checked = tmp.path().join("checked");
    std::fs::create_dir_all(&checked).unwrap();
    std::fs::write(checked.join(name), &data).unwrap();
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            opts: AddOptions {
                stop_condition: Some(StopCondition::FilesChecked),
                ..AddOptions::default()
            },
            ..intake(Source::File(tor.torrent_file.clone()), checked.clone())
        })
        .await
        .unwrap();
    wait_until("checked, then stopped", 20, || {
        let r = row(&engine, &hash);
        r.pause_reason == Some(PauseReason::Manual) && r.state == SeedState::Paused
    })
    .await;
    assert!(row(&engine, &hash).finished, "the check found every piece");
    engine.remove(&hash, false).await.unwrap();

    // "Metadata received" means nothing for a .torrent file: it starts.
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            opts: AddOptions {
                stop_condition: Some(StopCondition::MetadataReceived),
                ..AddOptions::default()
            },
            ..intake(Source::File(tor.torrent_file.clone()), checked.clone())
        })
        .await
        .unwrap();
    wait_until("seeding", 20, || {
        row(&engine, &hash).state == SeedState::Seeding
    })
    .await;
    engine.remove(&hash, false).await.unwrap();

    // Skipping the check: a damaged first piece is still found by the sample, so the
    // torrent is not taken as complete.
    let damaged = tmp.path().join("damaged");
    std::fs::create_dir_all(&damaged).unwrap();
    let mut bad = data.clone();
    bad[10] ^= 0xff;
    std::fs::write(damaged.join(name), &bad).unwrap();
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            ratio_limit: None,
            opts: AddOptions {
                skip_check: true,
                ..AddOptions::default()
            },
            ..intake(Source::File(tor.torrent_file.clone()), damaged)
        })
        .await
        .unwrap();
    wait_until("checked", 20, || {
        matches!(
            row(&engine, &hash).state,
            SeedState::Downloading | SeedState::Seeding
        )
    })
    .await;
    let r = row(&engine, &hash);
    assert!(!r.finished, "the sample found the damaged piece");
    assert!(r.progress_bytes < tor.len);
    engine.remove(&hash, false).await.unwrap();

    // Whole files skip the full check and are complete at once.
    let hash = engine
        .add_request(bolttorrent_core::AddRequest {
            ratio_limit: None,
            opts: AddOptions {
                skip_check: true,
                ..AddOptions::default()
            },
            ..intake(Source::File(tor.torrent_file.clone()), checked)
        })
        .await
        .unwrap();
    wait_until("complete", 20, || row(&engine, &hash).finished).await;
    engine.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn completion_checks_again_and_copies_the_torrent_files() {
    init_logs();
    let tmp = tempfile::tempdir().unwrap();
    let tracker = FakeTracker::start().await;
    let tor = make_single(tmp.path(), 6, &tracker).await;
    let source = serve(&tor, &tracker).await;
    let engine = start(&test_config(tmp.path())).await;
    let (added_dir, done_dir) = (tmp.path().join("added"), tmp.path().join("done"));
    engine
        .set_adding(AddingSettings {
            recheck_on_completion: true,
            copy_torrents_to: Some(added_dir.clone()),
            copy_finished_to: Some(done_dir.clone()),
            add_to_top: true,
            ..adding(&engine)
        })
        .await
        .unwrap();
    // A first one waits paused; the new one goes ahead of it in the queue.
    let other = make_single(tmp.path(), 7, &tracker).await;
    let first = engine
        .add_request(bolttorrent_core::AddRequest {
            start_paused: true,
            ..intake(
                Source::File(other.torrent_file.clone()),
                tmp.path().join("o"),
            )
        })
        .await
        .unwrap();
    let hash = engine
        .add_request(intake(
            Source::File(tor.torrent_file.clone()),
            tmp.path().join("dl"),
        ))
        .await
        .unwrap();
    assert_eq!(row(&engine, &hash).queue_pos, Some(0));
    assert_eq!(row(&engine, &first).queue_pos, Some(1));
    let copy_name = format!(
        "{}.torrent",
        tor.source_file.file_name().unwrap().to_string_lossy()
    );
    assert_eq!(
        std::fs::read(added_dir.join(&copy_name)).unwrap(),
        std::fs::read(&tor.torrent_file).unwrap(),
        "a copy of the added .torrent"
    );

    let checks = |engine: &Engine| {
        engine
            .events()
            .iter()
            .filter(|e| e.kind == EventKind::CheckDone && e.info_hash.as_deref() == Some(&hash))
            .count()
    };
    wait_until("downloaded", 30, || row(&engine, &hash).finished).await;
    let before = checks(&engine);
    wait_until("checked once more", 20, || checks(&engine) > before).await;
    wait_until("the finished copy", 10, || {
        done_dir.join(&copy_name).is_file()
    })
    .await;
    assert!(
        row(&engine, &hash).finished,
        "still complete after the check"
    );
    assert_eq!(row(&engine, &hash).kind, Kind::Intake);
    engine.shutdown().await;
    source.stop().await;
}
