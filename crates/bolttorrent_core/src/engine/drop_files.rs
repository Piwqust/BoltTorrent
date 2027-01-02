//! "Delete from disk" for chosen files of a download (issue #34): they leave the disk, are not
//! downloaded from now on, and the download goes on seeding the rest.
//!
//! A piece can lie across a file that goes and one that stays. Its bytes in the file that goes
//! are the only thing kept: at most the first and the last piece's worth of it, in a small file
//! under a hidden folder of the torrent's folder (`disk::kept_path`). A file cut down in its own
//! place would have done as well, but its name would stay in the folder, as large as before to
//! look at, with nothing in it to open; and on an exFAT or a network drive, which know no sparse
//! files, it would not free a byte. The small file is the torrent's file in the place of the
//! deleted one (`disk::apply_deleted`): a move, a rename of the folder, a check, "remove with
//! files" all take it along without knowing of it.
//!
//! BitTorrent has no word for "I no longer have this piece". So the download leaves its session
//! and comes back with a smaller map of pieces: every peer is disconnected and gets the new map
//! when it connects again. A piece that is gone is not in the map, and its bytes cannot be read
//! (`KeptEnds::place`), so nobody is ever sent others in their place.
//!
//! Nothing is deleted until everything was looked at: the paths (no link, no file of Air or of
//! another download, nothing larger than the torrent says), what other programs have open, the
//! Recycle Bin, the room for the small files, and every shared piece, read back from the small
//! files and hashed. A file that changed meanwhile stops it. What is done is noted before it is
//! begun (`record.rs`), and a start after a power cut finishes from there.
//!
//! A chosen file may be gone from the disk already, deleted by hand (issue #191). It is noted as deleted with
//! the others, and nothing can be kept of it: a piece it shared with a file that stays is not there any more. The
//! map goes on naming that piece until the torrent is back in its session, which finds the file gone, takes the
//! piece out of the map before anything is sent, and remembers that the parts in the files that stay were whole
//! (issue #54): so they are not downloaded again for it. Only a file whose folder and drive are there is gone. One
//! of which only the ends are there, in the folder for parts (issue #55), loses nothing: they are kept as any other's.
//!
//! The last chosen file may go as well (issue #201). The download stays in the list as one with no file chosen
//! (`Seed::leave_all_out`), and files of such a one can be deleted too. Nothing needs the ends of what goes then, so
//! none are written; to the map of pieces these files are as ones that were gone before.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

use librqbit::{KeptEnds, ReadOnlyCheck, TorrentLayout};

use crate::{
    adding::{self, RemoveMode},
    disk::Endings,
};
use moves::journal::{self, Stamp};
use record::{Entry, Record};

mod back;
mod record;
pub(super) use back::{is_same_file, rebuild};
use record::bytes_had;
pub(super) use record::{
    UNFINISHED, named_files, forget_hashed, forget_pieces, has_unread, is_whole as is_kept_whole, saved_pieces, side_of as kept_file, write_side,
};

/// The event of files deleted while their torrent stays begins with this; their number follows.
pub(super) const FILES_DELETED: &str = "Files deleted from the disk";

/// The same of files that were not there any more (issue #191). It begins with `FILES_DELETED`: it is news of the torrent.
const FILES_NOTED: &str = "Files deleted from the disk before, noted now";

/// Said before the reason a deletion was refused for.
const NOTHING: &str = "Nothing was deleted";

/// The download runs with what it lacks, and some of its files wait for their check (issue #32).
const NOT_ALL_CHECKED: &str =
    "Some of its files are not checked yet. Try again when their check is over";

/// What "Delete from disk" would do with chosen files of a download, told before it is done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileDeletion {
    /// The files, by index, sorted, each once. Files deleted before are left out.
    pub files: Vec<usize>,
    /// Their sizes in the torrent, together.
    pub bytes: u64,
    /// How many of them are on the disk now, whole or in part. None: nothing is deleted, they are only noted as
    /// deleted (issue #191).
    pub on_disk: u32,
    /// The others, by index: whoever says yes to this says yes to noting these, not to deleting them
    /// (`Engine::delete_files_told`).
    pub not_there: Vec<usize>,
    /// Those on the disk of which not all is known to come from this torrent, by index: one may be somebody's own file under
    /// the name of the torrent's, or have the beginning of a piece. They go only with a yes of somebody who was told of them
    /// (`Engine::delete_files_told`).
    pub not_known: Vec<usize>,
    /// Those not there (`not_there`) may only be away, with a drive or in a folder somebody renamed: none of the torrent's
    /// files was seen in the folder they were in. They are noted as deleted only with a yes of somebody who was told of this (`Engine::delete_files_told`).
    pub may_be_away: bool,
    /// Those of them that are chosen now, by index. Who was told that one is not does not say yes to leaving it out.
    pub chosen: Vec<usize>,
    /// The room they take on the drive now (a sparse file less than its size), less what is kept.
    pub freed_bytes: u64,
    /// Kept in small hidden files: parts of pieces that files that stay need.
    pub kept_bytes: u64,
    /// They go to the Recycle Bin (the Trash on a Mac), not for good.
    pub to_bin: bool,
    /// No file is chosen in the torrent once they are gone: it stays in the list and stands (`Seed::has_no_files`).
    pub none_chosen: bool,
}

/// What `delete_files` did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeletedFiles {
    /// Files deleted from the disk and not downloaded any more.
    pub deleted: u32,
    /// Files that were not there any more, noted as deleted too (issue #191).
    pub were_gone: u32,
    /// Files still on the disk, with the reason.
    pub kept: Vec<String>,
}

/// A download whose deletion of files is not over (`Shared::drops`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DropState {
    /// Its files are going now.
    Working,
    /// It was cut off and cannot be finished yet (the drive is away).
    Left,
}

/// The bit of piece `piece` in a map of pieces as a session keeps it (the first piece in the
/// highest bit of the first byte).
fn has(have: &[u8], piece: u32) -> bool {
    let i = piece as usize;
    have.get(i / 8).is_some_and(|b| b & (0x80 >> (i % 8)) != 0)
}

fn clear(have: &mut [u8], piece: u32) {
    let i = piece as usize;
    if let Some(b) = have.get_mut(i / 8) {
        *b &= !(0x80 >> (i % 8));
    }
}

/// The pieces the torrent has that file `index` shares with a file that is not in `gone`: the
/// first and the last one at most.
fn shared_pieces(
    layout: &TorrentLayout,
    index: usize,
    gone: &BTreeSet<usize>,
    have: &[u8],
) -> BTreeSet<u32> {
    ends_of(layout, index)
        .into_iter()
        .filter(|&p| has(have, p) && layout.files_of_piece(p).any(|other| !gone.contains(&other)))
        .collect()
}

/// The first and the last piece of file `index`: the only ones another file can lie in.
fn ends_of(layout: &TorrentLayout, index: usize) -> BTreeSet<u32> {
    let pieces = layout.pieces_of_file(index);
    if pieces.is_empty() { BTreeSet::new() } else { [pieces.start, pieces.end - 1].into() }
}

/// A file to delete.
#[derive(Debug, Clone)]
struct Doomed {
    index: usize,
    folder: PathBuf,
    rel: PathBuf,
    length: u64,
    kept: KeptEnds,
}

/// What somebody was told before they said yes.
#[derive(Debug, Clone, Default)]
struct Told {
    /// These are not on the disk: none of them is deleted.
    gone: BTreeSet<usize>,
    /// These may be files of their own (`FileDeletion::not_known`): no other such file is deleted. None: it is only looked
    /// what there is to tell.
    not_known: Option<BTreeSet<usize>>,
    /// Those that are not there may only be away (`FileDeletion::may_be_away`). None: as above.
    may_be_away: Option<bool>,
    /// These were not chosen.
    not_chosen: BTreeSet<usize>,
}

/// What is known without looking at the files.
struct Plan {
    seed: Seed,
    torrent: Bytes,
    layout: TorrentLayout,
    meta: Arc<Metainfo>,
    files: Vec<Doomed>,
    /// The files off the disk once this is done, those of earlier deletions included.
    gone: BTreeSet<usize>,
    mode: RemoveMode,
    told: Told,
    /// No file is chosen once they are gone, so nothing is kept of them (issue #201).
    none_chosen: bool,
}

/// The files to delete as they are on the disk.
struct Found {
    /// Under a name of their own: these are deleted.
    there: Vec<(usize, PathBuf)>,
    /// Their ends in the folder for parts (issue #55), what is kept of them is taken from there.
    parts: BTreeMap<usize, PathBuf>,
    /// Neither: nothing of them is left.
    lost: BTreeSet<usize>,
    /// The pieces of the download without those the lost files lie in.
    have: Vec<u8>,
}

impl Found {
    fn own(&self, index: usize) -> Option<&Path> {
        self.there.iter().find(|(i, _)| *i == index).map(|(_, path)| path.as_path())
    }
}

/// Where a file is on the disk: under its own name or with an ending of unfinished files, None
/// when under none of them. Refused when two are there, when it is no plain file (a link, a
/// folder), or when it is larger than the torrent says: then it is not the torrent's file.
fn on_disk(
    folder: &Path,
    rel: &Path,
    endings: &Endings,
    length: u64,
) -> anyhow::Result<Option<PathBuf>> {
    let mut found: Option<PathBuf> = None;
    for path in crate::disk::names_of(&folder.join(rel), endings) {
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if paths::is_absent(&e) => continue,
            Err(e) => return Err(e).with_context(|| format!("Could not check {}", path.display())),
        };
        ensure!(
            !meta.is_symlink() && meta.is_file(),
            "{} is not a plain file",
            path.display()
        );
        ensure!(
            meta.len() <= length,
            "{} is larger than the torrent says",
            path.display()
        );
        if let Some(other) = &found {
            bail!(
                "Both {} and {} exist. Move one of them away first",
                other.display(),
                path.display()
            );
        }
        found = Some(path);
    }
    Ok(found)
}

/// A file that takes all of its room is looked through for data of somebody else when it is no larger than this.
const LOOK_THROUGH: u64 = 64 << 20;

/// Refuses a file another program has open in a way that does not let it be deleted, before
/// anything is changed. A Mac deletes open files.
fn ensure_not_in_use(path: &Path) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        /// winnt.h: the right to delete the file, and with it nothing of its data.
        const DELETE: u32 = 0x0001_0000;
        std::fs::OpenOptions::new()
            .access_mode(DELETE)
            .open(path)
            .with_context(|| {
                format!(
                    "{} cannot be deleted now. Close the program that has it open and try again",
                    path.display()
                )
            })?;
    }
    #[cfg(not(windows))]
    let _ = path;
    Ok(())
}

/// The drive of `folder` has a letter, which goes with it: no drive is mounted in a folder on the way, where an empty one
/// would stay without it.
fn goes_with_its_letter(folder: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let has_letter = |c: Component<'_>| {
            matches!(c, Component::Prefix(p) if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
        };
        let is_plain = |dir: &Path| std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir());
        folder.components().next().is_some_and(has_letter) && folder.ancestors().all(is_plain)
    }
    #[cfg(not(windows))]
    {
        let _ = folder;
        false
    }
}

fn is_chosen(seed: &Seed, index: usize) -> bool {
    seed.only_files.as_ref().is_none_or(|chosen| chosen.contains(&index))
}

impl Plan {
    /// The files whose ends a file that stays needs.
    fn with_sides(&self, have: &[u8]) -> Vec<&Doomed> {
        if self.none_chosen {
            return Vec::new();
        }
        self.files
            .iter()
            .filter(|f| !shared_pieces(&self.layout, f.index, &self.gone, have).is_empty())
            .collect()
    }

    /// Whether all that is in the file at `path`, one of those to delete, is known to come from this torrent. What counts is
    /// what is known of this very file: that it is ticked says nothing by itself, for a file of somebody's may lie there under
    /// its name, nor does a piece that only reaches into it, for that part may be in the folder for parts or be all the two
    /// have in common. No piece is read again: a file put there since is told by its length alone.
    fn is_known(&self, file: &Doomed, path: &Path, have: &[u8]) -> bool {
        // An ending of unfinished files: a download made it.
        if file.length == 0 || path != file.folder.join(&file.rel) {
            return true;
        }
        let length = std::fs::metadata(path).map_or(0, |m| m.len());
        // Nobody has read the files yet (issue #32), which is so with none chosen alone (`pieces_now`): one that was ticked
        // and has just the length of the torrent's is that. Once they were read the length says nothing, for a download
        // gives it to any file it is to write to.
        let was_ticked = |had: &crate::store::BeforeNone| had.files.as_ref().is_none_or(|files| files.contains(&file.index));
        if have.is_empty() && length == file.length && self.seed.before_none.as_deref().is_some_and(was_ticked) {
            return true;
        }
        let pieces = self.layout.pieces_of_file(file.index);
        let is_own = |piece: u32| self.layout.files_of_piece(piece).all(|other| other == file.index);
        let has_own = pieces.clone().any(|piece| is_own(piece) && has(have, piece));
        // The ends that are in the folder for parts are not in this file.
        let is_here = |piece: u32| has(have, piece) && (is_own(piece) || self.seed.part_of(file.index).is_none());
        let begins = self.layout.files.get(file.index).map_or(0, |f| f.offset_in_torrent);
        let reaches = pieces.clone().rev().find(|piece| is_here(*piece)).map_or(0, |piece| {
            ((u64::from(piece) + 1) * u64::from(self.layout.piece_length)).saturating_sub(begins).min(file.length)
        });
        if length < reaches {
            return false;
        }
        if has_own || pieces.clone().all(is_here) {
            return true;
        }
        let end = |bytes: u64, piece: u32| if is_here(piece) { bytes } else { 0 };
        let ends = KeptEnds {
            head: end(file.kept.head, pieces.start),
            tail: end(file.kept.tail, pieces.end.saturating_sub(1)),
        };
        // Beside them only zeros: a download made it, for those or to have its room.
        (file.length <= LOOK_THROUGH || parts::is_hollow(path, &ends))
            && parts::has_only_ends(path, &ends, file.length, &|| false)
    }

    /// Looks at each file on the disk. Changes nothing; blocks.
    fn look(&self, have: &[u8]) -> anyhow::Result<(FileDeletion, Found)> {
        let mut found =
            Found { there: Vec::new(), parts: BTreeMap::new(), lost: BTreeSet::new(), have: have.to_vec() };
        let (mut freed, mut not_known) = (0, Vec::new());
        let room = |path: &Path| crate::disk::room_taken(path, std::fs::metadata(path).map_or(0, |m| m.len()));
        for file in &self.files {
            let own = on_disk(&file.folder, &file.rel, &self.meta.endings, file.length)?;
            let part = self.part_of(file)?;
            if own.is_none() && part.is_none() {
                found.lost.insert(file.index);
            }
            if let Some(path) = own {
                ensure!(!self.told.gone.contains(&file.index), "{} changed meanwhile. Try again", path.display());
                if !self.is_known(file, &path, have) {
                    ensure!(
                        self.told.not_known.as_ref().is_none_or(|told| told.contains(&file.index)),
                        "It is not certain that everything in {} came from this torrent, so it may be a file of yours. Delete it by hand if you do not need it",
                        path.display()
                    );
                    not_known.push(file.index);
                }
                ensure_not_in_use(&path)?;
                if self.mode == RemoveMode::RecycleBin {
                    adding::ensure_recycle_bin(&file.folder)?;
                }
                freed += room(&path);
                found.there.push((file.index, path));
            }
            if let Some(path) = part {
                freed += room(&path);
                found.parts.insert(file.index, path);
            }
        }
        let gone = |f: &&Doomed| found.own(f.index).is_none();
        let not_there = self.files.iter().filter(gone).map(|f| f.index).collect();
        let folders: BTreeSet<&Path> = self.files.iter().filter(gone).map(|f| f.folder.as_path()).collect();
        let mut may_be_away = false;
        for folder in folders {
            self.ensure_there(folder)?;
            if !self.is_certain(folder) {
                ensure!(
                    self.told.may_be_away.is_none_or(|told| told),
                    "None of the torrent's files was found in {}. They may only be away, with a drive or in a folder that was renamed",
                    folder.display()
                );
                may_be_away = true;
            }
        }
        // A file lost in an earlier deletion too: the saved map may still name its pieces.
        let before = record::without_sides(&self.seed);
        for index in found.lost.iter().copied().chain(before) {
            for piece in ends_of(&self.layout, index) {
                clear(&mut found.have, piece);
            }
        }
        let kept_bytes = self.with_sides(&found.have).iter().map(|f| f.kept.stored()).sum();
        let out = FileDeletion {
            files: self.files.iter().map(|f| f.index).collect(),
            bytes: self.files.iter().map(|f| f.length).sum(),
            on_disk: u32::try_from(found.there.len()).unwrap_or(u32::MAX),
            not_there,
            not_known,
            may_be_away,
            chosen: self.files.iter().map(|f| f.index).filter(|i| is_chosen(&self.seed, *i)).collect(),
            freed_bytes: freed.saturating_sub(kept_bytes),
            kept_bytes,
            to_bin: self.mode == RemoveMode::RecycleBin && !found.there.is_empty(),
            none_chosen: self.none_chosen,
        };
        Ok((out, found))
    }

    /// The small file with the ends of `file` in the folder for parts. An error when that folder cannot be asked: they
    /// may be there.
    fn part_of(&self, file: &Doomed) -> anyhow::Result<Option<PathBuf>> {
        let Some((path, ends)) = self.seed.part_of(file.index) else { return Ok(None) };
        match std::fs::symlink_metadata(&path) {
            Ok(m) => {
                ensure!(m.is_file(), "{} is not a plain file", path.display());
                ensure!(ends == file.kept, "bug: other ends of the file are kept in {}", path.display());
                Ok(Some(path))
            }
            Err(e) if paths::is_absent(&e) => {
                let is_known = self.seed.parts.as_ref().is_none_or(|p| {
                    crate::disk::are_parts_known(&p.folder, p.drive.as_deref(), &self.seed.info_hash, [file.index])
                });
                ensure!(is_known, "Could not open {}. Is its drive connected?", path.display());
                Ok(None)
            }
            Err(e) => Err(e).with_context(|| format!("Could not check {}", path.display())),
        }
    }

    /// What is not in `folder` is gone for certain: another file of the torrent is there. Else another drive may stand in its
    /// place, mounted where the noted one was too, or another folder.
    fn is_certain(&self, folder: &Path) -> bool {
        let is_here = |f: &&PreviewFile| {
            !self.seed.deleted_files.contains_key(&f.index) && self.seed.file_folder(f.index) == folder
        };
        self.meta.files.iter().filter(is_here).any(|f| {
            let own = folder.join(f.path.iter().collect::<PathBuf>());
            crate::disk::names_of(&own, &self.meta.endings).iter().any(|p| p.is_file())
        })
    }

    /// What is not in `folder` is gone, not away with its drive: the folder is there, and so is the drive it was on
    /// (as `DiskLayout::ensure_drive` has it).
    fn ensure_there(&self, folder: &Path) -> anyhow::Result<()> {
        let drive = self.seed.drive.as_deref().filter(|d| folder.starts_with(d));
        let is_mounted = drive.is_none_or(crate::disk::is_mounted)
            || self.meta.files.iter().filter(|f| self.seed.file_folder(f.index) == folder).any(|f| {
                let own = folder.join(f.path.iter().collect::<PathBuf>());
                crate::disk::names_of(&own, &self.meta.endings).iter().any(|p| p.is_file())
            });
        ensure!(
            crate::disk::volume_is_there(&crate::disk::volume_root(folder)) && folder.is_dir() && is_mounted
                || self.took_folder(folder),
            "Could not open {}. Is its drive connected?",
            folder.display()
        );
        Ok(())
    }

    /// `folder` is not there because this program took it, empty, with files deleted before (`Record::clean`, issue
    /// #215). Said only when nothing speaks for a drive that is away, as a mount point that stands empty does. A folder that
    /// somebody renamed and another disk under the same letter look the same: nobody is certain here (`is_certain`).
    fn took_folder(&self, folder: &Path) -> bool {
        let seed = &self.seed;
        let is_absent = std::fs::symlink_metadata(folder).is_err_and(|e| paths::is_absent(&e));
        let goes_with_files =
            seed.has_no_files() && !seed.deleted_files.is_empty() && seed.owns_folder(self.meta.multi_file);
        let Some(parent) = folder.parent().filter(|_| is_absent && goes_with_files) else { return false };
        // Behind a link too.
        let Ok(real) = parent.canonicalize() else { return false };
        let is_on_drive = |path: &Path| {
            let root = crate::disk::volume_root(path);
            crate::disk::volume_is_there(&root) && (root == Path::new("/") || crate::disk::is_mounted(&root))
        };
        if !(parent.is_dir() && is_on_drive(parent) && is_on_drive(&real)) {
            return false;
        }
        match seed.drive.as_deref().filter(|d| folder.starts_with(d)) {
            Some(drive) => crate::disk::is_mounted(drive),
            // Which drive it was on nobody noted: every disk has a root, and a mount point without its drive is empty.
            None => {
                goes_with_its_letter(parent)
                    || crate::disk::volume_root(parent) != parent
                        && std::fs::read_dir(parent).is_ok_and(|mut entries| entries.next().is_some())
            }
        }
    }

    /// Deletes the files, the download being out of its session. An error: nothing was deleted,
    /// the disk is as it was. Else the record of it, for `Shared::finish_drop`, and why files
    /// stay that do. Blocks, and waits for the user when Windows asks him.
    fn run(&self, data: &Path, have: &[u8], ask: bool, pace: &Pace) -> anyhow::Result<(Record, Vec<String>)> {
        let (_, found) = self.look(have)?;
        let mut stamps = Vec::new();
        for (_, path) in &found.there {
            stamps.push(Stamp::at(path)?.with_context(|| {
                format!("{} is gone", path.display())
            })?);
        }
        let record = Record {
            hash: self.seed.info_hash.clone(),
            home: self.seed.folder.clone(),
            files: self
                .files
                .iter()
                .map(|f| {
                    Ok(Entry {
                        index: f.index,
                        folder: f.folder.clone(),
                        rel: f.rel.clone(),
                        volume: journal::volume(&f.folder)?,
                        kept: f.kept,
                        gone: found.own(f.index).is_none(),
                        // One in the folder for parts keeps its small file, as `keep_shared` has it.
                        lost: found.lost.contains(&f.index)
                            || self.none_chosen && !found.parts.contains_key(&f.index),
                    })
                })
                .collect::<anyhow::Result<_>>()?,
            back: false,
            emptied: BTreeSet::new(),
        };
        let prepared = (|| {
            self.keep_shared(&record, &found, data)?;
            for ((_, path), stamp) in found.there.iter().zip(&stamps) {
                ensure!(
                    Stamp::at(path)?.is_some_and(|now| now.unchanged(stamp)),
                    "{} changed meanwhile. Try again",
                    path.display()
                );
            }
            // Nobody was asked about one that is there now.
            for file in self.files.iter().filter(|f| found.own(f.index).is_none()) {
                ensure!(
                    on_disk(&file.folder, &file.rel, &self.meta.endings, file.length)?.is_none(),
                    "{} changed meanwhile. Try again",
                    file.folder.join(&file.rel).display()
                );
            }
            Ok(())
        })();
        if let Err(e) = prepared {
            record.undo(data, &self.seed);
            return Err(e);
        }
        #[cfg(test)]
        tests::reached(&self.seed.info_hash, tests::At::BeforeDelete);
        let paths: Vec<PathBuf> = found.there.into_iter().map(|(_, path)| path).collect();
        let kept = if paths.is_empty() { Vec::new() } else { pace.delete(&paths, self.mode, ask) };
        #[cfg(test)]
        tests::reached(&self.seed.info_hash, tests::At::AfterDelete);
        let kept = kept
            .into_iter()
            .map(|k| {
                let path = k.path.display();
                match k.why.as_str() {
                    "" => path.to_string(),
                    why => format!("{path}: {why}"),
                }
            })
            .collect();
        Ok((record, kept))
    }

    /// Notes the deletion, writes the small files with what the files that stay need, and hashes
    /// every shared piece the download has, read as it will be read from now on.
    fn keep_shared(&self, record: &Record, found: &Found, data: &Path) -> anyhow::Result<()> {
        let mut sides = self.with_sides(&found.have);
        // One that is there in its ends only always has its small file: `Record::outcome` goes by that.
        let is_side = |f: &&Doomed| sides.iter().any(|s| s.index == f.index);
        let parts: Vec<&Doomed> =
            self.files.iter().filter(|f| found.parts.contains_key(&f.index) && !is_side(f)).collect();
        sides.extend(parts);
        let need: u64 = sides.iter().map(|f| f.kept.stored()).sum();
        if let Some(free) = crate::disk::free_room(&record.home) {
            ensure!(
                need == 0 || free > need,
                "The files that stay need {} of these, and the drive has no room for a copy of that",
                crate::disk::size_text(need)
            );
        }
        record.save(data)?;
        let side = |index: usize| record::side_of(&record.home, &record.hash, index);
        let mut pieces = BTreeSet::new();
        for file in &sides {
            if let Some(part) = found.parts.get(&file.index) {
                record::copy_side(part, &side(file.index), &file.kept)?;
            } else {
                let path = found.own(file.index).with_context(|| {
                    format!("{} is gone", file.folder.join(&file.rel).display())
                })?;
                record::write_side(path, &side(file.index), &file.kept, file.length)?;
            }
            pieces.extend(shared_pieces(&self.layout, file.index, &self.gone, &found.have));
        }
        #[cfg(test)]
        tests::reached(&self.seed.info_hash, tests::At::SidesWritten);
        if self.none_chosen {
            // No piece of a file that is wanted hangs on them.
            crate::disk::hide_kept_folder(&record.home);
            return Ok(());
        }
        if pieces.is_empty() {
            return Ok(());
        }
        crate::disk::hide_kept_folder(&record.home);
        let kept: BTreeMap<usize, KeptEnds> = self
            .files
            .iter()
            .map(|f| (f.index, f.kept))
            .chain(self.seed.deleted_files.iter().map(|(i, k)| (*i, *k)))
            .collect();
        // Those of files left out are in a folder of their own (issue #55).
        let apart: BTreeMap<usize, KeptEnds> =
            parts::kept_apart(&self.seed).filter(|(i, _)| !kept.contains_key(i)).collect();
        let check = ReadOnlyCheck::new(
            self.torrent.clone(),
            self.seed.name_rules(),
            |index, _| {
                if kept.contains_key(&index) {
                    return Some(side(index));
                }
                if apart.contains_key(&index) {
                    return self.seed.part_of(index).map(|(path, _)| path);
                }
                let file = self.meta.files.iter().find(|f| f.index == index)?;
                let path = self.seed.file_folder(index).join(file.path.iter().collect::<PathBuf>());
                crate::disk::names_of(&path, &self.meta.endings).into_iter().find(|p| p.is_file())
            },
        )?
        .kept(kept.clone())
        .kept(apart.clone());
        let pieces: Vec<u32> = pieces.into_iter().collect();
        let whole = check.check_pieces(&pieces)?;
        ensure!(
            whole.iter().all(|ok| *ok),
            "A part these files share with one that stays is damaged on the disk. Check the files first"
        );
        Ok(())
    }
}

impl Shared {
    /// Everything about deleting `files` of `hash` that can be told without looking at them.
    /// Call with `op_lock` held.
    fn plan_drop(&self, hash: &str, files: Vec<usize>, told: Told) -> anyhow::Result<Plan> {
        ensure!(!self.shutdown.is_cancelled(), "Engine stopped");
        let seed = self.seed(hash)?;
        ensure!(
            seed.kind == Kind::Intake,
            "Air seeds your own files and never deletes one"
        );
        self.ensure_not_moving(hash)?;
        self.ensure_drop_over(hash)?;
        ensure!(
            !self.held_moves.lock().contains_key(hash)
                && !journal::path_of(&self.data_dir, hash).try_exists().unwrap_or(true),
            "A move of its files is not finished yet. Try again when it is done"
        );
        let meta = self.metainfo(hash)?;
        let mut wanted: BTreeSet<usize> = files.into_iter().collect();
        ensure!(!wanted.is_empty(), "Choose the files to delete");
        for index in &wanted {
            ensure!(
                meta.files.iter().any(|f| f.index == *index),
                "There is no file {index} in this torrent"
            );
        }
        wanted.retain(|index| !seed.deleted_files.contains_key(index));
        ensure!(!wanted.is_empty(), "These files are deleted already");
        ensure!(
            !told.not_chosen.iter().any(|index| is_chosen(&seed, *index)),
            "The choice of files changed meanwhile. Try again"
        );
        let none_chosen = !meta.files.iter().any(|f| !wanted.contains(&f.index) && is_chosen(&seed, f.index));
        let mode = self.store.lock().settings.adding.remove_mode;
        let mut after = (*meta).clone();
        let (torrent, _) = read_seed_metainfo(&seed)?;
        let layout = TorrentLayout::of(torrent.clone(), seed.name_rules())?;
        let ends: BTreeMap<usize, KeptEnds> =
            wanted.iter().map(|&index| (index, layout.kept_ends(index))).collect();
        crate::disk::apply_deleted(&mut after, &ends);
        // Each in the folder it is in (`Seed::split`): not through a link, and nobody else's.
        let mut folders: BTreeMap<PathBuf, BTreeSet<usize>> = BTreeMap::new();
        for &index in &wanted {
            folders.entry(seed.file_folder(index).to_owned()).or_default().insert(index);
        }
        for (folder, files) in &folders {
            let part = paths::only_files(&meta, files);
            paths::check_output_paths(folder, &part)?;
            if let Some((path, name)) = self.used_elsewhere(folder, &part)? {
                bail!(
                    "{} is a file of \"{name}\" too",
                    path.display()
                );
            }
        }
        // The small files go into the torrent's own folder, wherever the file was.
        paths::check_output_paths(&seed.folder, &paths::only_files(&after, &wanted))?;
        let files = meta
            .files
            .iter()
            .filter(|f| wanted.contains(&f.index))
            .map(|f| Doomed {
                index: f.index,
                folder: seed.file_folder(f.index).to_owned(),
                rel: f.path.iter().collect(),
                length: f.length,
                kept: ends.get(&f.index).copied().unwrap_or_default(),
            })
            .collect();
        wanted.extend(seed.deleted_files.keys());
        Ok(Plan {
            seed,
            torrent,
            layout,
            meta,
            files,
            gone: wanted,
            mode,
            told,
            none_chosen,
        })
    }

    /// Files of this download are being deleted now, or a deletion that was cut off waits for
    /// its drive: nothing else may touch its files.
    pub(super) fn ensure_drop_over(&self, hash: &str) -> anyhow::Result<()> {
        self.ensure_not_clearing(hash)?;
        let state = self.drops.lock().get(hash).cloned();
        match state {
            // Nor while a rename that was cut off has left one with a wrong name.
            None => self.settle_left_names(hash),
            Some(DropState::Working) => {
                bail!("Files of this download are being deleted. Wait until that is done")
            }
            Some(DropState::Left) => {
                bail!("A deletion of its files is not finished. Connect their drive and check the files")
            }
        }
    }

    /// The pieces the download has now. While it runs or is paused its session knows; one that
    /// is paused since the start has not been looked at, and its saved pieces are taken (each
    /// shared one is hashed anyway). Refused while it is checked, and while some of its pieces
    /// were not read yet (issue #32): what is saved after a deletion is a plain map, in which
    /// those would be missing, and be downloaded over what may be there.
    ///
    /// One with no file chosen is out of its session (None), and what it saved is taken. That may be nothing: no piece
    /// hangs on it then, and all are read once files are chosen (`forget_unread`).
    async fn pieces_now(
        &self,
        hash: &str,
    ) -> anyhow::Result<(Option<(Arc<Session>, Arc<ManagedTorrent>)>, Vec<u8>)> {
        if self.seed(hash)?.has_no_files() {
            let id = Id20::from_str(hash).map_err(|e| anyhow!("{e}"))?;
            let data = self.data_dir.clone();
            let have = tokio::task::spawn_blocking(move || saved_pieces(&data, id)).await?;
            return Ok((None, have.unwrap_or_default()));
        }
        let session = self.require_session(Kind::Intake)?;
        let handle = torrent_handle(Some(&session), hash).with_context(|| self.not_open(hash))?;
        let have = match handle.stats().state {
            TorrentStatsState::Live | TorrentStatsState::Paused => {
                // An empty answer: every piece is known.
                ensure!(handle.unread_files().is_empty(), NOT_ALL_CHECKED);
                handle.have_pieces()?.0
            }
            TorrentStatsState::Initializing { .. } if !handle.is_checking() => {
                match session.load_fastresume(handle.info_hash()).await? {
                    Some(have) => have.into_vec(),
                    None if record::has_unread(&self.data_dir, handle.info_hash()) => {
                        bail!(NOT_ALL_CHECKED)
                    }
                    None => bail!("Its files were never checked. Check them first"),
                }
            }
            TorrentStatsState::Error => {
                bail!("The torrent stopped with an error. Check its files first")
            }
            _ => bail!("Its files are being checked. Try again when that is done"),
        };
        Ok((Some((session, handle)), have))
    }

    /// Finishes a deletion that was cut off of one with no file chosen: nothing opens it, which would do that for
    /// another. Call with `op_lock` held.
    pub(super) async fn finish_drop_of_none(&self, hash: &str) -> anyhow::Result<()> {
        if self.seed(hash).is_ok_and(|seed| seed.has_no_files()) && self.drops.lock().contains_key(hash) {
            self.finish_left_drop(hash).await?;
        }
        Ok(())
    }

    /// How much of each file is on the disk by its saved pieces. Empty: that is not known.
    pub(super) async fn have_by_saved_pieces(&self, seed: Seed) -> Vec<u64> {
        let data = self.data_dir.clone();
        let look = move || {
            let have = saved_pieces(&data, Id20::from_str(&seed.info_hash).ok()?)?;
            let layout = TorrentLayout::of(read_seed_metainfo(&seed).ok()?.0, seed.name_rules()).ok()?;
            Some(bytes_had(&layout, &have))
        };
        tokio::task::spawn_blocking(look).await.ok().flatten().unwrap_or_default()
    }

    /// Files are gone, and the saved pieces are of a download with some that nobody has read (issue #32): they say
    /// nothing any more, and every file is read when it is opened next.
    async fn forget_unread(&self, hash: &str) -> anyhow::Result<()> {
        self.verified.lock().remove(hash);
        self.forget_pieces(Kind::Intake, hash).await
    }

    async fn file_deletion(
        &self,
        hash: &str,
        files: Vec<usize>,
        told: Told,
    ) -> anyhow::Result<FileDeletion> {
        let (plan, have) = {
            let _guard = self.op_lock.lock().await;
            self.finish_drop_of_none(hash).await?;
            let plan = self.plan_drop(hash, files, told)?;
            let (_, have) = self.pieces_now(hash).await?;
            (plan, have)
        };
        tokio::task::spawn_blocking(move || Ok(plan.look(&have)?.0))
            .await
            .context("Could not look at the files of the torrent")?
    }

    async fn delete_files(
        &self,
        hash: &str,
        files: Vec<usize>,
        told: Told,
        attended: bool,
    ) -> anyhow::Result<DeletedFiles> {
        // What can be refused is, before the download is stopped for it.
        self.file_deletion(hash, files.clone(), told.clone()).await.context(NOTHING)?;
        // Closing the program waits for it, as for a move.
        let _in_flight = self.moves_in_flight.read().await;
        let (plan, have) = {
            let _guard = self.op_lock.lock().await;
            let plan = self.plan_drop(hash, files, told)?;
            self.end_file_check(hash, FilesCheckEnd::Interrupted).await;
            let have = match self.pieces_now(hash).await? {
                (Some((session, handle)), have) => self.take_out(&session, &handle).await?.unwrap_or(have),
                (None, have) => have,
            };
            // Nothing else may touch its files, and their names stay taken.
            self.drops.lock().insert(hash.to_owned(), DropState::Working);
            self.moving.lock().insert(hash.to_owned(), plan.seed.folder.clone());
            self.publish();
            (plan, have)
        };
        let data = self.data_dir.clone();
        let pieces = have.clone();
        let working = self.works.begin(What::DeleteFiles, hash, None, Some(plan.files.len()));
        let pace = working.pace();
        let done = tokio::task::spawn_blocking(move || plan.run(&data, &pieces, attended, &pace))
            .await
            .map_err(|e| anyhow!("Internal error: {e}"));

        let _guard = self.op_lock.lock().await;
        self.moving.lock().remove(hash);
        self.drops.lock().remove(hash);
        let result = match done {
            Ok(Ok((record, kept))) => match self.finish_drop(&record, Some(have)).await {
                Ok(done) => Ok(DeletedFiles { kept, ..done }),
                Err(e) => {
                    // The record stays: the next try to open the torrent finishes from it.
                    self.drops.lock().insert(hash.to_owned(), DropState::Left);
                    Err(e)
                }
            },
            Ok(Err(e)) => Err(e.context(NOTHING)),
            Err(e) => {
                // It broke off in the middle: whatever is gone, the record says how to go on.
                self.drops.lock().insert(hash.to_owned(), DropState::Left);
                Err(e)
            }
        };
        self.back_to_session(hash).await;
        result
    }

    /// Takes the download out of its session, all its files closed, and returns the pieces it
    /// had at the end when its session knew them. Its saved pieces stay. Call with `op_lock`
    /// held.
    pub(super) async fn take_out(
        &self,
        session: &Arc<Session>,
        handle: &Arc<ManagedTorrent>,
    ) -> anyhow::Result<Option<Vec<u8>>> {
        let hash = handle.info_hash().as_string();
        self.collect(Kind::Intake, session);
        let left = async {
            // Stopped first, so no piece comes in after they are counted.
            if matches!(handle.stats().state, TorrentStatsState::Live) {
                session.pause(handle).await?;
            }
            let have = match handle.stats().state {
                TorrentStatsState::Paused => Some(handle.have_pieces()?.0),
                _ => None,
            };
            session
                .forget_keep_fastresume(TorrentIdOrHash::Hash(handle.info_hash()))
                .await?;
            anyhow::Ok(have)
        };
        let have = match left.await {
            Ok(have) => have,
            Err(e) => {
                // Still in its session: it goes on there.
                if let Err(e) = self.finish_action(Kind::Intake).await {
                    tracing::warn!("{e:#}");
                }
                return Err(e.context("Could not stop the torrent to change its files. Try again"));
            }
        };
        self.telemetry.lock().observed.remove(&hash);
        self.layouts.lock().remove(&hash);
        self.absent_files.lock().remove(&hash);
        Ok(have)
    }

    /// The download goes into its session again, as the list has it now. Call with `op_lock`
    /// held.
    pub(super) async fn back_to_session(&self, hash: &str) {
        let session = self.session(Kind::Intake);
        if !self.shutdown.is_cancelled()
            && let Some(session) = &session
            && let Ok(seed) = self.seed(hash)
        {
            self.attach(session, &seed, Vec::new(), false).await;
        }
        if let Err(e) = self.finish_action(Kind::Intake).await {
            tracing::warn!("{e:#}");
        }
    }

    /// Brings the list in line with what a deletion did on the disk, and clears up after it.
    /// Returns what became of the files, but for why some stay. An error leaves the record: this can be done again.
    /// Call with `op_lock` held and the download out of its session.
    async fn finish_drop(&self, record: &Record, have: Option<Vec<u8>>) -> anyhow::Result<DeletedFiles> {
        let seed = self.seed(&record.hash)?;
        let look = record.clone();
        let outcome = tokio::task::spawn_blocking(move || look.outcome(&seed, have))
            .await
            .context("Could not look at the files of the torrent")??;
        if let Some(have) = &outcome.have {
            let id = Id20::from_str(&record.hash).map_err(|e| anyhow!("{e}"))?;
            let session = self.session(Kind::Intake);
            let have = have.clone().into_boxed_slice();
            if let Err(e) = self.save_pieces(session.as_ref(), id, have).await {
                // The old ones vouch for files that are gone: every piece is read again.
                tracing::warn!("\"{}\": {e:#}", record.hash);
                self.verified.lock().remove(&record.hash);
                self.forget_pieces(Kind::Intake, &record.hash).await?;
            }
        } else if !outcome.gone.is_empty() && record::has_unread(&self.data_dir, record.id()?) {
            self.forget_unread(&record.hash).await?;
        }
        #[cfg(test)]
        tests::reached(&record.hash, tests::At::PiecesSaved);
        let done = self.commit_drop(record, &outcome).await?;
        #[cfg(test)]
        tests::reached(&record.hash, tests::At::ListSaved);
        let (work, data, own) = (record.clone(), self.data_dir.clone(), self.leaves_its_folder(&record.hash));
        let now = self.seed(&record.hash)?;
        let cleaned = tokio::task::spawn_blocking(move || {
            let went = work.clean(&data, &outcome, own);
            work.not_there(&outcome, &went, &now)
        });
        match cleaned.await {
            Ok(not_there) => {
                self.count_no_more(&record.hash, &not_there).await?;
                record.forget(&self.data_dir);
            }
            Err(e) => tracing::warn!("Could not clear up after a deletion of files: {e}"),
        }
        Ok(done)
    }

    /// Nothing of these files is on the disk: the list of one with no file chosen counts nothing of them (issue #215).
    /// With an error the record of the deletion has to stay: this is done again from there.
    async fn count_no_more(&self, hash: &str, files: &BTreeSet<usize>) -> anyhow::Result<()> {
        #[cfg(test)]
        tests::reached(hash, tests::At::FolderWent);
        if !files.is_empty() {
            let meta = self.metainfo(hash)?;
            let forget = |seed: &mut Seed| {
                if let Some(had) = &mut seed.before_none {
                    had.leave_out(meta.files.iter().map(|f| f.index), |i| files.contains(&i));
                    for index in files {
                        if let Some(have) = had.have.get_mut(*index) {
                            *have = 0;
                        }
                    }
                }
                Ok(())
            };
            self.edit_seed(hash, forget).await?;
        }
        #[cfg(test)]
        tests::reached(hash, tests::At::Counted);
        Ok(())
    }

    /// It has no file chosen, and a folder made for it: once that is empty it goes, as with a torrent that is removed.
    fn leaves_its_folder(&self, hash: &str) -> bool {
        self.seed(hash).is_ok_and(|seed| {
            seed.has_no_files() && self.metainfo(hash).is_ok_and(|meta| seed.owns_folder(meta.multi_file))
        })
    }

    /// The list says which files are deleted and chooses only the others.
    async fn commit_drop(&self, record: &Record, outcome: &record::Outcome) -> anyhow::Result<DeletedFiles> {
        let hash = record.hash.as_str();
        if outcome.gone.is_empty() {
            return Ok(DeletedFiles::default());
        }
        let meta = self.metainfo(hash)?;
        // Of a file that could not be deleted the list may lack a piece now, one it shared with a
        // file that went. It is not downloaded again for that: it was not wanted.
        let skipped = |index: usize| {
            outcome.gone.contains_key(&index) || outcome.lost.contains(&index)
        };
        let seed = self.edit_seed(hash, |seed| {
            let chosen = match &seed.only_files {
                Some(chosen) => chosen.clone(),
                None => meta.files.iter().map(|f| f.index).collect(),
            };
            let chosen: Vec<usize> = chosen.into_iter().filter(|i| !skipped(*i)).collect();
            seed.high_files.retain(|i| !skipped(*i));
            let is_none_chosen = chosen.is_empty();
            if !is_none_chosen {
                seed.only_files = Some(chosen);
            } else if !seed.has_no_files() {
                // Issue #201: it stands from now on, as when all of its files are unticked (issue #178).
                seed.leave_all_out(outcome.left.clone().unwrap_or_default());
            }
            if let Some(had) = seed.before_none.as_mut().filter(|_| is_none_chosen) {
                had.leave_out(meta.files.iter().map(|f| f.index), skipped);
                for (index, have) in had.have.iter_mut().enumerate() {
                    if outcome.gone.contains_key(&index) {
                        *have = 0;
                    }
                }
            }
            // What is kept of them is in the torrent's own folder, wherever the files were.
            let home = seed.folder.clone();
            seed.put_files(&outcome.gone.keys().copied().collect(), &home)?;
            seed.deleted_files.extend(&outcome.gone);
            if let Some(parts) = &mut seed.parts {
                parts.files.retain(|index, _| !outcome.gone.contains_key(index));
                // With no other file on the disk the ends of those left out are of no use to anybody.
                let had = seed.before_none.as_ref().filter(|had| is_none_chosen && !had.have.is_empty());
                let is_there = |had: &crate::store::BeforeNone| {
                    meta.files.iter().any(|f| {
                        !outcome.gone.contains_key(&f.index)
                            && !seed.deleted_files.contains_key(&f.index)
                            && !parts.files.contains_key(&f.index)
                            && had.have_of(f.index, f.length) > 0
                    })
                };
                if had.is_some_and(|had| !is_there(had)) {
                    parts.files.clear();
                }
            }
            if outcome.complete == Some(false) {
                seed.finished_unix = None;
                if seed.pause_reason == Some(PauseReason::Ratio) {
                    seed.set_pause_reason(None);
                }
            }
            Ok(())
        })
        .await?;
        self.refresh_metainfo(&seed);
        if seed.has_no_files() {
            // What was wrong with files that are not wanted is no trouble (`leave_all_out`).
            self.seed_errors.lock().remove(hash);
            self.passing.over(hash);
        }
        let are_parts_less = seed.has_no_files() || record.files.iter().any(|f| f.gone);
        if let Some(parts) = seed.parts.as_ref().filter(|_| are_parts_less) {
            // The ends of those in the folder for parts are in the torrent's own folder now.
            parts::sweep(&parts.folder, hash, |index| parts.files.contains_key(&index));
            self.parts_folder_over(&parts.folder);
        }
        let count = |of_gone: bool| {
            let files = record.files.iter().filter(|f| f.gone == of_gone && outcome.gone.contains_key(&f.index));
            u32::try_from(files.count()).unwrap_or(u32::MAX)
        };
        let done = DeletedFiles { deleted: count(false), were_gone: count(true), kept: Vec::new() };
        for (what, n) in [(FILES_DELETED, done.deleted), (FILES_NOTED, done.were_gone)] {
            if n > 0 {
                let text = format!("{what}: {n}");
                tracing::info!("\"{}\": {text}", seed.shown_name());
                self.event(EventKind::Removed, Some(&seed), &text);
            }
        }
        Ok(done)
    }

    /// The torrent's files as the record of it has them now.
    pub(super) fn refresh_metainfo(&self, seed: &Seed) {
        match read_seed_metainfo(seed) {
            Ok((_, meta)) => {
                self.metadata.lock().insert(seed.info_hash.clone(), Arc::new(meta));
            }
            Err(e) => tracing::warn!("\"{}\": {e:#}", seed.shown_name()),
        }
    }

    /// Finishes a deletion of files that was cut off, if there is one for this torrent: before
    /// it goes into its session. Returns whether the list changed. Call with `op_lock` held.
    pub(super) async fn finish_left_drop(&self, hash: &str) -> anyhow::Result<bool> {
        // The names first: the deletion goes by them.
        let had_names = self.names_left(hash) || self.names_aside.lock().contains(hash);
        self.settle_left_names(hash)?;
        if self.drops.lock().get(hash) != Some(&DropState::Left) {
            return Ok(had_names);
        }
        let Some(record) = record::read(&self.data_dir, hash)? else {
            self.drops.lock().remove(hash);
            return Ok(had_names);
        };
        if record.back {
            let seed = self.seed(hash)?;
            let look = move || back::outcome(&record, &seed).map(|o| (record, o));
            let (record, came) = tokio::task::spawn_blocking(look)
                .await
                .context("Could not look at the files of the torrent")??;
            self.commit_back(&record, &came, &self.data_dir).await?;
        } else {
            let id = Id20::from_str(hash).map_err(|e| anyhow!("{e}"))?;
            let have = saved_pieces(&self.data_dir, id);
            self.finish_drop(&record, have).await?;
        }
        self.drops.lock().remove(hash);
        Ok(true)
    }

    /// Deletions of files a crash or a power cut stopped, finished before any session opens a
    /// file. One that cannot be (its drive is away) keeps its torrent out of the session, with
    /// the reason, until it can (`finish_left_drop`).
    pub(super) async fn recover_drops(&self) {
        for record in record::all(&self.data_dir) {
            let hash = record.hash.clone();
            let Ok(seed) = self.seed(&hash) else {
                // Off the list since: what was kept is of no use to anybody.
                record::sweep_sides(&record.home, &hash, |_| false);
                record.forget(&self.data_dir);
                continue;
            };
            let finished = if record.back {
                match back::outcome(&record, &seed) {
                    Ok(came) => self.commit_back(&record, &came, &self.data_dir).await,
                    Err(e) => Err(e),
                }
            } else {
                self.finish_drop_now(&record, &seed).await
            };
            if let Err(e) = finished {
                tracing::warn!("\"{}\": {e:#}", seed.shown_name());
                self.drops.lock().insert(hash, DropState::Left);
            }
        }
    }

    /// `finish_drop` at the start, no session being there.
    async fn finish_drop_now(&self, record: &Record, seed: &Seed) -> anyhow::Result<()> {
        let id = Id20::from_str(&record.hash).map_err(|e| anyhow!("{e}"))?;
        let outcome = record.outcome(seed, saved_pieces(&self.data_dir, id))?;
        if let Some(have) = &outcome.have {
            record::forget_hashed(&self.data_dir, id)?;
            crate::store::write_atomic(&record::pieces_path(&self.data_dir, id), have)?;
        } else if !outcome.gone.is_empty() && record::has_unread(&self.data_dir, id) {
            record::forget_pieces(&self.data_dir, id)?;
        }
        self.commit_drop(record, &outcome).await?;
        let went = record.clean(&self.data_dir, &outcome, self.leaves_its_folder(&record.hash));
        let not_there = record.not_there(&outcome, &went, &self.seed(&record.hash)?);
        self.count_no_more(&record.hash, &not_there).await?;
        record.forget(&self.data_dir);
        Ok(())
    }

    /// A torrent leaves the list: what was kept of its deleted files goes too, when its files
    /// stay on the disk (deleting them takes that along), and so does what a deletion that was
    /// cut off made.
    pub(super) fn forget_deleted_files(&self, seed: &Seed, files_go: bool) {
        self.forget_parts(seed);
        let left = self.drops.lock().remove(&seed.info_hash) == Some(DropState::Left);
        if left && let Ok(Some(record)) = record::read(&self.data_dir, &seed.info_hash) {
            record.forget(&self.data_dir);
        }
        if left || (!seed.deleted_files.is_empty() && !files_go) {
            let (home, hash) = (seed.folder.clone(), seed.info_hash.clone());
            self.on_blocking(move || record::sweep_sides(&home, &hash, |_| false));
        }
    }

    pub(super) fn on_blocking(&self, work: impl FnOnce() + Send + 'static) {
        match tokio::runtime::Handle::try_current() {
            Ok(runtime) => drop(runtime.spawn_blocking(work)),
            Err(_) => work(),
        }
    }
}

/// What is kept of the deleted files of a torrent goes from its folder.
pub(super) fn sweep_kept_ends(folder: &Path, hash: &str) {
    sweep_ends_but(folder, hash, &HashSet::new());
}

/// The same, but for what is kept of the files `still` deleted.
pub(super) fn sweep_ends_but(folder: &Path, hash: &str, still: &HashSet<usize>) {
    record::sweep_sides(folder, hash, |index| still.contains(&index));
}

impl Engine {
    /// "Delete from disk" of files of a download, as it would be done now. Changes nothing, and
    /// refuses what `delete_files` refuses.
    pub fn file_deletion(&self, hash: &str, files: Vec<usize>) -> Answer<FileDeletion> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.file_deletion(&hash, files, Told::default()).await })
    }

    /// Deletes files of a download from the disk, for good or into the Recycle Bin as the
    /// settings say for a torrent removed with its files; they are not downloaded any more, and
    /// the rest is seeded on. `attended`: somebody is there to answer a question of Windows. Nobody was asked about files that
    /// may be somebody's own (`FileDeletion::not_known`), or may only be away: with one of them it is refused.
    pub fn delete_files(&self, hash: &str, files: Vec<usize>, attended: bool) -> Answer<DeletedFiles> {
        self.delete_files_or_note(hash, files, attended, false)
    }

    /// `delete_files`; `may_be_away`: those that may only be away are noted as deleted too, somebody said yes to that.
    pub fn delete_files_or_note(
        &self,
        hash: &str,
        files: Vec<usize>,
        attended: bool,
        may_be_away: bool,
    ) -> Answer<DeletedFiles> {
        let hash = hash.to_owned();
        let told = Told { not_known: Some(BTreeSet::new()), may_be_away: Some(may_be_away), ..Told::default() };
        self.run(|sh| async move { sh.delete_files(&hash, files, told, attended).await })
    }

    /// `delete_files` for somebody who has just said yes to `asked` (`file_deletion`). Refused when a file they were told
    /// is not on the disk is there by now: it came back while the question stood open. So it is when one may be their own file,
    /// or those that are not there may only be away, and they were not told, and when one was chosen since.
    pub fn delete_files_told(&self, hash: &str, asked: FileDeletion) -> Answer<DeletedFiles> {
        let hash = hash.to_owned();
        let told = Told {
            gone: asked.not_there.into_iter().collect(),
            not_known: Some(asked.not_known.into_iter().collect()),
            may_be_away: Some(asked.may_be_away),
            not_chosen: asked.files.iter().copied().filter(|i| !asked.chosen.contains(i)).collect(),
        };
        self.run(|sh| async move { sh.delete_files(&hash, asked.files, told, true).await })
    }
}

#[cfg(test)]
#[path = "drop_files_tests.rs"]
pub(super) mod tests;
