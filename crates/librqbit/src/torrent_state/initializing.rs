use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::Context;

use bitvec::{order::Msb0, slice::BitSlice, vec::BitVec};
use librqbit_core::lengths::ValidPieceIndex;
use parking_lot::{Mutex, RwLock};
use rand::{RngExt, seq::IteratorRandom};
use tokio::sync::SemaphorePermit;
use tracing::{debug, info, warn};

use crate::{
    api::TorrentIdOrHash,
    bitv::BitV,
    bitv_factory::BitVFactory,
    chunk_tracker::{ChunkTracker, Unread, Vouched, compute_selected_pieces, no_pieces},
    file_info::{FileInfo, files_of_pieces},
    file_ops::FileOps,
    size_text::SizeText,
    type_aliases::{BF, FileStorage},
};

const MAX_FASTRESUME_CHECKS: usize = 64;

use super::{
    DiskWork, ManagedTorrentShared, TorrentMetadata,
    check_progress::CheckProgress,
    hashed::Mark,
    known_first::{FullCheckWaits, Look, NothingKnown},
    left_out::{LeftOut, SavedBorders},
    on_disk,
    part_sums::{self, PartSums},
    paused::{TorrentStatePaused, size_chosen_files},
    reserving,
    stats::{CheckFiles, CheckPhase, CheckStats},
};

/// Says that nothing is read any more when a check ends, however it ends.
struct CheckEnds<'a>(&'a CheckProgress);

impl Drop for CheckEnds<'_> {
    fn drop(&mut self) {
        self.0.set_phase(CheckPhase::Waiting);
    }
}

pub struct TorrentStateInitializing {
    pub(crate) files: FileStorage,
    pub(crate) shared: Arc<ManagedTorrentShared>,
    pub(crate) metadata: Arc<TorrentMetadata>,
    /// As chosen when its check began, or as chosen now while it waits for it.
    only_files: RwLock<Option<Vec<usize>>>,
    /// BoltTorrent (issue #9): how far the check is, in all and file by file.
    pub(crate) progress: CheckProgress,
    pause_requested: AtomicBool,
    check_running: AtomicBool,
    previously_errored: bool,
    /// `AddTorrentOptions::trust_fastresume`, until the first check takes it.
    trusted: AtomicBool,
    /// `AddTorrentOptions::absent_files` named every file: the first check expects to read
    /// nothing (it looks again before it relies on it).
    nothing_expected: AtomicBool,
    /// `AddTorrentOptions::verify_on_upload` (issue #21), until the first check takes it.
    verify_on_upload: AtomicBool,
    /// `AddTorrentOptions::saved_bitfield_unchecked` (issue #29).
    unchecked: AtomicBool,
    /// `AddTorrentOptions::full_check_waits` (issue #62).
    full_check_waits: AtomicBool,
    /// A check has found that every piece is to be read, and ended there: the next one does it.
    needs_full: AtomicBool,
    /// `ManagedTorrent::download_before_check` (issue #32).
    pub(super) look: Mutex<Look>,
}

/// The pieces of `have` a sample reads: at least one in each file, and some more.
pub(super) fn pieces_to_sample(have: &BitSlice<u8, Msb0>, files: &[FileInfo]) -> BF {
    let mut to_validate: BF = BitVec::repeat(false, have.len()).into_boxed_bitslice();
    let mut queue = have.to_owned();

    // Validate at least one piece from each file, if we claim we have it.
    for fi in files {
        let prange = fi.piece_range_usize();
        let offset = prange.start;
        for piece_id in have
            .get(prange)
            .into_iter()
            .flat_map(|s| s.iter_ones())
            .map(|pid| pid + offset)
            .take(1)
        {
            to_validate.set(piece_id, true);
            queue.set(piece_id, false);
        }
    }

    // For all the remaining pieces we claim we have, validate them with decreasing probability.
    let queue = queue
        .iter_ones()
        .sample(&mut rand::rng(), MAX_FASTRESUME_CHECKS);

    for (tmp_id, piece_id) in queue.into_iter().enumerate() {
        let denom: u32 = (tmp_id + 1).min(50).try_into().unwrap();
        if rand::rng().random_ratio(1, denom) {
            to_validate.set(piece_id, true);
        }
    }
    to_validate
}

impl TorrentStateInitializing {
    pub fn new(
        shared: Arc<ManagedTorrentShared>,
        metadata: Arc<TorrentMetadata>,
        only_files: Option<Vec<usize>>,
        files: FileStorage,
        previously_errored: bool,
    ) -> Self {
        Self {
            progress: CheckProgress::new(metadata.file_infos.len()),
            shared,
            metadata,
            only_files: RwLock::new(only_files),
            files,
            pause_requested: AtomicBool::new(false),
            check_running: AtomicBool::new(false),
            previously_errored,
            trusted: AtomicBool::new(false),
            nothing_expected: AtomicBool::new(false),
            verify_on_upload: AtomicBool::new(false),
            unchecked: AtomicBool::new(false),
            full_check_waits: AtomicBool::new(false),
            needs_full: AtomicBool::new(false),
            look: Mutex::default(),
        }
    }

    pub(crate) fn trust_fastresume(&self) {
        self.trusted.store(true, Ordering::Release);
    }

    /// `AddTorrentOptions::absent_files`: what the caller found on no disk a moment ago.
    pub(crate) fn expect_absent(&self, absent: &[usize]) {
        let none = super::on_disk::nothing_expected(&self.metadata.file_infos, absent);
        self.nothing_expected.store(none, Ordering::Release);
    }

    pub(crate) fn verify_on_upload(&self) {
        self.verify_on_upload.store(true, Ordering::Release);
    }

    pub(crate) fn saved_bitfield_unchecked(&self) {
        self.unchecked.store(true, Ordering::Release);
    }

    pub(crate) fn full_check_waits(&self) {
        self.full_check_waits.store(true, Ordering::Release);
    }

    /// `ManagedTorrent::needs_full_check`.
    pub(crate) fn needs_full_check(&self) -> bool {
        self.needs_full.load(Ordering::Acquire)
    }

    /// The files chosen: with these the check runs.
    pub(crate) fn only_files(&self) -> Option<Vec<usize>> {
        self.only_files.read().clone()
    }

    /// Other files are chosen. A check under way goes on with those it began with, and the
    /// change is made when it ends.
    pub(crate) fn choose_files(&self, only_files: Vec<usize>) {
        if self.check_started() {
            return;
        }
        *self.only_files.write() = Some(only_files);
        let mut look = self.look.lock();
        if *look == Look::NothingKnown {
            // Something may be known of these.
            *look = Look::NotTaken;
        }
    }

    /// `ManagedTorrent::download_before_check` (issue #32).
    pub(crate) fn download_before_check(&self, has_slot: bool) -> bool {
        let can = if has_slot {
            !self.check_started() && *self.look.lock() != Look::NotWanted
        } else {
            self.may_know_missing()
        };
        if can {
            *self.look.lock() = if has_slot { Look::BeforeFull } else { Look::Only };
        }
        can
    }

    /// `ManagedTorrent::check_all_first`.
    pub(crate) fn check_all_first(&self) {
        *self.look.lock() = Look::NotWanted;
    }

    /// `ManagedTorrent::may_know_missing`.
    pub(crate) fn may_know_missing(&self) -> bool {
        !self.check_started()
            && !matches!(*self.look.lock(), Look::NothingKnown | Look::NotWanted)
    }

    /// `ManagedTorrent::looks_for_missing`.
    pub(crate) fn looks_for_missing(&self) -> bool {
        self.check_started() && *self.look.lock() == Look::Only
    }

    /// Whether the next check expects to read nothing: it takes the saved bitfield as it is
    /// (plainly, or with its pieces hashed before upload, issue #21), or none of the files are
    /// on the disk, or it starts with the pieces known to be missing (issue #32). It then starts
    /// without a check slot, and takes one itself if it has to read after all.
    pub(crate) fn trusts_fastresume(&self) -> bool {
        self.trusted.load(Ordering::Acquire)
            || self.nothing_expected.load(Ordering::Acquire)
            || self.verify_on_upload.load(Ordering::Acquire)
            || *self.look.lock() == Look::Only
    }

    /// BoltTorrent (issue #32): the pieces with a byte on no disk now, looked at file by file
    /// (`TorrentStorage::look_on_disk`), and what was found of each file. Nothing is read.
    fn missing_on_disk(&self) -> (BF, on_disk::Looked) {
        let files = &self.metadata.file_infos;
        let looked = self
            .shared
            .spawner
            .block_in_place(|| on_disk::look_now(&*self.files, files));
        let mut missing = on_disk::missing_pieces(self.metadata.lengths(), files, &looked.lengths);
        on_disk::mark_gone(&mut missing, self.metadata.lengths(), files, &*self.files);
        (missing, looked)
    }

    /// Issue #72: what is known of the pieces hashed so far. `all_read`: this check has read every
    /// file, and they were so when it began. True when that is to be saved.
    async fn note_hashed(
        &self,
        bitv_factory: &Arc<dyn BitVFactory>,
        have: &BitSlice<u8, Msb0>,
        all_read: Option<&[Option<Mark>]>,
    ) -> bool {
        let (hashed, flusher) = (&self.shared.hashed, self.files.data_flusher());
        let Some(before) = all_read else {
            let saved = (bitv_factory.clone(), self.shared.info_hash);
            hashed.sleep(&self.metadata, flusher, saved);
            return false;
        };
        hashed.begin(&self.metadata, flusher);
        self.shared
            .spawner
            .block_in_place_with_semaphore(|| hashed.all_read(&*self.files, have, before))
            .await;
        true
    }

    /// Issue #21: whether `have` can be taken for this run with its pieces hashed before upload
    /// (`upload_gate::trustworthy_bitfield`). By the lengths this check has found (`on_disk`): asked for each file a
    /// second time, they took a good part of the start of a long list (issue #205). None: the disk did not say all of
    /// them, and is asked now.
    async fn trustworthy(
        &self,
        have: &dyn BitV,
        chosen: Option<&[usize]>,
        on_disk: Option<&[Option<u64>]>,
    ) -> anyhow::Result<()> {
        let bytes = have.as_bytes().to_vec();
        let by_hand = self.unchecked.load(Ordering::Acquire);
        self.shared
            .spawner
            .block_in_place_with_semaphore(|| {
                let length = |index: usize| match on_disk {
                    Some(lengths) => Ok(lengths[index]),
                    None => self.files.length_on_disk(index),
                };
                super::upload_gate::trustworthy_bitfield(&self.metadata, length, &bytes, chosen, by_hand)
            })
            .await
    }

    /// Issue #54: `saved` goes to the disk before the map that has these pieces no more. A failure
    /// costs a download, not the check.
    async fn save_borders(&self, bitv_factory: &dyn BitVFactory, saved: &SavedBorders) {
        if let Err(e) = bitv_factory.store_borders(self.shared.info_hash.into(), saved).await {
            warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, "error saving border pieces: {e:#}");
        }
    }

    /// The saved map is wrong and goes, and with it what it claims of border pieces (issue #54).
    async fn drop_map(&self, bitv_factory: &dyn BitVFactory, borders: &mut SavedBorders) {
        let is_gone = |e: &anyhow::Error| {
            let e = e.downcast_ref::<std::io::Error>();
            e.is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        };
        if let Err(e) = bitv_factory.clear(self.shared.info_hash.into()).await
            && !is_gone(&e)
        {
            warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, "error clearing bitfield: {e:#}");
        }
        borders.doubt();
    }

    /// Issue #54: which of `parts` (by piece, files that have their part of it on the disk) are the
    /// ones their sums were made of, and which are not. One without a sum, or that cannot be read, is
    /// in neither.
    async fn by_sums(&self, sums: &PartSums, parts: &Vouched) -> (Vouched, Vouched) {
        let read = || {
            let (mut right, mut wrong) = (Vouched::new(), Vouched::new());
            for (piece, files) in parts {
                let known = sums.get(piece);
                let Some(id) = self.metadata.lengths().validate_piece_index(*piece) else { continue };
                for index in files {
                    let Some(sum) = known.and_then(|k| k.get(index)) else { continue };
                    match part_sums::matches(&self.metadata, &*self.files, id, *index, sum) {
                        Ok(true) => right.entry(*piece).or_default().push(*index),
                        Ok(false) => wrong.entry(*piece).or_default().push(*index),
                        Err(e) => debug!(%id, index, "could not be read: {e:#}"),
                    }
                }
            }
            (right, wrong)
        };
        self.shared.spawner.block_in_place_with_semaphore(read).await
    }

    /// Issue #54: `have` without the pieces that lie in a file left out that is gone or too short
    /// for them, which `borders` remembers for the files they were whole in. None: it has pieces
    /// of a chosen file that is not there, and says nothing true of the others.
    async fn without_lost_borders(
        &self,
        bitv_factory: &dyn BitVFactory,
        mut have: Box<dyn BitV>,
        left_out: &LeftOut<'_>,
        borders: &mut SavedBorders,
    ) -> Option<Box<dyn BitV>> {
        let Some(lost) = left_out.lost(have.as_slice()) else {
            borders.lacking.extend(left_out.claims(have.as_slice()));
            return None;
        };
        if lost.pieces.is_empty() {
            return Some(have);
        }
        info!(
            id = ?self.shared.id,
            info_hash = ?self.shared.info_hash,
            pieces = lost.pieces.len(),
            "parts of files left out are not on the disk: only the pieces they lie in are missing"
        );
        // The map had them whole; where a part has a sum, that is asked, and knows better.
        let (_, wrong) = self.by_sums(&borders.sums, &lost.vouched).await;
        for (piece, mut files) in lost.vouched {
            files.retain(|f| !wrong.get(&piece).is_some_and(|w| w.contains(f)));
            if !files.is_empty() {
                borders.lacking.insert(piece, files);
            }
        }
        self.save_borders(bitv_factory, borders).await;
        for piece in lost.pieces {
            have.as_slice_mut().set(piece as usize, false);
        }
        if let Err(e) = have.flush(false) {
            warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, "error flushing bitfield: {e:#}");
        }
        Some(have)
    }

    /// The usual way for a saved bitfield that is not taken as it is: a sample of its pieces, or
    /// none of it when it was made by hand (issue #29) or does not fit the files on disk
    /// (`misfit`: a sample could miss the pieces of a file cut short), then the full check.
    async fn not_trusted(
        &self,
        bitv_factory: &dyn BitVFactory,
        have_pieces: Option<Box<dyn BitV>>,
        misfit: bool,
        left_out: &LeftOut<'_>,
    ) -> anyhow::Result<Option<Box<dyn BitV>>> {
        if have_pieces.is_some() && (misfit || self.unchecked.load(Ordering::Acquire)) {
            warn!(
                id = ?self.shared.id,
                info_hash = ?self.shared.info_hash,
                "the saved bitfield was marked complete by hand or does not fit the files: checking every piece"
            );
            if let Err(e) = bitv_factory.clear(self.shared.id.into()).await {
                warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, "error clearing bitfield: {e:#}");
            }
            return Ok(None);
        }
        self.validate_fastresume(bitv_factory, have_pieces, left_out).await
    }

    pub fn get_checked_bytes(&self) -> u64 {
        self.progress.bytes()
    }

    /// BoltTorrent (issue #9): where the check is and the file it reads.
    pub fn check_stats(&self) -> CheckStats {
        self.progress.stats(&self.metadata.file_infos)
    }

    /// BoltTorrent (issue #181): how far the check is, while it reads.
    pub(crate) fn disk_work(&self) -> Option<DiskWork> {
        self.progress.disk_work(&self.metadata.file_infos, self.metadata.lengths().total_length())
    }

    /// BoltTorrent (issue #9): what the check found of each file so far.
    pub fn check_files(&self) -> CheckFiles {
        self.progress.files(&self.metadata.file_infos)
    }

    pub(crate) fn request_pause(&self) {
        self.pause_requested.store(true, Ordering::Relaxed);
    }

    pub(crate) fn clear_pause_request(&self) {
        self.pause_requested.store(false, Ordering::Relaxed);
    }

    pub(crate) fn is_pause_requested(&self) -> bool {
        self.pause_requested.load(Ordering::Relaxed)
    }

    pub(crate) fn try_start_check(&self) -> bool {
        self.check_running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    pub(crate) fn finish_check(&self) {
        self.check_running.store(false, Ordering::Release);
    }

    /// BoltTorrent (issue #17): a check was started and has not ended (it may still wait for a
    /// check slot of the session).
    pub(crate) fn check_started(&self) -> bool {
        self.check_running.load(Ordering::Acquire)
    }

    async fn validate_fastresume(
        &self,
        bitv_factory: &dyn BitVFactory,
        have_pieces: Option<Box<dyn BitV>>,
        left_out: &LeftOut<'_>,
    ) -> anyhow::Result<Option<Box<dyn BitV>>> {
        let Some(mut hp) = have_pieces else { return Ok(None) };
        let actual = hp.as_bytes().len();
        let expected = self.metadata.lengths().piece_bitfield_bytes();
        if actual != expected {
            warn!(
                actual,
                expected,
                "the bitfield loaded isn't of correct length, ignoring it, will do full check"
            );
            return Ok(None);
        }

        let lengths = self.metadata.lengths();
        let file_infos = &self.metadata.file_infos;
        self.progress.claim(lengths, file_infos, hp.as_slice());
        self.progress.set_phase(CheckPhase::Sample);
        // Issue #54: a file left out is there in part and may be anything by now. A piece it lies
        // in that is not whole says nothing of the pieces that lie in chosen files alone.
        let borders = left_out.claimed_borders(hp.as_slice());
        let mut bad_borders = Vec::new();
        let is_broken = self
            .shared
            .spawner
            .block_in_place_with_semaphore(|| {
                let fo = crate::file_ops::FileOps::new(&self.metadata, &self.files);

                let mut errors = on_disk::ReadErrors::default();
                let to_validate = pieces_to_sample(hp.as_slice(), &self.metadata.file_infos);
                let to_validate_count = to_validate.count_ones();
                let count = u32::try_from(to_validate_count).unwrap_or(u32::MAX);
                for (id, piece_id) in to_validate
                    .iter_ones()
                    .filter_map(|id| {
                        self.metadata
                            .lengths()
                            .validate_piece_index(id.try_into().ok()?)
                    })
                    .enumerate()
                {
                    // The pieces go in their order: the place of this one names its file.
                    let done = u32::try_from(id).unwrap_or(u32::MAX);
                    self.progress
                        .sample_at(done, count, lengths.piece_offset(piece_id));
                    // A piece that reads but does not match its hash is broken too, not only
                    // one that cannot be read (`check_piece` gives Ok(false) for it).
                    let read = fo.check_piece(piece_id);
                    if read.is_err() {
                        // Issue #190: with the drive away the bitfield is as right as it was, and stays.
                        errors.ensure_drive_of(&*self.files, file_infos, lengths, piece_id)?;
                    }
                    if !matches!(read, Ok(true)) {
                        if !borders[piece_id.get_usize()] {
                            return Ok(true);
                        }
                        bad_borders.push(piece_id);
                    }

                    // The sample's own share of its pieces, as bytes: it reads only these.
                    #[allow(clippy::cast_possible_truncation)]
                    let progress = (self.metadata.lengths().total_length() as f64
                        / to_validate_count as f64
                        * (id + 1) as f64) as u64;
                    let progress = progress.min(self.metadata.lengths().total_length());
                    self.progress.set_bytes(progress);
                    self.progress.sample_at(done + 1, count, lengths.piece_offset(piece_id));
                }
                if bad_borders.is_empty() {
                    return Ok(false);
                }
                Ok::<_, anyhow::Error>(self.bad_borders(&fo, hp.as_slice(), &borders, &mut bad_borders))
            })
            .await?;

        if is_broken {
            warn!(
                id = ?self.shared.id,
                info_hash = ?self.shared.info_hash,
                "data corrupted, ignoring fastresume data"
            );
            if let Err(e) = bitv_factory.clear(self.shared.id.into()).await {
                warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, "error clearing bitfield: {e:#}");
            }
            // The full check that follows reads every piece from the first.
            self.progress.restart();
            return Ok(None);
        }
        if !bad_borders.is_empty() {
            info!(
                id = ?self.shared.id,
                info_hash = ?self.shared.info_hash,
                pieces = bad_borders.len(),
                "pieces with parts of files left out are damaged: only those are missing"
            );
            // Issue #72: a hash that does not match says that no other can be relied on.
            bitv_factory.forget_hashed(self.shared.info_hash);
            for piece in bad_borders {
                hp.as_slice_mut().set(piece.get_usize(), false);
            }
            if let Err(e) = hp.flush(false) {
                warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, "error flushing bitfield: {e:#}");
            }
        }

        Ok(Some(hp))
    }

    /// Issue #54: a sample found the pieces `bad`, all of `borders` (the claimed ones that files
    /// left out lie in), not whole. The files beside them are the ones they were when another
    /// piece of theirs is whole: true when one is not. Then every other piece of `borders` is read,
    /// and `bad` has all that are not whole.
    fn bad_borders(
        &self,
        ops: &FileOps<'_>,
        have: &BitSlice<u8, Msb0>,
        borders: &BF,
        bad: &mut Vec<ValidPieceIndex>,
    ) -> bool {
        let lengths = self.metadata.lengths();
        let whole = |id: usize| {
            let piece = id.try_into().ok().and_then(|id| lengths.validate_piece_index(id));
            piece.is_some_and(|p| matches!(ops.check_piece(p), Ok(true)))
        };
        let beside = files_of_pieces(&self.metadata.file_infos, bad.iter().map(|p| p.get()));
        for index in beside {
            let mut own = self.metadata.file_infos[index].piece_range_usize();
            if let Some(piece) = own.find(|p| have[*p] && !borders[*p])
                && !whole(piece)
            {
                return true;
            }
        }
        let known: Vec<usize> = bad.iter().map(|p| p.get_usize()).collect();
        for id in borders.iter_ones().filter(|id| !known.contains(id) && !whole(*id)) {
            bad.extend(id.try_into().ok().and_then(|id| lengths.validate_piece_index(id)));
        }
        false
    }

    /// `stands`: whether the torrent is paused, asked when every piece is known. Its files are left as they are
    /// then (issue #115): a check is a question. `chosen_now`: a file may be unchosen while its room is taken
    /// (issue #176). `slot`: among the checks of the session, if it has one.
    pub(crate) async fn check(
        &self,
        stands: impl Fn() -> bool,
        chosen_now: impl Fn(usize) -> bool,
        slot: Option<SemaphorePermit<'_>>,
    ) -> anyhow::Result<TorrentStatePaused> {
        // A check paused and started again is this same state: it reads every piece again, so
        // it counts from nothing, not on from where it stopped (it went past 100 %).
        self.progress.restart();
        let _ends = CheckEnds(&self.progress);
        let id: TorrentIdOrHash = self.shared.info_hash.into();
        let session = self.shared.session.upgrade().context("session is dead")?;
        let bitv_factory = session.bitv_factory.clone();
        let have_pieces = bitv_factory
            .load(id)
            .await
            .context("error loading have_pieces");
        let have_pieces = if self.previously_errored {
            have_pieces.unwrap_or_default()
        } else {
            have_pieces?
        };

        let only_seeds = session.seed_only || self.shared.options.seed_only;
        // Issue #190. Before anything of the map is changed and saved. One with every piece lacks none.
        let is_full = |hp: &dyn BitV| hp.as_slice().count_ones() >= self.metadata.lengths().total_pieces() as usize;
        let behind = if only_seeds || have_pieces.as_deref().is_some_and(is_full) {
            None
        } else {
            bitv_factory.load_behind(self.shared.info_hash)
        };
        let mut have_pieces = have_pieces;
        if let Some(have) = have_pieces.as_mut().filter(|_| behind.is_some()) {
            have.stay_behind();
        }

        // Started without a check slot (`trusts_fastresume`): a check that has to read after all
        // waits for a slot here.
        let without_slot = self.trusts_fastresume();
        // Trusted once, expected empty once: a later check of this torrent (a recheck) reads
        // the files again.
        let trusted = self.trusted.swap(false, Ordering::AcqRel) && !self.previously_errored;
        let verify_on_upload =
            self.verify_on_upload.swap(false, Ordering::AcqRel) && !self.previously_errored;
        self.nothing_expected.store(false, Ordering::Release);
        let look = if only_seeds {
            Look::NotWanted
        } else {
            *self.look.lock()
        };
        let only_files = self.only_files();
        let lengths = self.metadata.lengths();
        let expected = lengths.piece_bitfield_bytes();

        // Issue #32: what is on no disk now is missing without a read, whatever a saved
        // bitfield or the caller's look said of it. Asked again here, just before the pieces
        // are counted and the files made: a file that turned up since is read.
        let (missing, looked) = self.missing_on_disk();
        let on_disk::Looked { lengths: on_disk, stamps, all_asked } = looked;
        // As a read of them would have found (again after a sample that failed starts over).
        let mark_short = || {
            for file in on_disk::short_files(&self.metadata.file_infos, &on_disk) {
                self.progress.mark_unreadable(file);
            }
        };
        mark_short();
        let is_chosen = |idx: &usize| only_files.as_ref().is_none_or(|v| v.contains(idx));
        // Issue #115: a longer file may be somebody else's. That is known when all of it was read: nothing is
        // downloaded into it before.
        let infos = &self.metadata.file_infos;
        let is_longer = |i: usize| infos[i].len > 0 && !infos[i].attrs.padding && on_disk[i] > Some(infos[i].len);
        let asks_first = self.shared.asks_first() && !only_seeds;
        let doubts = asks_first && (0..infos.len()).any(|i| is_chosen(&i) && is_longer(i));
        // Issue #54: what is known of the pieces that chosen files share with files left out.
        let left_out = LeftOut {
            lengths,
            files: &self.metadata.file_infos,
            chosen: only_files.as_deref(),
            on_disk: &on_disk,
        };
        let mut borders = bitv_factory.load_borders(id).await.unwrap_or_else(|e| {
            warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, "error loading border pieces: {e:#}");
            SavedBorders::default()
        });
        let saved_borders = borders.clone();
        let have_pieces = if self.previously_errored {
            drop(have_pieces);
            self.drop_map(&*bitv_factory, &mut borders).await;
            None
        } else {
            have_pieces
        };
        let have_pieces = match have_pieces {
            Some(hp)
                if hp.as_bytes().len() == expected
                    && (on_disk::claims_missing(hp.as_slice(), &missing) || left_out.has_longer()) =>
            {
                let fits =
                    self.without_lost_borders(&*bitv_factory, hp, &left_out, &mut borders).await;
                if fits.is_none() {
                    // Saved for files that are not there now: it says nothing true of the others.
                    info!(
                        id = ?self.shared.id,
                        "the saved bitfield has pieces of files that are not on the disk, ignoring it"
                    );
                    self.drop_map(&*bitv_factory, &mut borders).await;
                }
                fits
            }
            have_pieces => have_pieces,
        };

        let selected_pieces = compute_selected_pieces(
            self.metadata.lengths(),
            |idx| {
                only_files
                    .as_ref()
                    .map(|o| o.contains(&idx))
                    .unwrap_or(true)
            },
            &self.metadata.file_infos,
        );

        // Issue #54: those that are missing and that no chosen file lacks anything of are no reason
        // to start before the check, nor are those that may be here (issue #62).
        let wanted_first = {
            let none = no_pieces(lengths);
            let have = have_pieces.as_ref().map_or(none.as_bitslice(), |hp| hp.as_slice());
            let mut wanted = selected_pieces.clone();
            if have.len() == wanted.len() {
                for (piece, files) in left_out.still_vouched(&borders.lacking, have) {
                    if left_out.covers_chosen(piece, &files) {
                        wanted.set(piece as usize, false);
                    }
                }
                for piece in left_out.maybe_here(have).difference(&borders.read) {
                    wanted.set(*piece as usize, false);
                }
            }
            wanted
        };
        let mut read_all = false;
        // Issue #72: the files as they are before all of them are read.
        let mut before = Vec::new();
        // It starts without a map: no piece of it is known to have been here or not.
        let mut no_map = false;
        // Issue #62: it was started as a check that reads little or nothing.
        let mut was_short = without_slot;
        // Issue #32: the pieces that wait for their check while the others are downloaded.
        let mut unread = None;
        // Issue #21: the pieces this run takes on trust, hashed before their first upload.
        let mut unverified = None;
        let mut late_slot = None;
        let mut have_pieces = if on_disk::all_missing(lengths, &missing) {
            info!(
                id = ?self.shared.id,
                "none of the files are on the disk: every piece is missing, nothing to read"
            );
            self.progress.set_bytes(lengths.total_length());
            let none = BF::from_boxed_slice(vec![0u8; expected].into_boxed_slice());
            bitv_factory
                .store_initial_check(id, none)
                .await
                .context("error storing initial check bitfield")?
        } else {
            let have_pieces = match have_pieces {
                // A bitfield made by hand is never taken plainly, only with its pieces hashed.
                Some(hp)
                    if trusted
                        && !self.unchecked.load(Ordering::Acquire)
                        && hp.as_bytes().len() == expected =>
                {
                    self.progress.set_bytes(lengths.total_length());
                    Ok(hp)
                }
                // Only one whose files fit: a bitfield with pieces of absent files is gone
                // already (issue #32).
                Some(hp) if verify_on_upload => match self
                    .trustworthy(&*hp, only_files.as_deref(), all_asked.then_some(&on_disk[..]))
                    .await
                {
                    Ok(()) => {
                        info!(
                            id = ?self.shared.id,
                            info_hash = ?self.shared.info_hash,
                            "saved bitfield taken on trust; each piece is hashed before its first upload"
                        );
                        unverified = Some(hp.as_slice().to_bitvec().into_boxed_bitslice());
                        self.progress.set_bytes(lengths.total_length());
                        Ok(hp)
                    }
                    Err(why) => {
                        info!(
                            id = ?self.shared.id,
                            info_hash = ?self.shared.info_hash,
                            "saved bitfield not taken on trust ({why:#}), checking every piece"
                        );
                        Err((Some(hp), true))
                    }
                },
                have_pieces => Err((have_pieces, false)),
            };
            let have_pieces = match have_pieces {
                Ok(hp) => Some(hp),
                Err((mut have_pieces, misfit)) => 'read: {
                    // A disk that did not say what is on it: nothing is known to be missing.
                    let missing_now = all_asked.then_some(&missing);
                    if look == Look::Only {
                        let doubtful = misfit || self.unchecked.load(Ordering::Acquire);
                        let known = if doubts {
                            *self.look.lock() = Look::NothingKnown;
                            None
                        } else {
                            self.known_first(
                                &*bitv_factory,
                                &mut have_pieces,
                                doubtful,
                                missing_now,
                                &wanted_first,
                            )
                            .await?
                        };
                        if let Some(known) = known {
                            unread = Some(known.unread);
                            break 'read Some(known.have);
                        }
                        // One that does not fit the files is not to be taken for a sound one at
                        // the next check: this one goes on.
                        if !misfit {
                            return Err(NothingKnown.into());
                        }
                    }
                    if without_slot {
                        late_slot = Some(
                            session
                                .concurrent_initialize_semaphore
                                .clone()
                                .acquire_owned()
                                .await
                                .context("bug: concurrent init semaphore was closed")?,
                        );
                    }
                    let had = have_pieces.is_some();
                    let have_pieces =
                        self.not_trusted(&*bitv_factory, have_pieces, misfit, &left_out).await?;
                    if had && have_pieces.is_none() {
                        self.drop_map(&*bitv_factory, &mut borders).await;
                        was_short = true;
                    }
                    if have_pieces.is_none() && look == Look::BeforeFull && !doubts {
                        // Every piece would be read now, for hours maybe.
                        let known = self
                            .known_first(
                                &*bitv_factory,
                                &mut None,
                                true,
                                missing_now,
                                &wanted_first,
                            )
                            .await?;
                        if let Some(known) = known {
                            unread = Some(known.unread);
                            no_map = true;
                            break 'read Some(known.have);
                        }
                    }
                    have_pieces
                }
            };
            match have_pieces {
                Some(h) => h,
                None => {
                    if was_short
                        && self.full_check_waits.load(Ordering::Acquire)
                        && !self.needs_full.swap(true, Ordering::AcqRel)
                    {
                        info!(
                            id = ?self.shared.id,
                            info_hash = ?self.shared.info_hash,
                            "every piece is to be read: the check waits for its turn"
                        );
                        if borders != saved_borders {
                            self.save_borders(&*bitv_factory, &borders).await;
                        }
                        return Err(FullCheckWaits.into());
                    }
                    info!("Doing initial checksum validation, this might take a while...");
                    self.progress.set_phase(CheckPhase::Full);
                    read_all = true;
                    before = Mark::before_all_read(&*self.files, &stamps);
                    mark_short();
                    let have_pieces = self
                        .shared
                        .spawner
                        .block_in_place_with_semaphore(|| {
                            FileOps::new(&self.metadata, &self.files)
                            .initial_check(
                                &self.progress,
                                &self.pause_requested,
                                Some(&missing),
                            )
                        })
                        .await?;
                    bitv_factory
                        .store_initial_check(id, have_pieces)
                        .await
                        .context("error storing initial check bitfield")?
                }
            }
        };

        if let Some(flusher) = self.files.data_flusher() {
            have_pieces.flush_data_first(flusher);
        }

        // Every file was read: what was claimed of them before counts for nothing. Else it stands, and
        // the sums may know of more (the files were found in another folder, say).
        let mut vouched = if read_all {
            Vouched::new()
        } else {
            left_out.still_vouched(&borders.lacking, have_pieces.as_slice())
        };
        let mut unproven = left_out.still_vouched(&borders.unproven, have_pieces.as_slice());
        let mut said_unproven = 0;
        if unread.is_none() {
            let mut lacking = left_out.lacking(have_pieces.as_slice());
            lacking.retain(|piece, _| !vouched.contains_key(piece));
            let (sure, wrong) = self.by_sums(&borders.sums, &lacking).await;
            vouched.extend(left_out.still_vouched(&sure, have_pieces.as_slice()));
            if std::mem::take(&mut borders.by_hand) {
                // What is known better than by somebody's word.
                let (_, wrong) = self.by_sums(&borders.sums, &vouched).await;
                vouched.retain(|piece, _| !wrong.contains_key(piece));
            }
            if read_all {
                let now = left_out.unproven(have_pieces.as_slice(), &sure, &wrong);
                said_unproven = u32::try_from(now.len()).unwrap_or(u32::MAX);
                unproven.extend(now);
            }
        } else if no_map {
            let now = left_out.unproven(have_pieces.as_slice(), &vouched, &Vouched::new());
            unproven.extend(now);
        }
        unproven.retain(|piece, _| !vouched.contains_key(piece));
        borders.lacking.clone_from(&vouched);
        borders.unproven.clone_from(&unproven);
        // Issue #190: the last run ended before it saved all it had got. What was written and is not in the
        // map is read before anybody is asked for it; the pieces nobody wrote to go on at once.
        let is_whole = {
            let here = |p: usize| have_pieces.as_slice()[p] || unread.as_ref().is_some_and(|u: &Unread| u.has(p));
            selected_pieces.iter_ones().all(here)
        };
        if let Some(got) = behind.as_deref().filter(|_| !read_all && !is_whole) {
            let mut lacked = no_pieces(lengths);
            for piece in 0..lengths.total_pieces() as usize {
                let is_known = have_pieces.as_slice()[piece] || missing[piece];
                lacked.set(piece, !is_known && !unread.as_ref().is_some_and(|u| u.has(piece)));
            }
            let written = || on_disk::written_pieces(lacked.clone(), lengths, infos, &*self.files);
            let mut written = self.shared.spawner.block_in_place_with_semaphore(written).await;
            if got.len() == expected {
                written |= BF::from_boxed_slice(got.into()) & lacked;
            }
            info!(
                id = ?self.shared.id,
                info_hash = ?self.shared.info_hash,
                to_read = written.count_ones(),
                "the saved bitfield is older than the files: what was written since is read first"
            );
            if written.any() {
                let none = || no_pieces(lengths);
                let unread =
                    unread.get_or_insert_with(|| Unread { claimed: none(), unknown: none(), absent: missing.clone() });
                unread.unknown |= written.as_bitslice();
            }
        }
        // Issue #62: a piece the map does not have may be on the disk all the same. It is read before
        // anybody is asked for it, once (`live/border_reads.rs`).
        let mut maybe_here = left_out.maybe_here(have_pieces.as_slice());
        if read_all {
            borders.read = std::mem::take(&mut maybe_here);
        } else {
            borders.read.retain(|p| maybe_here.contains(p));
            maybe_here.retain(|p| {
                !borders.read.contains(p) && !unread.as_ref().is_some_and(|u| u.has(*p as usize))
            });
        }
        if borders != saved_borders {
            self.save_borders(&*bitv_factory, &borders).await;
        }

        if let Some(unread) = &unread {
            have_pieces.set_unread(Some(unread));
        }
        if behind.is_some() {
            // From here on the saved pieces say all there is to say.
            have_pieces.catch_up();
        }
        let mut chunk_tracker = ChunkTracker::new(
            have_pieces.into_dyn(),
            selected_pieces,
            *self.metadata.lengths(),
            &self.metadata.file_infos,
        )
        .context("error creating chunk tracker")?;
        if let Some(unread) = unread {
            chunk_tracker.hold_unread(unread);
        }
        if !self.shared.options.no_place_for.is_empty() {
            let mut barred = no_pieces(lengths);
            for index in &self.shared.options.no_place_for {
                if let Some(file) = self.metadata.file_infos.get(*index) {
                    barred[file.piece_range_usize()].fill(true);
                }
            }
            chunk_tracker.bar(barred);
        }
        chunk_tracker.set_borders(vouched, &self.metadata.file_infos, |i| left_out.is_chosen(i));
        chunk_tracker.set_unproven(unproven);
        chunk_tracker.read_borders_first(maybe_here, borders.read);
        chunk_tracker.set_part_sums(borders.sums);
        // Worth a word only when nothing else is missing: an unfinished download lacks such pieces
        // like any other.
        let is_all = chunk_tracker.pieces_needed() == said_unproven;
        self.shared.unproven.store(if is_all { said_unproven } else { 0 }, Ordering::Release);
        let waits = chunk_tracker.unread().is_some();

        let hns = chunk_tracker.get_hns();

        info!(
            torrent=?self.shared.id,
            border_pieces = chunk_tracker.border_pieces(),
            unproven = said_unproven,
            "Initial check results: have {}, needed {}, total selected {}",
            SizeText(hns.have_bytes),
            SizeText(hns.needed_bytes),
            SizeText(hns.selected_bytes)
        );

        // Air reads its files as before: it takes nothing on trust.
        let save_hashed = !only_seeds && {
            let have = chunk_tracker.get_have_pieces().as_slice();
            self.note_hashed(&bitv_factory, have, read_all.then_some(&before)).await
        };

        // Issue #115: somebody else's files. The torrent stands until the user has said what to do.
        let others: Vec<usize> = (0..infos.len())
            .filter(|i| asks_first && is_chosen(i) && is_longer(*i) && chunk_tracker.has_nothing_of(*i, infos))
            .collect();
        *self.shared.other_files.lock() = None;
        let asks = !others.is_empty();
        if asks {
            let there = (0..infos.len()).filter(|i| is_chosen(i) && on_disk[*i].is_some());
            self.shared.note_other_files(others, there.collect());
        }

        // Ensure file lengths are correct. While pieces wait for their check only the files with
        // something known to be missing get their length: the others stay as they are until then.
        // Those of one that was complete and lacks something may not be its own (`stop_if_incomplete`),
        // and one that stands was only asked about (issue #115). They get it when it goes on; one with pieces still to
        // be read, when those are.
        let lacks = self.shared.options.stop_if_incomplete && hns.progress() < hns.total();
        let may_size = !lacks && !asks && !stands();
        let keeps_tail = |i: usize| chunk_tracker.keeps_tail(i, infos);
        *self.shared.left_unsized.lock() = if may_size || (lacks && waits) {
            Vec::new()
        } else {
            let lacking = infos.iter().enumerate();
            let lacking = lacking.filter(|(_, f)| (f.len == 0 && !waits) || !chunk_tracker.may_be_whole(f));
            let lacking = lacking.filter(|(i, f)| !(on_disk[*i] > Some(f.len) && keeps_tail(*i)));
            lacking.map(|(i, _)| i).filter(is_chosen).collect()
        };
        let whole = |i: usize| chunk_tracker.may_be_whole(&infos[i]);
        let chosen = (0..infos.len())
            .filter(|_| may_size)
            .filter(is_chosen)
            .filter(|idx| !waits || !whole(*idx));
        if self.files.reserves() {
            let chosen: Vec<usize> = chosen.collect();
            let keeps_tail: Vec<bool> = (0..infos.len()).map(keeps_tail).collect();
            // The check is over: what each file has, for as long as it takes, and the others have its place.
            self.progress.claim(lengths, infos, chunk_tracker.get_have_pieces().as_slice());
            self.progress.set_phase(CheckPhase::Waiting);
            drop((slot, late_slot));
            // Whoever removes it meanwhile gives the room back by these (`unchoose`).
            self.shared.leave_unsized(&chosen);
            let left = reserving::size_in_portions(
                &self.shared,
                &self.metadata,
                &*self.files,
                &chosen,
                Some(&on_disk),
                |i| keeps_tail[i],
                // Issue #176: a pause (a removal is one too) or the end of the session does not wait for all of it.
                || !self.is_pause_requested() && !session.cancellation_token().is_cancelled(),
                chosen_now,
            )
            .await;
            // One unchosen may be chosen again by the time the torrent goes on. In one go: a removal looks at
            // any moment.
            let mut waiting = self.shared.left_unsized.lock();
            waiting.retain(|i| !chosen.contains(i));
            waiting.extend(left);
        } else {
            self.shared
                .spawner
                .block_in_place_with_semaphore(|| {
                    size_chosen_files(&self.shared, &self.metadata, &*self.files, chosen, Some(&on_disk), keeps_tail);
                })
                .await;
        }
        if save_hashed {
            self.shared.save_hashed(&bitv_factory).await;
        }

        // Whatever an earlier run of this torrent took on trust is over now.
        self.shared
            .upload_gate
            .arm(unverified, self.files.files_changed());
        let paused = TorrentStatePaused {
            shared: self.shared.clone(),
            metadata: self.metadata.clone(),
            files: self.files.take()?,
            chunk_tracker,
            streams: Arc::new(Default::default()),
        };
        Ok(paused)
    }
}
