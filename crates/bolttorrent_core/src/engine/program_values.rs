//! What qBittorrent hands an external program about a torrent besides what the snapshot row
//! has: its content path, root path, file count and current tracker.

use super::*;

/// qBittorrent's %F, %R, %C and %T of a torrent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProgramValues {
    /// The single file, or the folder the files are rooted in.
    pub content_path: PathBuf,
    /// The torrent's own folder (its first subfolder); None when its files lie straight in the
    /// save folder.
    pub root_path: Option<PathBuf>,
    pub files: usize,
    /// The first tracker of the torrent's list (its address as the torrent has it).
    pub tracker: Option<String>,
}

impl Engine {
    /// The file of a torrent (or a link) that is one file, where it is once whole; None for one of
    /// several, and while the files are not known. The disk is not asked.
    pub fn one_file(&self, hash: &str) -> Option<PathBuf> {
        if let Some(file) = self.shared.direct_file(hash) {
            return Some(file);
        }
        let seed = self.shared.seed(hash).ok()?;
        let meta = self.shared.metainfo(hash).ok()?;
        let [file] = &meta.files[..] else { return None };
        Some(file.path.iter().fold(seed.folder, |p, part| p.join(part)))
    }

    /// Where file `index` of a torrent is on the disk (issue #189): under its name, with an ending of unfinished files,
    /// or where a rename that was cut off left it. Where it belongs when it is not there: also of one of which only the
    /// ends are kept in a hidden folder, for that is nothing to open. Asks the disk.
    pub fn file_place(&self, hash: &str, index: usize) -> anyhow::Result<PathBuf> {
        let seed = self.shared.seed(hash)?;
        let meta = self.shared.metainfo(hash)?;
        let file = meta.files.iter().find(|f| f.index == index);
        let file = file.with_context(|| format!("There is no file {index} in this torrent"))?;
        let own = seed.file_folder(index).join(meta.own_path(file).iter().collect::<PathBuf>());
        if meta.deleted.contains_key(&index) || seed.part_of(index).is_some() {
            return Ok(own);
        }
        let layout = self.shared.layouts.lock().get(hash).cloned();
        let known = layout.and_then(|l| l.on_disk(index));
        let mut names = known.into_iter().chain(crate::disk::names_of(&own, &meta.endings));
        Ok(names.find(|p| p.is_file()).unwrap_or(own))
    }

    /// The torrent or link of the list, of either kind, that has `path` among its files, or some of
    /// its files in it: a program there came with the torrent (issue #183). Asks the disk.
    pub fn brought_by(&self, path: &Path) -> anyhow::Result<Option<String>> {
        off_workers(|| self.shared.brought_by(path))
    }

    /// The torrent or link that put something beside `program` which that one would run or load (`video::runs_beside`).
    /// Asks the disk.
    pub fn brought_beside(&self, program: &Path) -> anyhow::Result<Option<String>> {
        off_workers(|| self.shared.brought_beside(program))
    }

    pub fn program_values(&self, hash: &str) -> anyhow::Result<ProgramValues> {
        if let Some(file) = self.shared.direct_file(hash) {
            return Ok(ProgramValues { content_path: file, files: 1, ..Default::default() });
        }
        let seed = self.shared.seed(hash)?;
        let meta = self.shared.metainfo(hash)?;
        // Its folder is where the files are rooted, its own folder (or the one found) included.
        let root = seed.folder.clone();
        let rooted = seed.root_name(meta.multi_file).is_some();
        let content_path = match (meta.multi_file, meta.files.first()) {
            (false, Some(f)) => f.path.iter().fold(root.clone(), |p, part| p.join(part)),
            _ => root.clone(),
        };
        Ok(ProgramValues {
            content_path,
            root_path: rooted.then_some(root),
            files: meta.files.len(),
            tracker: effective_trackers(&seed, &meta)
                .into_iter()
                .next()
                .map(|t| t.url),
        })
    }
}

impl Shared {
    pub(super) fn brought_beside(&self, program: &Path) -> anyhow::Result<Option<String>> {
        // Where it is, and where the name in PATH leads to.
        let mut folders: Vec<PathBuf> = [Some(program.to_owned()), program.canonicalize().ok()].into_iter().flatten().filter_map(|p| Some(p.parent()?.to_owned())).collect();
        folders.dedup();
        for entry in folders.iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten() {
            if crate::video::runs_beside(&entry.file_name().to_string_lossy())
                && let Some(by) = self.brought_by(&entry.path())?
            {
                return Ok(Some(by));
            }
        }
        Ok(None)
    }
}
