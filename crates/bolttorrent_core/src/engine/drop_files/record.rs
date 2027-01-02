//! What is on the disk of a deletion of files (issue #34): the small files with what is kept of
//! them, and the record written before the first change. A power cut at any moment leaves the
//! record; the next start looks at which files are gone and finishes from there. It never deletes
//! a file of the user's: one that is still there stays, and stays in the torrent.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{File, OpenOptions},
    io::{Seek as _, SeekFrom, Write as _},
    path::{Path, PathBuf},
};

use anyhow::{Context, ensure};
use librqbit::{KeptEnds, TorrentLayout};
use serde::{Deserialize, Serialize};

use super::{
    super::{
        moves::journal::{DriveAway, volume},
        paths, read_seed_metainfo,
    },
    clear, ends_of, has,
};
use crate::{
    disk::{self, Endings},
    store::Seed,
};

/// The ending of a small file while it is written.
pub(in crate::engine) const UNFINISHED: &str = ".new";

/// A deletion under way, in `drops/<hash>.json` of the data folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Record {
    pub hash: String,
    /// The torrent's folder, where the small files are.
    pub home: PathBuf,
    pub files: Vec<Entry>,
    /// The other way: files deleted before that come back (`back.rs`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub back: bool,
    /// The folders made for the torrent that stood empty and were about to go (`clean`): one of them that is not there
    /// went by that, and nobody renamed it.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub emptied: BTreeSet<PathBuf>,
}

/// One file of it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Entry {
    pub index: usize,
    /// The folder it is in, its path there, and the drive that held the folder.
    pub folder: PathBuf,
    pub rel: PathBuf,
    pub volume: u64,
    pub kept: KeptEnds,
    /// It had no file under its name when this began (issue #191).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// Nothing of it is kept: nor were its ends in the folder for parts, or no file that stays is chosen (issue #201).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lost: bool,
}

/// The file of `Record` for a torrent.
pub(super) fn path_of(data: &Path, hash: &str) -> PathBuf {
    folder_of(data).join(format!("{hash}.json"))
}

pub(super) fn folder_of(data: &Path) -> PathBuf {
    data.join("drops")
}

/// The small file with what is kept of file `index`.
pub(in crate::engine) fn side_of(home: &Path, hash: &str, index: usize) -> PathBuf {
    home.join(disk::kept_path(hash, index).iter().collect::<PathBuf>())
}

/// Whether the file is there under any of its names. An error when that cannot be told.
fn is_there(folder: &Path, rel: &Path, endings: &Endings) -> anyhow::Result<bool> {
    for path in disk::names_of(&folder.join(rel), endings) {
        match std::fs::symlink_metadata(&path) {
            Ok(_) => return Ok(true),
            Err(e) if paths::is_absent(&e) => {}
            Err(e) => return Err(e).with_context(|| format!("Could not check {}", path.display())),
        }
    }
    Ok(false)
}

/// The small file is there with both ends.
pub(in crate::engine) fn is_whole(side: &Path, kept: &KeptEnds) -> bool {
    kept.stored() > 0
        && std::fs::symlink_metadata(side).is_ok_and(|m| m.is_file() && m.len() >= kept.stored())
}

/// The files deleted before of which nothing is kept.
pub(super) fn without_sides(seed: &Seed) -> impl Iterator<Item = usize> + '_ {
    let is_kept = |index, kept| is_whole(&side_of(&seed.folder, &seed.info_hash, index), kept);
    seed.deleted_files.iter().filter(move |(index, kept)| !is_kept(**index, kept)).map(|(index, _)| *index)
}

/// Copies what is kept of `from` into a new small file `side`, on the drive before it takes the
/// name. One of that name was left by a deletion that was cut off: the list knows of none here. `length` is the file's in the torrent: an unfinished one may be shorter, and what it
/// does not have was never downloaded.
pub(in crate::engine) fn write_side(
    from: &Path,
    side: &Path,
    kept: &KeptEnds,
    length: u64,
) -> anyhow::Result<()> {
    copy_ends(from, side, kept, &[(0, 0, kept.head), (length - kept.tail, kept.head, kept.tail)])
}

/// The same from a small file in the folder for parts, which has the ends as this one does. It may be shorter as well.
pub(super) fn copy_side(from: &Path, side: &Path, kept: &KeptEnds) -> anyhow::Result<()> {
    copy_ends(from, side, kept, &[(0, 0, kept.stored())])
}

/// `ranges`: where in `from`, where in the small file, how many bytes.
fn copy_ends(from: &Path, side: &Path, kept: &KeptEnds, ranges: &[(u64, u64, u64)]) -> anyhow::Result<()> {
    let mut name = side.as_os_str().to_owned();
    name.push(UNFINISHED);
    let unfinished = PathBuf::from(name);
    let written = (|| {
        let dir = side.parent().context("bug: no parent")?;
        disk::make_parts_dir(dir)?;
        match std::fs::remove_file(&unfinished) {
            Err(e) if !paths::is_absent(&e) => return Err(e.into()),
            _ => {}
        }
        let mut src = File::open(from)?;
        let has = src.metadata()?.len();
        let mut dst = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&unfinished)?;
        // An end that was never downloaded, a hole there, takes no room here either (issue #209).
        disk::set_hollow(&dst, kept.stored())?;
        for &(offset, at, len) in ranges {
            let there = len.min(has.saturating_sub(offset));
            src.seek(SeekFrom::Start(offset))?;
            let copied = disk::copy_hollow(&mut src, &mut dst, at, there)?;
            ensure!(copied == there, "the file got shorter meanwhile");
        }
        dst.flush()?;
        librqbit::sync::sync_all(&dst)?;
        drop(dst);
        disk::put_in_place(&unfinished, side, from)
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&unfinished);
        return Err(e).with_context(|| {
            format!(
                "Could not keep the part of {} the other files need",
                from.display()
            )
        });
    }
    Ok(())
}

/// What the disk says became of a deletion, and what follows from it.
#[derive(Debug, Default)]
pub(super) struct Outcome {
    /// The files of the record that are gone, with what was to be kept of each.
    pub gone: BTreeMap<usize, KeptEnds>,
    /// The files of the record still there that lost a piece they shared with one that is gone.
    pub lost: BTreeSet<usize>,
    /// The pieces the torrent has now, and those its session is to take out itself; None when they were not
    /// known before.
    pub have: Option<Vec<u8>>,
    /// Every file still chosen is whole; None when that is not known.
    pub complete: Option<bool>,
    /// How much of each file is there by those pieces.
    pub left: Option<Vec<u64>>,
    /// The deleted files, of this and of earlier deletions, whose small file is still of use.
    sides: BTreeSet<usize>,
}

/// How much of each file, by index, lies in the pieces `have` names.
pub(super) fn bytes_had(layout: &TorrentLayout, have: &[u8]) -> Vec<u64> {
    let piece = u64::from(layout.piece_length);
    let of = |index: usize| {
        let file = &layout.files[index];
        let (start, end) = (file.offset_in_torrent, file.offset_in_torrent + file.len);
        let pieces = layout.pieces_of_file(index).filter(|p| has(have, *p));
        pieces.map(|p| end.min((u64::from(p) + 1) * piece) - start.max(u64::from(p) * piece)).sum()
    };
    (0..layout.files.len()).map(of).collect()
}

impl Record {
    pub fn id(&self) -> anyhow::Result<librqbit::dht::Id20> {
        self.hash.parse().map_err(|e| anyhow::anyhow!("{e}"))
    }

    /// Looks at the disk after the deletion, whatever stopped it. `have`: the pieces the torrent
    /// had before. Changes nothing, and may be asked again and again.
    pub fn outcome(&self, seed: &Seed, have: Option<Vec<u8>>) -> anyhow::Result<Outcome> {
        let mut out = Outcome::default();
        let endings = seed.endings();
        for file in &self.files {
            if volume(&file.folder).ok() != Some(file.volume) {
                return Err(DriveAway::new(format!(
                    "The deletion of its files is not finished. Is the drive of {} connected?",
                    file.folder.display()
                ))
                .into());
            }
            // Its ends are only in the folder for parts still: it was cut off before anything was done.
            let is_waiting = file.gone
                && !file.lost
                && seed.part_of(file.index).is_some()
                && !is_whole(&side_of(&self.home, &self.hash, file.index), &file.kept);
            if !is_waiting && !is_there(&file.folder, &file.rel, &endings)? {
                out.gone.insert(file.index, file.kept);
            }
        }
        let (torrent, _) = read_seed_metainfo(seed)?;
        let layout = TorrentLayout::of(torrent, seed.name_rules())?;
        // What a lost file shared. The map keeps such a piece for the session to take out: it knows by it that the
        // parts in the files that stay are whole (issue #54).
        let left_to_session: BTreeSet<u32> = self
            .files
            .iter()
            .filter(|f| f.lost && out.gone.contains_key(&f.index))
            .map(|f| f.index)
            // Those of an earlier deletion, when the session has not looked since.
            .chain(without_sides(seed))
            .flat_map(|index| ends_of(&layout, index))
            .collect();
        let mut deleted = seed.deleted_files.clone();
        deleted.extend(&out.gone);
        let stays = |piece: u32| {
            layout.files_of_piece(piece).any(|other| !deleted.contains_key(&other))
        };
        let before = have.filter(|h| h.len() == (layout.pieces as usize).div_ceil(8));
        let mut after = before.clone();
        for (&index, kept) in &deleted {
            let whole = is_whole(&side_of(&self.home, &self.hash, index), kept);
            for piece in layout.pieces_of_file(index) {
                if !((whole || left_to_session.contains(&piece)) && stays(piece))
                    && let Some(after) = &mut after
                {
                    clear(after, piece);
                }
            }
        }
        for (&index, kept) in &deleted {
            let pieces = layout.pieces_of_file(index);
            let used = [pieces.start, pieces.end.saturating_sub(1)]
                .iter()
                .filter(|p| !left_to_session.contains(p))
                .any(|&p| after.as_ref().map_or_else(|| stays(p), |after| has(after, p)));
            if used && is_whole(&side_of(&self.home, &self.hash, index), kept) {
                out.sides.insert(index);
            }
        }
        if let (Some(before), Some(after)) = (&before, &after) {
            out.lost = self
                .files
                .iter()
                .filter(|f| !out.gone.contains_key(&f.index))
                .filter(|f| {
                    layout.pieces_of_file(f.index).any(|p| has(before, p) && !has(after, p))
                })
                .map(|f| f.index)
                .collect();
            let chosen = |index: usize| {
                seed.only_files.as_ref().is_none_or(|files| files.contains(&index))
                    && !deleted.contains_key(&index)
                    && !out.lost.contains(&index)
            };
            // It was finished without a piece it lacks for want of a file left out (issue #54), and
            // it still is.
            let is_whole = |p| has(after, p) || seed.finished_unix.is_some() && !has(before, p);
            out.complete = Some(
                (0..layout.files.len())
                    .filter(|&i| !layout.files[i].attrs.padding && chosen(i))
                    .all(|i| layout.pieces_of_file(i).all(is_whole)),
            );
        }
        out.left = after.as_ref().map(|have| bytes_had(&layout, have));
        out.have = after;
        Ok(out)
    }

    /// The deletion is in the list: what no file needs any more goes, then the folders left
    /// empty behind the files that are gone. Nothing here can fail for good:
    /// a small file that stays takes little room, and the next deletion sweeps it. `own`: the folder of the files
    /// goes too once it is empty. Returns those that went, now or the last time, when it was cut off after that. The record
    /// stays until the list has heard of it (`forget`).
    pub fn clean(&self, data: &Path, outcome: &Outcome, own: bool) -> BTreeSet<PathBuf> {
        sweep_sides(&self.home, &self.hash, |index| outcome.sides.contains(&index));
        let mut by_folder: HashMap<&Path, Vec<PathBuf>> = HashMap::new();
        for file in self.files.iter().filter(|f| outcome.gone.contains_key(&f.index)) {
            by_folder.entry(&file.folder).or_default().push(file.rel.clone());
        }
        for (folder, rels) in by_folder {
            disk::remove_empty_parents(folder, &rels);
        }
        let is_absent = |folder: &Path| std::fs::symlink_metadata(folder).is_err_and(|e| paths::is_absent(&e));
        let mut noted = self.clone();
        let mut went: BTreeSet<PathBuf> = noted.emptied.iter().filter(|f| own && is_absent(f)).cloned().collect();
        let folders: BTreeSet<&PathBuf> = self.files.iter().map(|f| &f.folder).chain([&self.home]).filter(|_| own).collect();
        // Never a link to one: that is somebody's.
        let is_plain = |folder: &Path| std::fs::symlink_metadata(folder).is_ok_and(|m| m.is_dir());
        let is_empty = |folder: &Path| std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none());
        let empty: BTreeSet<PathBuf> =
            folders.into_iter().filter(|f| is_plain(f) && is_empty(f)).cloned().collect();
        if empty.is_empty() {
            return went;
        }
        noted.emptied.extend(empty.iter().cloned());
        if let Err(e) = noted.save(data) {
            // An empty folder that stays does no harm.
            tracing::warn!("{e:#}");
            return went;
        }
        went.extend(empty.into_iter().filter(|folder| std::fs::remove_dir(folder).is_ok()));
        went
    }

    /// The files of a torrent with none chosen that the list (`seed`, as it is after this) counts bytes of, and that are
    /// not on the disk (issue #215): those of a folder that `went`, for it was empty, and those the pieces of the files
    /// deleted now reach into, whose bytes may never have been in a file of their own. The others are not looked for.
    pub fn not_there(&self, outcome: &Outcome, went: &BTreeSet<PathBuf>, seed: &Seed) -> BTreeSet<usize> {
        let Some(had) = seed.before_none.as_deref().filter(|_| seed.has_no_files()) else { return BTreeSet::new() };
        let Ok((torrent, meta)) = read_seed_metainfo(seed) else { return BTreeSet::new() };
        let Ok(layout) = TorrentLayout::of(torrent, seed.name_rules()) else { return BTreeSet::new() };
        let beside: BTreeSet<usize> = (outcome.gone.keys())
            .flat_map(|index| ends_of(&layout, *index))
            .flat_map(|piece| layout.files_of_piece(piece).collect::<Vec<_>>())
            .collect();
        // Their drives were there a moment ago (`outcome`).
        let folders: BTreeSet<&Path> = self.files.iter().map(|f| f.folder.as_path()).collect();
        let is_gone = |index: usize, rel: &Path| {
            let folder = seed.file_folder(index);
            went.contains(folder)
                || beside.contains(&index)
                    && folders.contains(folder)
                    && folder.is_dir()
                    && is_there(folder, rel, &meta.endings).is_ok_and(|there| !there)
        };
        (meta.files.iter())
            .filter(|f| !seed.deleted_files.contains_key(&f.index) && seed.part_of(f.index).is_none())
            .filter(|f| had.have_of(f.index, f.length) > 0 && is_gone(f.index, &f.path.iter().collect::<PathBuf>()))
            .map(|f| f.index)
            .collect()
    }

    pub fn save(&self, data: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(folder_of(data))?;
        crate::store::save_json(&path_of(data, &self.hash), self)
            .context("Could not note what is being deleted, so nothing was")
    }

    pub fn forget(&self, data: &Path) {
        if let Err(e) = std::fs::remove_file(path_of(data, &self.hash))
            && !paths::is_absent(&e)
        {
            tracing::warn!("Could not remove the record of a deletion of files: {e}");
        }
    }

    /// Nothing was deleted: the small files made for it go.
    pub fn undo(&self, data: &Path, seed: &Seed) {
        sweep_sides(&self.home, &self.hash, |index| seed.deleted_files.contains_key(&index));
        self.forget(data);
    }
}

/// Removes the small files of a torrent but the ones to `keep`, and their folder when nothing is
/// left in it. Those of other torrents in the same folder are not touched.
pub(super) fn sweep_sides(home: &Path, hash: &str, keep: impl Fn(usize) -> bool) {
    let dir = home.join(librqbit::KEPT_FOLDER);
    // Never through a link: the folder is made by this program, or it is not ours.
    if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
        return;
    }
    let prefix = format!("{}-", hash.get(..16).unwrap_or(hash));
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(&prefix)) else {
            continue;
        };
        let (of, finished) = match rest.strip_suffix(UNFINISHED) {
            Some(of) => (of, false),
            None => (rest, true),
        };
        let Some(index) = of.strip_suffix(".kept").and_then(|n| n.parse::<usize>().ok()) else {
            continue;
        };
        if (!finished || !keep(index))
            && let Err(e) = std::fs::remove_file(entry.path())
        {
            tracing::debug!("Could not remove {}: {e}", entry.path().display());
        }
    }
    if std::fs::remove_dir(&dir).is_err() {
        disk::hide_kept_folder(home);
    }
}

/// The record of a deletion that was cut off, None when there is none.
pub(super) fn read(data: &Path, hash: &str) -> anyhow::Result<Option<Record>> {
    let path = path_of(data, hash);
    match std::fs::read(&path) {
        Ok(bytes) => {
            let record: Record = serde_json::from_slice(&bytes)
                .with_context(|| format!("{} is damaged", path.display()))?;
            ensure!(record.hash == hash, "{} is of another torrent", path.display());
            Ok(Some(record))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Every record there is. One that cannot be read is left where it is: it only says what was
/// being done, and what is on the disk is looked at whenever its torrent is opened.
pub(super) fn all(data: &Path) -> Vec<Record> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder_of(data)).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(hash) = name.to_str().and_then(|n| n.strip_suffix(".json")) else {
            continue;
        };
        match read(data, hash) {
            Ok(record) => out.extend(record),
            Err(e) => tracing::warn!("{e:#}"),
        }
    }
    out
}

/// Every file a record of a deletion names, by the torrent's name for it. An error: one of them cannot be read.
pub(in crate::engine) fn named_files(data: &Path) -> anyhow::Result<Vec<PathBuf>> {
    let entries = match std::fs::read_dir(folder_of(data)) {
        Err(e) if paths::is_absent(&e) => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut names = Vec::new();
    for entry in entries {
        let name = entry?.file_name();
        let Some(hash) = name.to_str().and_then(|n| n.strip_suffix(".json")) else { continue };
        for file in read(data, hash)?.into_iter().flat_map(|r| r.files) {
            names.push(file.folder.join(file.rel));
        }
    }
    Ok(names)
}

/// The saved pieces of a download out of its session (`Shared::save_pieces`).
pub(super) fn pieces_path(data: &Path, id: librqbit::dht::Id20) -> PathBuf {
    data.join("session-intake").join(format!("{id:?}.bitv"))
}

/// The saved pieces are those of a download with some not read yet (issue #32), and have a file
/// of their own.
pub(in crate::engine) fn has_unread(data: &Path, id: librqbit::dht::Id20) -> bool {
    pieces_path(data, id).with_extension("part").exists()
}

/// The pieces of a download out of its session that are known to be hashed count no more (issue #72):
/// before others are saved for it, or its files change.
pub(in crate::engine) fn forget_hashed(data: &Path, id: librqbit::dht::Id20) -> std::io::Result<()> {
    match std::fs::remove_file(pieces_path(data, id).with_extension("hashed")) {
        Err(e) if !paths::is_absent(&e) => Err(e),
        _ => Ok(()),
    }
}

/// Nothing is known of the pieces any more: every one is read. Whichever of the two files there
/// is goes; a `.part` left behind would still call a file that is back missing. So does what is
/// known of the pieces it shares with files left out (issue #54).
pub(in crate::engine) fn forget_pieces(data: &Path, id: librqbit::dht::Id20) -> std::io::Result<()> {
    forget_hashed(data, id)?;
    let saved = pieces_path(data, id);
    for path in [saved.with_extension("border"), saved.with_extension("part"), saved.with_extension("behind"), saved] {
        match std::fs::remove_file(path) {
            Err(e) if !paths::is_absent(&e) => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

pub(in crate::engine) fn saved_pieces(data: &Path, id: librqbit::dht::Id20) -> Option<Vec<u8>> {
    std::fs::read(pieces_path(data, id)).ok()
}
