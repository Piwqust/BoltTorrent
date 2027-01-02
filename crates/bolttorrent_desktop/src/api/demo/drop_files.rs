//! "Delete from disk…" of single files in the demo (issue #34): what is still on the disk of a
//! file that was unticked, which files were deleted, and the deletion itself.

use std::collections::{HashMap, HashSet};

use crate::api::types::{
    DeletedFiles, EventKind, FileDeletion, FileRow, Kind, Priority, RemoveMode,
};

use super::{MockTorrent, State};

/// The files of a torrent that are not chosen: how much of each is still on the disk, and those deleted.
#[derive(Clone, Default)]
pub(super) struct Dropped {
    left: HashMap<u32, u64>,
    gone: HashSet<u32>,
}

/// `--scenario unticked`.
pub(super) fn set(st: &mut State) {
    st.settings.adding.remove_mode = RemoveMode::RecycleBin;
    let sintel = st.torrents.iter_mut().find(|t| t.t.name.starts_with("Sintel"));
    if let Some(t) = sintel {
        let only = (0..t.files.len() as u32).filter(|i| ![1, 2, 4].contains(i)).collect();
        t.choosing(&only);
        t.only = Some(only);
        // It was unticked before all of it was here.
        t.dropped.left.insert(4, t.files[4].length * 36 / 100);
    }
    let sounds = st.torrents.iter_mut().find(|t| t.t.name.starts_with("Freesound"));
    if let Some(t) = sounds {
        let is_out = |i: &u32| t.files[*i as usize].path.iter().any(|name| name == "CD1");
        let (out, only): (Vec<u32>, Vec<u32>) = (0..t.files.len() as u32).partition(is_out);
        let only = only.into_iter().collect();
        t.choosing(&only);
        t.only = Some(only);
        // All here but the last two.
        for i in out.iter().rev().skip(2) {
            t.dropped.left.insert(*i, t.files[*i as usize].length);
        }
    }
}

impl MockTorrent {
    fn chosen(&self, i: u32) -> bool {
        self.only.as_ref().is_none_or(|o| o.contains(&i))
    }

    /// `only` is about to be chosen: a finished torrent has the files unticked now on its disk,
    /// and a deleted file ticked again is an ordinary one.
    pub(super) fn choosing(&mut self, only: &HashSet<u32>) {
        for i in 0..self.files.len() as u32 {
            if only.contains(&i) {
                self.dropped.left.remove(&i);
                self.dropped.gone.remove(&i);
            } else if self.t.finished && self.chosen(i) {
                self.dropped.left.insert(i, self.files[i as usize].length);
            }
        }
    }

    pub(super) fn deleted(&self, i: u32) -> bool {
        self.dropped.gone.contains(&i)
    }

    /// How much of a file that is not chosen lies on the disk.
    pub(super) fn left_of(&self, i: u32) -> u64 {
        self.dropped.left.get(&i).copied().unwrap_or(0)
    }
}

impl State {
    /// What deleting these files would do. Of several, a little is kept for the files that stay,
    /// as with a real torrent whose files share pieces.
    pub(super) fn file_deletion(&mut self, h: &str, files: Vec<u32>) -> anyhow::Result<FileDeletion> {
        let to_bin = self.settings.adding.remove_mode == RemoveMode::RecycleBin;
        let rows = self.files(h)?;
        let t = self.find(h)?;
        anyhow::ensure!(
            t.t.kind == Kind::Intake,
            "Air seeds your own files and never deletes one"
        );
        let asked: HashSet<u32> = files.into_iter().collect();
        let files: Vec<u32> = (0..t.files.len() as u32)
            .filter(|i| asked.contains(i) && !t.deleted(*i))
            .collect();
        anyhow::ensure!(!files.is_empty(), "Choose the files to delete");
        let none_chosen = !(0..t.files.len() as u32).any(|i| t.chosen(i) && !asked.contains(&i));
        let is_there = |i: &u32| rows[*i as usize].have_bytes > 0;
        #[cfg(test)]
        let is_there = |i: &u32| is_there(i) && !super::FOLDERS_GONE.get() && !super::THESE_GONE.get();
        #[cfg(test)]
        let may_be_away = super::FOLDERS_GONE.get();
        #[cfg(not(test))]
        let may_be_away = false;
        let not_there: Vec<usize> = files.iter().filter(|i| !is_there(i)).map(|i| *i as usize).collect();
        let on_disk = files.len() - not_there.len();
        let sum = |of: fn(&FileRow) -> u64| files.iter().map(|i| of(&rows[*i as usize])).sum();
        let (bytes, have): (u64, u64) = (sum(|f| f.length), sum(|f| f.have_bytes));
        let kept_bytes = if files.len() > 1 && !none_chosen { (3 << 20).min(have / 2) } else { 0 };
        Ok(FileDeletion {
            may_be_away,
            chosen: files.iter().filter(|i| t.chosen(**i)).map(|i| *i as usize).collect(),
            files: files.into_iter().map(|i| i as usize).collect(),
            bytes,
            on_disk: on_disk as u32,
            not_there,
            not_known: Vec::new(),
            freed_bytes: if on_disk > 0 { have - kept_bytes } else { 0 },
            kept_bytes: if on_disk > 0 { kept_bytes } else { 0 },
            to_bin: to_bin && on_disk > 0,
            none_chosen,
        })
    }

    pub(super) fn delete_files(&mut self, h: &str, asked: FileDeletion) -> anyhow::Result<DeletedFiles> {
        let done = self.file_deletion(h, asked.files.iter().map(|i| *i as u32).collect())?;
        if let Some(back) = asked.not_there.iter().find(|i| !done.not_there.contains(i)) {
            anyhow::bail!("{} changed meanwhile. Try again", self.files(h)?[*back].path.join("/"));
        }
        let t = self.find(h)?;
        let gone: HashSet<u32> = done.files.iter().map(|i| *i as u32).collect();
        let stay = (0..t.files.len() as u32)
            .filter(|i| t.chosen(*i) && !gone.contains(i))
            .collect();
        self.set_files(h, stay)?;
        let t = self.find(h)?;
        t.dropped.left.retain(|i, _| !gone.contains(i));
        t.dropped.gone.extend(&gone);
        if let Some((_, had)) = t.before_none.as_deref_mut() {
            let all = 0..t.files.len() as u32;
            had.get_or_insert_with(|| all.collect()).retain(|i| !gone.contains(i));
        }
        let prio = self.prio.entry(h.to_owned()).or_default();
        for i in gone {
            prio.insert(i, Priority::Skip);
        }
        let deleted = done.on_disk;
        let were_gone = done.files.len() as u32 - deleted;
        self.event(EventKind::Removed, &format!("Files deleted from the disk: {deleted}"), h);
        Ok(DeletedFiles { deleted, were_gone, kept: Vec::new() })
    }
}
