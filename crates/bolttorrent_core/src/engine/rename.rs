//! New names for many files of a download at once (issue #170): all of them or none. A rename of one
//! file or folder (`Engine::rename_path`) goes the same way, and so do the torrent's own names put back.
//!
//! The end is looked at first: no two files with one name, none where a strange one lies, none of
//! Air's. A name another file of the same rename has now, or that differs in case only, is reached
//! through a name in between, "bolttorrent-renaming-…": first all those files go there, then every
//! file to its new name. When one cannot be renamed, all that were go back.
//!
//! The list (seeds.json) is written once, at the end, and says what holds. Before the first file is
//! touched a record of all names goes to `renames/<hash>.json` in the data folder. After a crash or a
//! power cut the next start reads it before anything opens a file, looks where each file is, and
//! gives it the name the list has for it: the old ones when the list was not written yet, else the
//! new ones. Each file is told by its number on the drive, or by its size and time (`Stamp`): what is
//! not surely one of the record is never touched, and its torrent is read again instead. A drive that
//! is away keeps the download out of its session with that reason, and the next look at it tries again.
//!
//! The record goes once each of its files is known to have its name and none has one in between, and no
//! sooner: that a file is not found proves nothing. With the record on the disk (`Shared::left_names`) the
//! names are settled before anything else is done with the files. A file that lies under a name another
//! torrent has by now is that one's, and is left alone. What it says of a folder that is not the
//! download's any more is set aside, and stops nothing (`rename/aside.rs`).
//!
//! While files get their names nothing is read or written of the download (`DiskLayout::hold`), so
//! only the renames themselves are done then; all that asks the disk comes before or after.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use super::{
    moves::journal::{DriveAway, Stamp, volume},
    *,
};
use crate::disk::{self, DiskLayout, Endings, Spot};

mod aside;

/// Said when a rename that was cut off cannot be finished.
const LEFT: &str = "The renaming of its files was interrupted";

/// How long an open download with a record waits before its files are looked for again.
const LOOK_AGAIN: Duration = Duration::from_secs(30);

/// The look for the files of an open download that a rename left with wrong names. Not under `op_lock`: a
/// drive that sleeps is woken by it, and the names are settled once it has answered.
#[derive(Default)]
pub(super) struct NamesLook {
    /// None: there was no look yet.
    due: Option<Instant>,
    task: Option<tokio::task::JoinHandle<bool>>,
    /// No file was known to have a wrong name at the last tick.
    was_named: bool,
}

/// The renames under way or cut off, in `renames/<hash>.json` of the data folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Record {
    hash: String,
    files: Vec<Step>,
    /// Of a download that was removed with its files (`aside.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    removed: Option<aside::Removed>,
}

/// A file on the disk and its way.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Step {
    index: usize,
    /// The folder its names start from, and the drive that holds it.
    folder: PathBuf,
    volume: u64,
    /// The names in it, with the ending of unfinished files when it has one.
    from: PathBuf,
    to: PathBuf,
    ending: String,
    /// The name in between, for one whose old or new name another file needs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    via: Option<PathBuf>,
    /// Tells the file from any other one that has a name of the record by now.
    stamp: Stamp,
}

fn record_path(data: &Path, hash: &str) -> PathBuf {
    data.join("renames").join(format!("{hash}.json"))
}

fn read_record(path: &Path) -> anyhow::Result<Option<Record>> {
    match std::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(record) => Ok(Some(record)),
            Err(e) => {
                // Its names are lost. A file that has one in between is missing, and is told so.
                tracing::warn!("{} is damaged: {e}", path.display());
                std::fs::rename(path, path.with_extension("damaged"))?;
                Ok(None)
            }
        },
        Err(e) if paths::is_absent(&e) => Ok(None),
        Err(e) => Err(e).with_context(|| format!("Could not read {}", path.display())),
    }
}

/// Every name a record of a rename has, of a download in the list or not. An error: one of them cannot be read.
pub(super) fn named_files(data: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(data.join("renames")) {
        Err(e) if paths::is_absent(&e) => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let path = entry?.path();
        if path.extension().is_none_or(|e| e != "json" && e != "left") {
            continue;
        }
        let bytes = match std::fs::read(&path) {
            // It was over in this moment.
            Err(e) if paths::is_absent(&e) => continue,
            bytes => bytes?,
        };
        let record: Record =
            serde_json::from_slice(&bytes).with_context(|| format!("{} is damaged", path.display()))?;
        for step in record.files {
            let with_ending = [&step.from, &step.to].map(|name| disk::with_incomplete_ext(name, &step.ending));
            let all = with_ending.into_iter().chain([step.from, step.to]).chain(step.via);
            names.extend(all.map(|name| step.folder.join(name)));
        }
    }
    Ok(names)
}

impl Record {
    fn save(&self, data: &Path) -> anyhow::Result<()> {
        let path = record_path(data, &self.hash);
        std::fs::create_dir_all(data.join("renames"))?;
        crate::store::save_json(&path, self)
            .context("Could not note what is being renamed, so nothing was")
    }
}

fn is_there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// A name as two of them are compared for a circle: on any drive.
fn as_one(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Which files go through a name in between: those whose name another one gets, those that get one
/// another has, and those that change only their case.
fn tangle(steps: &mut [Step], hash: &str) {
    let from: HashSet<String> = steps.iter().map(|s| as_one(&s.from)).collect();
    let to: HashSet<String> = steps.iter().map(|s| as_one(&s.to)).collect();
    let short = hash.get(..8).unwrap_or(hash);
    let mut n = 0;
    for step in steps {
        if !from.contains(&as_one(&step.to)) && !to.contains(&as_one(&step.from)) {
            continue;
        }
        step.via = loop {
            n += 1;
            let path = step.to.with_file_name(format!("{}{short}-{n}", disk::BETWEEN));
            if !is_there(&path) {
                break Some(path);
            }
        };
    }
}

/// Gives one file the name `path`, wherever it is `now`. One that is nowhere has none to give.
fn bring(now: &mut Option<PathBuf>, path: &Path) -> anyhow::Result<()> {
    if let Some(from) = now.as_ref().filter(|now| now.as_os_str() != path.as_os_str()) {
        disk::rename_noreplace(from, path).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => anyhow!("{} already exists", path.display()),
            _ => anyhow!(e).context(format!("Could not rename {} to {}", from.display(), path.display())),
        })?;
        *now = Some(path.to_owned());
    }
    Ok(())
}

/// Brings every file from where it is (`at`) to its new name, those with a name in between through
/// it. Stops at the first that cannot be renamed; `at` says where each is.
fn carry(steps: &[Step], at: &mut [Option<PathBuf>], between: impl FnOnce()) -> anyhow::Result<()> {
    for (step, at) in steps.iter().zip(&mut *at) {
        if let Some(via) = step.via.as_ref().filter(|_| at.as_ref() != Some(&step.to)) {
            bring(at, via)?;
        }
    }
    between();
    for (step, at) in steps.iter().zip(at) {
        bring(at, &step.to)?;
    }
    Ok(())
}

/// Back to the old names, each file on its own: one that another program holds leaves the others
/// theirs. The first reason one did not get its name.
fn carry_back(steps: &[Step], at: &mut [Option<PathBuf>]) -> anyhow::Result<()> {
    let mut failed = None;
    for (step, at) in steps.iter().zip(&mut *at) {
        if let Some(via) = step.via.as_ref().filter(|_| at.as_ref() != Some(&step.from)) {
            failed = failed.or(bring(at, via).err());
        }
    }
    for (step, at) in steps.iter().zip(&mut *at) {
        if step.via.as_ref().is_none_or(|via| at.as_ref() == Some(via)) {
            failed = failed.or(bring(at, &step.from).err());
        }
    }
    failed.map_or(Ok(()), Err)
}

/// The folders these names lie in.
fn parents<'a>(names: impl Iterator<Item = &'a PathBuf>) -> HashSet<&'a Path> {
    names.filter_map(|p| p.parent()).collect()
}

fn make_folders<'a>(names: impl Iterator<Item = &'a PathBuf>) -> anyhow::Result<()> {
    for folder in parents(names) {
        std::fs::create_dir_all(folder).with_context(|| format!("Could not create {}", folder.display()))?;
    }
    Ok(())
}

/// The names are on the drive, not only in the system's memory, as far as the drive lets us ask for it:
/// what is written after them counts on them.
fn flush_folders(steps: &[Step]) {
    for folder in parents(steps.iter().flat_map(|s| [&s.from, &s.to])) {
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
            options.write(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
        }
        // A folder left empty is not there any more; a network drive may refuse.
        if let Err(e) = options.open(folder).and_then(|dir| dir.sync_all()) {
            tracing::debug!("{}: {e}", folder.display());
        }
    }
}

/// Removes the folders the files have left empty.
fn clean(steps: &[Step], which: fn(&Step) -> &PathBuf) {
    let mut by_folder: HashMap<&Path, Vec<&Path>> = HashMap::new();
    for step in steps {
        if let Ok(rel) = which(step).strip_prefix(&step.folder) {
            by_folder.entry(&step.folder).or_default().push(rel);
        }
    }
    for (folder, rels) in by_folder {
        disk::remove_empty_parents(folder, rels);
    }
}

fn away(folder: &Path) -> anyhow::Error {
    DriveAway::new(format!("{LEFT}. Is the drive of {} connected?", folder.display())).into()
}

/// Where the files of a record are now, and whether one could not be told from another file.
struct Located {
    at: Vec<Option<PathBuf>>,
    doubt: bool,
}

/// Looks for every file of `steps` under its names; `goals`: the ones they should have. One place is
/// one file's only, and a file nobody can vouch for is nowhere. An error: a drive is away, or another one
/// is in its place.
fn locate(steps: &[Step], goals: &[PathBuf]) -> anyhow::Result<Located> {
    let key = |p: &Path| if cfg!(target_os = "linux") { p.to_string_lossy().into_owned() } else { as_one(p) };
    let mut there: HashMap<String, Option<Stamp>> = HashMap::new();
    let mut at: Vec<Option<PathBuf>> = vec![None; steps.len()];
    let mut taken: HashSet<String> = HashSet::new();
    let mut volumes: HashMap<&Path, u64> = HashMap::new();
    for step in steps {
        if let std::collections::hash_map::Entry::Vacant(entry) = volumes.entry(&step.folder) {
            // A share that does not answer takes its time for every name asked of it.
            entry.insert(volume(&step.folder).map_err(|_| away(&step.folder))?);
        }
    }
    let names: Vec<Vec<&PathBuf>> = steps
        .iter()
        .zip(goals)
        .map(|(step, goal)| {
            let mut names: Vec<&PathBuf> = Vec::new();
            for name in step.via.iter().chain([goal, &step.from, &step.to]) {
                if names.iter().all(|n| key(n) != key(name)) {
                    names.push(name);
                }
            }
            names
        })
        .collect();
    for name in names.iter().flatten() {
        there.entry(key(name)).or_insert_with(|| Stamp::at(name).ok().flatten());
    }
    // Nobody but a rename of this torrent gives such a name.
    for (i, step) in steps.iter().enumerate() {
        if let Some(via) = &step.via
            && is_there(via)
        {
            taken.insert(key(via));
            at[i] = Some(via.clone());
        }
    }
    // Linux and a Mac may give a drive another number at each start. One file found on it proves it.
    let proven = |at: &[Option<PathBuf>]| -> HashSet<&Path> {
        steps.iter().zip(at).filter(|(_, at)| at.is_some()).map(|(s, _)| s.folder.as_path()).collect()
    };
    let mut stamps: Vec<Stamp> = steps.iter().map(|s| s.stamp.clone()).collect();
    for by_new_number in [false, true] {
        if by_new_number {
            let proven = proven(&at);
            let mut changed = false;
            for (step, stamp) in steps.iter().zip(&mut stamps) {
                let folder = step.folder.as_path();
                if volumes[folder] != step.volume && proven.contains(folder) {
                    *stamp = stamp.on_volume(step.volume, volumes[folder]);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for is_same in [Stamp::has_number_of, Stamp::looks_like] {
            // Which places could be whose; only what one file alone could be is taken.
            let mut found: Vec<Vec<String>> = vec![Vec::new(); steps.len()];
            let mut wanted: HashMap<String, usize> = HashMap::new();
            for i in (0..steps.len()).filter(|i| at[*i].is_none()) {
                for name in &names[i] {
                    let key = key(name);
                    if !taken.contains(&key) && there[&key].as_ref().is_some_and(|s| is_same(&stamps[i], s)) {
                        *wanted.entry(key.clone()).or_default() += 1;
                        found[i].push(key);
                    }
                }
            }
            for (i, keys) in found.into_iter().enumerate() {
                if let [only] = keys.as_slice()
                    && wanted[only] == 1
                {
                    at[i] = names[i].iter().find(|n| key(n) == *only).map(|n| (*n).clone());
                    taken.insert(only.clone());
                }
            }
        }
    }
    let proven = proven(&at);
    let mut doubt = false;
    for (i, step) in steps.iter().enumerate() {
        if let Some(now) = &mut at[i] {
            // To a drive that does not tell case apart the two are one: named once more, it is right.
            if !cfg!(target_os = "linux")
                && as_one(&step.from) == as_one(&step.to)
                && as_one(now) == as_one(&goals[i])
                && let Some(other) = [&step.from, &step.to].into_iter().find(|p| **p != goals[i])
            {
                now.clone_from(other);
            }
            continue;
        }
        let folder = step.folder.as_path();
        if volumes[folder] != step.volume && !proven.contains(folder) {
            return Err(away(&step.folder));
        }
        let strange = names[i].iter().any(|n| {
            let key = key(n);
            !taken.contains(&key) && is_there(n)
        });
        doubt |= strange && (step.via.is_some() || !is_there(&goals[i]));
    }
    Ok(Located { at, doubt })
}

/// The path each file of `steps` has in the list, and its whole name on the disk by that.
fn wanted_names(steps: &[Step], listed: &HashMap<usize, PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let wanted = |s: &Step| {
        let rel = match listed.get(&s.index) {
            Some(rel) => rel.clone(),
            None => s.from.strip_prefix(&s.folder).unwrap_or(&s.from).to_owned(),
        };
        let goal = disk::with_incomplete_ext(&s.folder.join(&rel), &s.ending);
        (rel, goal)
    };
    steps.iter().map(wanted).unzip()
}

/// `locate` for a download in its session, which knows where it reads its files; `rels`: the paths they
/// have in the list. Only those it does not know are looked for on the disk.
fn locate_open(
    layout: &DiskLayout,
    steps: &[Step],
    goals: &[PathBuf],
    rels: &[PathBuf],
) -> anyhow::Result<Located> {
    let spots = layout
        .hold(|held| steps.iter().map(|s| held.spot(s.index)).collect::<anyhow::Result<Vec<_>>>())?;
    let endings = layout.endings();
    let mut at = vec![None; steps.len()];
    let mut seen = HashSet::new();
    let mut rest: Vec<usize> = Vec::new();
    for (i, (step, spot)) in steps.iter().zip(spots).enumerate() {
        if let Some(via) = step.via.as_ref().filter(|via| is_there(via)) {
            at[i] = Some(via.clone());
            continue;
        }
        match spot {
            Spot::Kept => {}
            // It may have got or lost the ending of unfinished files since: right as it is.
            Spot::At(now) if is_there(&now) && seen.insert(now.clone()) => {
                at[i] = Some(now).filter(|now| !disk::names_of(&step.folder.join(&rels[i]), &endings).contains(now));
            }
            _ => rest.push(i),
        }
    }
    if rest.is_empty() {
        return Ok(Located { at, doubt: false });
    }
    let (steps, goals): (Vec<Step>, Vec<PathBuf>) =
        rest.iter().map(|&i| (steps[i].clone(), goals[i].clone())).unzip();
    let found = locate(&steps, &goals)?;
    for (i, now) in rest.into_iter().zip(found.at) {
        // Where the session reads another file of its own is not a place for this one.
        at[i] = now.filter(|now| !seen.contains(now));
    }
    Ok(Located { at, doubt: found.doubt })
}

/// The torrent's own name of each file, as a rename takes it. One in qBittorrent's folder
/// `.unwanted` (issue #54) stays there.
fn own_paths(now: &Metainfo, own: &Metainfo) -> BTreeMap<usize, Vec<String>> {
    let mut paths = BTreeMap::new();
    for (now, own) in now.files.iter().zip(&own.files) {
        let mut path = own.path.clone();
        if let Some(at) = now.path.len().checked_sub(2)
            && now.path[at] == crate::unwanted::FOLDER
            && now.path.len() == path.len() + 1
        {
            path.insert(at, crate::unwanted::FOLDER.to_owned());
        }
        paths.insert(now.index, path);
    }
    paths
}

/// The files with the names the list shows: one deleted from the disk (issue #34) has only a small
/// file there, which keeps its name. It gets the new one in the list, for when it is back.
pub(super) fn named(meta: &Metainfo) -> Metainfo {
    let mut named = meta.clone();
    for file in &mut named.files {
        file.path = meta.own_path(file).to_vec();
    }
    named
}

impl Engine {
    /// Gives files of a download new names, all of them or none: `names` by the torrent's index of
    /// the file, without its folder, where it stays. Names may change places. Kept across restarts,
    /// rechecks and moves; the download goes on meanwhile and nothing is checked again. Never for Air.
    pub fn rename_files(&self, hash: &str, names: BTreeMap<usize, String>) -> Answer<()> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.rename_files(&hash, names).await })
    }

    /// Gives every file and folder of a download the torrent's own name again, all or none.
    pub fn restore_names(&self, hash: &str) -> Answer<()> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.restore_names(&hash).await })
    }

    /// Whether a file of it has another name than the torrent gives it.
    pub fn has_new_names(&self, hash: &str) -> bool {
        self.shared.store.lock().find(hash).is_some_and(|s| !s.renames.is_empty())
    }
}

impl Shared {
    /// The record and the files of a download that is renamed, once nothing stands in the way of it.
    /// Call with `op_lock` held.
    pub(super) async fn to_rename(&self, hash: &str) -> anyhow::Result<(Seed, Arc<Metainfo>)> {
        let seed = self.seed(hash)?;
        ensure!(
            seed.kind == Kind::Intake,
            "Files seeded in Air are never renamed. Air seeds your originals as they are"
        );
        self.ensure_not_moving(hash)?;
        self.ensure_drop_over(hash)?;
        self.ensure_no_leftover(hash)?;
        self.end_file_check(hash, FilesCheckEnd::Interrupted).await;
        let meta = match self.metainfo(hash) {
            Ok(meta) => meta,
            Err(_) => Arc::new(read_seed_metainfo(&seed)?.1),
        };
        Ok((seed, meta))
    }

    async fn rename_files(&self, hash: &str, names: BTreeMap<usize, String>) -> anyhow::Result<()> {
        let _guard = self.op_lock.lock().await;
        let (seed, meta) = self.to_rename(hash).await?;
        let (named, own) = (named(&meta), original(&seed).ok());
        let mut paths = BTreeMap::new();
        for (index, name) in names {
            let file = named.files.iter().find(|f| f.index == index);
            let mut path = file.context("No such file in the torrent")?.path.clone();
            // Only the torrent itself gives a name with a space before or behind it: that one is given back as it was.
            let own = own.iter().flat_map(|m| &m.files).find(|f| f.index == index).and_then(|f| f.path.last());
            let name = if own == Some(&name) { name } else { name.trim().to_owned() };
            *path.last_mut().context("bug: no name")? = name;
            paths.insert(index, path);
        }
        self.rename_all(&seed, &meta, &named, own.as_ref(), paths).await
    }

    async fn restore_names(&self, hash: &str) -> anyhow::Result<()> {
        let _guard = self.op_lock.lock().await;
        let (seed, meta) = self.to_rename(hash).await?;
        let (named, own) = (named(&meta), original(&seed)?);
        let mut paths = own_paths(&named, &own);
        // One that was put out of the way of ours when it was added stays so.
        for (index, path) in crate::names::off_ours(&own) {
            if named.files.iter().any(|f| f.index == index && Some(&f.path) != paths.get(&index)) {
                paths.insert(index, path);
            }
        }
        self.rename_all(&seed, &meta, &named, Some(&own), paths).await
    }

    async fn rename_all(
        &self,
        seed: &Seed,
        meta: &Metainfo,
        named: &Metainfo,
        own: Option<&Metainfo>,
        paths: BTreeMap<usize, Vec<String>>,
    ) -> anyhow::Result<()> {
        let moved = crate::names::plan_all(named, own, paths)?;
        let count = moved.len();
        if self.rename_moved(seed, meta, moved).await? {
            tracing::info!("Renamed {count} files in \"{}\"", seed.shown_name());
        }
        Ok(())
    }

    /// Renames the files of `moved` to these paths on the disk and in the list, all or none. False:
    /// there was nothing to do. Call with `op_lock` held and the names compared with one another.
    pub(super) async fn rename_moved(
        &self,
        seed: &Seed,
        meta: &Metainfo,
        moved: Vec<(usize, Vec<String>)>,
    ) -> anyhow::Result<bool> {
        if moved.is_empty() {
            return Ok(false);
        }
        let hash = seed.info_hash.as_str();
        let mut renamed = meta.clone();
        let mut changes: Vec<Change> = Vec::new();
        let places: HashMap<usize, usize> =
            renamed.files.iter().enumerate().map(|(at, f)| (f.index, at)).collect();
        for (index, path) in &moved {
            if let Some(gone) = renamed.deleted.get_mut(index) {
                gone.path.clone_from(path);
                continue;
            }
            let at = *places.get(index).context("No such file in the torrent")?;
            let old = std::mem::replace(&mut renamed.files[at].path, path.clone());
            changes.push(Change { index: *index, old, new: path.clone() });
        }
        // The new names must not be Air's files, nor another download's, nor any file already there.
        self.check_seed_paths(seed, meta)?;
        self.check_seed_paths(seed, &renamed)?;

        let _working = self.works.begin(What::Rename, hash, None, Some(changes.len()));
        // What the session has whole must be there: a file somebody deleted is none that has not begun yet.
        let handle = torrent_handle(self.session(Kind::Intake).as_ref(), hash);
        let have = handle.map(|h| h.stats().file_progress).unwrap_or_default();
        let is_whole = |index: usize| {
            let length = places.get(&index).map_or(0, |at| meta.files[*at].length);
            length > 0 && have.get(index).is_some_and(|have| *have >= length)
        };
        let layout = self.layouts.lock().get(hash).cloned();
        let (record, mut at) = off_workers(|| {
            self.rename_on_disk(seed, &meta.endings, layout.as_deref(), &changes, is_whole)
        })?;
        let put_back = |at: &mut Vec<Option<PathBuf>>| {
            off_workers(|| self.names_back(&record, at, layout.as_deref(), &changes, 0));
        };
        // Issue #146: with another case only, Windows and a Mac took the files for being there already, and
        // the folder kept its name. It gets the new one itself, wherever files of it are.
        let name_folder = |parent: &Path, name: &str| {
            off_workers(|| match &layout {
                Some(layout) => layout.rename_folder(parent, name),
                None => disk::rename_folder_case(parent, name),
            })
        };
        let mut folders: Vec<(PathBuf, String)> = Vec::new();
        let undo_folders = |folders: &[(PathBuf, String)]| {
            for (parent, name) in folders.iter().rev() {
                if let Err(back) = name_folder(parent, name) {
                    tracing::warn!("Could not name the folder {} again: {back:#}", parent.join(name).display());
                }
            }
        };
        for (parent, name) in folders_by_case(seed, &changes) {
            match name_folder(&parent, name) {
                Ok(had) => folders.extend(had.map(|had| (parent, had))),
                Err(e) => {
                    undo_folders(&folders);
                    put_back(&mut at);
                    return Err(e);
                }
            }
        }
        #[cfg(test)]
        tests::reached(hash, tests::At::Renamed);

        // Kept in seeds.json against the .torrent's own names.
        let own = original(seed).ok();
        let own: HashMap<usize, &Vec<String>> =
            own.iter().flat_map(|m| &m.files).map(|f| (f.index, &f.path)).collect();
        let saved = self.edit_seed(hash, |s| {
            for (index, path) in &moved {
                if own.get(index) == Some(&path) {
                    s.renames.remove(index);
                } else {
                    s.renames.insert(*index, path.clone());
                }
            }
            Ok(())
        })
        .await;
        if let Err(e) = saved {
            // The list keeps the old names, so the files get them back.
            undo_folders(&folders);
            put_back(&mut at);
            return Err(e);
        }
        #[cfg(test)]
        tests::reached(hash, tests::At::ListSaved);
        self.forget_names(hash);
        self.metadata.lock().insert(hash.to_owned(), Arc::new(renamed));
        self.publish();
        Ok(true)
    }

    /// The files of `changes` on the disk: what stands in the way is looked for, the record written, and
    /// every file renamed, or none. Returns where each is. Blocks.
    fn rename_on_disk(
        &self,
        seed: &Seed,
        endings: &Endings,
        layout: Option<&DiskLayout>,
        changes: &[Change],
        is_whole: impl Fn(usize) -> bool,
    ) -> anyhow::Result<(Record, Vec<Option<PathBuf>>)> {
        let hash = seed.info_hash.as_str();
        for _ in 0..5 {
            let mut spots = match layout {
                Some(layout) => layout.hold(|held| spots_of(held, changes))?,
                None => Vec::new(),
            };
            // One that is left out may have been deleted by hand: nobody misses it, and it is noted as gone.
            for (spot, change) in spots.iter_mut().zip(changes) {
                if is_left_out(seed, change.index)
                    && matches!(&*spot, Spot::At(at) if !is_there(at))
                    && let Some(layout) = layout
                    && layout.look_on_disk(change.index)?.is_none()
                {
                    *spot = Spot::Nowhere;
                }
            }
            let steps = self.steps(seed, endings, &spots, changes, &is_whole)?;
            let mut at: Vec<Option<PathBuf>> = steps.iter().map(|s| Some(s.from.clone())).collect();
            let record = Record { hash: hash.to_owned(), files: steps, removed: None };
            if !record.files.is_empty() {
                self.left_names.lock().insert(hash.to_owned());
                let ready = record.save(&self.data_dir);
                if let Err(e) = ready.and_then(|()| make_folders(record.files.iter().map(|s| &s.to))) {
                    clean(&record.files, |s| &s.to);
                    self.forget_names(hash);
                    return Err(e);
                }
                #[cfg(test)]
                tests::reached(hash, tests::At::Recorded);
            }
            let between = || {
                #[cfg(test)]
                tests::reached(hash, tests::At::Between);
            };
            let done = match layout {
                None => Some(carry(&record.files, &mut at, between)),
                Some(layout) => layout.hold(|held| {
                    // The session has made or opened one meanwhile: it is looked at again.
                    if spots_of(held, changes).ok().as_ref() != Some(&spots) {
                        return None;
                    }
                    let done = carry(&record.files, &mut at, between);
                    // The first try at the way back while nobody can look.
                    let rel: fn(&Change) -> &Vec<String> = match &done {
                        Ok(()) => |c| &c.new,
                        Err(_) => {
                            let _ = carry_back(&record.files, &mut at);
                            |c| &c.old
                        }
                    };
                    held.renamed(located(&record, &at, changes, rel));
                    Some(done)
                }),
            };
            match done {
                None => {
                    clean(&record.files, |s| &s.to);
                    self.forget_names(hash);
                }
                Some(Ok(())) => {
                    clean(&record.files, |s| &s.from);
                    flush_folders(&record.files);
                    return Ok((record, at));
                }
                Some(Err(e)) => {
                    self.names_back(&record, &mut at, layout, changes, 1);
                    return Err(e);
                }
            }
        }
        bail!("The torrent changed meanwhile. Try again")
    }

    /// The way of every file that is on the disk, once it is sure that each can have its name.
    fn steps(
        &self,
        seed: &Seed,
        endings: &Endings,
        spots: &[Spot],
        changes: &[Change],
        is_whole: &impl Fn(usize) -> bool,
    ) -> anyhow::Result<Vec<Step>> {
        let mut volumes: HashMap<&Path, u64> = HashMap::new();
        for folder in changes.iter().map(|c| seed.file_folder(c.index)).collect::<HashSet<_>>() {
            // Names cannot be changed where nobody sees the files: they would be looked for by the new ones.
            let away = || format!("Could not open {}. Is its drive connected?", folder.display());
            let on = seed.drive.as_deref().filter(|d| folder.starts_with(d));
            ensure!(
                disk::volume_is_there(&disk::volume_root(folder)) && on.is_none_or(disk::is_mounted),
                away()
            );
            volumes.insert(folder, volume(folder).with_context(away)?);
        }
        let mut steps = Vec::new();
        for (i, change) in changes.iter().enumerate() {
            let spot = spots.get(i).unwrap_or(&Spot::Nowhere);
            // The parts of a file left out (issue #55) are named by the torrent, not by the file.
            if *spot == Spot::Kept || seed.part_of(change.index).is_some() {
                continue;
            }
            let folder = seed.file_folder(change.index);
            let (old, new) = (change.old_in(folder), change.new_in(folder));
            let names = match spot {
                Spot::At(at) if is_there(at) => vec![(at.clone(), disk::ending_there(at, &old, endings))],
                _ => disk::names_there(&old, endings),
            };
            ensure!(
                !names.is_empty()
                    || is_left_out(seed, change.index)
                    || !matches!(spot, Spot::At(_)) && !is_whole(change.index),
                "{} is gone from the disk. Check the files again to download it once more",
                old.display()
            );
            for (from, ending) in names {
                let stamp = Stamp::at(&from)
                    .with_context(|| format!("Could not open {}", from.display()))?
                    .with_context(|| format!("{} is gone", from.display()))?;
                let to = disk::with_incomplete_ext(&new, &ending);
                let (folder, volume) = (folder.to_owned(), volumes[folder]);
                steps.push(Step { index: change.index, folder, volume, from, to, ending, via: None, stamp });
            }
        }
        let mut own = HashSet::with_capacity(steps.len());
        for step in &steps {
            own.insert(path_key(&step.from)?);
        }
        for change in changes {
            for to in disk::names_of(&change.new_in(seed.file_folder(change.index)), endings) {
                ensure!(
                    !to.try_exists()? || own.contains(&path_key(&to)?),
                    "{} already exists. Choose a different name",
                    to.display()
                );
            }
        }
        tangle(&mut steps, &seed.info_hash);
        Ok(steps)
    }

    /// The files go back to their old names after all: one that another program holds for a moment is
    /// waited for, for a second, `tries` of it over already. When one does not get its name the record
    /// stays. A download in its session reads the file where it is and tries the name again each second
    /// (`DiskLayout::sync_names_but`); whatever else is to be done with it settles the names first.
    fn names_back(
        &self,
        record: &Record,
        at: &mut [Option<PathBuf>],
        layout: Option<&DiskLayout>,
        changes: &[Change],
        tries: u32,
    ) {
        let is_back = |at: &[Option<PathBuf>]| {
            record.files.iter().zip(at).all(|(s, at)| at.as_ref() == Some(&s.from))
        };
        let mut failed = make_folders(record.files.iter().map(|s| &s.from)).err();
        for attempt in tries..20 {
            if is_back(at) {
                break;
            }
            if attempt > 0 {
                std::thread::sleep(Duration::from_millis(50));
            }
            let done = match layout {
                None => carry_back(&record.files, at),
                Some(layout) => layout.hold(|held| {
                    let done = carry_back(&record.files, at);
                    held.renamed(located(record, at, changes, |c| &c.old));
                    done
                }),
            };
            failed = done.err();
        }
        clean(&record.files, |s| &s.to);
        if is_back(at) {
            flush_folders(&record.files);
            self.forget_names(&record.hash);
        } else if let Some(e) = failed {
            tracing::warn!("{LEFT}: {e:#}. It is tried again");
        }
    }

    /// No file of the download has a wrong name any more.
    fn forget_names(&self, hash: &str) {
        if !self.names_left(hash) {
            return;
        }
        match std::fs::remove_file(record_path(&self.data_dir, hash)) {
            Err(e) if !paths::is_absent(&e) => {
                tracing::warn!("Could not remove the record of a rename: {e}");
            }
            _ => {
                self.left_names.lock().remove(hash);
            }
        }
    }

    /// A rename has left a record: a file of the download may have a wrong name.
    pub(super) fn names_left(&self, hash: &str) -> bool {
        self.left_names.lock().contains(hash)
    }

    /// The record of an open download goes when `sync_disk_names` gave the last file its name. What that
    /// cannot do, or a file somebody deleted, is settled now and then (`NamesLook`). Call with `op_lock` held.
    pub(super) async fn mend_left_names(&self) {
        let left = self.left_names.lock().clone();
        self.names_looks.lock().retain(|hash, _| left.contains(hash));
        for hash in left {
            let layout = self.layouts.lock().get(&hash).cloned();
            let is_open = torrent_handle(self.session(Kind::Intake).as_ref(), &hash).is_some();
            let Some(layout) = layout.filter(|_| is_open) else { continue };
            let mut look = self.names_looks.lock().remove(&hash).unwrap_or_default();
            let was_named = std::mem::replace(&mut look.was_named, layout.all_named());
            if look.was_named && !was_named && off_workers(|| self.all_have_names(&hash, &layout)) {
                self.forget_names(&hash);
                continue;
            }
            let mut patience = Duration::ZERO;
            if look.task.is_none() && look.due.is_none_or(|due| Instant::now() >= due) {
                look.due = Some(Instant::now() + LOOK_AGAIN);
                look.task = self.look_for_left_names(&hash, layout);
                patience = Duration::from_millis(50);
            }
            let done = match &mut look.task {
                Some(task) => tokio::time::timeout(patience, task).await.ok(),
                None => None,
            };
            if let Some(done) = done {
                look.task = None;
                if matches!(done, Ok(true))
                    && let Err(e) = self.settle_left_names(&hash)
                {
                    tracing::debug!("\"{hash}\": {e:#}");
                }
            }
            if self.names_left(&hash) {
                self.names_looks.lock().insert(hash, look);
            }
        }
    }

    /// Asks the disk for the files of a record. True: it answers, and by now it does so at once.
    fn look_for_left_names(
        &self,
        hash: &str,
        layout: Arc<DiskLayout>,
    ) -> Option<tokio::task::JoinHandle<bool>> {
        let seed = self.seed(hash).ok()?;
        let path = record_path(&self.data_dir, hash);
        Some(tokio::task::spawn_blocking(move || {
            let look = || -> anyhow::Result<Located> {
                let steps = read_record(&path)?.unwrap_or_default().files;
                let (rels, goals) = wanted_names(&steps, &names_in_list(&seed)?);
                locate_open(&layout, &steps, &goals, &rels)
            };
            look().is_ok()
        }))
    }

    /// Takes the files out of `at` that lie under a name another torrent of the list or Air has by now: they
    /// are that one's. `goals`: the names of this download, which it keeps. Returns which they were.
    fn leave_to_others(&self, hash: &str, goals: &[PathBuf], at: &mut [Option<PathBuf>]) -> Vec<usize> {
        let strange = |(at, goal): (&Option<PathBuf>, &PathBuf)| {
            at.clone().filter(|at| at != goal && !disk::is_between(at))
        };
        let elsewhere: Vec<PathBuf> = at.iter().zip(goals).filter_map(strange).collect();
        let taken = self.taken_by_others(hash, &elsewhere);
        let mut lost = Vec::new();
        for (i, at) in at.iter_mut().enumerate() {
            if let Some(path) = at.take_if(|at| taken.contains(&*at)) {
                tracing::warn!("{LEFT}, and {} belongs to another torrent now", path.display());
                lost.push(i);
            }
        }
        lost
    }

    /// Each file of the record is known to have its own name, or that of an unfinished one, and none has the
    /// one in between. Asks the disk for what the layout does not know.
    fn all_have_names(&self, hash: &str, layout: &DiskLayout) -> bool {
        let record = match read_record(&record_path(&self.data_dir, hash)) {
            Ok(Some(record)) => record,
            Ok(None) => return true,
            Err(_) => return false,
        };
        let endings = layout.endings();
        let spots = layout.hold(|held| {
            record.files.iter().map(|s| held.spot(s.index).ok().zip(held.full(s.index))).collect::<Vec<_>>()
        });
        let all = record.files.iter().zip(spots).all(|(step, spot)| {
            !step.via.as_deref().is_some_and(is_there)
                && spot.is_some_and(|(spot, own)| match spot {
                    Spot::Kept => true,
                    Spot::At(at) => disk::names_of(&own, &endings).contains(&at),
                    Spot::Nowhere => !disk::names_there(&own, &endings).is_empty(),
                })
        });
        if all {
            flush_folders(&record.files);
        }
        all
    }

    /// Gives the files of a rename that was cut off, or could not be taken back, the names the list has
    /// for them; nothing when there is no such rename. An error says what stands in the way, and leaves
    /// the record: before anything else is done with the files this is to be asked. Call with `op_lock` held.
    pub(super) fn settle_left_names(&self, hash: &str) -> anyhow::Result<()> {
        let is_open = torrent_handle(self.session(Kind::Intake).as_ref(), hash).is_some();
        if !is_open {
            self.settle_names_aside(hash)?;
        }
        if !self.names_left(hash) {
            return Ok(());
        }
        off_workers(|| {
            if let Some(mut record) = read_record(&record_path(&self.data_dir, hash))? {
                let Ok(seed) = self.seed(hash) else {
                    self.set_names_aside(&record)?;
                    self.forget_names(hash);
                    return Ok(());
                };
                let elsewhere: Vec<Step> = record
                    .files
                    .extract_if(.., |s| !aside::same_path(seed.file_folder(s.index), &s.folder))
                    .collect();
                if !elsewhere.is_empty() {
                    self.set_names_aside(&Record { files: elsewhere, ..record.clone() })?;
                    record.save(&self.data_dir)?;
                }
                let layout = self.layouts.lock().get(hash).cloned().filter(|_| is_open);
                if self.settle_on_disk(&record, &seed, layout.as_deref())? {
                    self.read_again(hash)?;
                    if is_open {
                        // Its session goes by pieces of a file it has no more.
                        self.rechecks_due.lock().insert(hash.to_owned());
                    }
                }
            }
            self.forget_names(hash);
            Ok(())
        })
    }

    /// A file of a rename could not be told from another one, and was left alone.
    fn read_again(&self, hash: &str) -> anyhow::Result<()> {
        tracing::warn!("{LEFT}, and not every file could be told: all of them are read again");
        self.verified.lock().remove(hash);
        let id = Id20::from_str(hash).map_err(|e| anyhow!("{e}"))?;
        Ok(drop_files::forget_pieces(&self.data_dir, id)?)
    }

    /// True: a file could not be told from another one, and was left alone.
    fn settle_on_disk(
        &self,
        record: &Record,
        seed: &Seed,
        layout: Option<&DiskLayout>,
    ) -> anyhow::Result<bool> {
        let mut steps = record.files.clone();
        let (rels, goals) = wanted_names(&steps, &names_in_list(seed)?);
        let Located { mut at, mut doubt } = match layout {
            None => locate(&steps, &goals)?,
            Some(layout) => locate_open(layout, &steps, &goals, &rels)?,
        };
        let lost = self.leave_to_others(&record.hash, &goals, &mut at);
        doubt |= !lost.is_empty();
        let mut kept = Vec::new();
        for ((step, goal), at) in steps.iter_mut().zip(&goals).zip(&at) {
            step.to.clone_from(goal);
            kept.extend(at.is_some().then(|| step.clone()));
        }
        make_folders(kept.iter().map(|s| &s.to))?;
        let done = match layout {
            None => carry(&steps, &mut at, || ()),
            Some(layout) => layout.hold(|held| {
                let done = carry(&steps, &mut at, || ());
                let files = steps.iter().zip(&rels).zip(&at);
                held.renamed(files.map(|((s, rel), at)| (s.index, rel.clone(), at.clone())));
                let is_gone = |held: &disk::Held, step: &Step| {
                    let own = held.full(step.index);
                    matches!(held.spot(step.index), Ok(Spot::At(at)) if Some(&at) != own.as_ref() && !is_there(&at))
                };
                for (i, step) in steps.iter().enumerate() {
                    if lost.contains(&i) || is_gone(held, step) {
                        held.lost(step.index);
                    }
                }
                done
            }),
        };
        clean(&record.files, |s| &s.from);
        clean(&record.files, |s| &s.to);
        flush_folders(&kept);
        done.context(LEFT)?;
        Ok(doubt)
    }

    /// The renames a crash or a power cut stopped, settled before any session opens a file.
    pub(super) fn recover_renames(&self) {
        for entry in std::fs::read_dir(self.data_dir.join("renames")).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(hash) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            self.left_names.lock().insert(hash.to_owned());
            if let Err(e) = self.settle_left_names(hash) {
                tracing::warn!("\"{hash}\": {e:#}");
            }
        }
        self.recover_names_aside();
    }

    /// The files of a download that is about to be removed with them, and have another name than the list
    /// says: a rename that could not be settled (`settle_left_names`) left them so.
    pub(super) fn files_with_wrong_names(&self, seed: &Seed) -> Vec<PathBuf> {
        let hash = seed.info_hash.as_str();
        let look = |path: &Path| -> anyhow::Result<Vec<PathBuf>> {
            let mut steps = read_record(path)?.unwrap_or_default().files;
            steps.retain(|s| aside::same_path(seed.file_folder(s.index), &s.folder));
            let (rels, goals) = wanted_names(&steps, &names_in_list(seed)?);
            let mut at = locate(&steps, &goals)?.at;
            self.leave_to_others(hash, &goals, &mut at);
            let endings = seed.endings();
            let wrong = at.into_iter().zip(&steps).zip(&rels).filter_map(|((at, step), rel)| {
                at.filter(|at| !disk::names_of(&step.folder.join(rel), &endings).contains(at))
            });
            Ok(wrong.collect())
        };
        off_workers(|| {
            let mut records = self.names_set_aside(hash);
            records.extend(self.names_left(hash).then(|| record_path(&self.data_dir, hash)));
            let mut wrong = Vec::new();
            for path in records {
                match look(&path) {
                    Ok(files) => wrong.extend(files),
                    Err(e) => tracing::warn!("\"{}\": {e:#}", seed.shown_name()),
                }
            }
            wrong
        })
    }
}

/// The file is not chosen for download.
fn is_left_out(seed: &Seed, index: usize) -> bool {
    seed.only_files.as_ref().is_some_and(|chosen| !chosen.contains(&index))
}

/// What the layout knows of the files of `changes`, in their order.
fn spots_of(held: &disk::Held, changes: &[Change]) -> anyhow::Result<Vec<Spot>> {
    changes.iter().map(|c| held.spot(c.index)).collect()
}

/// The path the list has for each file, in the folder it is in.
fn names_in_list(seed: &Seed) -> anyhow::Result<HashMap<usize, PathBuf>> {
    let (_, meta) = read_seed_metainfo(seed)?;
    Ok(meta.files.iter().map(|f| (f.index, meta.own_path(f).iter().collect())).collect())
}

/// The .torrent's own names, by the rules the record reads them.
fn original(seed: &Seed) -> anyhow::Result<Metainfo> {
    let bytes = std::fs::read(&seed.torrent_file)
        .with_context(|| format!("File not found: {}", seed.torrent_file.display()))?;
    Metainfo::parse_with(&bytes, seed.name_rules())
}

/// A file and its paths in the torrent.
struct Change {
    index: usize,
    old: Vec<String>,
    new: Vec<String>,
}

impl Change {
    fn old_in(&self, folder: &Path) -> PathBuf {
        folder.join(self.old.iter().collect::<PathBuf>())
    }

    fn new_in(&self, folder: &Path) -> PathBuf {
        folder.join(self.new.iter().collect::<PathBuf>())
    }
}

/// Every file of a rename for `Held::renamed`: its path in the torrent, and where it is on the disk.
fn located<'a>(
    record: &'a Record,
    at: &'a [Option<PathBuf>],
    changes: &'a [Change],
    rel: fn(&Change) -> &Vec<String>,
) -> impl Iterator<Item = (usize, PathBuf, Option<PathBuf>)> + 'a {
    let mut on_disk: HashMap<usize, &PathBuf> = HashMap::new();
    for (step, at) in record.files.iter().zip(at) {
        if let Some(at) = at {
            on_disk.entry(step.index).or_insert(at);
        }
    }
    changes
        .iter()
        .map(move |c| (c.index, rel(c).iter().collect(), on_disk.get(&c.index).map(|p| (*p).clone())))
}

/// The folders whose name changes only its case, with the folder over each: the upper ones first.
fn folders_by_case<'a>(seed: &Seed, changes: &'a [Change]) -> Vec<(PathBuf, &'a str)> {
    let mut seen = HashSet::new();
    let mut folders = Vec::new();
    for change in changes {
        let home = seed.file_folder(change.index);
        for depth in 0..change.new.len().min(change.old.len()).saturating_sub(1) {
            let (old, new) = (&change.old[depth], &change.new[depth]);
            if old == new || old.to_lowercase() != new.to_lowercase() {
                continue;
            }
            let parent = home.join(change.new[..depth].iter().collect::<PathBuf>());
            if seen.insert((parent.clone(), new)) {
                folders.push((depth, parent, new.as_str()));
            }
        }
    }
    folders.sort_by_key(|(depth, ..)| *depth);
    folders.into_iter().map(|(_, parent, new)| (parent, new)).collect()
}

#[cfg(test)]
#[path = "rename_tests.rs"]
mod tests;
