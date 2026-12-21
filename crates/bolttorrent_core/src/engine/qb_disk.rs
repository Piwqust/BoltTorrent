//! qBittorrent 5.3 parity for how a download fetches and stores its data (Intake only):
//! sequential download and first-and-last-pieces-first per torrent; preallocation, the folder
//! for incomplete downloads and the `.!qB` ending as engine settings; renaming files and
//! folders inside a torrent. The file side lives in `crate::disk`.

use std::{
    collections::BTreeSet,
    future::Future,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, ensure};
use librqbit::{Session, TorrentStatsState, file_info::PieceOrder};

use super::{Engine, Shared, path_key, paths, read_seed_metainfo, torrent_handle};
use crate::{
    disk::{self, DiskLayout},
    preflight::Metainfo,
    store::{Kind, Seed},
};

pub(super) fn piece_order(seed: &Seed) -> PieceOrder {
    PieceOrder {
        sequential: seed.kind == Kind::Intake && seed.sequential,
        first_last: seed.kind == Kind::Intake && seed.first_last_pieces,
    }
}

impl Engine {
    /// Downloads the pieces in the torrent's order (qBittorrent's "Download in sequential
    /// order"). Pieces a player waits for still come first. Intake only; applies at once.
    pub fn set_sequential(
        &self,
        hash: &str,
        on: bool,
    ) -> impl Future<Output = anyhow::Result<()>> + Send + 'static + use<> {
        let sh = self.shared.clone();
        let hash = hash.to_owned();
        self.on_rt(async move { sh.set_piece_order(&hash, Some(on), None).await })
    }

    /// Fetches the first and last pieces of each file before the others (qBittorrent's
    /// "Download first and last pieces first"). Intake only; applies at once.
    pub fn set_first_last_pieces(
        &self,
        hash: &str,
        on: bool,
    ) -> impl Future<Output = anyhow::Result<()>> + Send + 'static + use<> {
        let sh = self.shared.clone();
        let hash = hash.to_owned();
        self.on_rt(async move { sh.set_piece_order(&hash, None, Some(on)).await })
    }

    /// Renames a file of a download, or a folder (every file under it), on disk and in the
    /// list: `from` is the path inside the torrent as `files()` gives it, `new_name` the new
    /// last part. Kept across restarts, rechecks and moves. Never for Air.
    pub fn rename_path(
        &self,
        hash: &str,
        from: Vec<String>,
        new_name: String,
    ) -> impl Future<Output = anyhow::Result<()>> + Send + 'static + use<> {
        let sh = self.shared.clone();
        let hash = hash.to_owned();
        self.on_rt(async move { sh.rename_path(&hash, from, new_name).await })
    }

    /// Intake's disk options (qBittorrent: Options → Downloads): preallocate wanted files,
    /// keep new downloads in `incomplete_folder` until finished, name unfinished files
    /// `<name>.!qB`, and with `move_completed_files` move each finished file of such a download
    /// to its own folder at once. The folder applies to downloads added from now on; the rest
    /// at once. Files moved already stay where they are when that is turned off.
    pub fn set_disk_options(
        &self,
        preallocate: bool,
        incomplete_folder: Option<PathBuf>,
        incomplete_ext: bool,
        move_completed_files: bool,
    ) -> impl Future<Output = anyhow::Result<()>> + Send + 'static + use<> {
        let incomplete_folder = incomplete_folder.filter(|p| !p.as_os_str().is_empty());
        let checked = match &incomplete_folder {
            Some(folder) => std::path::absolute(folder)
                .with_context(|| format!("{} is not a valid folder path", folder.display()))
                .map(Some),
            None => Ok(None),
        };
        let sh = self.shared.clone();
        let update = checked.map(|folder| {
            self.update_settings(move |s| {
                s.preallocate = preallocate;
                s.incomplete_folder = folder;
                s.incomplete_ext = incomplete_ext;
                s.move_completed_files = move_completed_files;
                Ok(())
            })
        });
        async move {
            update?.await?;
            for layout in sh.layouts.lock().values() {
                layout.set_incomplete_ext(incomplete_ext);
            }
            Ok(())
        }
    }
}

/// Whether a new download starts in the folder for incomplete downloads. Not when the hash
/// check is skipped (qBittorrent: a torrent added as finished uses its save path), nor when
/// the chosen folder already holds some of its files (adding existing data): those are
/// checked and seeded where they are, and no move on completion would meet them there.
/// `content`: where its files would be in the chosen folder, its own folder included.
pub(super) fn starts_incomplete(skip_check: bool, meta: &Metainfo, content: &Path) -> bool {
    if skip_check {
        return false;
    }
    !meta.paths().any(|(rel, _)| {
        disk::both_names(&content.join(rel))
            .iter()
            .any(|p| std::fs::symlink_metadata(p).is_ok())
    })
}

impl Shared {
    /// For a new download while a folder for incomplete downloads is set: puts that folder in
    /// `folder` and returns the chosen one, where it moves when finished.
    pub(super) fn incomplete_target(&self, folder: &mut PathBuf) -> Option<PathBuf> {
        let incomplete = self.store.lock().settings.incomplete_folder.clone()?;
        if path_key(&incomplete).ok()? == path_key(folder).ok()? {
            return None;
        }
        Some(std::mem::replace(folder, incomplete))
    }

    /// Files newly chosen in a download that is in its own folder download in the folder for
    /// incomplete downloads, when one is set, and come into the download's folder when they
    /// are finished (`Seed::split`). Only those not on the disk in either folder: a file that is
    /// there stays where it is, and the finished ones never move back. Written to the list
    /// before the session can make the files. Returns the files put there. Call with `op_lock`
    /// held.
    pub(super) fn keep_new_files_apart(
        &self,
        seed: &Seed,
        files: &[usize],
    ) -> anyhow::Result<Option<BTreeSet<usize>>> {
        let Some(incomplete) = self.store.lock().settings.incomplete_folder.clone() else {
            return Ok(None);
        };
        // Still in the folder for incomplete downloads: new files are made there anyway.
        if seed.final_folder.is_some() {
            return Ok(None);
        }
        // Everything was chosen: nothing is new.
        let Some(before) = &seed.only_files else {
            return Ok(None);
        };
        let meta = self.metainfo(&seed.info_hash)?;
        let mut folder = seed.content_in(meta.multi_file, &incomplete);
        if path_key(&folder)? == path_key(&seed.folder)? {
            return Ok(None);
        }
        match &seed.split {
            // More of them: in the same folder, by the name the list has for it.
            Some(split) if path_key(&split.folder)? == path_key(&folder)? => {
                folder = split.folder.clone();
            }
            // Kept apart in another folder (the setting changed): the new ones stay home.
            Some(_) => return Ok(None),
            None => {}
        }
        let mut new = BTreeSet::new();
        for file in meta.files.iter().filter(|f| files.contains(&f.index)) {
            if before.contains(&file.index) || seed.file_folder(file.index) != seed.folder {
                continue;
            }
            let rel: PathBuf = file.path.iter().collect();
            let mut names = disk::both_names(&seed.folder.join(&rel))
                .into_iter()
                .chain(disk::both_names(&folder.join(&rel)));
            if !names.any(|p| std::fs::symlink_metadata(p).is_ok()) {
                new.insert(file.index);
            }
        }
        if new.is_empty() {
            return Ok(None);
        }
        // Never where Air or another download has its files, nor through a link.
        if let Err(e) = self.check_download_paths(&folder, &paths::only_files(&meta, &new)) {
            tracing::info!(
                "\"{}\": the new files download in its folder, not in {}: {e:#}",
                seed.shown_name(),
                folder.display()
            );
            return Ok(None);
        }
        self.edit_seed(&seed.info_hash, |s| s.put_files(&new, &folder))?;
        // Out of the lock first: `forget_new_files_apart` takes it again.
        let layout = self.layouts.lock().get(&seed.info_hash).cloned();
        if let Some(layout) = layout {
            let list: Vec<usize> = new.iter().copied().collect();
            if let Err(e) = layout.place_new(&list, &folder) {
                // One appeared meanwhile: everything stays as it was.
                self.forget_new_files_apart(&seed.info_hash, &new);
                return Err(e);
            }
        }
        tracing::info!(
            "\"{}\": {} new file(s) download in {}",
            seed.shown_name(),
            new.len(),
            folder.display()
        );
        Ok(Some(new))
    }

    /// Takes back `keep_new_files_apart` when the files are not chosen after all. The list and
    /// the layout always agree, whatever fails: a file the session made or opened meanwhile stays
    /// where it is, and is kept there on the list; only the others come home. The layout says
    /// which, and the list in memory follows it at once; it is saved now, or by the next save that
    /// works (`supervise` saves every half minute) when seeds.json cannot be written now.
    pub(super) fn forget_new_files_apart(&self, hash: &str, new: &BTreeSet<usize>) {
        let Ok(seed) = self.seed(hash) else { return };
        let Some(split) = seed.split.clone() else { return };
        let Ok(meta) = self.metainfo(hash) else { return };
        let home = seed.folder.clone();
        let mut back: BTreeSet<usize> = meta
            .files
            .iter()
            .filter(|f| new.contains(&f.index) && split.files.contains(&f.index))
            .filter(|f| {
                let rel: PathBuf = f.path.iter().collect();
                !disk::both_names(&split.folder.join(rel))
                    .into_iter()
                    .any(|p| std::fs::symlink_metadata(p).is_ok())
            })
            .map(|f| f.index)
            .collect();
        let layout = self.layouts.lock().get(hash).cloned();
        if let Some(layout) = layout {
            // One by one: one the layout has opened, or that is on the disk now, stays apart.
            // One it never took apart (it refused them all) is at home already.
            back.retain(|&index| match layout.place_new(&[index], &home) {
                Ok(()) => true,
                Err(e) => {
                    tracing::info!("{e:#}: it stays in {}", split.folder.display());
                    false
                }
            });
        }
        if back.is_empty() {
            return;
        }
        let mut store = self.store.lock();
        let Some(seed) = store.find_mut(hash) else { return };
        if let Err(e) = seed.put_files(&back, &home) {
            // Never: they come into the download's own folder.
            tracing::warn!("{e:#}");
            return;
        }
        if let Err(e) = store.save() {
            // Not taken back in memory: the layout has them at home.
            tracing::warn!("{e:#}. The list is saved again later");
        }
    }

    /// The layout a download's storage opens its files with, kept for renames and `.!qB`.
    pub(super) fn disk_layout(&self, seed: &Seed, meta: &Metainfo) -> Arc<DiskLayout> {
        let (preallocate, ext) = {
            let store = self.store.lock();
            (store.settings.preallocate, store.settings.incomplete_ext)
        };
        let layout = DiskLayout::of_seed(seed, meta, preallocate, ext);
        self.layouts
            .lock()
            .insert(seed.info_hash.clone(), layout.clone());
        layout
    }

    /// Gives every file of the open downloads its name for now, `.!qB` while unfinished, and
    /// closes the complete ones for writing.
    pub(super) fn sync_disk_names(&self, session: Option<&Arc<Session>>) {
        let Some(session) = session else { return };
        let layouts: Vec<(String, Arc<DiskLayout>)> = self
            .layouts
            .lock()
            .iter()
            .map(|(h, l)| (h.clone(), l.clone()))
            .collect();
        for (hash, layout) in layouts {
            let Some(handle) = torrent_handle(Some(session), &hash) else {
                continue;
            };
            let stats = handle.stats();
            if !matches!(
                stats.state,
                TorrentStatsState::Live | TorrentStatsState::Paused
            ) {
                continue;
            }
            for problem in layout.sync_names(&stats.file_progress) {
                tracing::debug!("{problem}");
            }
            let complete = layout.to_settle(&stats.file_progress);
            if !complete.is_empty() {
                // Waits for the disk, so not here with `op_lock` held.
                tokio::task::spawn_blocking(move || layout.settle(&complete));
            }
        }
    }

    async fn set_piece_order(
        &self,
        hash: &str,
        sequential: Option<bool>,
        first_last: Option<bool>,
    ) -> anyhow::Result<()> {
        let _guard = self.op_lock.lock().await;
        ensure!(
            self.seed(hash)?.kind == Kind::Intake,
            "Air only seeds, it has no pieces to download"
        );
        let seed = self.edit_seed(hash, |s| {
            if let Some(on) = sequential {
                s.sequential = on;
            }
            if let Some(on) = first_last {
                s.first_last_pieces = on;
            }
            Ok(())
        })?;
        if let Some(handle) = torrent_handle(self.session(Kind::Intake).as_ref(), hash) {
            handle.set_piece_order(piece_order(&seed));
        }
        self.publish();
        Ok(())
    }

    async fn rename_path(
        &self,
        hash: &str,
        from: Vec<String>,
        new_name: String,
    ) -> anyhow::Result<()> {
        let _guard = self.op_lock.lock().await;
        let seed = self.seed(hash)?;
        ensure!(
            seed.kind == Kind::Intake,
            "Files seeded in Air are never renamed. Air seeds your originals as they are"
        );
        self.ensure_not_moving(hash)?;
        self.ensure_no_leftover(hash)?;
        let meta = match self.metainfo(hash) {
            Ok(meta) => meta,
            Err(_) => Arc::new(read_seed_metainfo(&seed)?.1),
        };
        let moved = disk::plan_rename(&meta, &from, &new_name)?;
        if moved.is_empty() {
            return Ok(());
        }
        let mut renamed = (*meta).clone();
        let mut changes = Vec::new();
        for (index, path) in &moved {
            let file = renamed
                .files
                .iter_mut()
                .find(|f| f.index == *index)
                .context("No such file in the torrent")?;
            let old: PathBuf = file.path.iter().collect();
            file.path = path.clone();
            changes.push((*index, old, path.iter().collect::<PathBuf>()));
        }

        // The new names must not be Air's files, nor any file already there.
        self.check_seed_paths(&seed, &meta)?;
        self.check_seed_paths(&seed, &renamed)?;
        for (index, old, new) in &changes {
            // In the folder the file is in now (`Seed::split`).
            let folder = seed.file_folder(*index);
            for (from, to) in disk::both_names(&folder.join(old))
                .into_iter()
                .zip(disk::both_names(&folder.join(new)))
            {
                let to_key = path_key(&to)?;
                ensure!(
                    to_key == path_key(&from)? || !to.try_exists()?,
                    "{} already exists. Choose a different name",
                    to.display()
                );
            }
        }

        let layout = self.layouts.lock().get(hash).cloned();
        let rename_one = |index: usize, from: &Path, to: &Path| -> anyhow::Result<()> {
            match &layout {
                Some(layout) => layout.rename(index, to).map(|_| ()),
                None => {
                    // Not open in the session: whichever name it has on disk.
                    let folder = seed.file_folder(index);
                    for (from, to) in disk::both_names(&folder.join(from))
                        .into_iter()
                        .zip(disk::both_names(&folder.join(to)))
                    {
                        if std::fs::symlink_metadata(&from).is_ok() {
                            disk::rename_file(&from, &to)?;
                        }
                    }
                    Ok(())
                }
            }
        };
        // The folders a rename left empty, each in the folder of its file.
        let clean = |which: fn(&(usize, PathBuf, PathBuf)) -> &PathBuf| {
            for change in &changes {
                let rel = which(change);
                disk::remove_empty_parents(seed.file_folder(change.0), std::slice::from_ref(rel));
            }
        };
        let undo = |done: &[&(usize, PathBuf, PathBuf)]| {
            for (index, old, new) in done.iter().rev() {
                if let Err(back) = rename_one(*index, new, old) {
                    tracing::warn!("Could not rename {} back: {back:#}", new.display());
                }
            }
            clean(|c| &c.2);
        };
        let mut done: Vec<&(usize, PathBuf, PathBuf)> = Vec::new();
        for change in &changes {
            let (index, old, new) = change;
            if let Err(e) = rename_one(*index, old, new) {
                undo(&done);
                return Err(e);
            }
            done.push(change);
        }
        clean(|c| &c.1);

        // Kept in seeds.json against the .torrent's own names.
        let original = std::fs::read(&seed.torrent_file)
            .ok()
            .and_then(|bytes| Metainfo::parse_with(&bytes, seed.name_rules()).ok());
        let saved = self.edit_seed(hash, |s| {
            for (index, path) in &moved {
                let own = original.as_ref().and_then(|m| {
                    m.files
                        .iter()
                        .find(|f| f.index == *index)
                        .map(|f| f.path.clone())
                });
                if own.as_ref() == Some(path) {
                    s.renames.remove(index);
                } else {
                    s.renames.insert(*index, path.clone());
                }
            }
            Ok(())
        });
        if let Err(e) = saved {
            // The list keeps the old names, so the files get them back.
            undo(&done);
            return Err(e);
        }
        self.metadata
            .lock()
            .insert(hash.to_owned(), Arc::new(renamed));
        tracing::info!(
            "Renamed {} in \"{}\" to {new_name}",
            from.join("\\"),
            seed.shown_name()
        );
        self.publish();
        Ok(())
    }
}
