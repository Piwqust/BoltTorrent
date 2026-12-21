use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::Context;

use rand::{RngExt, seq::IteratorRandom};
use size_format::SizeFormatterBinary as SF;
use tracing::{info, warn};

use crate::{
    api::TorrentIdOrHash,
    bitv::BitV,
    bitv_factory::BitVFactory,
    chunk_tracker::{ChunkTracker, compute_selected_pieces},
    file_ops::FileOps,
    type_aliases::{BF, FileStorage},
};

const MAX_FASTRESUME_CHECKS: usize = 64;

use super::{
    ManagedTorrentShared, TorrentMetadata,
    check_progress::CheckProgress,
    paused::{TorrentStatePaused, size_chosen_files},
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
    pub(crate) only_files: Option<Vec<usize>>,
    /// BoltTorrent (issue #9): how far the check is, in all and file by file.
    pub(crate) progress: CheckProgress,
    pause_requested: AtomicBool,
    check_running: AtomicBool,
    previously_errored: bool,
    /// `AddTorrentOptions::trust_fastresume`, until the first check takes it.
    trusted: AtomicBool,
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
            only_files,
            files,
            pause_requested: AtomicBool::new(false),
            check_running: AtomicBool::new(false),
            previously_errored,
            trusted: AtomicBool::new(false),
        }
    }

    pub(crate) fn trust_fastresume(&self) {
        self.trusted.store(true, Ordering::Release);
    }

    /// Whether the next check takes the saved bitfield as it is (it then needs no check slot).
    pub(crate) fn trusts_fastresume(&self) -> bool {
        self.trusted.load(Ordering::Acquire)
    }

    pub fn get_checked_bytes(&self) -> u64 {
        self.progress.bytes()
    }

    /// BoltTorrent (issue #9): where the check is and the file it reads.
    pub fn check_stats(&self) -> CheckStats {
        self.progress.stats(&self.metadata.file_infos)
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
    ) -> Option<Box<dyn BitV>> {
        let hp = have_pieces?;
        let actual = hp.as_bytes().len();
        let expected = self.metadata.lengths().piece_bitfield_bytes();
        if actual != expected {
            warn!(
                actual,
                expected,
                "the bitfield loaded isn't of correct length, ignoring it, will do full check"
            );
            return None;
        }

        let lengths = self.metadata.lengths();
        let file_infos = &self.metadata.file_infos;
        self.progress.claim(lengths, file_infos, hp.as_slice());
        self.progress.set_phase(CheckPhase::Sample);
        let is_broken = self
            .shared
            .spawner
            .block_in_place_with_semaphore(|| {
                let fo = crate::file_ops::FileOps::new(
                    &self.metadata.info,
                    &self.files,
                    &self.metadata.file_infos,
                );

                let mut to_validate = BF::from_boxed_slice(
                    vec![0u8; self.metadata.lengths().piece_bitfield_bytes()].into_boxed_slice(),
                );
                let mut queue = hp.as_slice().to_owned();

                // Validate at least one piece from each file, if we claim we have it.
                for fi in self.metadata.file_infos.iter() {
                    let prange = fi.piece_range_usize();
                    let offset = prange.start;
                    for piece_id in hp
                        .as_slice()
                        .get(fi.piece_range_usize())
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
                    if !matches!(fo.check_piece(piece_id), Ok(true)) {
                        return true;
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

                false
            })
            .await;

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
            return None;
        }

        Some(hp)
    }

    pub async fn check(&self) -> anyhow::Result<TorrentStatePaused> {
        // A check paused and started again is this same state: it reads every piece again, so
        // it counts from nothing, not on from where it stopped (it went past 100 %).
        self.progress.restart();
        let _ends = CheckEnds(&self.progress);
        let id: TorrentIdOrHash = self.shared.info_hash.into();
        let session = self.shared.session.upgrade().context("session is dead")?;
        let bitv_factory = session.bitv_factory.clone();
        let have_pieces = if self.previously_errored {
            if let Err(e) = bitv_factory.clear(id).await {
                warn!(id=?self.shared.id, info_hash = ?self.shared.info_hash, error=?e, "error clearing bitfield");
            }
            None
        } else {
            bitv_factory
                .load(id)
                .await
                .context("error loading have_pieces")?
        };

        // Trusted once: a later check of this torrent (a recheck) reads the files again.
        let trusted = self.trusted.swap(false, Ordering::AcqRel) && !self.previously_errored;
        let expected = self.metadata.lengths().piece_bitfield_bytes();
        // Started without a check slot (`trusts_fastresume`): a bitfield that cannot be taken
        // as it is goes through the ordinary check, so it waits for a slot here.
        let mut _slot = None;
        let have_pieces = match have_pieces {
            Some(hp) if trusted && hp.as_bytes().len() == expected => {
                self.progress
                    .set_bytes(self.metadata.lengths().total_length());
                Some(hp)
            }
            have_pieces => {
                if trusted {
                    _slot = Some(
                        session
                            .concurrent_initialize_semaphore
                            .clone()
                            .acquire_owned()
                            .await
                            .context("bug: concurrent init semaphore was closed")?,
                    );
                }
                self.validate_fastresume(&*bitv_factory, have_pieces).await
            }
        };

        let mut have_pieces = match have_pieces {
            Some(h) => h,
            None => {
                info!("Doing initial checksum validation, this might take a while...");
                self.progress.set_phase(CheckPhase::Full);
                let have_pieces = self
                    .shared
                    .spawner
                    .block_in_place_with_semaphore(|| {
                        FileOps::new(&self.metadata.info, &self.files, &self.metadata.file_infos)
                            .initial_check(&self.progress, &self.pause_requested)
                    })
                    .await?;
                bitv_factory
                    .store_initial_check(id, have_pieces)
                    .await
                    .context("error storing initial check bitfield")?
            }
        };

        if let Some(flusher) = self.files.data_flusher() {
            have_pieces.flush_data_first(flusher);
        }

        let selected_pieces = compute_selected_pieces(
            self.metadata.lengths(),
            |idx| {
                self.only_files
                    .as_ref()
                    .map(|o| o.contains(&idx))
                    .unwrap_or(true)
            },
            &self.metadata.file_infos,
        );

        let chunk_tracker = ChunkTracker::new(
            have_pieces.into_dyn(),
            selected_pieces,
            *self.metadata.lengths(),
            &self.metadata.file_infos,
        )
        .context("error creating chunk tracker")?;

        let hns = chunk_tracker.get_hns();

        info!(
            torrent=?self.shared.id,
            "Initial check results: have {}, needed {}, total selected {}",
            SF::new(hns.have_bytes),
            SF::new(hns.needed_bytes),
            SF::new(hns.selected_bytes)
        );

        // Ensure file lengths are correct.
        self.shared
            .spawner
            .block_in_place_with_semaphore(|| {
                let chosen = (0..self.metadata.file_infos.len())
                    .filter(|idx| self.only_files.as_ref().is_none_or(|v| v.contains(idx)));
                size_chosen_files(&self.shared, &self.metadata, &*self.files, chosen);
            })
            .await;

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
