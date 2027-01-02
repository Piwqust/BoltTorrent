//! See `extras_in_folder.rs`. Real files in a folder of the test's own.
use std::{fs, time::Instant};

use super::*;
use crate::{
    adding::{AddOptions, ContentLayout, TEST_BINS},
    disk::{MOUNTS, link_folder},
    engine::{
        drop_files::tests::{World, a_torrent, tree},
        paths::tests::questions,
    },
};

type Hook = Box<dyn Fn() + Send>;

/// What a test does once the names are reserved, before it is looked whose they are.
static HOOKS: Mutex<Vec<(String, Hook)>> = Mutex::new(Vec::new());

pub(super) fn reserved(hash: &str) {
    let hook = {
        let mut hooks = HOOKS.lock();
        hooks.iter().position(|(of, _)| of == hash).map(|at| hooks.remove(at).1)
    };
    if let Some(hook) = hook {
        hook();
    }
}

/// Drives that are away: how long it takes to hear that, and how often it was asked.
static AWAY: Mutex<Vec<(PathBuf, Duration, u32)>> = Mutex::new(Vec::new());

pub(super) fn away(root: &Path) -> Option<Duration> {
    let mut all = AWAY.lock();
    let (_, takes, times) = all.iter_mut().find(|(at, ..)| at == root)?;
    *times += 1;
    Some(*takes)
}

/// A folder of the test that is a drive of its own, and away.
fn drive_away(w: &World, name: &str, takes: Duration) -> PathBuf {
    let root = w.root().join(name);
    crate::disk::MORE_DRIVES.lock().push(root.clone());
    AWAY.lock().push((root.clone(), takes, 0));
    root
}

/// How often it was asked for since the last time.
fn times(root: &Path) -> u32 {
    std::mem::take(&mut AWAY.lock().iter_mut().find(|(at, ..)| at == root).unwrap().2)
}

/// Another name for a folder, as of a share. `by`: with other numbers than the folder has by its own name.
fn share(w: &World, name: &str, to: &Path, by: Option<u64>) -> PathBuf {
    let at = w.root().join(name);
    link_folder(&at, to);
    crate::disk::SHARES.lock().push(at.clone());
    crate::disk::TELLS.lock().extend(by.map(|by| (at.clone(), Some(by))));
    at
}

fn put_at(w: &World, hash: &str, folder: &Path) {
    let mut store = w.sh().store.lock();
    let seed = store.seeds.iter_mut().find(|s| s.info_hash == hash).unwrap();
    // The folder for its parts stays behind, and would be somebody's too.
    (seed.folder, seed.parts) = (folder.to_owned(), None);
}

/// The test is over: its folders are as others again.
fn forget(w: &World) {
    crate::disk::SHARES.lock().retain(|at| !at.starts_with(w.root()));
    crate::disk::TELLS.lock().retain(|(at, _)| !at.starts_with(w.root()));
    crate::disk::MORE_DRIVES.lock().retain(|at| !at.starts_with(w.root()));
    AWAY.lock().retain(|(at, ..)| !at.starts_with(w.root()));
}

const SHOW: &[(&str, usize)] = &[("e1.mkv", 5000), ("Subs/e1.srt", 700), ("Subs/more/e2.srt", 800)];

/// The torrent is in the list and its files are on the disk. No session: nothing here needs one.
async fn show() -> World {
    let w = World::listed(SHOW, Default::default()).await;
    w.put_all();
    w
}

/// A file with its own name in it.
fn put(folder: &Path, rel: &str) {
    let path = folder.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, rel).unwrap();
}

fn shown(path: &Path) -> String {
    path.to_str().unwrap().replace('\\', "/")
}

async fn look(w: &World) -> ExtraFiles {
    w.engine().extra_files(&w.hash).await.unwrap()
}

/// The lines, a folder with the number of its files.
async fn listed(w: &World) -> Vec<String> {
    let line = |l: &ExtraLine| match l.files_in {
        Some(n) => format!("{}/ {n}", shown(&l.path)),
        None => shown(&l.path),
    };
    look(w).await.lines.iter().map(line).collect()
}

async fn refused(w: &World) -> String {
    format!("{:#}", w.engine().extra_files(&w.hash).await.unwrap_err())
}

async fn clear(w: &World, asked: &ExtraFiles, way: ExtrasWay) -> ExtrasDone {
    w.engine().clear_extras(&w.hash, asked.lines.clone(), way, mode_of(asked), false).await.unwrap()
}

/// Where deleted files go, as the window said.
fn mode_of(asked: &ExtraFiles) -> RemoveMode {
    if asked.to_bin { RemoveMode::RecycleBin } else { RemoveMode::Delete }
}

/// What stays, with the reason, `/` between the parts.
fn kept(done: &ExtrasDone) -> Vec<String> {
    done.kept.iter().map(|k| k.replace('\\', "/")).collect()
}

async fn add(w: &World, torrent: &Path, folder: &Path, kind: Kind, layout: ContentLayout) -> anyhow::Result<String> {
    let request = AddRequest {
        source: Source::File(torrent.to_owned()),
        kind,
        folder: folder.to_owned(),
        only_files: None,
        start_paused: true,
        ratio_limit: None,
        opts: AddOptions { layout: Some(layout), ..Default::default() },
    };
    w.engine().add_request(request).await
}

/// They are told of, a folder with nothing of the torrent in it as one; they go beside the folder with their folders, and a
/// name that is taken there gets a number. What held them goes once it is empty, and nothing else does.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn they_are_moved_beside_the_folder() {
    let mut w = show().await;
    let home = w.home();
    for rel in ["cover.jpg", "Subs/e1.fr.srt", "Extras/a.txt", "Extras/deep/b.txt", "Subs/more/x/y/z.txt"] {
        put(&home, rel);
    }
    fs::create_dir(home.join("empty")).unwrap();
    let before = tree(&home);
    let found = look(&w).await;
    assert_eq!(tree(&home), before, "a look changes nothing");
    assert_eq!(listed(&w).await, ["Extras/ 2", "Subs/e1.fr.srt", "Subs/more/x/ 1", "cover.jpg"]);
    assert_eq!((found.files, found.more, found.to_bin, found.left_out), (5, 0, false, 0));
    assert_eq!(found.bytes, found.lines.iter().map(|l| l.bytes).sum::<u64>());
    let beside = w.root().join("dl").join("Pack (extras)");
    assert_eq!(found.to.as_ref(), Some(&beside));

    // Not all of them.
    let mut some = found.clone();
    some.lines.retain(|l| l.path != Path::new("Extras"));
    let done = clear(&w, &some, ExtrasWay::Move).await;
    assert_eq!((done.files, done.kept.len(), done.to.as_ref()), (3, 0, Some(&beside)));
    assert_eq!(
        tree(&beside),
        ["Subs/", "Subs/e1.fr.srt", "Subs/more/", "Subs/more/x/", "Subs/more/x/y/", "Subs/more/x/y/z.txt", "cover.jpg"]
    );
    assert_eq!(
        tree(&home),
        ["Extras/", "Extras/a.txt", "Extras/deep/", "Extras/deep/b.txt", "Subs/", "Subs/e1.srt", "Subs/more/", "Subs/more/e2.srt", "e1.mkv", "empty/"]
    );
    for rel in ["e1.mkv", "Subs/e1.srt", "Subs/more/e2.srt"] {
        assert_eq!(fs::read(home.join(rel)).unwrap(), w.data(rel));
    }

    // The same names once more: nothing there is replaced.
    fs::write(home.join("cover.jpg"), "another").unwrap();
    let done = clear(&w, &look(&w).await, ExtrasWay::Move).await;
    assert_eq!((done.files, done.kept.len()), (3, 0));
    assert_eq!(fs::read(beside.join("cover.jpg")).unwrap(), b"cover.jpg");
    assert_eq!(fs::read(beside.join("cover (2).jpg")).unwrap(), b"another");
    assert!(!home.join("Extras").exists() && home.join("empty").exists());
    assert!(listed(&w).await.is_empty());
    let said: Vec<_> = w.engine().events().into_iter().filter(|e| e.text.contains("not part of")).collect();
    assert_eq!(said.len(), 2);
    assert!(w.sh().deleting.lock().is_empty() && w.sh().beside.clearing.lock().is_empty());
    w.close().await;
}

/// A file, a link or the folder of another torrent has the name: the next one is taken.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_folder_beside_is_nobody_elses() {
    let mut w = show().await;
    let dl = w.root().join("dl");
    fs::write(dl.join("Pack (extras)"), "a file").unwrap();
    assert_eq!(look(&w).await.to, Some(dl.join("Pack (extras) 2")));
    let elsewhere = w.root().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    link_folder(&dl.join("Pack (extras) 2"), &elsewhere);
    assert_eq!(look(&w).await.to, Some(dl.join("Pack (extras) 3")));
    let (torrent, _) = a_torrent(w.root(), "other", 100).await;
    add(&w, &torrent, &dl.join("Pack (extras) 3"), Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    assert_eq!(look(&w).await.to, Some(dl.join("Pack (extras) 4")));

    // So is a folder of the settings, before anything is in it.
    let w4 = dl.join("Pack (extras) 4");
    let category = |name: &str, folder: Option<PathBuf>| crate::store::Category::new(name, folder);
    type Change = Box<dyn Fn(&mut EngineSettings)>;
    let changes: [(&str, Change); 4] = [
        ("watched", Box::new({
            let watch = crate::adding::WatchFolder { folder: w4.clone(), ..Default::default() };
            move |s| s.adding.watch = vec![watch.clone()]
        })),
        ("category", Box::new({
            let one = category("A", Some(w4.clone()));
            move |s| s.categories = vec![one.clone()]
        })),
        ("in a category", Box::new({
            let both = [category("A", Some(dl.clone())), category("A/Pack (extras) 4", None)];
            move |s| s.categories = both.to_vec()
        })),
        ("completed", Box::new({
            let to = w4.clone();
            move |s| s.move_completed_to = Some(to.clone())
        })),
    ];
    for (name, change) in changes {
        let before = w.sh().store.lock().settings.clone();
        change(&mut w.sh().store.lock().settings);
        assert_eq!(look(&w).await.to, Some(dl.join("Pack (extras) 5")), "{name}");
        w.sh().store.lock().settings = before;
    }

    // Inside it a link has the place of a folder: the file stays.
    let fourth = dl.join("Pack (extras) 4");
    fs::create_dir(&fourth).unwrap();
    link_folder(&fourth.join("Subs"), &elsewhere);
    put(&w.home(), "Subs/mine.txt");
    let done = clear(&w, &look(&w).await, ExtrasWay::Move).await;
    assert_eq!(done.files, 0);
    assert!(kept(&done)[0].starts_with("Subs/mine.txt: ") && w.home().join("Subs/mine.txt").exists(), "{done:?}");
    assert!(tree(&elsewhere).is_empty());
    w.close().await;
}

/// A torrent without a folder made for it is not looked at: one of a single file, one laid straight into a folder, one
/// pointed at a folder by hand, one of Air.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_a_folder_made_for_the_torrent() {
    let mut w = show().await;
    put(&w.home(), "mine.txt");
    for root in [Root::None, Root::Found] {
        w.sh().edit_seed(&w.hash, |s| {
            s.root = Some(root);
            Ok(())
        })
        .await
        .unwrap();
        assert!(refused(&w).await.contains("no folder of its own"), "{root:?}");
    }
    let (torrent, folder) = a_torrent(w.root(), "one", 100).await;
    for (layout, kind) in [(ContentLayout::Original, Kind::Air), (ContentLayout::Subfolder, Kind::Intake)] {
        let hash = add(&w, &torrent, &folder, kind, layout).await.unwrap();
        let error = w.engine().extra_files(&hash).await.unwrap_err();
        assert!(format!("{error:#}").contains("no folder of its own"), "{kind:?}");
        w.engine().remove(&hash, false).await.unwrap();
    }
    w.close().await;
}

/// Its files by any name: in another case, with its letters in two parts, unfinished with the endings of today and of
/// before, renamed and as the torrent calls them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn its_files_by_any_name() {
    let files = &[("Café.mkv", 5000), ("b.bin", 600), ("c.bin", 700), ("d.bin", 800), ("Subs/e.srt", 900)];
    let mut w = World::listed(files, Default::default()).await;
    let home = w.home();
    w.sh().store.lock().settings.incomplete_suffix = ".later".into();
    let (b, c) = (w.index("b.bin"), w.index("c.bin"));
    w.sh().edit_seed(&w.hash, |s| {
        s.renames = [(b, vec!["Named".into(), "B here.bin".into()])].into();
        s.incomplete_suffix = Some(".now".into());
        s.suffixes_before = vec![".before".into()];
        s.only_files = Some(vec![b, c]);
        Ok(())
    })
    .await
    .unwrap();
    for rel in [
        "CAFE\u{301}.MKV", "b.bin", "Named/b HERE.bin", "c.bin.now", "d.bin.before", "subs/E.SRT.!qB", "e.srt", "c.bin.later",
        "c.bin.other",
    ] {
        put(&home, rel);
    }
    assert_eq!(listed(&w).await, ["c.bin.other", "e.srt"]);
    w.close().await;
}

/// Files it keeps in another folder for a while, which lies in its own.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn its_files_kept_apart() {
    let mut w = show().await;
    let home = w.home();
    for rel in ["apart/e1.mkv", "done/Pack/Subs/e1.srt", "mine.txt"] {
        put(&home, rel);
    }
    assert_eq!(listed(&w).await, ["apart/ 1", "done/ 1", "mine.txt"]);
    w.sh().edit_seed(&w.hash, |s| {
        s.split = Some(crate::store::Split { folder: home.join("apart"), files: [0].into() });
        s.final_folder = Some(home.join("done"));
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(listed(&w).await, ["mine.txt"]);
    assert!(w.sh().beside.looks.lock().is_empty());
    w.close().await;
}

/// The drive finds a file of the torrent by a name not known here: nothing in that folder is told apart. And one that is
/// not there by its name may be a file of just its length, renamed by hand.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_may_be_a_file_of_the_torrent() {
    let mut w = show().await;
    let home = w.home();
    fs::rename(home.join("e1.mkv"), home.join("The first one.mkv")).unwrap();
    fs::write(home.join("note.txt"), "mine").unwrap();
    fs::create_dir(home.join("Kept")).unwrap();
    fs::rename(home.join("Subs/e1.srt"), home.join("Kept/e1 (good).srt")).unwrap();
    fs::write(home.join("Kept/mine.txt"), "mine").unwrap();
    assert_eq!(listed(&w).await, ["Kept/mine.txt", "note.txt"]);
    assert_eq!(look(&w).await.left_out, 2);
    w.close().await;

    // As if the drive read a name in its own way.
    let folder = Path::new("nowhere");
    let extra = |rel: &str| Extra { rel: rel.into(), key: rel.into(), bytes: 1, modified: None };
    let of_walk = |rels: &[&str]| Walk {
        files: rels.iter().map(|r| extra(r)).collect(),
        seen: HashSet::new(),
        unread: Vec::new(),
        left_out: 0,
    };
    let real = tempfile::tempdir().unwrap();
    put(real.path(), "Subs/there.srt");
    let mut guard = Guard::new(real.path(), Arc::default()).unwrap();
    let strange = (real.path().join("Subs/there.srt"), "subs/not as it is listed".to_owned());
    guard.files.push(Known { at: vec![(folder.join("gone"), "gone".into()), strange], length: Some(50) });
    let mut walk = of_walk(&["subs/a", "subs/deep/b", "c"]);
    walk.leave_doubtful(&mut guard);
    assert_eq!(walk.files.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["c"]);
    assert_eq!(walk.left_out, 2);
}

/// The program's own files beside a download, what its records name, those of the system and of qBittorrent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_of_programs_and_of_the_system() {
    let mut w = show().await;
    let home = w.home();
    let hash = w.hash.clone();
    for rel in [
        format!(".bolttorrent/{}-1.kept", &hash[..16]),
        format!(".bolttorrent-parts/{hash}/1.part"),
        format!(".{hash}.parts"),
        "bolttorrent-renaming-1-2".into(),
        ".bolttorrent-abc".into(),
        ".unwanted/e1.mkv".into(),
        "Subs/.unwanted/x.srt".into(),
        "desktop.ini".into(),
        "Subs/Thumbs.db".into(),
        ".DS_Store".into(),
        "._e1.mkv".into(),
        "@eaDir/e1.mkv/x.jpg".into(),
        ".nfs000000000012".into(),
    ] {
        put(&home, &rel);
    }
    assert!(listed(&w).await.is_empty(), "{:?}", listed(&w).await);
    // Each once: `.bolttorrent`, its parts, what is being renamed, … and the one in `Subs`.
    assert_eq!(look(&w).await.left_out, 13);

    // Each of these would be listed, but for a record that names it.
    for rel in ["moved.bin", "to/renamed.bin", "via.bin", "dropped.bin"] {
        put(&home, rel);
    }
    assert_eq!(listed(&w).await.len(), 4);
    let state = w.sh().data_dir.clone();
    let save = |rel: &str, json: serde_json::Value| {
        fs::create_dir_all(state.join(rel).parent().unwrap()).unwrap();
        fs::write(state.join(rel), json.to_string()).unwrap();
    };
    let stamp = serde_json::to_value(journal::Stamp::at(&home.join("moved.bin")).unwrap().unwrap()).unwrap();
    let other = "1".repeat(40);
    save(
        &format!("moves/{other}.7.left"),
        serde_json::json!({"hash": other, "operation": 7, "volumes": [1, 1], "from": home, "to": w.root(), "files": [0],
            "entries": [{"rel": "moved.bin", "original": stamp, "file": 0}]}),
    );
    assert_eq!(listed(&w).await, ["dropped.bin", "to/ 1", "via.bin"]);
    save(
        &format!("renames/{other}.1.left"),
        serde_json::json!({"hash": other, "files": [{"index": 0, "folder": home, "volume": 1, "from": "a", "to": "to/renamed.bin",
            "ending": "", "via": "via.bin", "stamp": stamp}]}),
    );
    assert_eq!(listed(&w).await, ["dropped.bin"]);
    // One that cannot be read says nothing of what it names.
    save(&format!("moves/{other}.8.left"), serde_json::json!("damaged"));
    assert!(refused(&w).await.contains("Unreadable move manifest"));
    fs::remove_file(state.join(format!("moves/{other}.8.left"))).unwrap();

    // Folders things are saved in, and where copies of .torrent files go.
    for rel in ["copies/a.torrent", "films/b.mkv"] {
        put(&home, rel);
    }
    w.sh().store.lock().settings.adding.copy_torrents_to = Some(home.join("copies"));
    w.sh().store.lock().settings.move_completed_to = Some(home.join("films"));
    assert_eq!(listed(&w).await, ["dropped.bin"]);
    w.sh().store.lock().settings.move_completed_to = Some(home.clone());
    assert!(refused(&w).await.contains("Other downloads are saved in"));
    w.close().await;
}

/// What is kept of a file deleted from the disk, and its name; files nobody ticked.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_and_unticked_files() {
    let mut w = World::new(&[("a.bin", 5000), ("b.bin", 40000), ("c.bin", 9000)]).await;
    w.delete(&["b.bin"]).await.unwrap();
    assert!(w.side("b.bin").exists());
    w.settle().await;
    w.engine().set_only_files(&w.hash, vec![0]).await.unwrap();
    put(&w.home(), "b.bin");
    put(&w.home(), "mine.txt");
    assert_eq!(listed(&w).await, ["mine.txt"]);
    w.close().await;
}

/// Padding files other clients write, whatever they are called.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn padding_files() {
    let mut w = show().await;
    let (bytes, meta) = read_seed_metainfo(&w.seed()).unwrap();
    let names = names_of_own(&w.seed(), &bytes, &meta).unwrap();
    assert!(names.contains(Path::new("e1.mkv")));
    w.close().await;
    let dir = tempfile::tempdir().unwrap();
    for (name, len) in [("a", 20000), ("b", 20000)] {
        fs::create_dir_all(dir.path().join("Pad")).unwrap();
        fs::write(dir.path().join("Pad").join(name), vec![1u8; len]).unwrap();
    }
    let options = CreateTorrentOptions { piece_length: Some(16384), align_files_from: Some(1), ..Default::default() };
    let made = create_torrent(&dir.path().join("Pad"), options, &BlockingSpawner::new(1)).await.unwrap();
    let bytes = made.as_bytes().unwrap();
    let meta = Metainfo::parse(&bytes).unwrap();
    let names = names_of_own(&Seed { names: 1, ..Seed::default() }, &bytes, &meta).unwrap();
    assert!(names.len() > meta.files.len(), "{names:?}");
}

/// Another torrent inside the folder keeps its whole folder, one laid into a folder around it its files, and one that has
/// the same folder for its own makes it impossible to tell.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_of_other_torrents() {
    let mut w = show().await;
    let home = w.home();
    put(&home, "mine.txt");
    for (kind, name) in [(Kind::Intake, "inside"), (Kind::Air, "air")] {
        let (torrent, from) = a_torrent(w.root(), name, 300).await;
        let there = home.join(name);
        fs::create_dir(&there).unwrap();
        fs::copy(from.join(format!("{name}.bin")), there.join(format!("{name}.bin"))).unwrap();
        put(&there, "beside it.txt");
        assert_eq!(listed(&w).await, [format!("{name}/ 2"), "mine.txt".into()]);
        let hash = add(&w, &torrent, &there, kind, ContentLayout::NoSubfolder).await.unwrap();
        assert_eq!(listed(&w).await, ["mine.txt"], "{kind:?}");
        assert_eq!(look(&w).await.left_out, 1);

        // Removed a moment ago: it can come back.
        w.engine().remove_many(vec![hash.clone()], false, true).await.unwrap();
        assert_eq!(listed(&w).await, ["mine.txt"], "{kind:?}");
        w.sh().let_go_of(&hash);
        assert_eq!(listed(&w).await.len(), 2);
        fs::remove_dir_all(&there).unwrap();
    }

    // Straight in the same folder: by its names, an unfinished one too.
    let (torrent, _) = a_torrent(w.root(), "laid", 300).await;
    let hash = add(&w, &torrent, &home, Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    put(&home, "laid.bin.!qB");
    assert_eq!(listed(&w).await, ["mine.txt"]);
    // Its .torrent cannot be read: nothing is known of its files.
    let file = w.sh().seed(&hash).unwrap().torrent_file;
    fs::remove_file(&file).unwrap();
    w.sh().metadata.lock().remove(&hash);
    assert!(refused(&w).await.contains("has its files in this folder too"));
    w.sh().store.lock().seeds.retain(|s| s.info_hash != hash);

    // Its own folder is this one, or around it.
    let (torrent, _) = a_torrent(w.root(), "Pack", 310).await;
    let hash = add(&w, &torrent, &w.root().join("dl"), Kind::Intake, ContentLayout::Subfolder).await.unwrap();
    assert_eq!(w.sh().seed(&hash).unwrap().folder, home);
    assert!(refused(&w).await.contains("has its files in this folder too"));
    w.sh().edit_seed(&hash, |s| {
        s.folder = w.root().join("dl");
        Ok(())
    })
    .await
    .unwrap();
    assert!(refused(&w).await.contains("has its files in this folder too"));
    w.close().await;
}

/// This folder by the address of a share of this very computer, or None where it has none (`C$` is for administrators).
#[cfg(windows)]
fn shared(computer: &str, folder: &Path) -> Option<PathBuf> {
    let real = fs::canonicalize(folder).unwrap();
    let (drive, rest) = real.to_str().unwrap().trim_start_matches(r"\\?\").split_once(':').unwrap();
    let there = PathBuf::from(format!(r"\\{computer}\{drive}${rest}"));
    let is_there = there.is_dir();
    if !is_there {
        println!("{} does not answer: nothing is checked by it", there.display());
    }
    is_there.then_some(there)
}

/// Another torrent has the same folder, one in it or one around it by another address: a share by the name of its
/// computer, by its number, and the folder itself.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn another_torrent_by_another_address() {
    let mut w = show().await;
    let home = w.home();
    for rel in ["mine.txt", "theirs/theirs.bin", "theirs/beside it.txt", "laid.bin"] {
        put(&home, rel);
    }
    let (Some(named), Some(numbered)) = (shared("localhost", &home), shared("127.0.0.1", &home)) else {
        return w.close().await;
    };
    let (theirs, _) = a_torrent(w.root(), "theirs", 300).await;
    let (laid, _) = a_torrent(w.root(), "laid", 300).await;
    let inside = add(&w, &theirs, &home.join("theirs"), Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    let straight = add(&w, &laid, &home, Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    let put_at = |hash: &str, folder: PathBuf| {
        let mut store = w.sh().store.lock();
        let seed = store.seeds.iter_mut().find(|s| s.info_hash == hash).unwrap();
        // The folder for its parts stays behind, and would be somebody's too.
        (seed.folder, seed.parts) = (folder, None);
    };
    for ours in [&home, &named, &numbered] {
        put_at(&w.hash, ours.clone());
        for other in [&home, &named, &numbered] {
            put_at(&inside, other.join("theirs"));
            put_at(&straight, other.clone());
            assert_eq!(listed(&w).await, ["mine.txt"], "{} and {}", ours.display(), other.display());
            // Not there yet: its folder will be.
            put_at(&inside, other.join("later/theirs"));
            assert_eq!(listed(&w).await, ["mine.txt", "theirs/ 2"]);
            let guard = w.sh().guard(&w.seed(), Arc::default(), &CancellationToken::new());
            assert!(guard.unwrap().shut.contains("later/theirs"));
        }
        // On its way to this folder, or a folder of the settings.
        put_at(&inside, w.root().join("made"));
        put_at(&straight, w.root().join("made"));
        w.sh().moving.lock().insert(inside.clone(), named.join("theirs"));
        assert_eq!(listed(&w).await, ["laid.bin", "mine.txt"]);
        w.sh().moving.lock().clear();
        w.sh().store.lock().settings.adding.copy_torrents_to = Some(numbered.join("theirs"));
        assert_eq!(listed(&w).await, ["laid.bin", "mine.txt"]);
        // The place for what is moved is somebody's.
        let beside = numbered.parent().unwrap().join("Pack (extras)");
        w.sh().store.lock().settings.adding.copy_torrents_to = Some(beside);
        assert!(look(&w).await.to.unwrap().ends_with("Pack (extras) 2"));
        w.sh().store.lock().settings.adding.copy_torrents_to = None;
    }

    // Its own folder is this one.
    put_at(&w.hash, home.clone());
    for other in [&named, &numbered] {
        put_at(&inside, other.clone());
        w.sh().store.lock().seeds.iter_mut().find(|s| s.info_hash == inside).unwrap().root = Some(Root::Own);
        assert!(refused(&w).await.contains("has its files in this folder too"));
    }

    // One on a share that does not answer: told of only when this one is on no share.
    put_at(&inside, r"\\127.0.0.1\no such share of bolttorrent\theirs".into());
    assert_eq!(listed(&w).await, ["laid.bin", "mine.txt", "theirs/ 2"]);
    put_at(&w.hash, named.clone());
    assert!(refused(&w).await.contains("does not answer and may be this folder by another address"));
    w.close().await;
}

/// Shares that lie in one another: the path of neither leads to the other, and only the folders tell.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_share_inside_another_one() {
    let mut w = show().await;
    let (home, dl) = (w.home(), w.root().join("dl"));
    for rel in ["mine.txt", "Sub/theirs.bin", "Sub/deep/theirs.bin", "laid.bin"] {
        put(&home, rel);
    }
    let (theirs, _) = a_torrent(w.root(), "theirs", 300).await;
    let hash = add(&w, &theirs, &home.join("Sub"), Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    // The other one is on a share of a folder in this one.
    let inner = share(&w, "inner", &home.join("Sub"), None);
    put_at(&w, &hash, &inner);
    assert_eq!(listed(&w).await, ["laid.bin", "mine.txt"]);
    put_at(&w, &hash, &inner.join("deep"));
    assert_eq!(listed(&w).await, ["Sub/theirs.bin", "laid.bin", "mine.txt"]);

    // Who comes to such a folder after the last look keeps its files.
    put_at(&w, &hash, &w.root().join("made"));
    let asked = look(&w).await;
    assert_eq!(asked.files, 4);
    let (sh, of) = (w.sh().clone(), hash.clone());
    HOOKS.lock().push((
        w.hash.clone(),
        Box::new(move || {
            sh.store.lock().seeds.iter_mut().find(|s| s.info_hash == of).unwrap().folder = inner.clone();
        }),
    ));
    let mut some = asked.clone();
    some.lines.retain(|l| l.path.starts_with("Sub"));
    let done = clear(&w, &some, ExtrasWay::Delete).await;
    assert_eq!((done.files, done.kept.len()), (0, 2), "{done:?}");
    assert!(home.join("Sub/theirs.bin").exists());

    // This one is on a share inside the folder the other one is laid into: its files are named with more folders.
    let outer = share(&w, "outer", &dl, None);
    put_at(&w, &w.hash, &outer.join("Pack"));
    put_at(&w, &hash, w.root());
    let mut meta = (*w.sh().metainfo(&hash).unwrap()).clone();
    meta.files[0].path = ["dl", "Pack", "laid.bin"].map(str::to_owned).to_vec();
    w.sh().metadata.lock().insert(hash.clone(), Arc::new(meta));
    assert_eq!(listed(&w).await, ["Sub/ 2", "mine.txt"]);
    w.sh().store.lock().seeds.iter_mut().find(|s| s.info_hash == hash).unwrap().root = Some(Root::Own);
    assert!(refused(&w).await.contains("has its files in this folder too"));
    forget(&w);
    w.close().await;
}

/// Samba gives a folder another number, and its drive too, in a share that begins elsewhere. When it was made is the same.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shares_that_number_a_folder_anew() {
    let mut w = show().await;
    let home = w.home();
    // Two folders are told apart by when they were made, and the clock of a drive may stand still for 16 ms.
    tokio::time::sleep(Duration::from_millis(60)).await;
    for rel in ["mine.txt", "Sub/theirs.bin", "Sub/beside it.txt"] {
        put(&home, rel);
    }
    let (theirs, _) = a_torrent(w.root(), "theirs", 300).await;
    let hash = add(&w, &theirs, &home.join("Sub"), Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    let tank = share(&w, "tank", &w.root().join("dl"), Some(1));
    let media = share(&w, "media", &home.join("Sub"), Some(2));
    let whole = share(&w, "whole", &home, Some(3));
    tokio::time::sleep(Duration::from_millis(60)).await;
    fs::create_dir(w.root().join("made elsewhere")).unwrap();
    let other = share(&w, "other", &w.root().join("made elsewhere"), Some(4));
    put_at(&w, &w.hash, &tank.join("Pack"));
    put_at(&w, &hash, &other);
    assert_eq!(listed(&w).await, ["Sub/ 2", "mine.txt"]);
    put_at(&w, &hash, &media);
    assert_eq!(listed(&w).await, ["mine.txt"]);
    put_at(&w, &hash, &whole);
    assert!(refused(&w).await.contains("by another network address"));
    forget(&w);
    w.close().await;
}

/// A drive of this computer and a mount that shows the same files with numbers of its own, as mergerfs does: nothing says
/// that they are one, so what may be a file of the other torrent is left out. Two such mounts do not tell at all.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_mount_over_a_drive_of_this_computer() {
    let mut w = show().await;
    let home = w.home();
    let (theirs, from) = a_torrent(w.root(), "theirs", 300).await;
    let hash = add(&w, &theirs, &home, Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    for rel in ["mine.txt", "Sub/theirs.bin", "theirs.bin.!qB"] {
        put(&home, rel);
    }
    fs::copy(from.join("theirs.bin"), home.join("theirs.bin")).unwrap();
    let pool = share(&w, "pool", &w.root().join("dl"), Some(1));
    for (ours, other) in [(home.clone(), pool.join("Pack")), (pool.join("Pack"), home.clone())] {
        put_at(&w, &w.hash, &ours);
        put_at(&w, &hash, &other);
        // Of another length it is not that file.
        assert_eq!(listed(&w).await, ["Sub/ 1", "mine.txt"], "{}", ours.display());
        assert_eq!(look(&w).await.left_out, 2);
    }
    let second = share(&w, "second", &w.root().join("dl"), Some(2));
    put_at(&w, &hash, &second.join("Pack"));
    assert!(refused(&w).await.contains("network and FUSE mounts do not tell"));
    forget(&w);
    w.close().await;
}

/// A folder above the torrent's that does not let itself be asked says nothing against the folders of this computer. Who
/// has files in the torrent's folder by way of one above it is seen all the same, and so it is when that is a share itself.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_folder_above_that_denies_access() {
    let mut w = show().await;
    let (home, dl) = (w.home(), w.root().join("dl"));
    put(&home, "mine.txt");
    put(&home, "laid.bin");
    let (laid, _) = a_torrent(w.root(), "laid", 300).await;
    let hash = add(&w, &laid, &home, Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    let outer = share(&w, "outer", &dl, None);
    let bare = share(&w, "bare", &home, None);
    crate::disk::TELLS.lock().push((outer.clone(), None));
    for ours in [outer.join("Pack"), bare] {
        put_at(&w, &w.hash, &ours);
        put_at(&w, &hash, &w.root().join("made"));
        assert_eq!(listed(&w).await, ["laid.bin", "mine.txt"], "{}", ours.display());
        let was = w.sh().metainfo(&hash).unwrap();
        let mut meta = (*was).clone();
        meta.files[0].path = ["Pack", "laid.bin"].map(str::to_owned).to_vec();
        w.sh().metadata.lock().insert(hash.clone(), Arc::new(meta));
        put_at(&w, &hash, &dl);
        assert_eq!(listed(&w).await, ["mine.txt"], "{}", ours.display());
        w.sh().metadata.lock().insert(hash.clone(), was);
    }
    forget(&w);
    w.close().await;
}

/// Drives that are away are asked once in a look and side by side, however many torrents are on them, and nothing else is
/// asked of them.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn torrents_on_drives_that_are_away() {
    const TAKES: Duration = Duration::from_millis(1500);
    let mut w = show().await;
    put(&w.home(), "mine.txt");
    let drives = ["away", "gone"].map(|name| drive_away(&w, name, TAKES));
    let meta = w.sh().metainfo(&w.hash).unwrap();
    for n in 0..20 {
        let hash = format!("{n:040}");
        w.sh().metadata.lock().insert(hash.clone(), meta.clone());
        let folder = drives[n % 2].join(format!("{n}"));
        w.sh().store.lock().seeds.push(Seed { info_hash: hash, folder, kind: Kind::Intake, ..Seed::default() });
    }
    let begun = Instant::now();
    let (asked, lines) = questions(&drives[0], listed(&w)).await;
    assert_eq!((asked, lines), (0, vec!["mine.txt".to_owned()]));
    assert!(begun.elapsed() < TAKES * 2, "{:?}", begun.elapsed());
    assert_eq!(drives.each_ref().map(|d| times(d)), [1, 1]);
    // On a share itself, it may be theirs.
    let outer = share(&w, "outer", &w.root().join("dl"), None);
    put_at(&w, &w.hash, &outer.join("Pack"));
    #[cfg(unix)]
    assert!(refused(&w).await.contains("does not answer and may be this folder by another address"));
    // On Windows a drive with a letter is not one.
    #[cfg(windows)]
    assert_eq!(listed(&w).await, ["mine.txt"]);
    forget(&w);
    w.close().await;
}

/// Neither who closes the window nor the end of the program waits for such a drive.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nobody_waits_for_a_drive_that_is_away() {
    const SOON: Duration = Duration::from_secs(10);
    let mut w = show().await;
    put(&w.home(), "mine.txt");
    let asked = look(&w).await;
    let away = drive_away(&w, "away", Duration::from_secs(40));
    w.sh().moving.lock().insert("2".repeat(40), away.join("theirs"));
    let begins = async || {
        while times(&away) == 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let looks = tokio::spawn(w.engine().extra_files(&w.hash));
    begins().await;
    w.engine().stop_looking(&w.hash);
    let error = tokio::time::timeout(SOON, looks).await.unwrap().unwrap().unwrap_err();
    assert!(format!("{error:#}").contains("The search of the folder was stopped"));
    let clears = tokio::spawn(w.engine().clear_extras(&w.hash, asked.lines.clone(), ExtrasWay::Delete, mode_of(&asked), false));
    begins().await;
    assert!(w.engine().moves_running());
    tokio::time::timeout(SOON, w.engine().shutdown()).await.unwrap();
    clears.await.unwrap().unwrap_err();
    assert!(w.home().join("mine.txt").exists());
    forget(&w);
    w.close().await;
}

/// A look that takes no step is given up, and one that goes on is not, however long it takes.
#[tokio::test]
async fn a_look_that_stands_still_is_given_up() {
    let (stop, pulse) = (CancellationToken::new(), Arc::new(Pulse::default()));
    let watch = || Some((pulse.clone(), Duration::from_secs(2)));
    pulse.asks(Path::new("the share"));
    let (ends, over) = std::sync::mpsc::channel();
    let stands = move |stop: &CancellationToken| {
        while !stop.is_cancelled() {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(ends.send(())?)
    };
    let error = apart(&stop, watch(), stands).await.unwrap_err();
    assert_eq!(error.to_string(), "the share does not answer, so what else is there cannot be told apart");
    over.recv_timeout(Duration::from_secs(10)).expect("its thread hears that nobody waits any more");
    let of = pulse.clone();
    let goes_on = move |_: &CancellationToken| {
        for _ in 0..40 {
            of.asks(Path::new("the share"));
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(7)
    };
    assert_eq!(apart(&stop, watch(), goes_on).await.unwrap(), 7);
}

/// A torrent saved straight in `/`, the folder around every other one.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_torrent_in_the_root() {
    let mut w = show().await;
    put(&w.home(), "mine.txt");
    let (torrent, folder) = a_torrent(w.root(), "rooted", 300).await;
    let hash = add(&w, &torrent, &folder, Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    w.sh().store.lock().seeds.iter_mut().find(|s| s.info_hash == hash).unwrap().folder = "/".into();
    assert_eq!(listed(&w).await, ["mine.txt"]);
    let real = fs::canonicalize(w.home()).unwrap().join("mine.txt");
    let mut meta = (*w.sh().metainfo(&hash).unwrap()).clone();
    meta.files[0].path = real.to_str().unwrap().split('/').skip(1).map(str::to_owned).collect();
    w.sh().metadata.lock().insert(hash.clone(), Arc::new(meta));
    assert!(listed(&w).await.is_empty());
    w.sh().store.lock().seeds.iter_mut().find(|s| s.info_hash == hash).unwrap().root = Some(Root::Own);
    assert!(refused(&w).await.contains("has its files in this folder too"));
    w.close().await;
}

/// Files on their way out with a removed torrent, and files from links, with the ending they have meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_on_their_way_and_files_from_links() {
    let w = show().await;
    let home = w.home();
    for rel in ["mine.txt", "going.bin", "link.iso.part", "sub/done.iso"] {
        put(&home, rel);
    }
    let mut meta = (*w.sh().metainfo(&w.hash).unwrap()).clone();
    meta.files = vec![PreviewFile { index: 0, path: vec!["going.bin".into()], length: 1 }];
    let going = placing::Going { folder: home.clone(), meta: Arc::new(meta), name: "x".into(), pace: Arc::default() };
    w.sh().deleting.lock().insert("2".repeat(40), going);
    assert_eq!(listed(&w).await, ["link.iso.part", "mine.txt", "sub/ 1"]);
    let hash = w.hash.clone();
    let mut w = w;
    w.close().await;
    let direct = |id: &str, name: &str, folder: PathBuf| {
        serde_json::json!({"id": id, "url": "http://example.com/x", "name": name, "folder": folder, "ending": ".part",
            "added_unix": 1, "paused": "manual"})
    };
    let list = serde_json::json!({"downloads": [direct("a", "link.iso", home.clone()), direct("b", "done.iso", home.join("sub"))]});
    fs::write(w.root().join("state/direct.json"), list.to_string()).unwrap();
    w.engine_again();
    assert_eq!(w.hash, hash);
    assert_eq!(w.sh().directs.all_paths().len(), 4, "the list of links was read");
    assert_eq!(listed(&w).await, ["going.bin", "mine.txt"]);
    w.close().await;
}

/// Nothing is looked for behind a link or on another drive, and none of them is offered.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn links_and_drives() {
    let mut w = show().await;
    let (home, elsewhere) = (w.home(), w.root().join("elsewhere"));
    put(&elsewhere, "precious.txt");
    put(&home, "Mine/a.txt");
    link_folder(&home.join("linked"), &elsewhere);
    link_folder(&home.join("Mine").join("linked"), &elsewhere);
    put(&home, "drive/on it.txt");
    MOUNTS.lock().push((home.join("drive"), true));
    assert_eq!(listed(&w).await, ["Mine/ 1"]);
    assert_eq!(look(&w).await.left_out, 3);
    let done = clear(&w, &look(&w).await, ExtrasWay::Delete).await;
    assert_eq!((done.files, done.kept.len()), (1, 0));
    assert!(elsewhere.join("precious.txt").exists() && home.join("Mine/linked").exists());
    assert!(home.join("linked").exists() && home.join("drive/on it.txt").exists());

    // A folder becomes a link between the look and the yes.
    put(&home, "Later/precious.txt");
    fs::write(elsewhere.join("precious.txt"), "Later/precious.txt").unwrap();
    let asked = look(&w).await;
    fs::remove_dir_all(home.join("Later")).unwrap();
    link_folder(&home.join("Later"), &elsewhere);
    let done = clear(&w, &asked, ExtrasWay::Delete).await;
    assert_eq!((done.files, done.kept.len()), (0, 1));
    assert!(elsewhere.join("precious.txt").exists());
    MOUNTS.lock().retain(|(drive, _)| *drive != home.join("drive"));
    w.close().await;
}

/// What changed, went or became somebody's since it was told of is left alone and named. A folder with one more file in
/// it is not what was said yes to.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_changed_meanwhile_stays() {
    let mut w = show().await;
    let home = w.home();
    for rel in ["grown.txt", "gone.txt", "same.txt", "Mine/a.txt", "dated.txt"] {
        put(&home, rel);
    }
    let (torrent, from) = a_torrent(w.root(), "new", 300).await;
    fs::copy(from.join("new.bin"), home.join("new.bin")).unwrap();
    let asked = look(&w).await;
    assert_eq!(asked.files, 6);
    fs::write(home.join("grown.txt"), "more than before").unwrap();
    fs::remove_file(home.join("gone.txt")).unwrap();
    put(&home, "Mine/b.txt");
    let old = SystemTime::now() - Duration::from_secs(9000);
    fs::File::options().write(true).open(home.join("dated.txt")).unwrap().set_modified(old).unwrap();
    add(&w, &torrent, &home, Kind::Intake, ContentLayout::NoSubfolder).await.unwrap();
    let done = clear(&w, &asked, ExtrasWay::Delete).await;
    assert_eq!(done.files, 1, "{done:?}");
    let kept = kept(&done);
    assert!(kept.contains(&format!("gone.txt: {GONE}")), "{kept:?}");
    for rel in ["grown.txt", "Mine", "dated.txt", "new.bin"] {
        assert!(kept.contains(&format!("{rel}: {CHANGED}")), "{rel}: {kept:?}");
    }
    assert!(!home.join("same.txt").exists());
    for rel in ["grown.txt", "Mine/a.txt", "Mine/b.txt", "dated.txt", "new.bin"] {
        assert!(home.join(rel).exists(), "{rel}");
    }
    w.close().await;
}

/// The names are reserved before it is looked whose they are: a torrent that came in just before keeps its file, and none
/// can come after that. Nothing else is done with the torrent meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn nothing_comes_in_between() {
    let mut w = show().await;
    let home = w.home();
    put(&home, "theirs.bin");
    put(&home, "mine.txt");
    let asked = look(&w).await;
    let (sh, hash) = (w.sh().clone(), w.hash.clone());
    let (told, hear) = std::sync::mpsc::channel();
    let (folder, of) = (home.clone(), hash.clone());
    HOOKS.lock().push((
        hash.clone(),
        Box::new(move || {
            let meta = sh.metainfo(&of).unwrap();
            let mut new = (*meta).clone();
            new.files = vec![PreviewFile { index: 0, path: vec!["mine.txt".into()], length: 8 }];
            told.send(format!("{:#}", sh.ensure_not_deleting(&folder, &new).unwrap_err())).unwrap();
            told.send(format!("{:#}", sh.ensure_drop_over(&of).unwrap_err())).unwrap();
            told.send(format!("{:#}", sh.ensure_not_clearing(&of).unwrap_err())).unwrap();
            // One that was let in a moment before.
            new.info_hash = "3".repeat(40);
            new.files[0].path = vec!["theirs.bin".into()];
            let seed = Seed {
                info_hash: new.info_hash.clone(),
                folder: folder.clone(),
                root: Some(Root::None),
                kind: Kind::Intake,
                ..Seed::default()
            };
            sh.metadata.lock().insert(new.info_hash.clone(), Arc::new(new));
            sh.store.lock().seeds.push(seed);
        }),
    ));
    let done = clear(&w, &asked, ExtrasWay::Delete).await;
    assert_eq!((done.files, kept(&done)), (1, vec![format!("theirs.bin: {TAKEN}")]));
    assert!(home.join("theirs.bin").exists() && !home.join("mine.txt").exists());
    assert!(hear.recv().unwrap().contains("still being deleted"));
    assert!(hear.recv().unwrap().contains("are being moved or deleted"));
    assert!(hear.recv().unwrap().contains("are being moved or deleted"));
    w.sh().store.lock().seeds.retain(|s| s.info_hash == hash);

    // And the other way round.
    w.sh().moving.lock().insert(hash.clone(), home.clone());
    assert!(refused(&w).await.contains("being moved"));
    assert!(w.engine().clear_extras(&hash, asked.lines.clone(), ExtrasWay::Delete, RemoveMode::Delete, false).await.is_err());
    w.sh().moving.lock().clear();
    w.sh().beside.clearing.lock().insert(hash.clone());
    assert!(w.engine().remove(&hash, true).await.is_err());
    assert!(w.engine().move_storage(&hash, w.root().join("there")).await.is_err());
    assert!(w.engine().rename_files(&hash, [(0, "x.mkv".to_owned())].into()).await.is_err());
    w.sh().beside.clearing.lock().clear();
    assert!(home.join("e1.mkv").exists());
    w.close().await;
}

/// The Recycle Bin gets them when the settings say so, and a drive without one is refused before anything is done.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn into_the_recycle_bin() {
    let mut w = show().await;
    let (home, bin) = (w.home(), w.root().join("bin"));
    put(&home, "Mine/a.txt");
    put(&home, "b.txt");
    w.sh().store.lock().settings.adding.remove_mode = RemoveMode::RecycleBin;
    TEST_BINS.lock().push((home.clone(), None));
    let asked = look(&w).await;
    assert!(asked.to_bin);
    let delete = |mode| w.engine().clear_extras(&w.hash, asked.lines.clone(), ExtrasWay::Delete, mode, true);
    let error = delete(mode_of(&asked)).await.unwrap_err();
    assert!(format!("{error:#}").contains("without a Recycle Bin") && home.join("b.txt").exists());
    TEST_BINS.lock().retain(|(root, _)| *root != home);
    TEST_BINS.lock().push((home.clone(), Some(bin.clone())));
    // The settings are not what they were when the question was asked.
    let set = |sh: &Shared, mode| sh.store.lock().settings.adding.remove_mode = mode;
    set(w.sh(), RemoveMode::Delete);
    let error = delete(mode_of(&asked)).await.unwrap_err();
    assert!(format!("{error:#}").contains("have changed meanwhile"), "{error:#}");
    set(w.sh(), RemoveMode::RecycleBin);
    assert!(delete(RemoveMode::Delete).await.is_err());
    assert!(home.join("b.txt").exists() && home.join("Mine/a.txt").exists());
    // Something has the place of one in the bin: it stays and is named.
    fs::create_dir_all(bin.join("b.txt/in the way")).unwrap();
    let done = clear(&w, &asked, ExtrasWay::Delete).await;
    assert_eq!((done.files, done.kept.len(), done.to), (1, 1, None));
    assert!(done.kept[0].starts_with("b.txt: ") && home.join("b.txt").exists());
    assert_eq!(fs::read(bin.join("Mine/a.txt")).unwrap(), b"Mine/a.txt");
    assert!(!home.join("Mine").exists());
    TEST_BINS.lock().retain(|(root, _)| *root != home);
    w.close().await;
}

/// Another program has a file open: it stays and is named, and the others go.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_open_elsewhere_stays() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let mut w = show().await;
    let home = w.home();
    for way in [ExtrasWay::Move, ExtrasWay::Delete] {
        put(&home, "Mine/open.txt");
        put(&home, "Mine/free.txt");
        // Others may read it, and neither delete nor rename it.
        let open = fs::OpenOptions::new().read(true).share_mode(1).open(home.join("Mine/open.txt")).unwrap();
        let done = clear(&w, &look(&w).await, way).await;
        assert_eq!((done.files, done.kept.len()), (1, 1), "{way:?}");
        assert!(kept(&done)[0].starts_with("Mine/open.txt: "));
        assert!(home.join("Mine/open.txt").exists() && !home.join("Mine/free.txt").exists());
        drop(open);
    }
    w.close().await;
}

/// On Windows `e1.mkv.` asked for by its name is `e1.mkv`.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_name_windows_reads_as_another() {
    let mut w = show().await;
    let home = w.home();
    let real = fs::canonicalize(&home).unwrap();
    for name in ["e1.mkv.", "Subs ", "other.txt. "] {
        fs::write(real.join(name), "x").unwrap();
    }
    let found = look(&w).await;
    assert_eq!((found.lines.len(), found.unread.len()), (0, 3), "{found:?}");
    for name in ["e1.mkv.", "Subs ", "other.txt. "] {
        fs::remove_file(real.join(name)).unwrap();
    }
    w.close().await;
}

/// A folder that cannot be read is told of, and one of the torrent that is away is no empty one.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_cannot_be_read_is_told() {
    let mut w = show().await;
    let home = w.home();
    put(&home, "Closed/a.txt");
    let closed = home.join("Closed");
    #[cfg(windows)]
    let rights = |to: &[&str]| {
        assert!(std::process::Command::new("icacls").arg(&closed).args(to).output().unwrap().status.success());
    };
    #[cfg(windows)]
    rights(&["/deny", "*S-1-1-0:(RD)"]);
    #[cfg(unix)]
    let rights = |mode: u32| {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&closed, fs::Permissions::from_mode(mode)).unwrap();
    };
    #[cfg(unix)]
    rights(0);
    // An administrator of a Linux computer reads everything.
    if fs::read_dir(&closed).is_err() {
        let found = look(&w).await;
        assert!(found.lines.is_empty());
        assert_eq!(found.unread, [PathBuf::from("Closed")]);
    }
    #[cfg(windows)]
    rights(&["/remove:d", "*S-1-1-0"]);
    #[cfg(unix)]
    rights(0o755);
    assert_eq!(listed(&w).await, ["Closed/ 1"]);
    fs::rename(&home, w.root().join("away")).unwrap();
    assert!(refused(&w).await.contains("Is its drive connected?"));
    w.close().await;
}

/// Paths longer than Windows takes as they are, there and on the way out.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn long_paths() {
    let mut w = show().await;
    let long: String = ["a folder with quite a long name ".trim_end(); 9].join("/");
    let rel = format!("{long}/a file.txt");
    put(&w.home(), &rel);
    let done = clear(&w, &look(&w).await, ExtrasWay::Move).await;
    assert_eq!((done.files, done.kept.len()), (1, 0), "{done:?}");
    let to = done.to.unwrap();
    assert!(to.join(&rel).as_os_str().len() > 280 && to.join(&rel).exists());
    assert!(!w.home().join("a folder with quite a long name").exists());
    // Back, and off the disk.
    fs::rename(to.join("a folder with quite a long name"), w.home().join("back")).unwrap();
    let done = clear(&w, &look(&w).await, ExtrasWay::Delete).await;
    assert_eq!((done.files, done.kept.len()), (1, 0), "{done:?}");
    assert!(!w.home().join("back").exists());
    w.close().await;
}

/// Of very many only so many are told of, and a look can be stopped.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn very_many() {
    let mut w = show().await;
    for n in 0..MOST_LINES + 30 {
        fs::write(w.home().join(format!("{n:05}.txt")), "x").unwrap();
    }
    let found = look(&w).await;
    assert_eq!((found.lines.len(), found.more, found.files), (MOST_LINES, 30, MOST_LINES as u64 + 30));
    let stop = CancellationToken::new();
    stop.cancel();
    let error = w.sh().look_in(&w.seed(), &stop).await.err().unwrap();
    assert!(format!("{error:#}").contains("stopped"));
    let done = clear(&w, &found, ExtrasWay::Delete).await;
    assert_eq!((done.files, done.kept.len()), (MOST_LINES as u64, 0));
    assert_eq!(look(&w).await.files, 30);
    w.close().await;
}

/// After a check somebody asked for there is an answer with what lies beside, and none when there is nothing, or when the
/// torrent went meanwhile.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_check_tells_of_them() {
    let mut w = World::new(SHOW).await;
    let engine = w.engine().clone();
    let check = || {
        let (engine, hash) = (engine.clone(), w.hash.clone());
        tokio::spawn(async move { engine.check_and_look(&hash).await })
    };
    let first = check();
    while !first.is_finished() {
        w.settle().await;
    }
    assert_eq!(first.await.unwrap().unwrap(), None);
    put(&w.home(), "mine.txt");
    let second = check();
    while !second.is_finished() {
        w.settle().await;
    }
    let found = second.await.unwrap().unwrap().unwrap();
    assert_eq!((found.files, found.lines[0].path.as_path()), (1, Path::new("mine.txt")));
    assert!(w.sh().beside.checks.lock().is_empty());

    let wait = w.sh().beside.wait_for_check(&w.hash);
    w.sh().beside.check_is_over(&w.hash);
    assert!(w.sh().beside.checks.lock().contains_key(&w.hash), "one that ended before it began");
    engine.remove(&w.hash, false).await.unwrap();
    assert!(wait.await.is_err());
    drop(engine);
    w.close().await;
}
