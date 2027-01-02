//! Issue #196: a new .torrent of the same release takes the place of the one in the list. A tracker puts one out with
//! every episode, and most of its files are here already.
//!
//! Files are told by their path inside the torrent's folder and their size, so another name of that folder does not
//! matter: the one on the disk stays. In v2 and hybrid torrents a file is known by its hash as well, under another path
//! too. What of them needs no reading is said by `pieces.rs`; every other piece whose files are on the disk is read
//! before anybody is asked for it (`<hash>.behind`, as after a run that ended before it saved its pieces, issue #190),
//! and what is new downloads meanwhile.
//!
//! Nothing on the disk is moved, renamed or deleted by it. The files of the new torrent, its .torrent copy and what is
//! known of its pieces are ready before the list is saved, once: whatever happens, the list has the old torrent or the
//! new one. What only the old one needed goes after that.

use std::collections::{BTreeMap, BTreeSet};

use super::{sources::magnet_select_only, *};
use crate::store::{BeforeNone, Updated};
use librqbit::KeptEnds;

mod likely;
mod pieces;

pub use likely::{Likeness, Offered, likeness};
use pieces::{Had, Known, Pairs, Side, has};

/// A file of an [`UpdatePlan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateFile {
    /// Its path in the torrent, its parts joined with `/`.
    pub path: String,
    pub length: u64,
}

/// What a new .torrent changes for a torrent of the list (`Engine::update_plan`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdatePlan {
    /// The torrent in the list.
    pub old: String,
    pub old_name: String,
    /// The one that takes its place.
    pub info_hash: String,
    pub name: String,
    /// The same files as now.
    pub stays: Vec<UpdateFile>,
    pub new: Vec<UpdateFile>,
    /// Under the names of files that are here, with another content: they are downloaded in their place.
    pub changed: Vec<UpdateFile>,
    /// No longer in the torrent. They stay on the disk.
    pub gone: Vec<UpdateFile>,
    /// Of the chosen files: what is known to be here, what is read to know it, and what is downloaded for certain.
    pub known_bytes: u64,
    pub read_bytes: u64,
    pub fetch_bytes: u64,
    /// The files that were chosen are gone and nothing is new: it stands until others are chosen.
    pub leaves_none: bool,
}

/// Both torrents side by side, and the files on the disk.
struct Look {
    /// The record it was made for.
    was: Seed,
    old: Side,
    new: Side,
    bytes: Bytes,
    peers: Vec<SocketAddr>,
    magnet: Option<String>,
    old_meta: Metainfo,
    /// With the names its files have or get on the disk.
    meta: Metainfo,
    /// The files by the .torrent's own names.
    named: Metainfo,
    renames: BTreeMap<usize, Vec<String>>,
    /// The old file of each file that is the same.
    pairs: Pairs,
    /// The old file whose path a file with another content has.
    changed: Pairs,
    gone: Vec<usize>,
    /// The files the user has deleted (issue #34), by index in the new torrent: they stay deleted.
    deleted: BTreeMap<usize, KeptEnds>,
    /// By index in the new torrent: how long the file of the old one is on the disk.
    on_disk: HashMap<usize, u64>,
    /// New files in whose place a longer one lies that nobody knows: somebody's own (issue #115).
    not_ours: BTreeSet<usize>,
    so: Option<Vec<usize>>,
}

/// The parts of files left out (issue #55) that are of use to the new torrent as they are, by its index.
#[derive(Default)]
struct Parts(BTreeMap<usize, KeptEnds>);

impl Parts {
    fn has(&self, index: usize, length: u64, from: u64, to: u64) -> bool {
        self.0.get(&index).is_some_and(|ends| ends.place(length, from, to - from).is_some())
    }
}

/// What of the record says where its files are: with another one the look is not true any more.
fn is_as_looked_at(was: &Seed, now: &Seed) -> bool {
    was.folder == now.folder
        && was.renames == now.renames
        && was.deleted_files == now.deleted_files
        && was.parts == now.parts
        && was.names == now.names
        && was.incomplete_suffix == now.incomplete_suffix
        && was.suffixes_before == now.suffixes_before
        && was.torrent_file == now.torrent_file
}

fn joined(path: &[String]) -> PathBuf {
    path.iter().collect()
}

/// Two paths of one folder that are one file on this system.
fn place(path: &[String]) -> PathBuf {
    paths::normalize_path_case(joined(path).as_os_str())
}

impl Look {
    /// Blocks: reads the .torrent files and looks at the old one's files.
    fn take(was: Seed, resolved: sources::ResolvedMagnet, source: &Source) -> anyhow::Result<Self> {
        let (old_bytes, old_meta) = read_seed_metainfo(&was)?;
        // By the rules the files here got their names by.
        let rules = was.name_rules();
        let named = Metainfo::parse_with(&resolved.bytes, rules)?;
        ensure!(
            named.info_hash != was.info_hash,
            "This is the torrent that is in the list already, so there is nothing to update"
        );
        let old_named = Metainfo::parse_with(&old_bytes, rules)?;
        ensure!(
            named.multi_file == old_named.multi_file,
            "One of the two torrents is a single file and the other a folder of files. Add the new one as a separate torrent"
        );
        let mut disk = look::Look::with_lengths();
        disk.plan(&was.folder, &old_meta);
        disk.begin(|| false);
        if was.finished_unix.is_some() {
            let names = |f: &PreviewFile| crate::disk::names_of(&was.folder.join(joined(&f.path)), &was.endings());
            let files = old_meta.files.iter();
            let listed: HashSet<usize> =
                files.filter(|f| names(f).iter().any(|p| disk.length_of(p).is_some())).map(|f| f.index).collect();
            // One that is in no list is asked about before it counts as gone.
            again::ensure_there(&was, &old_meta, |f| {
                listed.contains(&f.index) || names(f).iter().any(|p| p.try_exists().unwrap_or(false))
            })?;
        }
        let (old, new) = (Side::of(&old_bytes, rules)?, Side::of(&resolved.bytes, rules)?);

        let by_place: HashMap<PathBuf, &PreviewFile> = old_named.files.iter().map(|f| (place(&f.path), f)).collect();
        let (mut pairs, mut changed) = (Pairs::new(), Pairs::new());
        for f in &named.files {
            let Some(there) = by_place.get(&place(&f.path)) else { continue };
            let into = if there.length == f.length { &mut pairs } else { &mut changed };
            into.insert(f.index, there.index);
        }
        for index in pieces::differing(&new, &old, &pairs) {
            changed.extend(pairs.remove_entry(&index));
        }
        // The same file under another path.
        let mut taken: BTreeSet<usize> = pairs.values().chain(changed.values()).copied().collect();
        for f in &named.files {
            let Some(root) = new.root(f.index).filter(|_| !pairs.contains_key(&f.index) && !changed.contains_key(&f.index))
            else {
                continue;
            };
            let same = |o: &&PreviewFile| o.length == f.length && old.root(o.index) == Some(root) && !taken.contains(&o.index);
            if let Some(there) = old_named.files.iter().find(same) {
                pairs.insert(f.index, there.index);
                taken.insert(there.index);
            }
        }
        ensure!(
            !taken.is_empty(),
            "The new torrent has none of the files of this one. Add it as a separate torrent"
        );
        let gone: Vec<usize> = old_named.files.iter().map(|f| f.index).filter(|i| !taken.contains(i)).collect();

        let mut look = Self {
            so: magnet_select_only(source, &named.files),
            magnet: match source {
                Source::Magnet(url) if url.trim_start().starts_with("magnet:") => Some(url.clone()),
                _ => None,
            },
            bytes: resolved.bytes,
            peers: resolved.peers,
            meta: named.clone(),
            renames: BTreeMap::new(),
            on_disk: HashMap::new(),
            not_ours: BTreeSet::new(),
            was,
            old,
            new,
            old_meta,
            named,
            pairs,
            changed,
            gone,
            deleted: BTreeMap::new(),
        };
        look.give_names();
        look.leave_deleted();
        look.see_the_disk(&mut disk)?;
        Ok(look)
    }

    /// The old file `index` as the user knows it, with its path on the disk.
    fn old_file(&self, index: usize) -> Option<&PreviewFile> {
        let at = self.old_meta.files.binary_search_by_key(&index, |f| f.index).ok()?;
        self.old_meta.files.get(at)
    }

    /// A file that is here keeps the name it has here, and a new one goes where its neighbours were put.
    fn give_names(&mut self) {
        let mut renames = crate::names::off_ours(&self.named);
        // By the folder in the torrent: the folder on the disk all of its files are in, None when they are in several.
        let mut folders: HashMap<&[String], Option<&[String]>> = HashMap::new();
        let mut keep = Vec::new();
        for f in &self.named.files {
            let Some(was) = self.pairs.get(&f.index).or_else(|| self.changed.get(&f.index)) else { continue };
            let Some(file) = self.old_file(*was) else { continue };
            let own = self.old_meta.own_path(file);
            keep.push((f.index, own.to_vec()));
            if let (Some((_, from)), Some((_, to))) = (f.path.split_last(), own.split_last()) {
                folders.entry(from).and_modify(|now| *now = now.filter(|now| *now == to)).or_insert(Some(to));
            }
        }
        for f in &self.named.files {
            let Some((name, from)) = f.path.split_last() else { continue };
            if let Some(Some(to)) = folders.get(from)
                && *to != from
                && !renames.contains_key(&f.index)
            {
                renames.insert(f.index, to.iter().chain([name]).cloned().collect());
            }
        }
        renames.extend(keep);
        for f in &self.named.files {
            if renames.get(&f.index) == Some(&f.path) {
                renames.remove(&f.index);
            }
        }
        crate::disk::apply_renames(&mut self.meta, &renames);
        self.meta.endings = self.was.endings();
        self.renames = renames;
    }

    fn leave_deleted(&mut self) {
        let files = self.named.files.iter().map(|f| f.index);
        let is_deleted = |i: &usize| self.old_of(*i).is_some_and(|was| self.was.deleted_files.contains_key(&was));
        self.deleted = files.filter(is_deleted).map(|i| (i, self.new.layout.kept_ends(i))).collect();
        crate::disk::apply_deleted(&mut self.meta, &self.deleted);
    }

    /// The files that stay are looked up in the lists of their folders; one that is in none, or has another length
    /// there, is asked about by itself, and so is the place of each new file. The lengths are looked at once more by the
    /// first check of the new torrent.
    fn see_the_disk(&mut self, disk: &mut look::Look) -> anyhow::Result<()> {
        let folder = &self.was.folder;
        disk.files(folder, &self.meta)?;
        // A file that leaves the torrent stays what it is: nothing is written into it under a name it was given.
        let left: HashMap<PathBuf, usize> =
            self.gone.iter().filter_map(|i| Some((place(self.old_meta.own_path(self.old_file(*i)?)), *i))).collect();
        for f in &self.meta.files {
            if left.contains_key(&place(&f.path)) {
                bail!(
                    "A new file of the torrent would lie in the place of {}, which is no longer in it. Rename that file first",
                    folder.join(joined(&f.path)).display()
                );
            }
        }
        let on_disk = |path: PathBuf| {
            let names = crate::disk::names_of(&path, &self.meta.endings);
            names.iter().find_map(|p| librqbit::storage::regular_file_length(p).ok()?)
        };
        let is_longer = |f: &&PreviewFile| on_disk(folder.join(joined(&f.path))).is_some_and(|there| there > f.length);
        let new = self.meta.files.iter().filter(|f| self.old_of(f.index).is_none());
        self.not_ours = new.filter(is_longer).map(|f| f.index).collect();
        for (index, was) in &self.pairs {
            let Some(file) = self.old_file(*was).filter(|f| !self.old_meta.deleted.contains_key(&f.index)) else { continue };
            // Its parts are in a folder of their own: `parts_along` says which of them come along.
            if self.was.part_of(*was).is_some() {
                continue;
            }
            let path = self.was.file_folder(*was).join(joined(&file.path));
            let names = crate::disk::names_of(&path, &self.meta.endings);
            let listed = names.iter().find_map(|p| disk.length_of(p)).filter(|length| *length == file.length);
            if let Some(length) = listed.or_else(|| on_disk(path)) {
                self.on_disk.insert(*index, length);
            }
        }
        Ok(())
    }

    /// What is kept of the old file `of` that was left out or deleted, and where.
    fn kept_of(was: &Seed, of: usize) -> Option<(PathBuf, KeptEnds)> {
        match was.deleted_files.get(&of) {
            Some(ends) => Some((drop_files::kept_file(&was.folder, &was.info_hash, of), *ends)),
            None => was.part_of(of),
        }
    }

    /// The parts of files left out that are there and that the new torrent needs the same bytes of.
    fn parts_along(&self, was: &Seed) -> Parts {
        let is_whole = |path: &Path, ends: KeptEnds| {
            librqbit::storage::regular_file_length(path).is_ok_and(|there| there == Some(ends.stored()))
        };
        let along = self.pairs.iter().filter_map(|(index, of)| {
            let (path, ends) = Self::kept_of(was, *of)?;
            (ends == self.new.layout.kept_ends(*index) && ends.stored() > 0 && is_whole(&path, ends))
                .then_some((*index, ends))
        });
        Parts(along.collect())
    }

    fn length(&self, index: usize) -> u64 {
        self.new.layout.files.get(index).map_or(0, |f| f.len)
    }

    /// The files the new torrent downloads: those that are here as they were chosen, and what is new.
    fn chosen(&self, was: Option<&Vec<usize>>) -> Option<Vec<usize>> {
        let was = was?;
        if was.is_empty() {
            return Some(Vec::new());
        }
        let is_wanted = |index: &usize| match self.old_of(*index) {
            Some(old) => was.contains(&old),
            None => self.so.as_ref().is_none_or(|so| so.contains(index)),
        };
        Some(self.named.files.iter().map(|f| f.index).filter(is_wanted).collect())
    }

    /// None of the files that were chosen is in it any more, and nothing is new.
    fn leaves_none(&self) -> bool {
        !self.was.has_no_files() && self.chosen(self.was.only_files.as_ref()).is_some_and(|c| c.is_empty())
    }

    fn old_of(&self, index: usize) -> Option<usize> {
        self.pairs.get(&index).or_else(|| self.changed.get(&index)).copied()
    }

    /// The pieces, with the parts of files left out that come along.
    fn known(&self, had: &Had, trust: bool, parts: &Parts) -> Known {
        let is_there = |index: usize, from: u64, to: u64| match self.on_disk.get(&index) {
            Some(&there) => there <= self.length(index) && there >= to,
            None => parts.has(index, self.length(index), from, to),
        };
        let mut known = pieces::known(&self.new, &self.old, &self.pairs, had, trust, is_there);
        // Not read, for what does not fit would be downloaded over it: the check asks about such a file.
        for index in &self.not_ours {
            self.new.layout.pieces_of_file(*index).for_each(|p| pieces::clear(&mut known.to_read, p));
        }
        known
    }

    /// The record of the new torrent: what the old one was told by the user, and its past.
    fn record(&self, was: &Seed, data: &Path) -> Seed {
        let map = |old: &Vec<usize>| -> Vec<usize> {
            let named = self.named.files.iter().map(|f| f.index);
            named.filter(|i| self.old_of(*i).is_some_and(|o| old.contains(&o))).collect()
        };
        let only_files = self.chosen(was.only_files.as_ref());
        let before_none = was.before_none.as_ref().filter(|_| was.has_no_files()).map(|had| {
            let have = |index: usize| {
                let from = self.pairs.get(&index)?;
                Some(had.have_of(*from, self.length(index)))
            };
            let files = 0..self.new.layout.files.len();
            Box::new(BeforeNone {
                files: self.chosen(had.files.as_ref()),
                finished_unix: None,
                have: files.map(|i| have(i).unwrap_or(0)).collect(),
                ..(**had).clone()
            })
        });
        Seed {
            info_hash: self.named.info_hash.clone(),
            name: self.named.name.clone(),
            total_bytes: self.named.total_bytes,
            torrent_file: data.join("torrents").join(format!("{}.torrent", self.named.info_hash)),
            only_files,
            before_none,
            high_files: map(&was.high_files),
            magnet: self.magnet.clone(),
            trackers: self.trackers(was),
            web_seeds: None,
            http_seeds: None,
            renames: self.renames.clone(),
            deleted_files: self.deleted.clone(),
            root: Some(was.root(self.named.multi_file)),
            parts: None,
            marked_complete: false,
            fetch_again: false,
            looked_aside: true,
            only_ours: false,
            came_since_check: false,
            check_due: false,
            done_due: false,
            stalled_secs: 0,
            updated: Some(Updated {
                came: false,
                was_complete: was.finished_unix.is_some() || was.updated.is_some_and(|u| u.was_complete),
            }),
            ..was.clone()
        }
    }

    /// Those of the new .torrent, and what the user added to the old one's. Not where the new one has an address of its
    /// own at the same server: the old address may have a passkey that is no longer his.
    fn trackers(&self, was: &Seed) -> Option<Vec<TrackerEntry>> {
        let had = was.trackers.as_ref()?;
        if self.named.private && !self.old_meta.private {
            return None;
        }
        let hosts: HashSet<String> = self.named.trackers.iter().map(|(url, _)| host_of(url)).collect();
        let is_added = |t: &&TrackerEntry| {
            !self.old_meta.trackers.iter().any(|(url, _)| *url == t.url) && !hosts.contains(&host_of(&t.url))
        };
        let mut list: Vec<TrackerEntry> =
            self.named.trackers.iter().map(|(url, tier)| TrackerEntry { url: url.clone(), tier: *tier }).collect();
        let next = list.iter().map(|t| t.tier + 1).max().unwrap_or(0);
        let added: Vec<TrackerEntry> = had.iter().filter(is_added).cloned().collect();
        let first = added.iter().map(|t| t.tier).min()?;
        list.extend(added.into_iter().map(|t| TrackerEntry { tier: next + (t.tier - first), ..t }));
        Some(list)
    }

    fn plan(&self, had: &Had, trust: bool, parts: &Parts) -> UpdatePlan {
        let shown = |meta: &Metainfo, index: usize| {
            let f = &meta.files[meta.files.binary_search_by_key(&index, |f| f.index).ok()?];
            Some(UpdateFile { path: meta.own_path(f).join("/"), length: f.length })
        };
        let of = |is: &dyn Fn(usize) -> bool| -> Vec<UpdateFile> {
            let files = self.meta.files.iter().map(|f| f.index).filter(|i| is(*i));
            files.filter_map(|i| shown(&self.meta, i)).collect()
        };
        let known = self.known(had, trust, parts);
        let chosen = self.chosen(self.was.only_files.as_ref());
        let is_chosen = |i: usize| chosen.as_ref().is_none_or(|c| c.contains(&i));
        // A piece with a byte that is on no disk is not read, whatever else is in it.
        let is_absent = |f: &&PreviewFile| {
            let names = || crate::disk::names_of(&self.was.folder.join(joined(&f.path)), &self.meta.endings);
            f.length > 0 && !self.on_disk.contains_key(&f.index) && !names().iter().any(|p| p.is_file())
        };
        let absent: HashSet<usize> = self.meta.files.iter().filter(is_absent).map(|f| f.index).collect();
        let (mut known_bytes, mut read_bytes, mut fetch_bytes) = (0, 0, 0);
        for f in self.named.files.iter().filter(|f| f.length > 0 && is_chosen(f.index)) {
            for piece in self.new.layout.pieces_of_file(f.index) {
                let bytes = self.new.bytes_in(piece, f.index);
                let is_here = || self.new.layout.files_of_piece(piece).all(|i| !absent.contains(&i) || parts.0.contains_key(&i));
                match () {
                    () if has(&known.have, piece) => known_bytes += bytes,
                    () if has(&known.to_read, piece) && is_here() => read_bytes += bytes,
                    () => fetch_bytes += bytes,
                }
            }
        }
        UpdatePlan {
            old: self.was.info_hash.clone(),
            old_name: self.was.shown_name().to_owned(),
            info_hash: self.named.info_hash.clone(),
            name: self.named.name.clone(),
            stays: of(&|i| self.pairs.contains_key(&i)),
            new: of(&|i| self.old_of(i).is_none()),
            changed: of(&|i| self.changed.contains_key(&i)),
            gone: self.gone.iter().filter_map(|i| shown(&self.old_meta, *i)).collect(),
            known_bytes,
            read_bytes,
            fetch_bytes,
            leaves_none: self.leaves_none(),
        }
    }
}

impl Engine {
    /// What "Update the torrent" with this .torrent, link or magnet link would do to a download. Changes nothing, and
    /// refuses what `update_torrent` refuses.
    pub fn update_plan(&self, hash: &str, source: Source) -> Answer<UpdatePlan> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.update_plan(&hash, source).await })
    }

    /// The torrent of `source` takes the place of a download in the list (issue #196): its folder, its category, its
    /// limits and its past stay, what is known of its files is not read again, and the rest is read or downloaded.
    /// What it did, looked at anew.
    pub fn update_torrent(&self, hash: &str, source: Source) -> Answer<UpdatePlan> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.update_torrent(&hash, source).await })
    }
}

/// How often it is looked again when the torrent changed meanwhile.
const LOOKS: usize = 5;

impl Shared {
    async fn update_plan(self: &Arc<Self>, hash: &str, mut source: Source) -> anyhow::Result<UpdatePlan> {
        let look = self.look_at_update(hash, &mut source).await?;
        let had = self.had_now(&look.was);
        let trust = self.store.lock().settings.behaviour.is_sample_enough();
        let plan = move || look.plan(&had, trust, &look.parts_along(&look.was));
        Ok(tokio::task::spawn_blocking(plan).await?)
    }

    /// Everything that takes its time, without `op_lock`.
    async fn look_at_update(self: &Arc<Self>, hash: &str, source: &mut Source) -> anyhow::Result<Look> {
        let was = self.seed(hash)?;
        self.may_update(&was)?;
        let resolved = self.load_source(Kind::Intake, source, true).await?;
        let (sh, source) = (self.clone(), source.clone());
        let look = tokio::task::spawn_blocking(move || {
            let root = crate::disk::volume_root(&was.folder);
            ensure!(
                crate::disk::volume_is_there(&root) && was.drive.as_deref().is_none_or(crate::disk::is_mounted),
                "The drive with the files of this torrent is not there. Connect it and try again"
            );
            let look = Look::take(was, resolved, &source)?;
            sh.may_take_place(&look)?;
            anyhow::Ok(look)
        });
        look.await.context("Could not look at the files of the torrent")?
    }

    /// Whether the torrent stands still enough to be updated.
    fn may_update(&self, seed: &Seed) -> anyhow::Result<()> {
        let hash = seed.info_hash.as_str();
        ensure!(seed.kind == Kind::Intake, "Air seeds your files as they are. Only a download can be updated");
        ensure!(!self.waits_to_load(hash), "The list is still being opened. Try again in a moment");
        ensure!(
            seed.found_part.is_none(),
            "This torrent waits for your word about the files in its folder. Decide that first"
        );
        if let Some(state) = self.drops.lock().get(hash) {
            bail!(match state {
                drop_files::DropState::Working => "Files of this download are being deleted. Wait until that is done",
                drop_files::DropState::Left =>
                    "A deletion of its files is not finished. Connect their drive and check the files",
            });
        }
        let is_moving = self.moving.lock().contains_key(hash)
            || self.held_moves.lock().contains_key(hash)
            || self.pending_moves.lock().iter().any(|p| p.hash == hash);
        let is_due = seed.move_due
            || seed.follow_due
            || seed.split.is_some()
            || seed.finished_unix.is_some() && seed.final_folder.is_some();
        ensure!(
            !is_moving && !is_due,
            "The files of this torrent are on their way to another folder. Wait until all of them are there"
        );
        self.ensure_no_leftover(hash)
    }

    /// The new torrent is not in the list, and its files are nobody else's. Asks the drives.
    fn may_take_place(&self, look: &Look) -> anyhow::Result<()> {
        ensure!(
            self.store.lock().find(&look.named.info_hash).is_none(),
            "\"{}\" is in the list already as a torrent of its own. Remove one of the two first",
            look.named.name
        );
        // Another folder is no way out here: the torrent stays in its own.
        let own = |e: anyhow::Error| match e.downcast::<paths::Taken>() {
            Ok(taken) => anyhow!(
                "A new file of the torrent would lie in the place of {}, which belongs to \"{}\". Move one of the two torrents to another folder first",
                taken.path.display(),
                taken.by
            ),
            Err(e) => e,
        };
        self.check_paths_but(&look.was.folder, &look.meta, &look.was.info_hash).map_err(own)?;
        self.ensure_off_parts(&look.was.folder, &look.was.folder, &look.meta)
    }

    /// What is known of the pieces of a torrent that goes on running.
    fn had_now(&self, seed: &Seed) -> Had {
        let handle = torrent_handle(self.session(Kind::Intake).as_ref(), &seed.info_hash);
        let of_session = handle.and_then(|handle| {
            let stats = handle.stats();
            if !matches!(stats.state, TorrentStatsState::Live | TorrentStatsState::Paused) {
                return None;
            }
            Some((handle.have_pieces().ok()?.0, stats.rest.is_none()))
        });
        self.had(seed, of_session)
    }

    /// `of_session`: the pieces its session had, and whether it had read all of them. Else what is saved.
    fn had(&self, seed: &Seed, of_session: Option<(Vec<u8>, bool)>) -> Had {
        let by_hand = seed.marked_complete;
        if let Some((have, lacks)) = of_session {
            return Had { have, lacks, by_hand };
        }
        let Ok(id) = Id20::from_str(&seed.info_hash) else { return Had::default() };
        let lacks = !pieces_file(&self.data_dir, id, "behind").exists();
        drop_files::saved_pieces(&self.data_dir, id).map(|have| Had { have, lacks, by_hand }).unwrap_or_default()
    }

    async fn update_torrent(self: &Arc<Self>, hash: &str, mut source: Source) -> anyhow::Result<UpdatePlan> {
        for _ in 0..LOOKS {
            let look = self.look_at_update(hash, &mut source).await?;
            let _guard = self.lock_open().await?;
            let now = self.seed(hash)?;
            self.may_update(&now)?;
            self.ensure_drop_over(hash)?;
            if is_as_looked_at(&look.was, &now) {
                return self.take_place(look).await;
            }
        }
        bail!("The torrent changed in the meantime. Try again")
    }

    /// Call with `op_lock` held.
    async fn take_place(self: &Arc<Self>, look: Look) -> anyhow::Result<UpdatePlan> {
        off_workers(|| self.may_take_place(&look))?;
        let old = look.was.info_hash.clone();
        self.let_go_of(&look.named.info_hash);
        let mut new = look.record(&self.seed(&old)?, &self.data_dir);
        if look.was.parts.is_some() {
            off_workers(|| self.give_parts_a_place(&mut new, &look.meta, &look.bytes, false));
        }
        let mut is_out = false;
        let (plan, was) = match self.swap(&look, &mut new, &mut is_out).await {
            Ok(done) => done,
            Err(e) => {
                self.forget_new(&old, &new).await;
                if is_out {
                    self.back_to_session(&old).await;
                }
                return Err(e);
            }
        };
        // The list has the new one. Nothing after this can take that back, or fail it.
        #[cfg(test)]
        tests::reached(&old, tests::At::ListSaved)?;
        self.old_is_over(&was, &new).await;
        self.event(EventKind::CheckDone, Some(&new), &updated_text(&plan));
        tracing::info!(
            "\"{}\" ({}) took the place of \"{}\" ({}): {} files stay, {} are new, {} have another content, {} are no longer in it",
            new.name, new.info_hash, was.name, was.info_hash,
            plan.stays.len(), plan.new.len(), plan.changed.len(), plan.gone.len()
        );
        if !new.has_no_files() {
            self.new_files_apart(&look, &new).await;
        }
        self.check_soon(&new.info_hash);
        if let (Some(session), Ok(new)) = (self.session(Kind::Intake), self.seed(&new.info_hash)) {
            self.attach(&session, &new, look.peers.clone(), false).await;
            if new.pause_reason == Some(PauseReason::Manual) && !new.has_no_files() {
                // Paused too it says at once what it has.
                self.paused_checks.lock().insert(new.info_hash.clone());
            }
        }
        if let Err(e) = self.finish_action(Kind::Intake).await {
            tracing::warn!("{e:#}");
        }
        Ok(plan)
    }

    /// What the new one needs is written, the old one leaves its session, and the list changes.
    async fn swap(&self, look: &Look, new: &mut Seed, is_out: &mut bool) -> anyhow::Result<(UpdatePlan, Seed)> {
        let old = look.was.info_hash.as_str();
        // A start after a power cut clears up after the one of the two the list does not have.
        undo::note_change(&self.data_dir, [&look.was, new])?;
        crate::store::write_atomic(&new.torrent_file, &look.bytes)
            .with_context(|| format!("Could not save {}", new.torrent_file.display()))?;
        self.end_file_check(old, FilesCheckEnd::Interrupted).await;
        let session = self.session(Kind::Intake);
        let mut of_session = None;
        if let Some(session) = &session
            && let Some(handle) = torrent_handle(Some(session), old)
        {
            let is_read = handle.stats().rest.is_none();
            let have = self.take_out(session, &handle).await?;
            *is_out = true;
            of_session = have.map(|have| (have, is_read));
        }
        #[cfg(test)]
        tests::reached(old, tests::At::OldIsOut)?;
        // With what it gave and got to the end.
        let was = self.seed(old)?;
        let had = self.had(&was, of_session);
        let parts = off_workers(|| {
            let mut parts = look.parts_along(&was);
            parts.0.retain(|index, ends| self.part_comes(look, &was, new, *index, *ends));
            parts
        });
        let trust = self.store.lock().settings.behaviour.is_sample_enough();
        let known = off_workers(|| look.known(&had, trust, &parts));
        let plan = off_workers(|| look.plan(&had, trust, &parts));

        let chosen = |f: &&PreviewFile| new.only_files.as_ref().is_none_or(|c| c.contains(&f.index));
        let is_whole = look.named.files.iter().filter(chosen).all(|f| {
            look.new.layout.pieces_of_file(f.index).all(|p| has(&known.have, p))
        });
        let made = look.record(&was, &self.data_dir);
        *new = Seed { parts: new.parts.take(), marked_complete: known.on_trust, ..made };
        if !is_whole {
            new.finished_unix = None;
        }
        if look.leaves_none() {
            // As one whose files were all unticked: it stands until others are chosen.
            new.finished_unix = None;
            new.forced = false;
            new.set_pause_reason(Some(PauseReason::Manual));
        }
        if new.finished_unix.is_some() {
            new.updated = None;
        } else if new.pause_reason == Some(PauseReason::Ratio) {
            // The limit was one of seeding.
            new.set_pause_reason(None);
        }
        let selected = look.named.selected_bytes(new.only_files.as_deref());

        self.forget_pieces(Kind::Intake, &new.info_hash).await?;
        let id = Id20::from_str(&new.info_hash).map_err(|e| anyhow!("{e}"))?;
        off_workers(|| write_pieces(&self.data_dir, id, &known))?;
        #[cfg(test)]
        tests::reached(old, tests::At::PiecesSaved)?;

        self.commit(|store| {
            ensure!(store.find(&new.info_hash).is_none(), "\"{}\" is already in the list", new.name);
            let at = store.seeds.iter().position(|s| s.info_hash == old).context("Torrent not found in the list")?;
            take_limits(new, &store.seeds[at]);
            // Neither now nor as soon as the new files are here.
            let finished = new.finished_unix.replace(unix_now());
            crate::share::never_removed_on_arrival(new, selected, &store.settings);
            new.finished_unix = finished;
            let before = std::mem::replace(&mut store.seeds[at], new.clone());
            let hash = new.info_hash.clone();
            self.metadata.lock().insert(hash.clone(), Arc::new(look.meta.clone()));
            let undo = move |store: &mut Store, ()| {
                self.metadata.lock().remove(&hash);
                if let Some(listed) = store.find_mut(&hash) {
                    *listed = before;
                }
            };
            Ok(Change::Made((), undo))
        })
        .await?;
        Ok((plan, was))
    }

    /// The part of a file left out, copied for the new torrent. False: it is not, and its piece is downloaded again.
    fn part_comes(&self, look: &Look, was: &Seed, new: &Seed, index: usize, ends: KeptEnds) -> bool {
        let from = look.pairs.get(&index).and_then(|of| Look::kept_of(was, *of));
        let to = Look::kept_of(new, index).filter(|(_, now)| *now == ends);
        let (Some((from, _)), Some((to, _))) = (from, to) else { return false };
        match parts::copy_part(&from, &to) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("\"{}\": {e:#}", new.name);
                false
            }
        }
    }

    /// While a folder for unfinished downloads is set, the new files of a finished one come there, as those chosen
    /// later do.
    async fn new_files_apart(&self, look: &Look, new: &Seed) {
        let all: Vec<usize> = look.named.files.iter().map(|f| f.index).collect();
        let chosen = new.only_files.clone().unwrap_or(all);
        let before = chosen.iter().copied().filter(|i| look.old_of(*i).is_some()).collect();
        let as_before = Seed { only_files: Some(before), ..new.clone() };
        if let Err(e) = self.keep_new_files_apart(&as_before, &chosen).await {
            tracing::warn!("\"{}\": {e:#}", new.name);
        }
    }

    /// The update did not come about: nothing is left of what was made for it.
    async fn forget_new(&self, old: &str, new: &Seed) {
        if let Err(e) = self.forget_pieces(Kind::Intake, &new.info_hash).await {
            tracing::warn!("{e:#}");
        }
        off_workers(|| {
            let _ = std::fs::remove_file(&new.torrent_file);
            if !new.deleted_files.is_empty() {
                drop_files::sweep_kept_ends(&new.folder, &new.info_hash);
            }
            if let Some(parts) = &new.parts {
                parts::sweep(&parts.folder, &new.info_hash, |_| false);
            }
        });
        if let Some(parts) = &new.parts {
            self.parts_folder_over(&parts.folder);
        }
        undo::change_is_over(&self.data_dir, [old, &new.info_hash]);
    }

    /// What only the old torrent needed goes, and its past goes on under the new hash.
    async fn old_is_over(&self, old: &Seed, new: &Seed) {
        let (was, now) = (old.info_hash.as_str(), new.info_hash.as_str());
        self.file_checks.forget(was);
        self.beside.forget(was);
        self.loaded(was);
        self.telemetry.lock().goes_on_as(was, now);
        self.move_shares.lock().remove(was);
        self.move_failures.lock().remove(was);
        self.metadata.lock().remove(was);
        self.layouts.lock().remove(was);
        self.seed_errors.lock().remove(was);
        self.verified.lock().remove(was);
        self.check_first.lock().remove(was);
        self.paused_checks.lock().remove(was);
        self.has_fastresume.lock().remove(was);
        self.rechecks_due.lock().remove(was);
        self.passing.over(was);
        self.forget_urls(now);
        if let Err(e) = self.forget_pieces(Kind::Intake, was).await {
            tracing::warn!("\"{}\": {e:#}", old.shown_name());
        }
        if let (Some(session), Ok(id)) = (self.session(Kind::Intake), was.parse()) {
            let _ = session.forget_part_sums(id).await;
        }
        let _ = tokio::fs::remove_file(&old.torrent_file).await;
        self.forget_journal(was);
        self.forget_deleted_files(old, false);
        undo::change_is_over(&self.data_dir, [was, now]);
        self.parts_due(now);
    }
}

/// Limits are set while `op_lock` is held, too (`in_force.rs`): those of this moment, not of a copy from before.
fn take_limits(new: &mut Seed, now: &Seed) {
    (new.up_limit_kib, new.down_limit_kib, new.peer_limit) = (now.up_limit_kib, now.down_limit_kib, now.peer_limit);
    new.set_share_limits(now.share_limits());
    if new.pause_reason == Some(PauseReason::Ratio) && now.pause_reason != new.pause_reason {
        // A limit it stood at was lifted.
        new.set_pause_reason(None);
    }
}

/// The journal's words. No ": " in them: the window translates them link by link at ": ".
fn updated_text(plan: &UpdatePlan) -> String {
    format!(
        "Updated with a new torrent. It took the place of \"{}\" (files that stay {}, new {}, no longer in it {})",
        plan.old_name.replace(": ", " - "),
        plan.stays.len(),
        plan.new.len() + plan.changed.len(),
        plan.gone.len()
    )
}

/// A file of the saved pieces of a download, as `librqbit` names them.
fn pieces_file(data: &Path, id: Id20, extension: &str) -> PathBuf {
    data.join("session-intake").join(format!("{id:?}.{extension}"))
}

/// The pieces of the new torrent for its first check. With none known that is the check of any new one.
fn write_pieces(data: &Path, id: Id20, known: &Known) -> anyhow::Result<()> {
    if known.have.iter().all(|b| *b == 0) {
        return Ok(());
    }
    let bitv = pieces_file(data, id, "bitv");
    std::fs::create_dir_all(bitv.parent().context("bug: no parent")?)?;
    // First: without it the pieces in question would pass for missing ones.
    if known.to_read.iter().any(|b| *b != 0) {
        crate::store::write_atomic(&pieces_file(data, id, "behind"), &known.to_read)?;
    }
    crate::store::write_atomic(&bitv, &known.have)
}

#[cfg(test)]
#[path = "update_torrent/tests.rs"]
mod tests;
