//! How a download keeps its files on disk (Intake only, never Air), as qBittorrent 5.3 does:
//!
//! * files and folders renamed inside a torrent (`Seed::renames`, applied to the metainfo so
//!   every path check of the engine sees the names on disk);
//! * the `.!qB` ending of files still downloading (`EngineSettings::incomplete_ext`): a file
//!   gets its real name once all its pieces are here, and the ending back if a recheck finds it
//!   incomplete;
//! * preallocation (`EngineSettings::preallocate`): a wanted file gets its full size on disk,
//!   not as a sparse file, once it has been checked. Skipped files are never preallocated.
//!
//! A `DiskStorage` reads and writes the files of one torrent; its `DiskLayout`, shared with
//! the engine, knows where each file is right now. Renaming a file renames it on disk while the
//! storage keeps it open (Windows allows that: files are opened with FILE_SHARE_DELETE).

use std::{
    any::TypeId,
    collections::{BTreeMap, HashSet},
    fs::{File, OpenOptions},
    io::IoSlice,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Context, bail, ensure};
use librqbit::{
    ManagedTorrentShared, TorrentMetadata,
    storage::{
        BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage,
        filesystem::{FilesystemStorageFactory, OurFileExt},
    },
};
use parking_lot::{Mutex, RwLock};

use crate::preflight::{Metainfo, validate_component};

/// What qBittorrent appends to the name of a file that is not complete yet.
pub const INCOMPLETE_EXT: &str = ".!qB";

/// `path` with `.!qB` appended to its file name.
pub(crate) fn with_incomplete_ext(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(INCOMPLETE_EXT);
    PathBuf::from(name)
}

/// Both names a download's file may have on disk: its own and the one with `.!qB`.
pub(crate) fn both_names(path: &Path) -> [PathBuf; 2] {
    [path.to_owned(), with_incomplete_ext(path)]
}

/// Checks a new name for a file or folder of a torrent like qBittorrent 5.3: not empty, no
/// path separators, no characters or device names Windows refuses, no trailing dot or space.
pub fn validate_file_name(name: &str) -> anyhow::Result<()> {
    ensure!(!name.trim().is_empty(), "Type a name");
    ensure!(
        name != "." && name != "..",
        "\"{name}\" cannot be used as a name"
    );
    // No ": " in these messages: the window translates them link by link at ": ".
    ensure!(
        !name.chars().any(|c| "\\/:*?\"<>|".contains(c)),
        "A name cannot contain any of \\/:*?\"<>|"
    );
    ensure!(
        !name.chars().any(char::is_control),
        "A name cannot contain control characters"
    );
    ensure!(
        !name.ends_with(['.', ' ']),
        "A name cannot end with a dot or a space"
    );
    ensure!(
        !name.ends_with(INCOMPLETE_EXT),
        "A name cannot end with {INCOMPLETE_EXT}, which marks unfinished files"
    );
    ensure!(name.len() <= 255, "The name is too long");
    validate_component(name).map_err(|_| anyhow::anyhow!("\"{name}\" is reserved by Windows"))
}

/// Gives the files their renamed paths (`Seed::renames`). Entries for unknown files, or that
/// are not safe paths, are ignored: the file keeps its name from the .torrent.
pub(crate) fn apply_renames(meta: &mut Metainfo, renames: &BTreeMap<usize, Vec<String>>) {
    if renames.is_empty() {
        return;
    }
    for file in &mut meta.files {
        if let Some(path) = renames.get(&file.index)
            && !path.is_empty()
            && path.iter().all(|c| validate_component(c).is_ok())
        {
            file.path = path.clone();
        }
    }
}

fn key(path: &[String]) -> Vec<String> {
    path.iter().map(|c| c.to_lowercase()).collect()
}

/// What renaming `from` (a file's path, or a folder: the path shared by the files under it)
/// to `new_name` changes: the new path of every file it moves. Refused when the name is not
/// valid or when two files would end up with the same path (Windows ignores case), or a file
/// where a folder is.
pub(crate) fn plan_rename(
    meta: &Metainfo,
    from: &[String],
    new_name: &str,
) -> anyhow::Result<Vec<(usize, Vec<String>)>> {
    validate_file_name(new_name)?;
    ensure!(!from.is_empty(), "Choose a file or a folder to rename");
    let depth = from.len();
    let is_file = meta.files.iter().any(|f| f.path == from);
    let moved: Vec<(usize, Vec<String>)> = meta
        .files
        .iter()
        .filter(|f| {
            if is_file {
                f.path == from
            } else {
                f.path.len() > depth && f.path[..depth] == *from
            }
        })
        .map(|f| {
            let mut path = f.path.clone();
            path[depth - 1] = new_name.to_owned();
            (f.index, path)
        })
        .collect();
    ensure!(!moved.is_empty(), "No such file or folder in the torrent");
    if from[depth - 1] == new_name {
        return Ok(Vec::new());
    }
    // The new set of paths: one name per file, no file where a folder is.
    let mut paths: Vec<Vec<String>> = meta
        .files
        .iter()
        .map(|f| {
            moved
                .iter()
                .find(|(i, _)| *i == f.index)
                .map_or_else(|| f.path.clone(), |(_, p)| p.clone())
        })
        .collect();
    paths.sort_by_key(|p| key(p));
    let mut seen = HashSet::new();
    for path in &paths {
        ensure!(
            seen.insert(key(path)),
            "The torrent already has a file named \"{}\"",
            path.join("\\")
        );
    }
    let files: HashSet<Vec<String>> = paths.iter().map(|p| key(p)).collect();
    for path in &paths {
        for depth in 1..path.len() {
            ensure!(
                !files.contains(&key(&path[..depth])),
                "\"{}\" would be both a file and a folder",
                path[..depth].join("\\")
            );
        }
    }
    Ok(moved)
}

/// A file of the torrent: where it belongs (inside the torrent's folder) and where it is now.
struct Place {
    rel: PathBuf,
    length: u64,
    /// Where the storage opened it; None until then.
    on_disk: Option<PathBuf>,
}

/// Where each file of one download is, shared by the engine and the download's storage.
pub(crate) struct DiskLayout {
    folder: PathBuf,
    /// By torrent file index; None for padding files.
    places: Mutex<Vec<Option<Place>>>,
    preallocate: bool,
    incomplete_ext: AtomicBool,
}

impl DiskLayout {
    pub(crate) fn new(
        folder: &Path,
        meta: &Metainfo,
        preallocate: bool,
        incomplete_ext: bool,
    ) -> Arc<Self> {
        let count = meta.files.iter().map(|f| f.index + 1).max().unwrap_or(0);
        let mut places: Vec<Option<Place>> = (0..count).map(|_| None).collect();
        for file in &meta.files {
            places[file.index] = Some(Place {
                rel: file.path.iter().collect(),
                length: file.length,
                on_disk: None,
            });
        }
        Arc::new(Self {
            folder: folder.to_owned(),
            places: Mutex::new(places),
            preallocate,
            incomplete_ext: AtomicBool::new(incomplete_ext),
        })
    }

    pub(crate) fn set_incomplete_ext(&self, on: bool) {
        self.incomplete_ext.store(on, Ordering::SeqCst);
    }

    /// Where file `index` is on disk now, if it was opened.
    #[cfg(test)]
    pub(crate) fn on_disk(&self, index: usize) -> Option<PathBuf> {
        self.places
            .lock()
            .get(index)?
            .as_ref()?
            .on_disk
            .clone()
    }

    /// Gives every file the name it should have now: `<name>.!qB` while it is incomplete and
    /// the option is on, its own name otherwise. `progress` is the bytes each file has.
    /// Returns what could not be renamed.
    pub(crate) fn sync_names(&self, progress: &[u64]) -> Vec<String> {
        let ext = self.incomplete_ext.load(Ordering::SeqCst);
        let mut problems = Vec::new();
        let mut places = self.places.lock();
        for (index, place) in places.iter_mut().enumerate() {
            let Some(place) = place else { continue };
            let Some(current) = &place.on_disk else {
                continue;
            };
            let Some(&have) = progress.get(index) else {
                continue;
            };
            let full = self.folder.join(&place.rel);
            let wanted = if ext && have < place.length {
                with_incomplete_ext(&full)
            } else {
                full
            };
            if *current == wanted {
                continue;
            }
            if std::fs::symlink_metadata(&wanted).is_ok() {
                problems.push(format!(
                    "Could not rename {}: {} already exists",
                    current.display(),
                    wanted.display()
                ));
                continue;
            }
            match std::fs::rename(current, &wanted) {
                Ok(()) => place.on_disk = Some(wanted),
                Err(e) => problems.push(format!(
                    "Could not rename {} to {}: {e}",
                    current.display(),
                    wanted.display()
                )),
            }
        }
        problems
    }

    /// Moves file `index` to `rel` inside the torrent's folder, on disk too (keeping its `.!qB`
    /// ending, if it has one). The storage may not have opened it yet (a paused or queued
    /// download after a restart): then whichever of its names is on disk moves. Returns the
    /// old and the new place on disk when a file was moved.
    pub(crate) fn rename(
        &self,
        index: usize,
        rel: &Path,
    ) -> anyhow::Result<Option<(PathBuf, PathBuf)>> {
        let mut places = self.places.lock();
        let place = places
            .get_mut(index)
            .and_then(Option::as_mut)
            .context("No such file in the torrent")?;
        let moved = match place.on_disk.clone() {
            Some(current) => {
                let full = self.folder.join(rel);
                let target = if current == with_incomplete_ext(&self.folder.join(&place.rel)) {
                    with_incomplete_ext(&full)
                } else {
                    full
                };
                rename_file(&current, &target)?;
                place.on_disk = Some(target.clone());
                Some((current, target))
            }
            None => {
                let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
                for (from, to) in both_names(&self.folder.join(&place.rel))
                    .into_iter()
                    .zip(both_names(&self.folder.join(rel)))
                {
                    if std::fs::symlink_metadata(&from).is_err() {
                        continue;
                    }
                    if let Err(e) = rename_file(&from, &to) {
                        for (from, to) in moved.iter().rev() {
                            let _ = std::fs::rename(to, from);
                        }
                        return Err(e);
                    }
                    moved.push((from, to));
                }
                moved.into_iter().next()
            }
        };
        place.rel = rel.to_owned();
        Ok(moved)
    }
}

/// Renames a file, making its folder first. Never over another file; a change of case only
/// is allowed (the same file on Windows).
pub(crate) fn rename_file(from: &Path, to: &Path) -> anyhow::Result<()> {
    let same_file = from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase();
    if !same_file && std::fs::symlink_metadata(to).is_ok() {
        bail!("{} already exists", to.display());
    }
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("Could not create {}", dir.display()))?;
    }
    std::fs::rename(from, to)
        .with_context(|| format!("Could not rename {} to {}", from.display(), to.display()))
}

/// Removes the folders under `root` that held `rels` and are empty now (deepest first).
pub(crate) fn remove_empty_parents(root: &Path, rels: &[PathBuf]) {
    let mut dirs: Vec<PathBuf> = rels
        .iter()
        .flat_map(|rel| {
            rel.ancestors()
                .skip(1)
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| root.join(p))
                .collect::<Vec<_>>()
        })
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    for dir in dirs {
        let _ = std::fs::remove_dir(dir);
    }
}

/// Makes `DiskStorage`s over one `DiskLayout`. It counts as a filesystem storage, so the
/// session keeps its fast-resume data.
#[derive(Clone)]
pub(crate) struct DiskStorageFactory {
    layout: Arc<DiskLayout>,
}

impl DiskStorageFactory {
    pub(crate) fn new(layout: Arc<DiskLayout>) -> Self {
        Self { layout }
    }
}

impl StorageFactory for DiskStorageFactory {
    type Storage = DiskStorage;

    fn create(
        &self,
        _shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<DiskStorage> {
        Ok(DiskStorage {
            layout: self.layout.clone(),
            files: Vec::new(),
        })
    }

    fn is_type_id(&self, type_id: TypeId) -> bool {
        type_id == TypeId::of::<Self>() || type_id == TypeId::of::<FilesystemStorageFactory>()
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

pub(crate) struct DiskStorage {
    layout: Arc<DiskLayout>,
    /// By torrent file index; None for padding files (and after `take`).
    files: Vec<RwLock<Option<File>>>,
}

impl DiskStorage {
    fn file(&self, index: usize) -> anyhow::Result<parking_lot::MappedRwLockReadGuard<'_, File>> {
        let lock = self.files.get(index).context("no such file")?;
        parking_lot::RwLockReadGuard::try_map(lock.read(), Option::as_ref)
            .ok()
            .context("the file is closed")
    }
}

impl TorrentStorage for DiskStorage {
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        let ext = self.layout.incomplete_ext.load(Ordering::SeqCst);
        let mut places = self.layout.places.lock();
        let mut files = Vec::with_capacity(metadata.file_infos.len());
        for (index, info) in metadata.file_infos.iter().enumerate() {
            if info.attrs.padding {
                files.push(RwLock::new(None));
                continue;
            }
            let place = places
                .get_mut(index)
                .and_then(Option::as_mut)
                .with_context(|| format!("bug: no place for file {index}"))?;
            let full = self.layout.folder.join(&place.rel);
            let marked = with_incomplete_ext(&full);
            // Whichever name the file has now; a new file gets the ending while the option
            // is on.
            let path = if marked.exists() {
                marked
            } else if full.exists() || !ext {
                full
            } else {
                marked
            };
            std::fs::create_dir_all(path.parent().context("bug: no parent")?)?;
            // A download always resumes over its own files (`AddTorrentOptions::overwrite`).
            let file = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(&path)
                .with_context(|| format!("Could not open {}", path.display()))?;
            place.on_disk = Some(path);
            files.push(RwLock::new(Some(file)));
        }
        self.files = files;
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        self.file(file_id)?.pread_exact(offset, buf)
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        self.file(file_id)?.pwrite_all(offset, buf)
    }

    fn pwrite_all_vectored(
        &self,
        file_id: usize,
        offset: u64,
        bufs: [IoSlice<'_>; 2],
    ) -> anyhow::Result<usize> {
        self.file(file_id)?.pwrite_all_vectored(offset, bufs)
    }

    fn remove_file(&self, file_id: usize, _filename: &Path) -> anyhow::Result<()> {
        let path = self
            .layout
            .places
            .lock()
            .get(file_id)
            .and_then(Option::as_ref)
            .and_then(|p| p.on_disk.clone())
            .context("no such file")?;
        Ok(std::fs::remove_file(path)?)
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        let path = self.layout.folder.join(path);
        if path.is_dir() && std::fs::read_dir(&path)?.next().is_none() {
            std::fs::remove_dir(&path)?;
        }
        Ok(())
    }

    /// Called for every wanted file once the torrent is checked. Preallocated files get their
    /// clusters now; the others become sparse first, as rqbit's own storage makes them.
    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        let file = self.file(file_id)?;
        #[cfg(windows)]
        if !self.layout.preallocate {
            librqbit::storage::filesystem::mark_file_sparse(&file);
        }
        Ok(file.set_len(length)?)
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(Self {
            layout: self.layout.clone(),
            files: self
                .files
                .iter()
                .map(|f| RwLock::new(f.write().take()))
                .collect(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::PreviewFile;

    fn meta(paths: &[&str]) -> Metainfo {
        let mut meta = Metainfo::parse(&single_torrent()).unwrap();
        meta.files = paths
            .iter()
            .enumerate()
            .map(|(index, p)| PreviewFile {
                index,
                path: p.split('/').map(str::to_owned).collect(),
                length: 10,
            })
            .collect();
        meta
    }

    fn single_torrent() -> Vec<u8> {
        // d4:infod6:lengthi10e4:name1:a12:piece lengthi16384e6:pieces20:<20 bytes>ee
        let mut t = b"d4:infod6:lengthi10e4:name1:a12:piece lengthi16384e6:pieces20:".to_vec();
        t.extend_from_slice(&[0u8; 20]);
        t.extend_from_slice(b"ee");
        t
    }

    fn s(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn names_are_checked_like_qbittorrent() {
        for ok in ["Movie (2026).mkv", "файл.txt", ".hidden", "a b"] {
            validate_file_name(ok).unwrap_or_else(|e| panic!("{ok}: {e:#}"));
        }
        for bad in [
            "", "  ", ".", "..", "a/b", "a\\b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b",
            "a\u{1}b", "name.", "name ", "CON", "con.txt", "LPT1", "COM9.log", "NUL", "x.!qB",
        ] {
            assert!(validate_file_name(bad).is_err(), "{bad:?} must be refused");
        }
        assert!(validate_file_name(&"a".repeat(256)).is_err());
    }

    #[test]
    fn a_file_and_a_folder_are_renamed() {
        let m = meta(&["a.bin", "sub/b.bin", "sub/deep/c.bin", "notes.txt"]);
        assert_eq!(
            plan_rename(&m, &s(&["a.bin"]), "A movie.bin").unwrap(),
            vec![(0, s(&["A movie.bin"]))]
        );
        assert_eq!(
            plan_rename(&m, &s(&["sub"]), "Extras").unwrap(),
            vec![
                (1, s(&["Extras", "b.bin"])),
                (2, s(&["Extras", "deep", "c.bin"]))
            ]
        );
        assert_eq!(
            plan_rename(&m, &s(&["sub", "deep"]), "more").unwrap(),
            vec![(2, s(&["sub", "more", "c.bin"]))]
        );
        assert!(plan_rename(&m, &s(&["a.bin"]), "a.bin").unwrap().is_empty());
        // Only the case changes: allowed, it is the same name to nobody else.
        assert_eq!(
            plan_rename(&m, &s(&["a.bin"]), "A.BIN").unwrap(),
            vec![(0, s(&["A.BIN"]))]
        );
    }

    #[test]
    fn renames_that_clash_are_refused() {
        let m = meta(&["a.bin", "sub/b.bin", "notes.txt"]);
        let err = |from: &[&str], to: &str| {
            format!("{:#}", plan_rename(&m, &s(from), to).unwrap_err())
        };
        assert!(err(&["a.bin"], "NOTES.txt").contains("already has"));
        assert!(err(&["a.bin"], "sub").contains("both a file and a folder"));
        assert!(err(&["sub"], "a.bin").contains("both a file and a folder"));
        assert!(err(&["missing"], "x").contains("No such"));
        assert!(err(&["a.bin"], "bad|name").contains("cannot contain"));
    }

    #[test]
    fn renames_are_applied_to_the_metainfo() {
        let mut m = meta(&["a.bin", "sub/b.bin"]);
        let mut renames = BTreeMap::new();
        renames.insert(1, s(&["Extras", "b.bin"]));
        renames.insert(7, s(&["ghost"]));
        renames.insert(0, s(&["..", "escape"]));
        apply_renames(&mut m, &renames);
        assert_eq!(m.files[0].path, s(&["a.bin"]), "an unsafe path is ignored");
        assert_eq!(m.files[1].path, s(&["Extras", "b.bin"]));
    }

    #[test]
    fn names_follow_progress_and_the_option() {
        let dir = tempfile::tempdir().unwrap();
        let m = meta(&["a.bin", "sub/b.bin"]);
        let layout = DiskLayout::new(dir.path(), &m, false, true);
        {
            let mut places = layout.places.lock();
            for (i, rel) in ["a.bin.!qB", "sub/b.bin.!qB"].iter().enumerate() {
                let path = dir.path().join(rel);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(&path, b"0123456789").unwrap();
                places[i].as_mut().unwrap().on_disk = Some(path);
            }
        }
        assert!(layout.sync_names(&[10, 3]).is_empty());
        assert_eq!(layout.on_disk(0).unwrap(), dir.path().join("a.bin"));
        assert!(dir.path().join("a.bin").exists());
        assert_eq!(
            layout.on_disk(1).unwrap(),
            dir.path().join("sub/b.bin.!qB")
        );
        layout.set_incomplete_ext(false);
        assert!(layout.sync_names(&[10, 3]).is_empty());
        assert!(dir.path().join("sub/b.bin").exists());
        layout.set_incomplete_ext(true);
        assert!(layout.sync_names(&[10, 3]).is_empty());
        assert!(dir.path().join("sub/b.bin.!qB").exists());

        // A rename keeps the ending of an unfinished file.
        layout
            .rename(1, Path::new("Extras/b2.bin"))
            .unwrap()
            .unwrap();
        assert!(dir.path().join("Extras/b2.bin.!qB").exists());
        assert!(!dir.path().join("sub/b.bin.!qB").exists());
        layout.rename(0, Path::new("A.bin")).unwrap();
        assert_eq!(layout.on_disk(0).unwrap(), dir.path().join("A.bin"));
    }

    #[test]
    fn files_not_opened_yet_are_renamed_on_disk() {
        // A paused download after a restart: its storage never opened the files.
        let dir = tempfile::tempdir().unwrap();
        let m = meta(&["a.bin", "sub/b.bin", "c.bin"]);
        let layout = DiskLayout::new(dir.path(), &m, false, true);
        std::fs::write(dir.path().join("a.bin"), b"done").unwrap();
        std::fs::create_dir_all(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("sub/b.bin.!qB"), b"part").unwrap();

        let moved = layout.rename(0, Path::new("A movie.bin")).unwrap();
        assert_eq!(
            moved,
            Some((dir.path().join("a.bin"), dir.path().join("A movie.bin")))
        );
        assert!(dir.path().join("A movie.bin").exists());
        assert!(!dir.path().join("a.bin").exists());
        assert_eq!(layout.on_disk(0), None, "still not opened");

        layout.rename(1, Path::new("Extras/b.bin")).unwrap();
        assert!(dir.path().join("Extras/b.bin.!qB").exists());
        assert!(!dir.path().join("sub/b.bin.!qB").exists());

        // Nothing on disk yet: only the name in the list changes.
        assert_eq!(layout.rename(2, Path::new("d.bin")).unwrap(), None);
        assert_eq!(layout.places.lock()[2].as_ref().unwrap().rel, Path::new("d.bin"));
        assert_eq!(
            layout.places.lock()[0].as_ref().unwrap().rel,
            Path::new("A movie.bin")
        );
    }
}
