//! The storage a session reads and writes a download through, over the download's `DiskLayout`.

use super::*;

/// Makes `DiskStorage`s over one `DiskLayout`. It counts as a filesystem storage, so the
/// session keeps its fast-resume data.
#[derive(Clone)]
pub(crate) struct DiskStorageFactory {
    pub(super) layout: Arc<DiskLayout>,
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
            slots: Arc::new(Vec::new()),
            checked: false,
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
    pub(super) layout: Arc<DiskLayout>,
    /// By torrent file index.
    pub(super) slots: Arc<Slots>,
    /// False until the check of the files is over (the storage that ran it is then replaced).
    pub(super) checked: bool,
}

impl DiskStorage {
    fn slot(&self, index: usize) -> anyhow::Result<&RwLock<Slot>> {
        self.slots.get(index).context("no such file")
    }

    /// Runs `f` on the file, opened for reading if it is not open yet.
    pub(super) fn read<R>(
        &self,
        file_id: usize,
        f: impl FnOnce(&File) -> anyhow::Result<R>,
    ) -> anyhow::Result<R> {
        let lock = self.slot(file_id)?;
        let mut slot = lock.read();
        if matches!(*slot, Slot::Shut) {
            drop(slot);
            let mut open = lock.write();
            if matches!(*open, Slot::Shut) {
                *open = Slot::Open {
                    file: self.layout.open_for_reading(file_id)?,
                    writable: false,
                };
            }
            slot = RwLockWriteGuard::downgrade(open);
        }
        let Slot::Open { file, .. } = &*slot else {
            bail!("the file is closed");
        };
        f(file)
    }

    /// Runs `f` on the file, opened for writing.
    pub(super) fn write<R>(
        &self,
        index: usize,
        f: impl FnOnce(&File) -> anyhow::Result<R>,
    ) -> anyhow::Result<R> {
        let lock = self.slot(index)?;
        let mut slot = lock.read();
        if !matches!(*slot, Slot::Open { writable: true, .. }) {
            drop(slot);
            let mut open = lock.write();
            match *open {
                Slot::Open { writable: true, .. } => {}
                Slot::Gone => bail!("the file is closed"),
                _ => {
                    *open = Slot::Open {
                        file: self.layout.open_for_writing(index, !self.checked)?,
                        writable: true,
                    }
                }
            }
            slot = RwLockWriteGuard::downgrade(open);
        }
        let Slot::Open { file, .. } = &*slot else {
            bail!("the file is closed");
        };
        let written = f(file);
        if written.as_ref().is_err_and(librqbit::passes_by_itself) {
            // Issue #121: tried again soon, and the handle of a share that was away works no more.
            drop(slot);
            let mut slot = lock.write();
            if matches!(*slot, Slot::Open { .. }) {
                *slot = Slot::Shut;
            }
        }
        written
    }
}

impl DiskStorage {
    /// `write` with nobody else reading or writing the file meanwhile; `f` gets its path too.
    fn write_alone<R>(
        &self,
        index: usize,
        f: impl FnOnce(&Path, &File) -> anyhow::Result<R>,
    ) -> anyhow::Result<R> {
        // Opens it.
        self.write(index, |_| Ok(()))?;
        let path = {
            let places = self.layout.places.lock();
            let place = places.get(index).and_then(Option::as_ref);
            place.and_then(|p| p.on_disk().map(Cow::into_owned)).context("no such file")?
        };
        let slot = self.slot(index)?.write();
        let Slot::Open { file, writable: true } = &*slot else {
            bail!("the file is closed");
        };
        f(&path, file)
    }
}

impl TorrentStorage for DiskStorage {
    /// Finds the files that are there. Nothing is opened or created yet.
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        // An unplugged drive must not pass for a download that has nothing yet: the check
        // would forget its pieces. Each folder its files are in.
        for folder in self.layout.folders() {
            ensure!(
                folder.ancestors().any(Path::is_dir),
                "Could not open {}. Is its drive connected?",
                folder.display()
            );
        }
        {
            // Found a moment ago by the engine: once, for the storage of the check.
            let found = self.layout.found.swap(false, Ordering::SeqCst);
            let mut places = self.layout.places.lock();
            for (index, info) in metadata.file_infos.iter().enumerate() {
                if info.attrs.padding {
                    continue;
                }
                let place = places
                    .get_mut(index)
                    .and_then(Option::as_mut)
                    .with_context(|| format!("bug: no place for file {index}"))?;
                if !found {
                    let there = self.layout.find_again(place)?;
                    place.found(there.as_ref().map(|(path, _)| path.as_path()));
                }
            }
            self.layout.ensure_drive(&places)?;
        }
        self.slots = self.layout.new_slots(metadata.file_infos.len());
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let at = self.layout.place_in_file(file_id, offset, buf.len())?;
        self.read(file_id, |file| file.pread_exact(at, buf))
    }

    fn pread_exact_aside(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let at = self.layout.place_in_file(file_id, offset, buf.len())?;
        // Held for the read: nobody takes the file away or renames it meanwhile.
        match &*self.slot(file_id)?.read() {
            Slot::Open { file, .. } => file.pread_exact(at, buf),
            Slot::Shut => self.layout.open_for_reading(file_id)?.pread_exact(at, buf),
            Slot::Gone => bail!("the file is closed"),
        }
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let at = self.layout.place_in_file(file_id, offset, buf.len())?;
        self.write(file_id, |file| file.pwrite_all(at, buf))?;
        self.layout.written(file_id);
        Ok(())
    }

    fn pwrite_all_vectored(
        &self,
        file_id: usize,
        offset: u64,
        bufs: [IoSlice<'_>; 2],
    ) -> anyhow::Result<usize> {
        if bufs.iter().all(|b| b.is_empty()) {
            return Ok(0);
        }
        let len = bufs.iter().map(|b| b.len()).sum();
        let at = self.layout.place_in_file(file_id, offset, len)?;
        let written = self.write(file_id, |file| file.pwrite_all_vectored(at, bufs))?;
        self.layout.written(file_id);
        Ok(written)
    }

    fn remove_file(&self, file_id: usize, _filename: &Path) -> anyhow::Result<()> {
        let path = self
            .layout
            .places
            .lock()
            .get(file_id)
            .and_then(Option::as_ref)
            .and_then(|p| p.on_disk().map(Cow::into_owned))
            .context("no such file")?;
        self.layout.mark_changed();
        Ok(std::fs::remove_file(path)?)
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        for folder in self.layout.folders() {
            let path = folder.join(path);
            if path.is_dir() && std::fs::read_dir(&path)?.next().is_none() {
                std::fs::remove_dir(&path)?;
            }
        }
        Ok(())
    }

    /// Called for every wanted file once the torrent is checked, and for a file chosen later.
    /// Preallocated files get their clusters now; the others are sparse, as rqbit's own storage
    /// makes them.
    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        if self.layout.kept.contains_key(&file_id) {
            // Deleted: nobody downloads it, and what is kept of it has the size it needs.
            return Ok(());
        }
        {
            let mut places = self.layout.places.lock();
            let place = places
                .get_mut(file_id)
                .and_then(Option::as_mut)
                .context("no such file")?;
            place.preallocated = self.layout.preallocate;
            // A complete file, or one that got its size before: no need to open it for writing.
            if let Some(path) = place.on_disk()
                && std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == length)
            {
                return Ok(());
            }
        }
        let reserve = self.layout.preallocate;
        // Another size, other bytes (issue #21): counted before and after, so a hash that read
        // the file meanwhile counts for nothing.
        self.layout.mark_changed();
        let sized = self.write(file_id, |file| {
            if reserve {
                set_len_with_room(file, length)?;
            } else {
                file.set_len(length)?;
            }
            Ok(())
        });
        self.layout.mark_changed();
        sized
    }

    fn reserves(&self) -> bool {
        self.layout.preallocate
    }

    fn takes_portions(&self, file_id: usize, length: u64) -> bool {
        if !self.reserves() || self.layout.kept.contains_key(&file_id) {
            return false;
        }
        let places = self.layout.places.lock();
        let Some(place) = places.get(file_id).and_then(Option::as_ref) else { return false };
        let there = place.on_disk();
        let has = there.as_ref().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len());
        let portion = reserve::portion_of(there.as_deref().unwrap_or(place.folder()));
        portion.is_some_and(|portion| length > has && length - has > portion)
    }

    /// Issue #176. Between two portions the file is let go of: a pause or a removal (`take`) gets it then.
    fn size_portion(&self, file_id: usize, length: u64, at: &mut Portions) -> anyhow::Result<()> {
        let had = match at.had {
            Some(had) => had,
            None if !self.takes_portions(file_id, length) => {
                self.ensure_file_length(file_id, length)?;
                at.done = length;
                return Ok(());
            }
            None => {
                let mut places = self.layout.places.lock();
                let place = places.get_mut(file_id).and_then(Option::as_mut).context("no such file")?;
                place.preallocated = true;
                place.on_disk().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len())
            }
        };
        at.had = Some(had);
        self.layout.mark_changed();
        let taken = self.write_alone(file_id, |path, file| {
            let taken = reserve::next_portion(path, file, at.done, length);
            if taken.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::StorageFull) {
                reserve::give_back(file, had, !self.checked);
            }
            Ok(taken?)
        });
        self.layout.mark_changed();
        at.done = taken?;
        self.write(file_id, |file| Ok(reserve::settle_portion(file)?))
    }

    fn give_room_back(&self, file_id: usize) {
        let is_there = |p: &Place| p.on_disk().is_some_and(|path| path.is_file());
        let there = self.layout.places.lock().get(file_id).and_then(Option::as_ref).is_some_and(is_there);
        if !self.reserves() || !there {
            return;
        }
        #[cfg(test)]
        reserve::ROOM_BACK.lock().push(self.layout.folder.to_path_buf());
        // Windows takes it with the length: nothing lies past the end there.
        if cfg!(windows) {
            return;
        }
        let given = self.write_alone(file_id, |_, file| {
            reserve::give_back(file, 0, false);
            Ok(())
        });
        if let Err(e) = given {
            tracing::debug!("The room of an unchosen file stays: {e:#}");
        }
        // Nobody writes to it any more, and a download that rests holds no file open.
        if let Ok(slot) = self.slot(file_id) {
            let mut slot = slot.write();
            if matches!(*slot, Slot::Open { .. }) {
                *slot = Slot::Shut;
            }
        }
    }

    fn data_flusher(&self) -> Option<librqbit::storage::DataFlusher> {
        let layout = self.layout.clone();
        Some(Arc::new(move || layout.flush_data()))
    }

    fn length_on_disk(&self, file_id: usize) -> anyhow::Result<Option<u64>> {
        Ok(self.look_on_disk(file_id)?.map(|there| there.length))
    }

    fn look_on_disk(&self, file_id: usize) -> anyhow::Result<Option<OnDisk>> {
        let there = self.layout.look_on_disk(file_id)?;
        if there.is_none() {
            // Deleted by hand and still open here, it would take what is written next, and
            // vanish with it (issue #32): the next write makes it anew.
            let mut slot = self.slot(file_id)?.write();
            if matches!(*slot, Slot::Open { .. }) {
                *slot = Slot::Shut;
            }
        }
        Ok(there)
    }

    fn file_place(&self, file_id: usize) -> u64 {
        self.layout.place_number(file_id)
    }

    fn gone_from_disk(&self, file_id: usize) -> Option<std::ops::Range<u64>> {
        let (kept, length) = self.layout.kept.get(&file_id)?;
        Some(kept.gone(*length))
    }

    fn is_written(&self, file_id: usize, bytes: std::ops::Range<u64>) -> bool {
        let Ok(len) = usize::try_from(bytes.end - bytes.start) else { return true };
        let Ok(at) = self.layout.place_in_file(file_id, bytes.start, len) else { return false };
        let is_in = |file: &File| next_written(file, at, at + len as u64).is_some();
        let Ok(slot) = self.slot(file_id) else { return true };
        match &*slot.read() {
            Slot::Open { file, .. } => is_in(file),
            Slot::Shut => self.layout.open_for_reading(file_id).is_ok_and(|file| is_in(&file)),
            Slot::Gone => true,
        }
    }

    /// Opens the file as a read does, once for all the questions.
    fn next_written(&self, file_id: usize, bytes: std::ops::Range<u64>) -> Option<u64> {
        let next = self.read(file_id, |file| Ok(next_written(file, bytes.start, bytes.end)));
        next.unwrap_or(Some(bytes.start))
    }

    fn has_holes(&self, file_id: usize) -> bool {
        // Of a deleted file only its ends are kept, in places of their own.
        !self.layout.kept.contains_key(&file_id)
            && self.read(file_id, |file| Ok(is_sparse(&file.metadata()?))).unwrap_or(false)
    }

    /// Issue #37: by the open handle, which asks nothing of the disk.
    fn file_stamp(&self, file_id: usize) -> Option<librqbit::storage::FileStamp> {
        self.read(file_id, |file| Ok(librqbit::storage::FileStamp::of(file)))
            .ok()?
    }

    /// Issue #21: the layout's count of renames, moves, copies, changes of size and removals.
    fn files_changed(&self) -> u64 {
        self.layout.changed.load(Ordering::Acquire)
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        for slot in self.slots.iter() {
            // Waits for a read or a write under way; later ones are refused.
            *slot.write() = Slot::Gone;
        }
        Ok(Box::new(Self {
            layout: self.layout.clone(),
            slots: self.layout.new_slots(self.slots.len()),
            checked: true,
        }))
    }
}
