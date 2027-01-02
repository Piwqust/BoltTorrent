//! Issue #215: a torrent with no file chosen whose folder went, empty, with its files: what is still counted of the
//! others is not there, and no drive is away for it.

use super::*;

/// c has bytes only in a piece it shares with b, kept in the folder for parts, and never had a file of its own.
async fn without_c() -> World {
    let mut w = World::with_only(&["a.bin", "b.bin"]).await;
    w.put("a.bin", w.data("a.bin"));
    w.put("b.bin", w.data("b.bin"));
    let c = w.index("c.bin");
    let (ends, folder) = (w.layout.kept_ends(c), disk::parts_beside(&w.root().join("parts")));
    let part = disk::part_path(&folder, &w.hash, c);
    fs::create_dir_all(part.parent().unwrap()).unwrap();
    let data = w.data("c.bin");
    fs::write(&part, [&data[..ends.head as usize], &data[data.len() - ends.tail as usize..]].concat()).unwrap();
    w.sh().edit_seed(&w.hash, |s| {
        s.parts = Some(crate::store::Parts { folder: folder.clone(), files: [(c, ends)].into(), ..Default::default() });
        Ok(())
    })
    .await
    .unwrap();
    w.open().await;
    assert!(w.have().await[2] && w.here()[c] > 0, "{:?}", w.here());
    w
}

/// As 2.9.5 left it: the folder went with a and b, and the list counts bytes of c.
async fn left_by_295() -> World {
    let w = without_c().await;
    assert_eq!(w.delete(&["a.bin", "b.bin"]).await.unwrap().deleted, 2);
    assert!(!w.home().exists());
    w.sh().edit_seed(&w.hash, |s| {
        let had = s.before_none.as_mut().unwrap();
        (had.files, had.have) = (Some(Vec::new()), vec![0, 0, 900]);
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(w.here(), [0, 0, 900]);
    w
}

fn beside(w: &World) {
    fs::write(w.root().join("dl").join("another.mkv"), b"another").unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_was_only_in_shared_pieces_is_counted_no_more() {
    for mine in [false, true] {
        let mut w = without_c().await;
        if mine {
            // The folder stays for it.
            w.put("mine.txt", b"my own notes");
        }
        assert_eq!(w.delete(&["a.bin", "b.bin"]).await.unwrap().deleted, 2);
        assert_eq!((w.home().exists(), w.here()), (mine, vec![0; 3]));
        w.close().await;
        w.open().await;
        assert_eq!(w.here(), [0; 3], "mine: {mine}");
        w.stands_empty().await;
        w.close().await;
    }
}

/// It was whole, and its person deleted it by hand. The folder went, so it is gone; ticked again it downloads.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_deleted_by_hand_is_counted_no_more_once_the_folder_went() {
    let mut w = World::new(PACK).await;
    w.tick_files(&[]).await;
    fs::remove_file(w.home().join("c.bin")).unwrap();
    assert_eq!(w.here()[2], 9000);
    assert_eq!(w.delete(&["a.bin", "b.bin"]).await.unwrap().deleted, 2);
    assert!(!w.home().exists());
    assert_eq!(w.here(), [0; 3]);
    w.tick_files(&["c.bin"]).await;
    let stats = w.settle().await.stats();
    assert!(!stats.finished && matches!(stats.state, TorrentStatsState::Live), "{stats:?}");
    w.close().await;
}

/// A file beside the deleted ones that is there, under the name of an unfinished one too, is counted as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_that_is_there_is_still_counted() {
    let mut w = without_c().await;
    w.tick_files(&[]).await;
    w.sh().edit_seed(&w.hash, |s| {
        s.parts = None;
        s.before_none.as_mut().unwrap().have[2] = 900;
        Ok(())
    })
    .await
    .unwrap();
    let name = disk::names_of(&w.home().join("c.bin"), &w.seed().endings()).pop().unwrap();
    fs::write(&name, &w.data("c.bin")[..900]).unwrap();
    assert_eq!(w.delete(&["a.bin", "b.bin"]).await.unwrap().deleted, 2);
    assert!(name.exists());
    assert!(w.here()[2] > 0);
    w.close().await;
}

/// The report. The question finds nothing there, and a yes to that ends it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_folder_that_went_is_no_drive_that_is_away() {
    for noted in [false, true] {
        let mut w = left_by_295().await;
        let drive = w.root().join("dl");
        if noted {
            disk::MOUNTS.lock().push((drive.clone(), true));
            w.sh().edit_seed(&w.hash, |s| {
                s.drive = Some(drive.clone().into());
                Ok(())
            })
            .await
            .unwrap();
        } else {
            beside(&w);
        }
        let asked = w.engine().file_deletion(&w.hash, vec![2]).await.unwrap();
        assert_eq!((asked.on_disk, &asked.not_there[..]), (0, &[2][..]), "noted: {noted}");
        let done = w.engine().delete_files_told(&w.hash, asked).await.unwrap();
        assert_eq!((done.deleted, done.were_gone), (0, 1));
        assert_eq!(w.here(), [0; 3]);
        assert!(w.seed().deleted_files.contains_key(&2) && !w.home().exists());
        w.stands_empty().await;
        disk::MOUNTS.lock().retain(|(d, _)| *d != drive);
        w.close().await;
    }
}

/// Everything that looks like it and may be a drive that is away: the error stays, and nothing is noted.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_may_be_away_is_not_gone_with_the_folder() {
    let mut w = left_by_295().await;
    let drive = w.root().join("dl");
    let refused = async |what: &str| {
        let error = w.refused(&["c.bin"]).await;
        assert!(error.contains("Is its drive connected?"), "{what}: {error}");
        assert_eq!(w.here(), [0, 0, 900], "{what}");
    };
    let set = async |change: &dyn Fn(&mut Seed)| {
        let change = |s: &mut Seed| {
            change(s);
            Ok(())
        };
        w.sh().edit_seed(&w.hash, change).await.unwrap();
    };
    refused("an empty folder may be where a drive is mounted").await;
    beside(&w);
    disk::MORE_DRIVES.lock().push(drive.clone());
    refused("another disk has a root as well").await;
    disk::MORE_DRIVES.lock().retain(|d| *d != drive);
    disk::MOUNTS.lock().push((drive.clone(), false));
    set(&|s| s.drive = Some(drive.clone().into())).await;
    refused("its drive is not mounted").await;
    set(&|s| s.drive = None).await;
    disk::MOUNTS.lock().retain(|(d, _)| *d != drive);
    let deleted = w.seed().deleted_files.clone();
    set(&|s| s.deleted_files.clear()).await;
    refused("this program took no folder").await;
    set(&|s| s.deleted_files = deleted.clone()).await;
    set(&|s| s.root = Some(adding::Root::Found)).await;
    refused("a folder that was there before the torrent").await;
    set(&|s| s.root = Some(adding::Root::Own)).await;
    let away = w.root().join("away");
    fs::rename(&drive, &away).unwrap();
    refused("the folder around it is not there either").await;
    fs::rename(&away, &drive).unwrap();
    // And with none of that it is known.
    assert_eq!(w.engine().file_deletion(&w.hash, vec![2]).await.unwrap().on_disk, 0);
    w.close().await;
}

/// The power goes before the list heard that the folder went: the next start finishes it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_power_cut_before_the_folder_goes() {
    let mut w = without_c().await;
    w.copy_at(At::ListSaved, |_| ());
    w.delete(&["a.bin", "b.bin"]).await.unwrap();
    w.power_cut().await;
    w.open().await;
    assert!(!w.home().exists());
    assert_eq!(w.here(), [0; 3]);
    w.stands_empty().await;
    w.close().await;
}

/// The same once the folder is gone, before the list has heard of it, and before the record of the deletion went.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_power_cut_after_the_folder_went() {
    for step in [At::FolderWent, At::Counted] {
        let mut w = without_c().await;
        w.copy_at(step, |_| ());
        w.delete(&["a.bin", "b.bin"]).await.unwrap();
        w.power_cut().await;
        assert!(!w.home().exists(), "{step:?}");
        assert!(record::path_of(&w.root().join("state"), &w.hash).exists(), "{step:?}: the record waits for the list");
        w.open().await;
        assert_eq!(w.here(), [0; 3], "{step:?}");
        w.stands_empty().await;
        w.close().await;
    }
}

/// The list cannot be saved at that moment: the record stays, and what is done with the torrent next finishes it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_list_that_cannot_be_saved_keeps_the_record() {
    let mut w = without_c().await;
    let list = w.root().join("state").join("seeds.json");
    let at = list.clone();
    HOOKS.lock().push((
        w.hash.clone(),
        Arc::new(move |step| {
            if step == At::FolderWent {
                // Nothing can take the place of a folder with a file in it.
                fs::rename(&at, at.with_extension("aside")).unwrap();
                fs::create_dir(&at).unwrap();
                fs::write(at.join("in the way"), b"x").unwrap();
            }
        }),
    ));
    w.delete(&["a.bin", "b.bin"]).await.unwrap_err();
    HOOKS.lock().retain(|(hash, _)| *hash != w.hash);
    assert!(!w.home().exists() && record::path_of(&w.sh().data_dir, &w.hash).exists());
    fs::remove_dir_all(&list).unwrap();
    fs::rename(list.with_extension("aside"), &list).unwrap();
    // Any command of the kind finishes it first.
    let _ = w.engine().file_deletion(&w.hash, vec![2]).await;
    assert_eq!(w.here(), [0; 3]);
    w.no_record();
    w.close().await;
}

/// Cut off before the folder went, and its person renamed it meanwhile: what is in it is not taken for gone.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_folder_renamed_after_a_power_cut_did_not_go() {
    let mut w = World::new(PACK).await;
    w.tick_files(&[]).await;
    w.copy_at(At::ListSaved, |_| ());
    w.delete(&["a.bin", "b.bin"]).await.unwrap();
    w.power_cut().await;
    fs::rename(w.home(), w.root().join("dl").join("Pack seen")).unwrap();
    w.open().await;
    assert_eq!(w.here()[2], 9000);
    w.stands_empty().await;
    w.close().await;
}

/// What else is done with such a torrent does not take its drive for away.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn other_commands_know_that_the_folder_went() {
    let mut w = left_by_295().await;
    beside(&w);
    let said = |e: anyhow::Error| {
        let e = format!("{e:#}");
        assert!(!e.contains("drive"), "{e}");
    };
    said(w.engine().recheck(&w.hash).await.unwrap_err());
    w.engine().move_storage(&w.hash, w.root().join("there")).await.unwrap();
    assert_eq!(w.folder().parent(), Some(&*w.root().join("there")));
    // Ticked again it downloads, and is checked as any other.
    w.tick_files(&["c.bin"]).await;
    assert!(!w.settle().await.stats().finished);
    w.engine().recheck(&w.hash).await.unwrap();
    w.settle().await;
    w.close().await;

    let mut w = left_by_295().await;
    beside(&w);
    w.engine().remove(&w.hash, true).await.unwrap();
    assert!(w.sh().seed(&w.hash).is_err());
    assert_eq!(tree(&w.root().join("dl")), ["another.mkv"]);
    w.close().await;
}
