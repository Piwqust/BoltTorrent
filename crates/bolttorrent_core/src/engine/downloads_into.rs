//! The folders that downloads go into. yt-dlp and ffmpeg run and load what lies beside them, under many names that change
//! with their versions, so neither is used out of such a folder, whatever is in it now (issue #227). Nothing of a folder
//! is read for that: the list and the settings say where downloads go.

use super::{paths::names_in, *};
use crate::category::DownloadPath;

/// What the list and the settings say, as they say it. Equal ones need no second look at the disk.
#[derive(Default, PartialEq)]
pub(super) struct FoldersSaid {
    /// Anything that is downloaded may land right in these.
    whole: HashSet<PathBuf>,
    /// The torrents by the folders their files are rooted in: which of the folders below have files the torrent says.
    of_torrents: HashMap<PathBuf, Vec<String>>,
}

/// The same with where the links of each folder lead.
pub(super) struct DownloadFolders<'a> {
    sh: &'a Shared,
    whole: HashSet<PathBuf>,
    roots: Vec<(PathBuf, String)>,
}

fn key_of(path: &Path) -> PathBuf {
    path_key(path).unwrap_or_else(|_| normalize_path_case(path.as_os_str()))
}

impl Shared {
    /// Asks no disk.
    pub(super) fn folders_said(&self) -> FoldersSaid {
        let mut whole: HashSet<PathBuf> = self.directs.folders().into_iter().collect();
        let mut of_torrents: HashMap<PathBuf, Vec<String>> = HashMap::new();
        {
            let store = self.store.lock();
            let s = &store.settings;
            whole.extend([&s.adding.save_path, &s.incomplete_folder, &s.move_completed_to].into_iter().flatten().cloned());
            whole.extend(s.adding.watch.iter().filter_map(|w| w.save_path.clone()));
            for c in &s.categories {
                // One inside another has a folder in that of the other.
                whole.extend(crate::adding::category_folder(&s.categories, &c.name, None));
                if let DownloadPath::Folder(own) = &c.rules.download_path {
                    whole.insert(own.clone());
                }
            }
            for seed in &store.seeds {
                // Where its files are, those it keeps apart, and where all of them go once it is done.
                let goes = seed.final_folder.as_ref().map(|base| [seed.content_in(true, base), seed.content_in(false, base)]);
                let folders = std::iter::once(seed.folder.clone()).chain(seed.split.as_ref().map(|s| s.folder.clone()));
                for folder in folders.chain(goes.into_iter().flatten()).collect::<HashSet<_>>() {
                    of_torrents.entry(folder).or_default().push(seed.info_hash.clone());
                }
            }
        }
        for (hash, folder) in self.moving.lock().iter() {
            of_torrents.entry(folder.clone()).or_default().push(hash.clone());
        }
        FoldersSaid { whole, of_torrents }
    }

    /// Asks the disk once for each folder there is, for where its links lead.
    pub(super) fn downloads_into(&self) -> DownloadFolders<'_> {
        let FoldersSaid { whole, of_torrents } = self.folders_said();
        let roots = of_torrents.into_iter().flat_map(|(folder, hashes)| {
            let key = key_of(&folder);
            hashes.into_iter().map(move |hash| (key.clone(), hash))
        });
        DownloadFolders { sh: self, whole: whole.iter().map(|f| key_of(f)).collect(), roots: roots.collect() }
    }
}

impl DownloadFolders<'_> {
    /// Downloads go right into `folder`.
    pub(super) fn have(&self, folder: &Path) -> bool {
        let key = key_of(folder);
        self.whole.contains(&key) || self.files_in(&key, |parent| parent == key)
    }

    /// Or anywhere below it.
    fn have_below(&self, folder: &Path) -> bool {
        let key = key_of(folder);
        self.whole.iter().chain(self.roots.iter().map(|(root, _)| root)).any(|f| f.starts_with(&key))
            || self.files_in(&key, |parent| parent.starts_with(&key))
    }

    /// A torrent rooted in `key` or over it has a file in a folder that `fits`.
    fn files_in(&self, key: &Path, fits: impl Fn(&Path) -> bool) -> bool {
        self.roots.iter().filter(|(root, _)| key.starts_with(root)).any(|(root, hash)| {
            let meta = self.sh.metainfo(hash).or_else(|_| {
                let seed = self.sh.seed(hash)?;
                read_seed_metainfo(&seed).map(|(_, meta)| Arc::new(meta))
            });
            match meta {
                Ok(meta) => names_in(root, &meta).any(|file| file.parent().is_some_and(&fits)),
                // Where its files are not known, they are right in its folder: a whole drive below it is not theirs.
                Err(_) => root == key,
            }
        })
    }

    /// They go beside `program`: where it is called and where that leads to, and into the folder a packed program keeps
    /// its own parts in.
    pub(super) fn are_beside(&self, program: &Path) -> bool {
        let real = program.canonicalize().ok();
        let folders = [Some(program), real.as_deref()].into_iter().flatten().filter_map(Path::parent);
        folders.into_iter().any(|f| self.have(f) || self.have_below(&f.join("_internal")))
    }

    /// `path`, the variable, without them and without places that depend on where one stands.
    pub(super) fn out_of(&self, path: &std::ffi::OsStr) -> std::ffi::OsString {
        let kept = std::env::split_paths(path).filter(|p| p.is_absolute() && !self.have(p));
        std::env::join_paths(kept).unwrap_or_default()
    }
}

impl Engine {
    /// Downloads go into the folder of `program` (`DownloadFolders`). Asks the disk.
    pub fn downloads_go_beside(&self, program: &Path) -> bool {
        off_workers(|| self.shared.downloads_into().are_beside(program))
    }

    /// The variable PATH for a program that looks for others in it: without the folders that downloads go into.
    pub fn path_without_downloads(&self, path: &std::ffi::OsStr) -> std::ffi::OsString {
        off_workers(|| self.shared.downloads_into().out_of(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One in the list, paused, with its files in `root/in`: a file of this name, or with `multi` a folder of it.
    async fn add(engine: &Engine, root: &Path, name: &str, multi: bool, id: u8) {
        let what = if multi { "5:filesld6:lengthi4e4:pathl1:aeee" } else { "6:lengthi4e" };
        let mut bytes = format!("d4:infod{what}4:name{}:{name}12:piece lengthi16384e6:pieces20:", name.len()).into_bytes();
        bytes.extend([id; 20]);
        bytes.extend(b"ee");
        let file = root.join(format!("{id}.torrent"));
        std::fs::write(&file, bytes).unwrap();
        let req = AddRequest {
            source: Source::File(file),
            kind: Kind::Intake,
            folder: root.join("in"),
            only_files: None,
            start_paused: true,
            ratio_limit: None,
            opts: Default::default(),
        };
        engine.add_request(req).await.unwrap();
    }

    /// The folders of the settings, of links and of torrents, each only itself; what is in them is never looked at.
    #[tokio::test]
    async fn the_folders_downloads_go_into_are_known() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        let beside = |folder: &str| engine.downloads_go_beside(&root.join(folder).join("yt-dlp.exe"));
        // The torrent "m" has its files in "in/m", the file "x.bin" lies in "in".
        add(&engine, root, "m", true, 7).await;
        assert!(beside("in/m") && !beside("in"), "{:?}", engine.shared.store.lock().seeds[0].folder);
        add(&engine, root, "x.bin", false, 1).await;
        assert!(beside("in"));
        let mut s = engine.snapshot().settings.clone();
        s.adding.save_path = Some(root.join("new"));
        s.adding.watch = vec![crate::adding::WatchFolder { folder: root.join("w"), save_path: Some(root.join("watched")), ..Default::default() }];
        s.incomplete_folder = Some(root.join("unfinished"));
        let mut films = crate::store::Category::new("Films", Some(root.join("films")));
        films.rules.download_path = DownloadPath::Folder(root.join("films-tmp"));
        s.categories = vec![films];
        engine.shared.store.lock().settings = s;
        for into in ["new", "watched", "unfinished", "films", "films-tmp"] {
            assert!(beside(into), "{into}");
            assert!(!beside(&format!("{into}/tools")), "a folder of its own in there is its own");
        }
        // Where one goes when it is done.
        assert!(!beside("done/m") && !beside("done"));
        engine.shared.store.lock().seeds[0].final_folder = Some(root.join("done"));
        assert!(beside("done/m") && !beside("done"));
        engine.shared.store.lock().seeds[1].final_folder = Some(root.join("done"));
        assert!(beside("done"));
        // What a packed program keeps beside itself.
        engine.shared.store.lock().settings.categories[0].folder = Some(root.join("tools/_internal"));
        assert!(beside("tools") && !beside("tool"));
        engine.shared.store.lock().settings.categories[0].folder = Some(root.join("tools/_internal/PIL/more"));
        assert!(beside("tools") && !beside("tools/_internal"));
        // A category inside another one has a folder in that one's.
        engine.shared.store.lock().settings.categories = vec![crate::store::Category::new("A", Some(root.join("a"))), crate::store::Category::new("A/B", None)];
        assert!(beside("a") && beside("a/B") && !beside("a/C"));
        // A torrent whose files nobody can tell: its own folder counts, and not all that is below.
        {
            let mut store = engine.shared.store.lock();
            let lost = Seed { folder: root.join("drive"), info_hash: "ab".repeat(20), torrent_file: root.join("gone"), final_folder: None, ..store.seeds[0].clone() };
            store.seeds.push(lost);
        }
        assert!(beside("drive") && !beside("drive/tools/yt-dlp"));
        if cfg!(any(windows, target_os = "macos")) {
            assert!(beside("NEW") && beside("new/../New"));
        }
        // By a link, both ways: to the program, and the folder itself.
        #[cfg(unix)]
        {
            std::fs::create_dir_all(root.join("new")).unwrap();
            std::fs::create_dir_all(root.join("bin")).unwrap();
            std::fs::write(root.join("new/yt-dlp"), "x").unwrap();
            std::os::unix::fs::symlink(root.join("new/yt-dlp"), root.join("bin/yt-dlp")).unwrap();
            std::os::unix::fs::symlink(root.join("new"), root.join("same")).unwrap();
            assert!(engine.downloads_go_beside(&root.join("bin/yt-dlp")) && beside("same"));
        }
        let path = std::env::join_paths([root.join("new"), root.join("free"), PathBuf::from("."), root.join("in/m")]).unwrap();
        assert_eq!(engine.path_without_downloads(&path), root.join("free").as_os_str());
    }

    /// Three hundred torrents, each in a folder of its own, and a hundred files beside the program.
    #[tokio::test]
    async fn the_question_is_quick() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        add(&engine, root, "m", true, 7).await;
        let first = engine.shared.store.lock().seeds[0].clone();
        for i in 0..300 {
            let folder = root.join(format!("all/{i}/m"));
            std::fs::create_dir_all(&folder).unwrap();
            engine.shared.store.lock().seeds.push(Seed { folder, info_hash: format!("{i:040x}"), ..first.clone() });
        }
        let tools = root.join("tools");
        std::fs::create_dir_all(&tools).unwrap();
        (0..100).for_each(|i| std::fs::write(tools.join(format!("{i}.dll")), "x").unwrap());
        let begun = Instant::now();
        assert!(!engine.downloads_go_beside(&tools.join("yt-dlp.exe")));
        let took = begun.elapsed();
        let begun = Instant::now();
        let path = std::env::var_os("PATH").unwrap_or_default();
        engine.path_without_downloads(&path);
        println!("one question {took:?}, PATH of {} {:?}", std::env::split_paths(&path).count(), begun.elapsed());
        assert!(took < Duration::from_secs(1), "{took:?}");
    }
}
