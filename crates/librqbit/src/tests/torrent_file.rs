//! BoltTorrent: a torrent that has its pieces keeps no .torrent file in memory, and gives everything it is asked for.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bytes::Bytes;

use super::v2::{add_with, assert_same_files, make_release, session};
use crate::{
    AddTorrent, AddTorrentOptions, CreateTorrentOptions, TorrentFileSource, TorrentFormat,
    create_torrent, spawn_utils::BlockingSpawner, torrent_state::ManagedTorrentHandle,
};

/// A copy of the .torrent file that counts how often it is read.
fn copy_of(bytes: &Bytes) -> (TorrentFileSource, Arc<AtomicUsize>) {
    let reads = Arc::new(AtomicUsize::new(0));
    let (bytes, counted) = (bytes.clone(), reads.clone());
    let source = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(bytes.clone())
    });
    (source, reads)
}

fn in_memory(torrent: &ManagedTorrentHandle) -> bool {
    torrent.with_metadata(|m| m.is_in_memory()).unwrap()
}

async fn from_a_seed_at_rest(format: TorrentFormat) {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = make_release(here.path());
    let options = CreateTorrentOptions { piece_length: Some(32768), format, ..Default::default() };
    let made = create_torrent(&root, options, &BlockingSpawner::new(1)).await.unwrap();
    let bytes = made.as_bytes().unwrap();

    let seeds = session(here.path()).await;
    let (copy, reads) = copy_of(&bytes);
    let options = AddTorrentOptions {
        output_folder: Some(root.to_str().unwrap().to_owned()),
        overwrite: true,
        torrent_file: Some(copy),
        ..Default::default()
    };
    let added = seeds.add_torrent(AddTorrent::from_bytes(bytes.clone()), Some(options)).await;
    let seed = added.unwrap().into_handle().unwrap();
    seed.wait_until_initialized().await.unwrap();
    assert!(seed.stats().finished, "{format:?}");
    assert_eq!(reads.load(Ordering::SeqCst), 0, "{format:?}: it had it for the check");
    assert!(!in_memory(&seed), "{format:?}: nobody asks for it");

    // A magnet link: the info dict comes from the seed, in a v2 torrent the piece layers too.
    let gets = session(there.path()).await;
    let link = match made.info_hash_v2() {
        Some(hash) => format!("magnet:?xt=urn:btmh:1220{}", hash.as_string()),
        None => made.as_magnet().to_string(),
    };
    let peer = seeds.listen_addr().unwrap();
    let (copy, own_reads) = copy_of(&bytes);
    let options = AddTorrentOptions { torrent_file: Some(copy), ..Default::default() };
    let out = there.path().join("out");
    let got = add_with(&gets, AddTorrent::from_url(link), &out, peer, options).await;
    let whole = tokio::time::timeout(Duration::from_secs(60), got.wait_until_completed()).await;
    whole.unwrap_or_else(|_| panic!("{format:?} did not complete")).unwrap();
    assert_same_files(&root, &out);
    assert_eq!(reads.load(Ordering::SeqCst), 1, "{format:?}: asked for in parts, read once");

    // The one who downloaded had it from the first piece to the last, and lets it go now.
    assert_eq!(own_reads.load(Ordering::SeqCst), 0, "{format:?}");
    for _ in 0..200 {
        if !in_memory(&got) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!in_memory(&got), "{format:?}: every piece is here");
    gets.stop().await;
    seeds.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_seed_reads_it_when_a_magnet_link_asks() {
    from_a_seed_at_rest(TorrentFormat::V1).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_v2_seed_reads_its_piece_layers_when_asked() {
    from_a_seed_at_rest(TorrentFormat::V2).await;
    from_a_seed_at_rest(TorrentFormat::Hybrid).await;
}

/// Stopped or waiting for its check, it needs none either; a download has it as long as pieces come.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn only_a_download_that_runs_keeps_it() {
    let (here, there) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let root = make_release(here.path());
    let options = CreateTorrentOptions { piece_length: Some(32768), ..Default::default() };
    let made = create_torrent(&root, options, &BlockingSpawner::new(1)).await.unwrap();
    let bytes = made.as_bytes().unwrap();
    let session = session(there.path()).await;
    let (copy, reads) = copy_of(&bytes);
    let options = AddTorrentOptions {
        output_folder: Some(there.path().join("out").to_str().unwrap().to_owned()),
        paused: true,
        defer_initial_check: true,
        torrent_file: Some(copy),
        ..Default::default()
    };
    let added = session.add_torrent(AddTorrent::from_bytes(bytes), Some(options)).await;
    let torrent = added.unwrap().into_handle().unwrap();
    assert!(!in_memory(&torrent), "it waits for its check");
    session.unpause(&torrent).await.unwrap();
    torrent.wait_until_initialized().await.unwrap();
    for _ in 0..200 {
        if torrent.live().is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(in_memory(&torrent), "pieces may come at any moment");
    let read = reads.load(Ordering::SeqCst);
    assert!(read >= 1);
    session.pause(&torrent).await.unwrap();
    session.unpause(&torrent).await.unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), read, "read a moment ago");
    session.stop().await;
}
