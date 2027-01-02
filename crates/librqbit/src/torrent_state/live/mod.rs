// The main logic of rqbit is here - connecting to peers, reading and writing messages
// to them, tracking peer state etc.
//
// ## Architecture
// There are many tasks cooperating to download the torrent. Tasks communicate both with message passing
// and shared memory.
//
// ### Shared locked state
// Shared state is access by almost all actors through RwLocks.
//
// There's one source of truth (TorrentStateLocked) for which chunks we have, need, and what peers are we waiting them from.
//
// Peer states that are important to the outsiders (tasks other than manage_peer) are in a sharded hash-map (DashMap)
//
// ### Tasks (actors)
// Peer adder task:
// - spawns new peers as they become known. It pulls them from a queue. The queue is filled in by DHT and torrent trackers.
//   Also gets updated when peers are reconnecting after errors.
//
// Each peer has one main task "manage_peer". It's composed of 2 futures running as one task through tokio::select:
// - "manage_peer" - this talks to the peer over network and calls callbacks on PeerHandler. The callbacks are not async,
//   and are supposed to finish quickly (apart from writing to disk, which is accounted for as "spawn_blocking").
// - "peer_chunk_requester" - this continuously sends requests for chunks to the peer.
//   it may steal chunks/pieces from other peers.
//
// ## Peer lifecycle
// State transitions:
// - queued (initial state) -> connected
// - connected -> live
// - ANY STATE -> dead (on error)
// - ANY STATE -> not_needed (when we don't need to talk to the peer anymore)
//
// When the peer dies, it's rescheduled with exponential backoff.
//
// > NOTE: deadlock notice:
// > peers and stateLocked are behind 2 different locks.
// > if you lock them in different order, this may deadlock.
// >
// > so don't lock them both at the same time at all, or at the worst lock them in the
// > same order (peers one first, then the global one).

mod bad_senders;
mod border_reads;
#[cfg(test)]
mod border_tests;
mod border_writes;
mod call_back;
pub mod peer;
pub mod peers;
pub mod stats;
mod file_check;
mod hash_first;
mod rest_check;
mod retries;
pub(crate) mod speed;
mod superseed;
pub mod takers;
pub(crate) mod unwritable;
mod v2_hashes;
mod webseed;
mod i2p_pex;
pub(crate) mod pex;
pub(crate) mod choke;
mod upload_queue;
#[cfg(test)]
mod upload_integrity;
mod cached_reads;
#[cfg(test)]
mod read_cache_tests;

use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet, VecDeque},
    net::{IpAddr, SocketAddr},
    num::NonZeroU32,
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, bail, ensure};
use buffers::{ByteBuf, ByteBufOwned};
use clone_to_owned::CloneToOwned;
use librqbit_core::{
    constants::CHUNK_SIZE,
    hash_id::Id20,
    lengths::{ChunkInfo, Lengths, ValidPieceIndex},
    spawn_utils::{spawn_holding, spawn_with_cancel},
    speed_estimator::SpeedEstimator,
};
use parking_lot::{Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};
use peer_binary_protocol::{
    Handshake, Message, Piece, Request,
    extended::{
        ExtendedMessage,
        handshake::ExtendedHandshake,
        ut_metadata::{UtMetadata, UtMetadataData},
        ut_pex::UtPex,
    },
};
use tokio::{
    sync::{Notify, OwnedSemaphorePermit, Semaphore},
    time::timeout,
};
use tokio_util::sync::CancellationToken;
use tracing::{Instrument, debug, debug_span, error, info, trace, warn};

use crate::{
    Error,
    chunk_tracker::{ChunkMarkingResult, ChunkTracker, HaveNeededSelected},
    file_ops::FileOps,
    journal::{JournalEvent, JournalWire, PeerEnd},
    limits::{Limits, LimitsConfig, Owed, Portions},
    on_demand::OnDemand,
    peer_cap::PeerPlace,
    peer_connection::{
        PeerConnection, PeerConnectionHandler, PeerConnectionOptions, WriterRequest,
    },
    piece_tracker::{
        AcquireRequest, AcquireResult, BlockNeed, PieceTracker, file_priority_order_for,
    },
    session::CheckedIncomingConnection,
    session_stats::SessionStats,
    spawn_utils::DiskJob,
    stream_connect::ConnectionKind,
    torrent_state::{peer::Peer, utils::atomic_inc},
    type_aliases::{BF, FilePriorities, FileStorage, PeerHandle},
};

use self::{
    peer::{
        PeerRx, PeerState, PeerTx, RemoveInflightRequestResult,
        stats::{
            atomic::PeerCountersAtomic as AtomicPeerCounters,
            snapshot::{PeerStats, PeerStatsFilter, PeerStatsFilterState, PeerStatsSnapshot},
        },
    },
    peers::PeerStates,
    stats::{atomic::AtomicStats, snapshot::StatsSnapshot},
};

use super::{
    ManagedTorrent, ManagedTorrentShared, TorrentMetadata,
    paused::{TorrentStatePaused, size_chosen_files},
    reserving::size_in_portions,
    streaming::TorrentStreams,
    utils::{TimedExistence, timeit},
};

fn make_piece_bitfield(lengths: &Lengths) -> BF {
    BF::from_boxed_slice(vec![0; lengths.piece_bitfield_bytes()].into_boxed_slice())
}

pub(crate) struct TorrentStateLocked {
    // Coordinates piece state: what chunks we have, need, and what pieces are in-flight.
    // If this is None, the torrent was paused, and this live state is useless, and needs to be dropped.
    pub(crate) pieces: Option<PieceTracker>,

    // The sorted file list in which order to download them.
    file_priorities: FilePriorities,

    // Whom a fatal error stops. If this is None, there was one, or the torrent was paused.
    stops_on_error: Option<Weak<ManagedTorrent>>,

    unflushed_bitv_bytes: u64,
}

impl TorrentStateLocked {
    pub(crate) fn get_chunks(&self) -> crate::Result<&ChunkTracker> {
        self.pieces
            .as_ref()
            .map(|p| p.chunks())
            .ok_or(Error::ChunkTrackerEmpty)
    }

    pub(crate) fn get_pieces(&self) -> crate::Result<&PieceTracker> {
        self.pieces.as_ref().ok_or(Error::ChunkTrackerEmpty)
    }

    pub(crate) fn get_pieces_mut(&mut self) -> crate::Result<&mut PieceTracker> {
        self.pieces.as_mut().ok_or(Error::ChunkTrackerEmpty)
    }

    fn try_flush_bitv(&mut self, shared: &ManagedTorrentShared, flush_async: bool) {
        // Issue #190: a pause also ends what a flush that could wait has left open.
        let is_open = || self.pieces.as_ref().is_some_and(|p| p.chunks().get_have_pieces().is_marked_behind());
        if self.unflushed_bitv_bytes == 0 && (flush_async || !is_open()) {
            return;
        }
        trace!("trying to flush bitfield");
        if let Some(Err(e)) = self
            .pieces
            .as_mut()
            .map(|pt| pt.flush_have_pieces(flush_async))
        {
            warn!(id=?shared.id, info_hash = ?shared.info_hash, "error flushing bitfield: {e:#}");
        } else {
            trace!("flushed bitfield");
            self.unflushed_bitv_bytes = 0;
        }
    }
}

const FLUSH_BITV_EVERY_BYTES: u64 = 16 * 1024 * 1024;

pub enum AddIncomingPeerResult {
    Added,
    AlreadyActive,
    ConcurrencyLimitReached,
}

pub struct TorrentStateLive {
    /// Itself, for the tasks that are started when there is something for them (`crate::on_demand`).
    this: Weak<TorrentStateLive>,
    peers: PeerStates,
    pub(crate) shared: Arc<ManagedTorrentShared>,
    metadata: Arc<TorrentMetadata>,
    _locked: RwLock<TorrentStateLocked>,

    pub(crate) files: FileStorage,

    /// BoltTorrent: made when the first piece is written (`Self::piece_lock`): a torrent that only
    /// seeds has no use for them, and they are eight bytes for each of its pieces.
    per_piece_locks: std::sync::OnceLock<Vec<RwLock<()>>>,

    stats: AtomicStats,
    lengths: Lengths,

    // Limits how many active (occupying network resources) peers there are at a moment in time.
    peer_semaphore: Arc<Semaphore>,

    /// The addresses to connect to, and whoever does that (`Self::task_peer_adder`).
    to_dial: Mutex<ToDial>,
    dialing: OnDemand,

    finished_notify: Notify,
    new_pieces_notify: Notify,

    down_speed_estimator: SpeedEstimator,
    up_speed_estimator: SpeedEstimator,
    cancellation_token: CancellationToken,
    /// `size_left` is at it.
    sizes_left: AtomicBool,

    session_stats: Arc<SessionStats>,
    /// BoltTorrent: the session's speed limits, asked for each block that comes.
    session_limits: Arc<Limits>,

    pub(crate) streams: Arc<TorrentStreams>,
    /// Tells the peers of a piece that is here now; made for the first of them (`Self::haves`).
    have_broadcast_tx: std::sync::OnceLock<tokio::sync::broadcast::Sender<ValidPieceIndex>>,

    /// The blocks that wait for the upload limit, and whoever takes them out (`Self::task_upload_scheduler`).
    uploads: Mutex<upload_queue::UploadQueue>,
    uploading: OnDemand,
    upload_news: Notify,

    /// BoltTorrent: peers not connected to because "seeding outgoing connections" was off, queued
    /// again when it is turned back on.
    held_back_outgoing: Mutex<BTreeSet<SocketAddr>>,

    /// BoltTorrent: BEP 52 trees of the files, built when a peer first asks for hashes.
    piece_trees: v2_hashes::PieceTreeCache,

    /// BoltTorrent: since when written pieces could not be read back for their hash check, and
    /// how many ([`Self::check_written_piece`]). `None` while the checks work.
    unreadable_since: Mutex<Option<(Instant, u32)>>,
    /// BoltTorrent (issue #121): the files that could not be written to a moment ago.
    unwritable: unwritable::Unwritable,

    /// BoltTorrent (issue #54): what came for border pieces and is not written yet.
    held_back: border_writes::HeldBack,
    /// BoltTorrent (issue #54): the reader of border pieces (`border_reads.rs`), and those it could not read.
    reading_borders: OnDemand,
    unreadable_borders: Mutex<BTreeSet<u32>>,

    /// BoltTorrent: who sent pieces that do not match their hashes.
    bad_senders: bad_senders::BadSenders,

    /// BoltTorrent (issue #51): the peers to call back, kept across the torrent's runs, and whoever
    /// waits for their time to come (`Self::task_call_back`).
    useful: Arc<crate::peer_book::TorrentPeers>,
    calling: OnDemand,
    /// The peers that are tried again after a pause; the same task waits for them.
    retries: retries::Retries,

    /// BoltTorrent (issue #37): this run's blocks in the session's read cache.
    cached: cached_reads::CachedReads,
    /// BoltTorrent (issue #32): the check of the pieces that were not read yet.
    rest: rest_check::RestCheck,
}

/// The addresses to connect to, in the order they are tried.
#[derive(Default)]
struct ToDial {
    /// BoltTorrent (issue #51): peers known to be useful go before addresses never tried.
    called: VecDeque<SocketAddr>,
    others: VecDeque<SocketAddr>,
}

/// BoltTorrent: how long the one who takes blocks out of the queue waits for more of them before it goes.
const UPLOADS_LINGER: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// BoltTorrent: pieces that cannot be read back are fetched again for at least this long and at
/// least this many times; then the torrent stops with an error.
const UNREADABLE_FOR: Duration = Duration::from_secs(60);
const UNREADABLE_PIECES: u32 = 5;

/// BoltTorrent (issue #158): a peer that owes us blocks for so long and sends nothing gets fewer
/// requests while there is a download limit.
pub(crate) const SILENT_AFTER: Duration = Duration::from_secs(5);

/// BoltTorrent: how long a peer that owes us blocks may stay silent (libtorrent's request
/// timeout). A seed that shares a slow line between many peers needs its time.
const SILENCE_OWING: Duration = Duration::from_secs(60);
/// BoltTorrent: how long any other peer may stay silent. Peers send a keep-alive every two
/// minutes at most (BEP 3), so one that missed it is gone.
const SILENCE_IDLE: Duration = Duration::from_secs(150);
/// BoltTorrent: the same when the torrent has no place left for new peers. Libtorrent sends a
/// keep-alive every minute.
const SILENCE_IDLE_FULL: Duration = Duration::from_secs(75);

/// How long a peer may stay silent now that nothing came for `waited`; `owes_since` is the age of
/// its oldest unanswered request.
fn silence_limit(waited: Duration, owes_since: Option<Duration>, full: bool) -> Duration {
    match owes_since {
        // A request made after a long silence gets its whole minute.
        Some(age) => waited.saturating_sub(age) + SILENCE_OWING,
        None if full => SILENCE_IDLE_FULL,
        None => SILENCE_IDLE,
    }
}

/// What a connected peer holds: a place under the torrent's cap and one under the session's.
pub(crate) struct PeerPermit {
    _torrent: OwnedSemaphorePermit,
    _session: Option<PeerPlace>,
}

impl TorrentStateLive {
    fn max_request_window(&self) -> usize {
        self.shared
            .options
            .peer_max_request_window
            .unwrap_or(DEFAULT_PEER_REQUEST_WINDOW)
            .max(1)
    }

    /// `torrent`: whom a fatal error stops.
    pub(crate) fn new(
        mut paused: TorrentStatePaused,
        torrent: Weak<ManagedTorrent>,
        cancellation_token: CancellationToken,
    ) -> anyhow::Result<Arc<Self>> {
        let session = paused
            .shared
            .session
            .upgrade()
            .context("session is dead, cannot start torrent")?;
        let session_stats = session.stats.clone();
        let down_speed_estimator = SpeedEstimator::default();
        let up_speed_estimator = SpeedEstimator::default();

        let have_bytes = paused.chunk_tracker.get_hns().have_bytes;
        let lengths = *paused.chunk_tracker.get_lengths();

        let piece_order = paused.shared.piece_order();
        let file_priorities = file_priority_order_for(
            &paused.metadata.file_infos,
            &paused.shared.high_priority_files.read(),
            piece_order,
        );
        paused.chunk_tracker.set_piece_order(
            piece_order,
            &file_priorities,
            &paused.metadata.file_infos,
        );

        // BoltTorrent: a hash is wanted for every piece that comes.
        if paused.chunk_tracker.is_finished() {
            paused.metadata.rest();
        } else {
            paused.metadata.hold();
        }

        let rest = rest_check::RestCheck::new(paused.metadata.file_infos.len());
        paused.shared.runs.fetch_add(1, Ordering::AcqRel);
        let state = Arc::new_cyclic(|this| TorrentStateLive {
            this: this.clone(),
            rest,
            shared: paused.shared.clone(),
            metadata: paused.metadata.clone(),
            peers: PeerStates {
                session_stats: session_stats.peers.clone(),
                stats: Default::default(),
                states: Default::default(),
                reachable: Default::default(),
                no_room_since: Default::default(),
            },
            _locked: RwLock::new(TorrentStateLocked {
                pieces: Some(PieceTracker::new(paused.chunk_tracker)),
                file_priorities,
                stops_on_error: Some(torrent),
                unflushed_bitv_bytes: 0,
            }),
            files: paused.files,
            stats: AtomicStats {
                have_bytes: AtomicU64::new(have_bytes),
                ..Default::default()
            },
            lengths,
            peer_semaphore: Arc::new(Semaphore::new(paused.shared.effective_peer_limit())),
            new_pieces_notify: Notify::new(),
            to_dial: Default::default(),
            dialing: Default::default(),
            finished_notify: Notify::new(),
            down_speed_estimator,
            up_speed_estimator,
            cancellation_token,
            sizes_left: AtomicBool::new(false),
            have_broadcast_tx: Default::default(),
            session_stats,
            session_limits: session.ratelimits.clone(),
            streams: paused.streams,
            per_piece_locks: Default::default(),
            uploads: Default::default(),
            uploading: Default::default(),
            upload_news: Notify::new(),
            held_back_outgoing: Default::default(),
            piece_trees: Default::default(),
            unreadable_since: Default::default(),
            unwritable: Default::default(),
            held_back: Default::default(),
            reading_borders: Default::default(),
            unreadable_borders: Default::default(),
            bad_senders: Default::default(),
            useful: session.peer_book.of(paused.shared.info_hash),
            calling: Default::default(),
            retries: Default::default(),
            cached: cached_reads::CachedReads::new(
                session.read_cache.clone(),
                lengths.total_pieces(),
            ),
        });

        session.stats.measured.lock().push(speed::Measured::new(&state));

        state.on_border_news();
        // Before any tracker is asked.
        state.call_remembered(&session);
        state.start_web_seeds();
        Ok(state)
    }

    #[track_caller]
    pub(crate) fn spawn(
        &self,
        span: tracing::Span,
        name: impl Into<Cow<'static, str>>,
        fut: impl std::future::Future<Output = crate::Result<()>> + Send + 'static,
    ) {
        let ends = self.shared.session.upgrade().map(|s| s.ends());
        spawn_holding(span, name, self.cancellation_token.clone(), ends, fut);
    }

    /// BoltTorrent: starts a task that the torrent has only now and then ([`OnDemand`]).
    #[track_caller]
    fn start<F>(&self, name: &'static str, work: impl FnOnce(Arc<Self>) -> F)
    where
        F: Future<Output = crate::Result<()>> + Send + 'static,
    {
        // Gone: so is the need for it.
        let Some(state) = self.this.upgrade() else { return };
        let span = debug_span!(parent: self.shared.span.clone(), "on_demand", name);
        self.spawn(span, format!("[{}]{name}", self.shared.id), work(state));
    }

    pub fn down_speed_estimator(&self) -> &SpeedEstimator {
        &self.down_speed_estimator
    }

    pub fn up_speed_estimator(&self) -> &SpeedEstimator {
        &self.up_speed_estimator
    }

    pub(crate) fn add_incoming_peer(
        self: &Arc<Self>,
        checked_peer: Box<CheckedIncomingConnection>,
    ) -> anyhow::Result<AddIncomingPeerResult> {
        use dashmap::mapref::entry::Entry;
        let (tx, rx) = crate::channel::channel();
        let session_cap = self.shared.session.upgrade().map(|s| s.peer_cap.clone());
        let permit = match (
            self.peer_semaphore.clone().try_acquire_owned(),
            session_cap.map_or(Some(None), |cap| cap.try_take().map(Some)),
        ) {
            (Ok(torrent), Some(session)) => PeerPermit {
                _torrent: torrent,
                _session: session,
            },
            _ => {
                debug!("limit of live peers reached, dropping incoming peer");
                self.peers.with_peer_mut(checked_peer.addr, "over the limit", |p| {
                    atomic_inc(&p.stats.counters().incoming_connections);
                });
                return Ok(AddIncomingPeerResult::ConcurrencyLimitReached);
            }
        };

        // BoltTorrent: the connected peers have their own limit, so this one is taken anyway.
        self.peers.make_room();
        let counters = match self.peers.states.entry(checked_peer.addr) {
            Entry::Occupied(mut occ) => {
                let peer = occ.get_mut();
                if let Err(e) = peer.incoming_connection(
                    checked_peer.handshake.peer_id,
                    tx.clone(),
                    &self.peers,
                    checked_peer.kind,
                ) {
                    match e {
                        peer::IncomingConnectionResult::AlreadyActive => {
                            debug!(
                                addr = %checked_peer.addr,
                                kind = %checked_peer.kind,
                                "peer already active, ignoring incoming connection"
                            );
                            return Ok(AddIncomingPeerResult::AlreadyActive);
                        }
                    }
                }
                peer.stats.counters().clone()
            }
            Entry::Vacant(vac) => {
                atomic_inc(&self.peers.stats.seen);
                let mut peer = Peer::new_live_for_incoming_connection(
                    *vac.key(),
                    checked_peer.handshake.peer_id,
                    tx.clone(),
                    &self.peers,
                    checked_peer.kind,
                );
                let counters = peer.stats.counters().clone();
                vac.insert(Box::new(peer));
                counters
            }
        };
        atomic_inc(&counters.incoming_connections);

        self.spawn(
            debug_span!(
                parent: self.shared.span.clone(),
                "manage_incoming_peer",
                addr = %checked_peer.addr
            ),
            format!(
                "[{}][addr={}]manage_incoming_peer",
                self.shared.id, checked_peer.addr
            ),
            aframe!(
                self.clone()
                    .task_manage_incoming_peer(checked_peer, counters, tx, rx, permit)
            ),
        );
        Ok(AddIncomingPeerResult::Added)
    }

    /// BoltTorrent: the speed limits of the torrent and of the session.
    fn limits(&self) -> [&Limits; 2] {
        [&self.shared.ratelimits, &self.session_limits]
    }

    /// Whether any of them is set, also for the upload only.
    fn has_limits(&self) -> bool {
        self.limits().iter().any(|l| l.get_config() != LimitsConfig::default())
    }

    fn has_download_limit(&self) -> bool {
        self.limits().iter().any(|l| l.get_download_bps().is_some())
    }

    /// BoltTorrent (issue #158): under a download limit, the peers that do not answer. Every
    /// [`SILENT_AFTER`], for all torrents in one task.
    pub(crate) fn look_for_silent_peers(&self) {
        if self.has_download_limit() && self.shared.ratelimits.expects_something() {
            for mut peer in self.peers.states.iter_mut() {
                if let Some(live) = peer.value_mut().get_live_mut() {
                    live.look_for_silence(SILENT_AFTER);
                }
            }
        }
    }

    /// BoltTorrent: a block a peer asked for waits for the upload limit.
    fn queue_upload(&self, tx: PeerTx, up: upload_queue::QueuedUpload) -> crate::Result<()> {
        if self.cancellation_token.is_cancelled() {
            return Err(Error::TorrentIsNotLive);
        }
        self.uploads.lock().push(tx, up);
        if self.uploading.call() {
            self.start("upload_scheduler", async |state| {
                let ended = state.clone().task_upload_scheduler().await;
                if ended.is_err() {
                    state.uploading.give_up();
                }
                ended
            });
        } else {
            self.upload_news.notify_one();
        }
        Ok(())
    }

    async fn task_upload_scheduler(self: Arc<Self>) -> crate::Result<()> {
        loop {
            // BoltTorrent: the peers take turns (see upload_queue.rs), not first come first served.
            let next = self.uploads.lock().pop();
            let Some((tx, up)) = next else {
                let news = self.upload_news.notified();
                if timeout(UPLOADS_LINGER, news).await.is_err() && self.uploading.rest() {
                    return Ok(());
                }
                continue;
            };
            let upload_queue::QueuedUpload {
                chunk: ci,
                addr,
                epoch,
            } = up;
            if !self.upload_still_wanted(addr, epoch, &ci) {
                // We choked the peer since it asked, or it does not want the block any more: the
                // request is void. Its writer drops it (and counts it off the peer's waiting
                // requests) without spending the limit.
                let _ = tx.send(WriterRequest::ReadChunkRequest(ci, epoch));
                continue;
            }
            tokio::select! {
                _ = tx.closed() => {
                    continue;
                }
                _ = self.shared.ratelimits.prepare_for_upload(NonZeroU32::new(ci.size).unwrap()) => {}
            };
            if let Some(session) = self.shared.session.upgrade() {
                tokio::select! {
                    _ = tx.closed() => {
                        continue;
                    }
                    _ = session.ratelimits.prepare_for_upload(NonZeroU32::new(ci.size).unwrap()) => {}
                }
                if session.peer_rules.count_overhead() {
                    // BoltTorrent: the piece message's header counts too.
                    crate::peer_rules::charge_upload(
                        &self.shared.ratelimits,
                        &session.ratelimits,
                        crate::peer_rules::PIECE_HEADER_BYTES,
                    )
                    .await;
                }
            }
            let _ = tx.send(WriterRequest::ReadChunkRequest(ci, epoch));
        }
    }

    async fn task_manage_incoming_peer(
        self: Arc<Self>,
        checked_peer: Box<CheckedIncomingConnection>,
        counters: Arc<AtomicPeerCounters>,
        tx: PeerTx,
        rx: PeerRx,
        permit: PeerPermit,
    ) -> crate::Result<()> {
        let handler = PeerHandler {
            addr: checked_peer.addr,
            incoming: true,
            on_bitfield_notify: Default::default(),
            flow_control: Mutex::new(PeerFlowControl::new(self.max_request_window())),
            state: self.clone(),
            tx,
            counters,
            first_message_received: AtomicBool::new(false),
            cancel_token: self.cancellation_token.child_token(),
            client_name_and_version: self.shared.client_name_and_version().to_owned(),
            utp: AtomicBool::new(false),
            queued_uploads: AtomicUsize::new(0),
            wants_pex: AtomicBool::new(false),
            told: Mutex::new(pex::Told::new()),
            i2p_pex_started: AtomicBool::new(false),
            bep52_queued: AtomicUsize::new(0),
            pex_taken_at: Mutex::new(None),
            read_ahead: self.cached.read_ahead(),
            portions: Default::default(),
            on_requests_to_repeat: Default::default(),
        };
        let _token_guard = handler.cancel_token.clone().drop_guard();
        let options = PeerConnectionOptions {
            connect_timeout: self.shared.options.peer_connect_timeout,
            read_write_timeout: self.shared.options.peer_read_write_timeout,
            ..Default::default()
        };
        let peer_connection = PeerConnection::new(
            checked_peer.addr,
            self.shared.info_hash,
            self.shared.peer_id,
            &handler,
            Some(options),
            self.shared.spawner.clone(),
            self.shared.connector.clone(),
        )
        .with_alt_info_hash(self.metadata.alt_info_hash());
        let requester = handler.task_peer_chunk_requester();

        let res = tokio::select! {
            r = requester => {r}
            r = peer_connection.manage_peer_incoming(
                rx,
                checked_peer,
                self.haves()
            ) => {r}
        };

        match res {
            // We disconnected the peer ourselves as we don't need it
            Ok(()) => {
                handler.on_peer_died(None)?;
            }
            Err(e) => {
                debug!("error managing peer: {:#}", e);
                handler.on_peer_died(Some(e))?;
            }
        };
        drop(permit);
        Ok(())
    }

    async fn task_manage_outgoing_peer(
        self: Arc<Self>,
        addr: SocketAddr,
        permit: PeerPermit,
    ) -> crate::Result<()> {
        let state = self;
        let (rx, tx) = state.peers.mark_peer_connecting(addr)?;
        let counters = state
            .peers
            .with_peer_mut(addr, "counters", |p| p.stats.counters().clone())
            .ok_or(Error::BugPeerNotFound)?;

        let handler = PeerHandler {
            addr,
            incoming: false,
            on_bitfield_notify: Default::default(),
            flow_control: Mutex::new(PeerFlowControl::new(state.max_request_window())),
            state: state.clone(),
            tx,
            counters,
            first_message_received: AtomicBool::new(false),
            cancel_token: state.cancellation_token.child_token(),
            client_name_and_version: state.shared.client_name_and_version().to_owned(),
            utp: AtomicBool::new(false),
            queued_uploads: AtomicUsize::new(0),
            wants_pex: AtomicBool::new(false),
            told: Mutex::new(pex::Told::new()),
            i2p_pex_started: AtomicBool::new(false),
            bep52_queued: AtomicUsize::new(0),
            pex_taken_at: Mutex::new(None),
            read_ahead: state.cached.read_ahead(),
            portions: Default::default(),
            on_requests_to_repeat: Default::default(),
        };
        let _token_guard = handler.cancel_token.clone().drop_guard();

        let options = PeerConnectionOptions {
            connect_timeout: state.shared.options.peer_connect_timeout,
            read_write_timeout: state.shared.options.peer_read_write_timeout,
            ..Default::default()
        };
        let peer_connection = PeerConnection::new(
            addr,
            state.shared.info_hash,
            state.shared.peer_id,
            &handler,
            Some(options),
            state.shared.spawner.clone(),
            state.shared.connector.clone(),
        );
        let requester = aframe!(
            handler
                .task_peer_chunk_requester()
                .instrument(debug_span!("chunk_requester"))
        );
        let conn_manager = aframe!(
            peer_connection
                .manage_peer_outgoing(rx, state.haves())
                .instrument(debug_span!("peer_connection"))
        );

        handler
            .counters
            .outgoing_connection_attempts
            .fetch_add(1, Ordering::Relaxed);
        let res = tokio::select! {
            r = requester => {r}
            r = conn_manager => {r}
        };

        match res {
            // We disconnected the peer ourselves as we don't need it
            Ok(()) => {
                handler.on_peer_died(None)?;
            }
            Err(e) => {
                debug!("error managing peer: {:#}", e);
                handler.on_peer_died(Some(e))?;
            }
        }
        drop(permit);
        Ok(())
    }

    /// Queues a connection to `addr`; `called`: it is a peer we call back (issue #51), which goes before the
    /// addresses never tried.
    fn dial(&self, addr: SocketAddr, called: bool) -> crate::Result<()> {
        if self.cancellation_token.is_cancelled() {
            return Err(Error::TorrentIsNotLive);
        }
        {
            let mut to_dial = self.to_dial.lock();
            let queue = if called { &mut to_dial.called } else { &mut to_dial.others };
            queue.push_back(addr);
        }
        if self.dialing.call() {
            self.start("peer_adder", Self::task_peer_adder);
        }
        Ok(())
    }

    async fn task_peer_adder(self: Arc<Self>) -> crate::Result<()> {
        let state = self;
        loop {
            let next = {
                let mut to_dial = state.to_dial.lock();
                let called = to_dial.called.pop_front().map(|a| (a, true));
                called.or_else(|| to_dial.others.pop_front().map(|a| (a, false)))
            };
            let Some((mut addr, called)) = next else {
                if state.dialing.rest() {
                    return Ok(());
                }
                continue;
            };
            if !state.may_dial(addr)? {
                continue;
            }

            let session = state
                .shared
                .session
                .upgrade()
                .ok_or(Error::SessionDestroyed)?;
            let session_cap = session.peer_cap.clone();
            drop(session);
            let torrent_permit = state.peer_semaphore.clone().acquire_owned().await?;
            let session_permit = session_cap.take().await;
            let permit = PeerPermit {
                _torrent: torrent_permit,
                _session: session_permit,
            };
            // BoltTorrent: the wait for a place may have been long: it goes to a peer we call back
            // (issue #51), if there is one by now.
            if !called {
                loop {
                    let first = state.to_dial.lock().called.pop_front();
                    let Some(first) = first else { break };
                    if state.may_dial(first)? {
                        let later = std::mem::replace(&mut addr, first);
                        state.to_dial.lock().others.push_front(later);
                        break;
                    }
                }
            }
            // BoltTorrent: the last thing before the call; the wait for a place is over.
            if !state.may_meet(addr, called || state.useful.knows(addr)) {
                continue;
            }
            state.spawn(
                debug_span!(parent: state.shared.span.clone(), "manage_peer", peer = ?addr),
                format!("[{}][addr={addr}]manage_peer", state.shared.id),
                aframe!(state.clone().task_manage_outgoing_peer(addr, permit)),
            );
        }
    }

    /// Whether the rules let us connect to `addr` now. If not, the peer is set aside.
    fn may_dial(&self, addr: SocketAddr) -> crate::Result<bool> {
        if self.shared.options.disable_upload() && self.is_finished_and_no_active_streams() {
            debug!(?addr, "ignoring peer as we are finished");
            self.peers.mark_peer_not_needed(addr);
            return Ok(false);
        }

        let session = self
            .shared
            .session
            .upgrade()
            .ok_or(Error::SessionDestroyed)?;

        if !session.connector.reaches(&addr) {
            debug!(?addr, "skipping ipv6 peer (ipv4_only=true)");
            self.peers.mark_peer_not_needed(addr);
            return Ok(false);
        }

        // BoltTorrent: I2P peers only for torrents that take them, IP peers only for those
        // that take those (`i2p::PeerNet`).
        if !session
            .peer_net_for(self.shared.trackers.read().iter())
            .allows(&addr)
        {
            debug!(
                ?addr,
                "skipping a peer of a network this torrent does not use"
            );
            self.peers.mark_peer_not_needed(addr);
            return Ok(false);
        }

        // BoltTorrent: "seeding outgoing connections" is off; such peers can still come in.
        if !session.peer_rules.seeding_outgoing() && self.is_finished_and_no_active_streams()
        {
            debug!(?addr, "not connecting out: the torrent is finished");
            self.peers.mark_peer_not_needed(addr);
            let mut held = self.held_back_outgoing.lock();
            if held.len() < peers::MAX_KNOWN_PEERS {
                held.insert(addr);
            }
            return Ok(false);
        }

        if addr.port() == 0 {
            debug!(?addr, "skipping peer with port 0");
            self.peers.mark_peer_not_needed(addr);
            return Ok(false);
        }

        if session.is_blocked(addr.ip()) {
            session
                .stats
                .counters
                .blocked_outgoing
                .fetch_add(1, Ordering::Relaxed);
            debug!(?addr, "blocked outgoing connection (by the blacklist)");
            session.log_ban(addr.ip(), false, Some(self.shared.info_hash));
            // Looked at again if it is named after the ban is lifted.
            self.peers.mark_peer_not_needed(addr);
            return Ok(false);
        }

        if session
            .allowlist
            .as_ref()
            .is_some_and(|l| !l.has(addr.ip()))
        {
            session
                .stats
                .counters
                .blocked_outgoing
                .fetch_add(1, Ordering::Relaxed);
            debug!(?addr, "blocked outgoing connection (by the allowlist)");
            self.peers.mark_peer_not_needed(addr);
            return Ok(false);
        }
        Ok(true)
    }

    pub fn torrent(&self) -> &ManagedTorrentShared {
        &self.shared
    }

    pub fn info_hash(&self) -> Id20 {
        self.shared.info_hash
    }
    pub fn peer_id(&self) -> Id20 {
        self.shared.peer_id
    }
    pub(crate) fn file_ops(&self) -> FileOps<'_> {
        FileOps::new(&self.metadata, &*self.files)
    }

    /// BoltTorrent (issue #72): the files, for what is written to them.
    fn own_writes(&self) -> super::hashed::OwnWrites<'_> {
        super::hashed::OwnWrites { hashed: &self.shared.hashed, files: &*self.files }
    }

    pub(crate) fn lock_read(
        &self,
        reason: &'static str,
    ) -> TimedExistence<RwLockReadGuard<'_, TorrentStateLocked>> {
        TimedExistence::new(timeit(reason, || self._locked.read()), reason)
    }
    pub(crate) fn lock_write(
        &self,
        reason: &'static str,
    ) -> TimedExistence<RwLockWriteGuard<'_, TorrentStateLocked>> {
        TimedExistence::new(timeit(reason, || self._locked.write()), reason)
    }

    fn set_peer_live(&self, handle: PeerHandle, h: Handshake, connection_kind: ConnectionKind) {
        self.peers.with_peer_mut(handle, "set_peer_live", |p| {
            p.connecting_to_live(h.peer_id, &self.peers, connection_kind);
        });
    }

    pub fn get_uploaded_bytes(&self) -> u64 {
        self.stats.uploaded_bytes.load(Ordering::Relaxed)
    }
    pub fn get_downloaded_bytes(&self) -> u64 {
        self.stats
            .downloaded_and_checked_bytes
            .load(Ordering::Acquire)
    }

    pub fn get_approx_have_bytes(&self) -> u64 {
        self.stats.have_bytes.load(Ordering::Relaxed)
    }

    pub fn get_hns(&self) -> Option<HaveNeededSelected> {
        self.lock_read("get_hns")
            .get_chunks()
            .ok()
            .map(|c| *c.get_hns())
    }

    fn transmit_haves(&self, index: ValidPieceIndex) {
        // Without a peer there has never been anybody to tell.
        if let Some(tx) = self.have_broadcast_tx.get() {
            let _ = tx.send(index);
        }
    }

    /// The pieces that are here from now on, for a peer to be told of.
    fn haves(&self) -> tokio::sync::broadcast::Receiver<ValidPieceIndex> {
        self.have_broadcast_tx.get_or_init(|| tokio::sync::broadcast::channel(128).0).subscribe()
    }

    /// Queues a connection to `addr` unless the peer is already known and needs no call
    /// ([`peer::Peer::call_back`]). Returns whether it was queued.
    pub fn add_peer_if_not_seen(&self, addr: SocketAddr) -> crate::Result<bool> {
        if self.peers.add_if_not_seen(addr).is_none()
            && !self
                .peers
                .with_peer_mut(addr, "call_back", |p| {
                    p.call_back(&self.peers, || self.is_finished_and_no_active_streams())
                })
                .unwrap_or(false)
        {
            return Ok(false);
        }

        // BoltTorrent (issue #51): a peer known to be useful goes first.
        self.dial(addr, self.useful.knows(addr))?;
        Ok(true)
    }

    pub fn stats_snapshot(&self) -> StatsSnapshot {
        use Ordering::*;
        let downloaded_bytes = self.stats.downloaded_and_checked_bytes.load(Relaxed);
        StatsSnapshot {
            downloaded_and_checked_bytes: downloaded_bytes,
            downloaded_and_checked_pieces: self.stats.downloaded_and_checked_pieces.load(Relaxed),
            fetched_bytes: self.stats.fetched_bytes.load(Relaxed),
            uploaded_bytes: self.stats.uploaded_bytes.load(Relaxed),
            total_piece_download_ms: self.stats.total_piece_download_ms.load(Relaxed),
            peer_stats: self.peers.stats(),
        }
    }

    pub fn per_peer_stats_snapshot(&self, filter: PeerStatsFilter) -> PeerStatsSnapshot {
        if matches!(filter.state, PeerStatsFilterState::Live) && self.nobody_is_connected() {
            return PeerStatsSnapshot { peers: Default::default() };
        }
        let total_pieces = self.lengths.total_pieces() as usize;
        // Our pieces, for each peer's relevance; the sources the session saw in its stream.
        let ours: Option<BF> = self
            .lock_read("per_peer_have")
            .get_chunks()
            .ok()
            .map(|c| c.get_have_pieces().as_slice().to_bitvec().into_boxed_bitslice());
        let session = self.shared.session.upgrade();
        // BoltTorrent (issue #51): who will be called back, and when.
        let waiting = if filter.state.matches(&PeerState::Dead) {
            self.waiting_for_a_call()
        } else {
            Default::default()
        };
        let file_infos = &self.metadata.file_infos;
        let files_of = |pieces: &mut dyn Iterator<Item = u32>| -> Vec<usize> {
            crate::file_info::files_of_pieces(file_infos, pieces)
        };
        PeerStatsSnapshot {
            peers: self
                .peers
                .states
                .iter()
                .filter(|e| filter.state.matches(e.value().get_state()))
                .map(|e| {
                    let mut stats = PeerStats::from_peer(e.value(), total_pieces);
                    if let Some(s) = &session {
                        stats.sources |= s.peer_sources_of(self.shared.info_hash, *e.key());
                    }
                    if let Some(live) = e.value().get_live() {
                        if let (Some(ours), true) = (&ours, live.bitfield_known) {
                            stats.relevance = Some(peer::stats::snapshot::relevance(
                                &ours[..total_pieces.min(ours.len())],
                                &live.bitfield,
                            ));
                        }
                        let mut fetching = live.inflight_requests().map(|r| r.piece_index.get());
                        stats.files = files_of(&mut fetching);
                        if stats.files.is_empty() {
                            stats.files = files_of(&mut live.last_requested_piece.into_iter());
                        }
                    } else if let Some(wait) = waiting.get(e.key())
                        && e.value().is_idle()
                    {
                        let secs = wait.as_millis().div_ceil(1000).max(1);
                        stats.reconnect_in = Some(u32::try_from(secs).unwrap_or(u32::MAX));
                        stats.client_name = e.value().last_client();
                    }
                    (e.key().to_string(), stats)
                })
                .collect(),
        }
    }

    /// BoltTorrent: a torrent that only waits has nobody to look at, and is looked at four times a second.
    fn nobody_is_connected(&self) -> bool {
        self.peers.stats().live == 0
    }

    /// Held while a block of the piece is written.
    fn piece_lock(&self, piece: ValidPieceIndex) -> &RwLock<()> {
        let locks = self.per_piece_locks.get_or_init(|| {
            (0..self.lengths.total_pieces()).map(|_| RwLock::new(())).collect()
        });
        &locks[piece.get_usize()]
    }

    /// BoltTorrent (issue #63): of each connected peer its address, its part of the pieces and the bytes
    /// sent to it. A row of the list says no more of them, and every row is made twice a second.
    pub fn each_connected_peer(&self, mut f: impl FnMut(SocketAddr, Option<f32>, u64)) {
        if self.nobody_is_connected() {
            return;
        }
        let total = self.lengths.total_pieces() as usize;
        for entry in self.peers.states.iter() {
            if let Some(live) = entry.value().get_live() {
                let sent = entry.value().stats.counted().uploaded_bytes.load(Ordering::Relaxed);
                f(*entry.key(), live.progress(total), sent);
            }
        }
    }

    /// How many connected peers have each piece (the pieces availability bar).
    pub fn piece_availability(&self) -> Vec<u32> {
        let mut counts = vec![0u32; self.lengths.total_pieces() as usize];
        if self.nobody_is_connected() {
            return counts;
        }
        for entry in self.peers.states.iter() {
            if let Some(live) = entry.value().get_live() {
                live.count_pieces(&mut counts);
            }
        }
        counts
    }

    /// Adds to the session's statistics, while the session is there.
    pub(crate) fn on_session_counters(
        &self,
        f: impl FnOnce(&crate::session_stats::SessionCountersAtomic),
    ) {
        if let Some(session) = self.shared.session.upgrade() {
            f(&session.stats.counters);
        }
    }

    pub async fn wait_until_completed(&self) {
        if self.is_finished() {
            return;
        }
        self.finished_notify.notified().await;
    }

    /// BoltTorrent (issue #37): the peers connected now, and the addresses the torrent knows.
    pub(crate) fn connected_peers(&self) -> u32 {
        self.peers.stats.live.load(Ordering::Relaxed)
    }

    pub(crate) fn known_peers(&self) -> HashSet<SocketAddr> {
        self.peers.states.iter().map(|p| *p.key()).collect()
    }

    pub fn pause(&self) -> anyhow::Result<TorrentStatePaused> {
        self.cancellation_token.cancel();
        self.metadata.rest();
        self.note_useful_peers();
        // Issue #21: the files may change while it is paused (copied in by hand, moved). They are
        // looked at before the next upload, and hashed again when they did (issue #72).
        self.shared.upload_gate.withdraw();
        // Issue #37: after the trust is withdrawn, see `cached_reads`.
        self.forget_cached_reads();

        let mut g = self.lock_write("pause");

        // It should be impossible to make a fatal error after pausing.
        g.stops_on_error.take();
        g.try_flush_bitv(&self.shared, false);

        let piece_tracker = g
            .pieces
            .take()
            .context("bug: pausing already paused torrent")?;
        // into_chunks() will requeue any in-flight pieces
        let chunk_tracker = piece_tracker.into_chunks();
        *self.shared.last_hns.lock() = Some((*chunk_tracker.get_hns(), self.lengths.total_length()));

        Ok(TorrentStatePaused {
            shared: self.shared.clone(),
            metadata: self.metadata.clone(),
            files: self.files.take()?,
            chunk_tracker,
            streams: self.streams.clone(),
        })
    }

    /// It stops with this error, as after a write that failed. Outside of this crate only the tests of the engine say so.
    #[doc(hidden)]
    pub fn on_fatal_error(&self, e: anyhow::Error) -> anyhow::Result<()> {
        // Issue #21: an error of the disk says nothing good of what was hashed before it.
        self.shared.distrust_hashed();
        self.shared.upload_gate.withdraw();
        self.forget_cached_reads();
        let torrent = self
            .lock_write("fatal_error")
            .stops_on_error
            .take()
            .context("the torrent stops already")?;
        let res = anyhow::anyhow!("fatal error: {:?}", e);
        // Not here: whoever found the error may hold what the stop needs.
        self.start("fatal_error", async move |state| {
            match torrent.upgrade() {
                Some(torrent) => torrent.stop_with_error(e),
                None => warn!(
                    id = state.shared.id,
                    info_hash = ?state.shared.info_hash,
                    "tried to stop the torrent with error, but couldn't upgrade the arc"
                ),
            }
            Ok(())
        });
        Err(res)
    }

    /// BoltTorrent (issue #100): the files the check left without their length get it, each once. In a task
    /// of its own: a drive may have to wake up for it, and whoever goes live holds the lock of the torrent,
    /// which everybody waits for who asks for its numbers. What a pause cuts short is left for the next run.
    pub(crate) fn size_left(&self) {
        if self.shared.left_unsized.lock().is_empty() || self.sizes_left.swap(true, Ordering::AcqRel) {
            return;
        }
        self.start("size_left", async |state| {
            let next = || {
                let left = state.shared.left_unsized.lock();
                if left.is_empty() {
                    // Under the lock: one left from now on is for a task of its own.
                    state.sizes_left.store(false, Ordering::Release);
                }
                left.first().copied()
            };
            // Issue #176: one that is unchosen is taken out of the list.
            let waits = |file: usize| state.shared.left_unsized.lock().contains(&file);
            let length = |file: &usize| state.metadata.file_infos.get(*file).map_or(0, |f| f.len);
            let to_come = || state.shared.left_unsized.lock().iter().map(length).sum::<u64>();
            let reserves = state.files.reserves();
            let _run = reserves.then(|| state.shared.reserving.begin(to_come()));
            while let Some(file) = next() {
                // An empty file has no piece and is only made: one with something in it stays as it is.
                let is_empty = |i: usize| state.metadata.file_infos[i].len == 0;
                let is_done = if reserves {
                    state.shared.reserving.to_come(to_come());
                    let (metadata, files, runs) = (&state.metadata, &*state.files, || state.runs());
                    size_in_portions(&state.shared, metadata, files, &[file], None, is_empty, runs, waits).await.is_empty()
                } else {
                    let size = || {
                        let one = std::iter::once(file);
                        size_chosen_files(&state.shared, &state.metadata, &*state.files, one, None, is_empty);
                    };
                    state.shared.spawner.block_in_place_with_semaphore(size).await;
                    true
                };
                if state.cancellation_token.is_cancelled() {
                    break;
                }
                if is_done {
                    state.shared.left_unsized.lock().retain(|i| *i != file);
                }
            }
            Ok(())
        });
    }

    /// `size_chosen_files`, but for those room is to be taken for in portions (issue #176): they get it behind
    /// (`size_left`, called after this). They are too short, so none passes for a whole one meanwhile.
    fn size_or_leave(&self, files: impl Iterator<Item = usize>, keeps_tail: impl Fn(usize) -> bool) {
        let long = |i: &usize| {
            let file = self.metadata.file_infos.get(*i);
            file.is_some_and(|f| !f.attrs.padding && self.files.takes_portions(*i, f.len))
        };
        let (later, now): (Vec<usize>, Vec<usize>) = files.partition(long);
        size_chosen_files(&self.shared, &self.metadata, &*self.files, now.into_iter(), None, keeps_tail);
        self.shared.leave_unsized(&later);
    }

    /// No pause, removal or end of the session has stopped it.
    fn runs(&self) -> bool {
        !self.cancellation_token.is_cancelled()
    }

    /// By file: `ChunkTracker::keeps_tail`.
    fn files_keep_tail(&self) -> anyhow::Result<Vec<bool>> {
        let g = self.lock_read("files_keep_tail");
        let chunks = g.get_chunks()?;
        let infos = &self.metadata.file_infos;
        Ok((0..infos.len()).map(|i| chunks.keeps_tail(i, infos)).collect())
    }

    pub(crate) fn update_only_files(
        &self,
        only_files: &HashSet<usize>,
        added: &[usize],
    ) -> anyhow::Result<()> {
        // Before their pieces are asked for. Whoever chose them holds the torrent's lock.
        let keep_tail = self.files_keep_tail()?;
        self.shared.unchoose(&*self.files, only_files);
        self.size_or_leave(added.iter().copied(), |i| keep_tail[i]);
        let hns = self
            .lock_write("update_only_files")
            .get_pieces_mut()?
            .update_only_files(&self.metadata.file_infos, only_files)?;
        self.size_left();
        // Issue #54: other files share pieces now.
        self.on_border_news();
        // Issue #37: the files left out may be deleted now.
        self.forget_cached_reads();
        // With the state lock released. A dying peer holds its shard of the peer table
        // while it asks whether the torrent is finished (on_peer_died), so touching the
        // table under the state lock is the reverse order, and the two deadlock.
        if !hns.finished() {
            self.metadata.hold();
            self.reconnect_all_not_needed_peers();
        }
        Ok(())
    }

    /// Rebuilds the file order of piece picking from the torrent's high-priority files.
    pub(crate) fn update_file_priorities(&self) {
        let piece_order = self.shared.piece_order();
        let order = file_priority_order_for(
            &self.metadata.file_infos,
            &self.shared.high_priority_files.read(),
            piece_order,
        );
        let mut g = self.lock_write("update_file_priorities");
        let g: &mut TorrentStateLocked = &mut g;
        g.file_priorities = order;
        if let Some(pieces) = g.pieces.as_mut() {
            pieces.set_piece_order(piece_order, &g.file_priorities, &self.metadata.file_infos);
        }
    }

    /// Moves the cap on connected peers from `old` to `new`. Room above the old cap is
    /// free at once; when the cap goes down, the surplus places are taken as connections
    /// close and kept, so no new connection is made until the peers fit the new cap.
    pub(crate) fn resize_peer_limit(&self, old: usize, new: usize) {
        if new > old {
            self.peer_semaphore.add_permits(new - old);
        } else if new < old {
            let surplus = u32::try_from(old - new).unwrap_or(u32::MAX);
            let semaphore = self.peer_semaphore.clone();
            self.spawn(
                debug_span!(parent: self.shared.span.clone(), "lower_peer_limit"),
                format!("[{}]lower_peer_limit", self.shared.id),
                async move {
                    if let Ok(permits) = semaphore.acquire_many_owned(surplus).await {
                        permits.forget();
                    }
                    Ok(())
                },
            );
        }
    }

    /// The peers that have a place now, and the bytes each gave and took.
    pub(crate) fn peers_by_use(&self) -> Vec<(u64, SocketAddr)> {
        self.peers
            .states
            .iter()
            .filter(|p| matches!(p.get_state(), PeerState::Live(_) | PeerState::Connecting(_)))
            .map(|p| {
                let c = p.stats.counted();
                let moved = c.fetched_bytes.load(Ordering::Relaxed) + c.uploaded_bytes.load(Ordering::Relaxed);
                (moved, *p.key())
            })
            .collect()
    }

    /// Lets one peer go, as `disconnect_peers_where` does.
    pub(crate) fn disconnect_peer(&self, addr: SocketAddr) {
        if let Some(pe) = self.peers.states.get(&addr) {
            Self::hang_up(pe.value());
        }
    }

    fn hang_up(peer: &Peer) {
        let tx = match peer.get_state() {
            PeerState::Live(l) => l.tx.clone(),
            PeerState::Connecting(tx) => tx.clone(),
            _ => return,
        };
        let _ = tx.send(WriterRequest::Disconnect(Ok(())));
    }

    /// Disconnects the peers whose address is now refused. The peer adder and the listener
    /// do not let them back while the session refuses them.
    ///
    /// Only the disconnect is sent: the peer's task ends and `on_peer_died` releases the pieces
    /// it had in flight and sets its state. Marking it NotNeeded here first made
    /// `on_peer_died` skip the release, so those pieces stayed reserved for a gone peer.
    pub(crate) fn disconnect_peers_where(&self, refused: impl Fn(IpAddr) -> bool) {
        for pe in self.peers.states.iter() {
            if refused(pe.key().ip()) {
                Self::hang_up(pe.value());
            }
        }
    }

    // If we have all selected pieces but not necessarily all pieces.
    pub(crate) fn is_finished(&self) -> bool {
        self.get_hns().map(|h| h.finished()).unwrap_or_default()
    }

    fn has_active_streams_unfinished_files(&self, state: &TorrentStateLocked) -> bool {
        let chunks = match state.get_chunks() {
            Ok(c) => c,
            Err(_) => return false,
        };
        self.streams
            .plays(|file_id| !chunks.is_file_finished(&self.metadata.file_infos[file_id]))
    }

    // We might have the torrent "finished" i.e. no selected files. But if someone is streaming files despite
    // them being selected, we aren't fully "finished".
    // BoltTorrent (issue #54): nor while a border piece is lacking that somebody may have.
    fn is_finished_and_no_active_streams(&self) -> bool {
        self.is_finished() && {
            let g = self.lock_read("is_finished_and_dont_need_peers");
            !self.has_active_streams_unfinished_files(&g)
                && !g.get_chunks().is_ok_and(|c| c.wants_borders())
        }
    }

    fn on_piece_completed(&self, id: ValidPieceIndex) -> anyhow::Result<()> {
        if let Err(e) = self.files.on_piece_completed(id) {
            debug!(?id, "file storage errored in on_piece_completed(): {e:#}");
        }
        let mut g = self.lock_write("on_piece_completed");
        let locked = &mut **g;
        let pieces = locked.get_pieces_mut()?;

        // if we have all the pieces of the file, reopen it read only
        for (idx, file_info) in self
            .metadata
            .file_infos
            .iter()
            .enumerate()
            .skip_while(|(_, fi)| !fi.piece_range.contains(&id.get()))
            .take_while(|(_, fi)| fi.piece_range.contains(&id.get()))
        {
            let _remaining = pieces.update_file_have_on_piece_completed(id, idx, file_info);
        }

        self.streams
            .wake_streams_on_piece_completed(id, self.metadata.lengths());

        locked.unflushed_bitv_bytes += self.metadata.lengths().piece_length(id) as u64;
        if locked.unflushed_bitv_bytes >= FLUSH_BITV_EVERY_BYTES {
            locked.try_flush_bitv(&self.shared, true)
        }

        let chunks = locked.get_chunks()?;
        if chunks.is_finished() {
            self.metadata.rest();
            if chunks.get_selected_pieces()[id.get_usize()] {
                locked.try_flush_bitv(&self.shared, false);
                info!(id=self.shared.id, info_hash=?self.shared.info_hash, "torrent finished downloading");
                // BoltTorrent: the trackers hear of it now, not at the next interval.
                self.shared.reannounce.notify_waiters();
            }
            self.finished_notify.notify_waiters();

            if !self.has_active_streams_unfinished_files(locked)
                && !locked.get_chunks()?.wants_borders()
            {
                // prevent deadlocks.
                drop(g);
                // There is not point being connected to peers that have all the torrent, when
                // we don't need anything from them, and they don't need anything from us.
                self.disconnect_all_peers_that_have_full_torrent();
            }
        }
        Ok(())
    }

    /// BoltTorrent: checks the hash of a piece that was just written and is not in flight any
    /// more. If it cannot be read back (an antivirus or a backup holds the file for a moment),
    /// it is queued again: it is in no list by now, so nobody would ever fetch it. A file that
    /// stays unreadable stops the torrent, or it would download the same pieces for ever.
    fn check_written_piece(&self, piece: ValidPieceIndex) -> anyhow::Result<bool> {
        let files_before = self.shared.hashed.before_read(&*self.files, piece);
        let e = match self.file_ops().check_piece(piece) {
            Ok(matches) => {
                if matches {
                    self.shared.hashed.matched(&*self.files, files_before);
                }
                match self.with_held_back(piece, matches) {
                    Ok(matches) => {
                        *self.unreadable_since.lock() = None;
                        return Ok(matches);
                    }
                    Err(e) => e,
                }
            }
            Err(e) => e.context(format!("error checking piece={piece}")),
        };
        self.lock_write("piece_not_checked")
            .get_pieces_mut()?
            .mark_piece_hash_failed(piece);
        self.new_pieces_notify.notify_waiters();
        let for_good = {
            let mut g = self.unreadable_since.lock();
            let (since, times) = g.get_or_insert((Instant::now(), 0));
            *times += 1;
            *times >= UNREADABLE_PIECES && since.elapsed() >= UNREADABLE_FOR
        };
        if for_good {
            error!(
                id = self.shared.id,
                info_hash = ?self.shared.info_hash,
                "FATAL: downloaded pieces cannot be read back: {e:#}"
            );
            self.on_fatal_error(e)?;
            bail!("downloaded pieces cannot be read back");
        }
        Err(e)
    }

    /// BoltTorrent (issue #21): before anything of `piece` is uploaded, hashes it when it is one
    /// taken on trust and not hashed in this run (`upload_gate`). With `block`, the bytes of that
    /// block as the hash read them are put into its buffer, and true is returned: the caller
    /// sends them as they are. False: the piece needs no hash (any more), read it as usual. An
    /// error: nothing may be sent; a piece that failed has lost its `have` bit and is reported.
    /// Blocks (call it where disk reads may block); no lock of the torrent is held meanwhile.
    pub(crate) fn verify_before_upload(
        &self,
        piece: ValidPieceIndex,
        block: Option<(&ChunkInfo, &mut [u8])>,
    ) -> anyhow::Result<bool> {
        use super::upload_gate::{Claim, files_of_piece, verified_block, verified_range};
        let gate = &self.shared.upload_gate;
        let generation = self.read_generation(piece);
        // A file renamed, moved, resized or removed since the last look: hashed again.
        gate.files_unchanged(self.files.files_changed());
        self.take_as_hashed(piece);
        let ticket = match gate.claim(piece.get()) {
            Claim::Ready => return Ok(false),
            Claim::Refused => bail!("piece {piece} failed its check before upload: not sent"),
            Claim::Verify(ticket) => ticket,
        };
        // Issue #72: its files, before they are read.
        let files_before = self.shared.hashed.before_read(&*self.files, piece);
        let chunk = block.as_ref().map(|(chunk, _)| **chunk);
        // Issue #37: the whole piece is read for the hash; the read cache keeps what it can of
        // it for the requests that follow.
        let room = chunk.and_then(|chunk| self.room_for_verified(&chunk, generation));
        let result = match (chunk, room) {
            (Some(chunk), Some(room)) => {
                let kept = (room.0.offset(), room.0.len());
                verified_range(&self.metadata, &*self.files, piece, Some(kept)).map(|data| {
                    let from = (chunk.offset - kept.0) as usize;
                    let bytes = data[from..from + chunk.size as usize].to_vec();
                    (Some(bytes), Some((room, data)))
                })
            }
            _ => verified_block(&self.metadata, &*self.files, piece, chunk.as_ref())
                .map(|bytes| (bytes, None)),
        };
        let matched = result.is_ok();
        if matched {
            self.cached.cache.note_check(self.lengths.piece_length(piece));
        }
        let current = gate.settle(ticket, matched);
        let (bytes, kept) = match result {
            Ok(read) => read,
            Err(error) => {
                if current {
                    let unreadable = error
                        .downcast_ref::<super::upload_gate::HashMismatch>()
                        .is_none()
                        .then(|| format!("{error:#}"));
                    self.revoke_damaged_piece(piece);
                    if self.trusts_after_sample() {
                        // Issue #172: what went unread for the sake of a sample goes so no more.
                        self.withdraw_trust();
                    }
                    gate.report(super::UploadCheckFailure {
                        piece: piece.get(),
                        files: files_of_piece(&self.metadata, piece),
                        unreadable,
                    });
                }
                return Err(error.context(format!("piece {piece} not sent")));
            }
        };
        // A new check began while it was hashed, or the torrent paused, or the piece went:
        // what was read belongs to a run that is over.
        ensure!(current, "piece {piece} was hashed for an earlier run, not sent");
        self.shared.hashed.matched(&*self.files, files_before);
        self.withdraw_from_changed_files();
        ensure!(
            self.lock_read("verified_before_upload")
                .get_chunks()?
                .is_piece_have(piece),
            "piece {piece} is not ours any more, not sent"
        );
        match (bytes, block) {
            (Some(bytes), Some((chunk, buf))) if bytes.len() == buf.len() => {
                buf.copy_from_slice(&bytes);
                if let Some((room, data)) = kept {
                    self.keep_verified(room, chunk, data);
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// `Session::set_trust_after_sample`.
    fn trusts_after_sample(&self) -> bool {
        self.shared.session.upgrade().is_some_and(|s| s.trusts_after_sample())
    }

    /// Every piece taken on trust is asked about again before its next upload.
    pub(crate) fn withdraw_trust(&self) {
        self.shared.upload_gate.withdraw();
        // After it, see `cached_reads`.
        self.forget_cached_reads();
    }

    /// BoltTorrent (issue #172): a file is not the one a sample was hashed of. Other pieces of it may
    /// have gone unread for that sample.
    fn withdraw_from_changed_files(&self) {
        if self.shared.hashed.take_changed() && self.trusts_after_sample() {
            self.withdraw_trust();
        }
    }

    /// Whether [`Self::take_as_hashed`] is worth asking. Asks no disk.
    pub(crate) fn may_need_no_hash(&self, piece: ValidPieceIndex) -> bool {
        let hashed = &self.shared.hashed;
        hashed.may_hold(piece) || self.trusts_after_sample() && hashed.has_sample(piece)
    }

    /// BoltTorrent (issue #72): whether the piece needs no hash (any more), because it was hashed in
    /// an earlier run or before a pause and its files are as they were then, or because enough of its
    /// torrent was, when that is to do (issue #172). Looks at the files, reads nothing. Blocks.
    pub(crate) fn take_as_hashed(&self, piece: ValidPieceIndex) -> bool {
        let gate = &self.shared.upload_gate;
        if gate.needs_check(piece.get()) {
            let generation = gate.generation();
            // After the generation: turned off since, the piece does not pass.
            let after_sample = self.trusts_after_sample();
            if self.shared.hashed.holds(&*self.files, piece) {
                gate.hashed_before(piece.get(), generation);
            } else if after_sample && self.shared.hashed.vouch_for(&*self.files, piece) {
                gate.pass_unread(piece.get(), generation);
            }
            self.withdraw_from_changed_files();
        }
        !gate.needs_check(piece.get())
    }

    /// BoltTorrent (issue #21): after a block that needed no hash was read for upload. When a
    /// file changed meanwhile (`TorrentStorage::files_changed`), the bytes may not be the hashed
    /// ones: trust is withdrawn and the block is not sent.
    pub(crate) fn ensure_files_unchanged_since_upload_check(&self) -> anyhow::Result<()> {
        ensure!(
            self.shared
                .upload_gate
                .files_unchanged(self.files.files_changed()),
            "the files changed while a block was read for upload: not sent"
        );
        Ok(())
    }

    /// BoltTorrent (issue #21): a piece we had is damaged or unreadable. Its `have` bit goes, and
    /// all that was counted from it (`ChunkTracker::revoke_piece`), and the saved bitfield is
    /// written without it. Peers connected later get a bitfield without it; the program checks
    /// the whole torrent again on the report.
    pub(crate) fn revoke_damaged_piece(&self, piece: ValidPieceIndex) {
        // First: cut off between the two, the next start hashes what the bitfield still has.
        self.shared.distrust_hashed();
        let piece_len = self.lengths.piece_length(piece) as u64;
        let revoked = {
            let mut g = self.lock_write("revoke_damaged_piece");
            let locked = &mut **g;
            let revoked = locked
                .pieces
                .as_mut()
                .is_some_and(|p| p.revoke_piece(piece, &self.metadata.file_infos));
            if revoked {
                locked.unflushed_bitv_bytes += piece_len;
                locked.try_flush_bitv(&self.shared, false);
            }
            revoked
        };
        self.forget_cached_piece(piece);
        if revoked {
            // Never below zero.
            let have = self.stats.have_bytes.load(Ordering::Relaxed);
            self.stats
                .have_bytes
                .fetch_sub(piece_len.min(have), Ordering::Relaxed);
            warn!(
                id = self.shared.id,
                info_hash = ?self.shared.info_hash,
                %piece,
                "a piece taken on trust failed its check before upload; it was not sent"
            );
            self.new_pieces_notify.notify_waiters();
        }
    }

    /// Records a downloaded piece whose hash matched and tells the peers about it.
    fn on_piece_verified(
        &self,
        index: ValidPieceIndex,
        download_time: Duration,
    ) -> anyhow::Result<()> {
        self.lock_write("mark_piece_downloaded")
            .get_pieces_mut()?
            .mark_piece_hash_ok(index);
        // Hashed now, whatever a saved bitfield said of it (issue #21).
        self.shared.upload_gate.forget(index.get());

        let piece_len = self.lengths.piece_length(index) as u64;
        self.stats
            .downloaded_and_checked_bytes
            // This counter is used to compute "is_finished", so using
            // stronger ordering.
            .fetch_add(piece_len, Ordering::Release);
        self.shared
            .traffic
            .disk
            .fetch_add(piece_len, Ordering::Relaxed);
        self.stats
            .downloaded_and_checked_pieces
            // This counter is used to compute "is_finished", so using
            // stronger ordering.
            .fetch_add(1, Ordering::Release);
        self.stats
            .have_bytes
            .fetch_add(piece_len, Ordering::Relaxed);
        #[allow(clippy::cast_possible_truncation)]
        self.stats
            .total_piece_download_ms
            .fetch_add(download_time.as_millis() as u64, Ordering::Relaxed);

        self.on_piece_completed(index)?;
        self.on_border_news();
        self.transmit_haves(index);
        Ok(())
    }

    /// Counts bytes received from the network for the speed and traffic totals.
    fn add_fetched_bytes(&self, len: u64) {
        self.stats.fetched_bytes.fetch_add(len, Ordering::Relaxed);
        self.shared.traffic.down.fetch_add(len, Ordering::Relaxed);
        self.session_stats
            .counters
            .fetched_bytes
            .fetch_add(len, Ordering::Relaxed);
    }

    fn disconnect_all_peers_that_have_full_torrent(&self) {
        for mut pe in self.peers.states.iter_mut() {
            if let PeerState::Live(l) = pe.value().get_state()
                && l.has_full_torrent(self.lengths.total_pieces() as usize)
            {
                // `on_peer_died` finds it not needed and says nothing.
                self.shared.journal(
                    Some(*pe.key()),
                    JournalEvent::PeerLeft {
                        why: PeerEnd::NothingToShare,
                    },
                );
                let prev = pe.value_mut().set_not_needed(&self.peers);
                let _ = prev
                    .take_live_no_counters()
                    .unwrap()
                    .tx
                    .send(WriterRequest::Disconnect(Ok(())));
            }
        }
    }

    pub(crate) fn reconnect_all_not_needed_peers(&self) {
        // BoltTorrent: a peer that came in from another port than it listens on is a new entry
        // of the table, made after the walk (rqbit queued the address without one, and the
        // connection failed).
        let mut other_addresses = Vec::new();
        for mut p in self.peers.states.iter_mut() {
            match p.value_mut().reconnect_not_needed_peer(&self.peers) {
                Some(addr) if addr == *p.key() => {
                    if self.dial(addr, false).is_err() {
                        return;
                    }
                }
                Some(addr) => other_addresses.push(addr),
                None => {}
            }
        }
        for addr in other_addresses {
            if self.add_peer_if_not_seen(addr).is_err() {
                return;
            }
        }
        self.useful.call_out_of_turn(true);
        self.mind_the_calls();
    }

    /// BoltTorrent: "seeding outgoing connections" was turned back on: the peers not connected to
    /// while it was off are queued again (those that are still not needed for that reason).
    pub(crate) fn reconnect_held_back_peers(&self) {
        self.mind_the_calls();
        let held = std::mem::take(&mut *self.held_back_outgoing.lock());
        for addr in held {
            let again = self.peers.with_peer_mut(addr, "reconnect_held_back", |p| {
                p.reconnect_not_needed_peer(&self.peers)
            });
            if let Some(Some(to)) = again
                && self.dial(to, false).is_err()
            {
                return;
            }
        }
    }
}

const DEFAULT_PEER_REQUEST_WINDOW: usize = 128;

struct PeerFlowControl {
    i_am_choked: bool,
    request_window: usize,
}

impl PeerFlowControl {
    fn new(max_request_window: usize) -> Self {
        Self {
            i_am_choked: true,
            request_window: max_request_window,
        }
    }
}

// All peer state that would never be used by other actors should pe put here.
// This state tracks a live peer.
struct PeerHandler {
    state: Arc<TorrentStateLive>,
    counters: Arc<AtomicPeerCounters>,
    // Semantically, we don't need a lock here, as this is only requested from
    // one future (requester + manage_peer).
    //
    // However as PeerConnectionHandler takes &self everywhere, we need shared mutability.
    // RefCell would do, but tokio is unhappy when we use it.
    flow_control: Mutex<PeerFlowControl>,

    // This is used to unpause chunk requester once the bitfield
    // is received.
    on_bitfield_notify: Notify,

    addr: SocketAddr,
    incoming: bool,
    tx: PeerTx,

    first_message_received: AtomicBool,

    cancel_token: CancellationToken,

    client_name_and_version: String,

    /// BoltTorrent: the connection is uTP (for "apply rate limit to µTP").
    utp: AtomicBool,
    /// BoltTorrent: blocks this peer requested that are not sent yet (for the request cap).
    queued_uploads: AtomicUsize,
    /// BoltTorrent: the peer understands PEX, and what it was told by it.
    wants_pex: AtomicBool,
    told: Mutex<pex::Told>,
    /// BoltTorrent: I2P PEX to this peer is running (an extended handshake sent again by the peer
    /// does not start it twice).
    i2p_pex_started: AtomicBool,
    /// BoltTorrent: BEP 52 replies queued to this peer and not written yet (`v2_hashes`).
    bep52_queued: AtomicUsize,
    /// BoltTorrent: when a PEX message from this peer was last taken ([`Self::take_pex_message`]).
    pex_taken_at: Mutex<Option<Instant>>,
    /// BoltTorrent (issue #37): what this peer asks for and how it takes it, for the length of
    /// the next read.
    read_ahead: Mutex<crate::read_cache::ReadAhead>,
    /// BoltTorrent (issue #158): what this peer has left of the torrent's and the session's limit.
    portions: [Portions; 2],
    /// BoltTorrent (issue #158): requests were taken back, or lost to a choke that is over.
    on_requests_to_repeat: Notify,
}

impl PeerConnectionHandler for &'_ PeerHandler {
    fn on_connected(&self, connection_time: Duration) {
        self.counters
            .outgoing_connections
            .fetch_add(1, Ordering::Relaxed);
        #[allow(clippy::cast_possible_truncation)]
        self.counters
            .total_time_connecting_ms
            .fetch_add(connection_time.as_millis() as u64, Ordering::Relaxed);
    }

    async fn on_received_message(&self, message: Message<'_>) -> anyhow::Result<()> {
        self.on_first_message(matches!(&message, Message::Bitfield(..)));

        match message {
            Message::Request(request) => {
                self.on_download_request(request)
                    .context("on_download_request")?;
            }
            Message::Bitfield(b) => self
                .on_bitfield(b.clone_to_owned(None))
                .context("on_bitfield")?,
            Message::Choke => self.on_i_am_choked(),
            Message::Unchoke => self.on_i_am_unchoked(),
            Message::Interested => self.on_peer_interested(),
            // BoltTorrent: in a box, as the rare one below: most connections bring no pieces.
            Message::Piece(piece) => Box::pin(self.on_received_piece(piece))
                .await
                .context("on_received_piece")?,
            Message::KeepAlive => {
                trace!("keepalive received");
            }
            Message::Have(h) => self.on_have(h),
            Message::NotInterested => {
                trace!("peer is not interested");
                self.state.peers.mark_peer_interested(self.addr, false);
                // Only the upload slots use it (see choke.rs).
                self.state.on_peer_interest(self.addr, false);
            }
            Message::Cancel(request) => self.on_cancel(&request),
            Message::Extended(ExtendedMessage::UtMetadata(UtMetadata::Request(
                metadata_piece_id,
            ))) => {
                if self.state.metadata.is_private() {
                    warn!(
                        id = self.state.shared.id,
                        info_hash = ?self.state.shared.info_hash,
                        "received noncompliant ut_metadata message from {}, ignoring",
                        self.addr
                    );
                } else {
                    self.send_metadata_piece(metadata_piece_id)
                        .with_context(|| {
                            format!("error sending metadata piece {metadata_piece_id}")
                        })?;
                }
            }
            Message::HashRequest(req) => Box::pin(self.on_hash_request(req)).await.context("on_hash_request")?,
            Message::Hashes(_) | Message::HashReject(_) => {
                trace!("BEP 52 hashes we did not ask for, ignoring")
            }
            Message::Extended(ExtendedMessage::UtPex(pex)) => {
                if self.state.metadata.is_private() {
                    warn!(
                        id = self.state.shared.id,
                        info_hash = ?self.state.shared.info_hash,
                        "received noncompliant PEX message from {}, ignoring",
                        self.addr
                    );
                } else if self.ut_pex_on() {
                    self.on_pex_message(pex);
                }
            }
            Message::Extended(ExtendedMessage::Dyn(crate::i2p::MY_EXTENDED_I2P_PEX, msg)) => {
                // Sent before the peer heard that it is off: no news.
                if self.i2p_pex_on() {
                    self.on_i2p_pex(&msg);
                }
            }
            message => {
                warn!(
                    id = self.state.shared.id,
                    info_hash = ?self.state.shared.info_hash,
                    "received unsupported message {:?}, ignoring", message
                );
            }
        };
        Ok(())
    }

    fn serialize_bitfield_message_to_buf(&self, buf: &mut [u8]) -> anyhow::Result<usize> {
        let g = self.state.lock_read("serialize_bitfield_message_to_buf");
        let msg = Message::Bitfield(ByteBuf(g.get_chunks()?.get_have_pieces().as_bytes()));
        let len = msg.serialize(buf, &Default::default)?;
        trace!("sending: {:?}, length={}", &msg, len);
        Ok(len)
    }

    fn bitfield_len(&self) -> usize {
        self.state.lengths.piece_bitfield_bytes()
    }

    fn on_handshake(
        &self,
        handshake: Handshake,
        ckind: ConnectionKind,
        encrypted: bool,
    ) -> anyhow::Result<()> {
        self.state.set_peer_live(self.addr, handshake, ckind);
        self.state.useful.unplan(self.addr);
        self.state.shared.journal(
            Some(self.addr),
            JournalEvent::PeerConnected {
                incoming: self.incoming,
                over: match ckind {
                    ConnectionKind::Utp => JournalWire::Utp,
                    ConnectionKind::I2p => JournalWire::I2p,
                    _ => JournalWire::Tcp,
                },
                encrypted,
            },
        );
        self.utp
            .store(matches!(ckind, ConnectionKind::Utp), Ordering::Relaxed);
        // With upload slots a new peer starts choked; the choker lets it in.
        let choked = self
            .state
            .shared
            .session
            .upgrade()
            .is_some_and(|s| s.peer_rules.slots_limited());
        if choked {
            self.state
                .peers
                .with_live_mut(self.addr, "start choked", |live| live.am_choking = true);
        }
        if encrypted {
            self.counters
                .encrypted_connections
                .fetch_add(1, Ordering::Relaxed);
        }
        // An incoming peer is live before its handshake is answered, so set these here for
        // both directions. Before any message is read: the first one may already bring an
        // offer of super seeding.
        let superseed = self.state.super_seeding_active();
        self.state
            .peers
            .with_live_mut(self.addr, "on_handshake", |live| {
                live.encrypted = encrypted;
                live.superseed_hidden = superseed;
                live.owed = Owed::new(self.state.shared.clone(), self.state.session_limits.clone());
            });
        Ok(())
    }

    fn on_uploaded_bytes(&self, bytes: u32) {
        // Only this (the writer) takes from the count, so it cannot go below zero.
        if self.queued_uploads.load(Ordering::Relaxed) > 0 {
            self.queued_uploads.fetch_sub(1, Ordering::Relaxed);
        }
        self.counters
            .uploaded_bytes
            .fetch_add(bytes as u64, Ordering::Relaxed);
        self.state
            .stats
            .uploaded_bytes
            .fetch_add(bytes as u64, Ordering::Relaxed);
        self.state
            .shared
            .traffic
            .up
            .fetch_add(bytes as u64, Ordering::Relaxed);
        self.state
            .session_stats
            .counters
            .uploaded_bytes
            .fetch_add(bytes as u64, Ordering::Relaxed);
    }

    fn read_chunk(&self, chunk: &ChunkInfo, buf: &mut [u8]) -> anyhow::Result<()> {
        let generation = self.state.read_generation(chunk.piece_index);
        // The request may have waited in either upload queue. Check our current bitfield
        // again, releasing the state lock before the disk read.
        self.ensure_upload_ready(chunk)?;
        // Issue #21: a piece taken on trust is hashed first; its first block is the one read
        // for the hash.
        if self.state.verify_before_upload(chunk.piece_index, Some((chunk, &mut *buf)))? {
            self.block_read(chunk);
            return Ok(());
        }
        // Issue #37: with other blocks around it, or from memory.
        if self.state.cached.cache.enabled() {
            self.read_through_cache(chunk, generation, buf)?;
        } else {
            self.state.file_ops().read_chunk(self.addr, chunk, buf)?;
        }
        self.state.ensure_files_unchanged_since_upload_check()
    }

    fn read_chunk_cached(&self, chunk: &ChunkInfo, buf: &mut [u8]) -> anyhow::Result<bool> {
        self.read_from_cache(chunk, buf)
    }

    async fn read_chunk_hashed(
        &self,
        chunk: &ChunkInfo,
        buf: &mut [u8],
        job: DiskJob,
    ) -> anyhow::Result<Option<DiskJob>> {
        self.hash_before_read(chunk, buf, job).await
    }

    fn on_extended_handshake(&self, hs: &ExtendedHandshake<ByteBuf>) -> anyhow::Result<()> {
        self.on_first_message(false);

        // BoltTorrent: where this peer sees us. The stand-in address of one in I2P says nothing.
        if let Some(ours) = hs.yourip.as_ref().filter(|_| !crate::i2p::is_i2p_addr(&self.addr)) {
            self.state.session_stats.seen_as.lock().note(self.addr.ip(), ours.0);
        }

        if let Some(client_name) = hs.v.as_ref().and_then(format_peer_client_name) {
            self.state.shared.journal(
                Some(self.addr),
                JournalEvent::PeerClient {
                    name: client_name.as_str().into(),
                },
            );
            self.state
                .peers
                .with_live_mut(self.addr, "update peer client name", |live| {
                    live.client_name = Some(client_name);
                });
        }

        if let Some(reqq) = hs.reqq.and_then(|reqq| usize::try_from(reqq).ok())
            && reqq > 0
        {
            let request_window = reqq.min(self.state.max_request_window());
            let mut flow = self.lock_flow_control("update request window");
            if flow.request_window != request_window {
                debug!(
                    reqq,
                    request_window, "updated peer request window from extended handshake"
                );
                flow.request_window = request_window;
                self.notify_request_slots_changed();
            }
        }

        if let Some(id) = hs.m.i2p_pex.filter(|id| *id != 0)
            && self.i2p_pex_on()
            && !self.i2p_pex_started.swap(true, Ordering::Relaxed)
        {
            spawn_with_cancel(
                debug_span!(
                    parent: self.state.shared.span.clone(),
                    "sending_i2p_pex_to_peer",
                    peer = ?self.addr,
                ),
                format!(
                    "[{}][addr={}]sending_i2p_pex_to_peer",
                    self.state.shared.id, self.addr
                ),
                self.cancel_token.clone(),
                self.state
                    .clone()
                    .task_send_i2p_pex_to_peer(self.addr, self.tx.clone(), id),
            );
        }
        if !self.state.metadata.is_private() {
            self.wants_pex.store(hs.m.ut_pex.is_some_and(|id| id != 0), Ordering::Relaxed);
        }
        // Lets update outgoing Socket address for incoming connection
        // (BoltTorrent: not for an I2P peer, which is reached by its destination only).
        if self.incoming
            && !crate::i2p::is_i2p_addr(&self.addr)
            && let Some(port) = hs.port()
        {
            let peer_ip = hs.ip_addr().unwrap_or(self.addr.ip());
            let outgoing_addr = SocketAddr::new(peer_ip, port);
            self.state
                .peers
                .with_peer_mut(self.addr, "update outgoing addr", |peer| {
                    peer.call_at(outgoing_addr)
                });
            if outgoing_addr.ip() == self.addr.ip() && outgoing_addr != self.addr {
                self.state.useful_peer_is_back(outgoing_addr);
            }
        }

        Ok(())
    }

    fn should_send_bitfield(&self) -> bool {
        if self.state.torrent().options.disable_upload() {
            return false;
        }

        if self
            .state
            .peers
            .with_live(self.addr, |live| live.superseed_hidden)
            .unwrap_or(false)
        {
            // Super seeding: pieces are offered one by one instead.
            return false;
        }

        self.state.get_approx_have_bytes() > 0
    }

    fn pex_at(&self) -> Option<Instant> {
        (!self.state.metadata.is_private()).then(|| self.told.lock().next_at())
    }

    fn take_pex(&self) -> Option<WriterRequest> {
        let mut told = self.told.lock();
        if !self.wants_pex.load(Ordering::Relaxed) || !self.ut_pex_on() {
            told.later();
            return None;
        }
        told.news(&self.state.peers.reachable, self.addr).map(WriterRequest::UtPex)
    }

    fn should_transmit_have(&self, _id: ValidPieceIndex) -> bool {
        if self.state.shared.options.disable_upload() {
            return false;
        }
        // Every peer hears about the piece, also one that seems to have it and a full seed (as
        // libtorrent's default "redundant HAVE"): a peer that has sent no bitfield has nothing
        // yet, a super seed (BEP 16) learns from it that its piece arrived, and a seed that gives
        // us much and hears of nothing takes us for a client that hides its progress (issue #225;
        // PeerBanHelper bans for it, and so may BoltTorrent). A peer we super seed to hears only
        // about the pieces offered to it.
        !self
            .state
            .peers
            .with_live(self.addr, |l| l.superseed_hidden)
            .unwrap_or(true)
    }

    fn update_my_extended_handshake(
        &self,
        handshake: &mut ExtendedHandshake<ByteBuf>,
    ) -> anyhow::Result<()> {
        if self.state.metadata.is_private() || !self.ut_pex_on() {
            handshake.m.ut_pex = Some(0);
        }
        if self.i2p_pex_on() {
            handshake.m.i2p_pex = Some(crate::i2p::MY_EXTENDED_I2P_PEX);
        }
        let info_len = self.state.metadata.info_len();
        if info_len > 0
            && let Ok(len) = info_len.try_into()
        {
            handshake.metadata_size = Some(len);
        }
        // The request cap, told to the peer (libtorrent's max_allowed_in_request_queue).
        if let Some(cap) = self.max_peer_requests() {
            handshake.reqq = Some(u32::try_from(cap).unwrap_or(u32::MAX));
        }

        Ok(())
    }

    fn client_name_and_version(&self) -> &str {
        &self.client_name_and_version
    }

    fn unchoke_at_start(&self) -> bool {
        !self.state.is_peer_choked(self.addr)
    }

    fn choked_by_us(&self) -> bool {
        self.state.is_peer_choked(self.addr)
    }

    fn silence_limit(&self, waited: Duration) -> Option<Duration> {
        let owes_since = self
            .state
            .peers
            .with_live(self.addr, |live| live.oldest_request_age())
            .flatten();
        let full = self.state.peer_semaphore.available_permits() == 0;
        Some(silence_limit(waited, owes_since, full))
    }

    fn upload_still_wanted(&self, epoch: u32, chunk: &ChunkInfo) -> bool {
        self.state.upload_still_wanted(self.addr, epoch, chunk)
    }

    fn on_bep52_reply_sent(&self) {
        PeerHandler::on_bep52_reply_sent(self)
    }

    fn on_upload_dropped(&self, chunk: &ChunkInfo) {
        self.block_not_wanted(chunk);
        self.state
            .peers
            .with_live_mut(self.addr, "cancelled_uploads", |live| {
                live.cancelled_uploads.remove(chunk)
            });
        // Only the writer takes from the count, so it cannot go below zero.
        if self.queued_uploads.load(Ordering::Relaxed) > 0 {
            self.queued_uploads.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl PeerHandler {
    fn on_peer_died(self, error: Option<crate::Error>) -> crate::Result<()> {
        let peers = &self.state.peers;
        let handle = self.addr;
        let mut pe = match peers.states.get_mut(&handle) {
            Some(peer) => TimedExistence::new(peer, "on_peer_died"),
            None => {
                warn!(
                    id = self.state.shared.id,
                    info_hash = ?self.state.shared.info_hash,
                    addr=?handle,
                    "bug: peer not found in table. Forgetting it forever"
                );
                return Ok(());
            }
        };
        let prev = pe.value_mut().take_state(peers);
        let since = call_back::since(&prev);
        // BoltTorrent (issue #37): the connection's end in the journal.
        if matches!(prev, PeerState::Live(_) | PeerState::Connecting(_)) {
            let refused = || {
                let session = self.state.shared.session.upgrade();
                session.is_some_and(|s| s.is_blocked(handle.ip()))
            };
            let why = PeerEnd::of(error.as_ref(), &refused);
            let event = match &prev {
                PeerState::Live(_) => JournalEvent::PeerLeft { why },
                _ => JournalEvent::PeerNotReached { why },
            };
            self.state.shared.journal(Some(handle), event);
        }

        match prev {
            PeerState::Connecting(_) => {}
            PeerState::Live(live) => {
                let mut g = self.state.lock_write("mark_chunk_requests_canceled");

                // Release all pieces owned by this peer (fixes the bug where pieces
                // could be in both queue_pieces AND inflight_pieces after peer death)
                let released = g.get_pieces_mut()?.release_pieces_owned_by(self.addr);
                if released > 0 {
                    trace!(
                        "peer dead, released {} in-flight pieces back to queue",
                        released
                    );
                }

                // Also handle any active chunk-level inflight requests.
                let mut had_inflight = false;
                for req in live.inflight_requests() {
                    had_inflight = true;
                    trace!(
                        "peer dead, marking chunk request cancelled, index={}, chunk={}",
                        req.piece_index.get(),
                        req.chunk_index
                    );
                }

                if released > 0 || had_inflight {
                    self.state.new_pieces_notify.notify_waiters();
                }
            }
            PeerState::NotNeeded => {
                // Restore it as std::mem::take() replaced it above.
                pe.value_mut().set_state(PeerState::NotNeeded, peers);
                return Ok(());
            }
            s @ PeerState::Queued | s @ PeerState::Dead => {
                warn!(
                    id = self.state.shared.id,
                    info_hash = ?self.state.shared.info_hash,
                    addr = ?handle,
                    "bug: peer was in a wrong state {s:?}, ignoring it forever"
                );
                // Prevent deadlocks.
                drop(pe);
                self.state.peers.drop_peer(handle);
                return Ok(());
            }
        };

        if error.is_some() {
            self.counters.errors.fetch_add(1, Ordering::Relaxed);
        }

        // BoltTorrent (issue #51): a useful peer is called back, whoever had connected to whom and
        // also when the torrent is finished.
        match self.state.useful_peer_lost(pe.value(), since, error.as_ref()) {
            call_back::AfterLoss::CalledAt(addr) => {
                pe.value_mut().set_state(PeerState::Dead, peers);
                // Prevent deadlocks.
                drop(pe);
                if addr != handle {
                    self.state.known_by_call_address(handle, addr);
                }
                return Ok(());
            }
            call_back::AfterLoss::LetGo => {
                // Prevent deadlocks.
                drop(pe);
                self.state.peers.drop_peer(handle);
                return Ok(());
            }
            call_back::AfterLoss::AsOthers => {}
        }

        if error.is_none() {
            trace!("peer died without errors, not re-queueing");
            pe.value_mut().set_state(PeerState::NotNeeded, peers);
            return Ok(());
        }

        if self.state.is_finished_and_no_active_streams() {
            debug!("torrent finished, not re-queueing");
            pe.value_mut().set_state(PeerState::NotNeeded, peers);
            return Ok(());
        }

        pe.value_mut().set_state(PeerState::Dead, peers);

        if self.incoming {
            // do not retry incoming peers
            debug!(
                peer = handle.to_string(),
                "incoming peer died, not re-queueing"
            );
            return Ok(());
        }

        let backoff = pe.value_mut().stats.backoff.next();

        // Prevent deadlocks.
        drop(pe);

        if let Some(dur) = backoff {
            if cfg!(feature = "_disable_reconnect_test") {
                return Ok(());
            }
            self.state.retry_in(handle, dur);
        } else {
            debug!("dropping peer, backoff exhausted");
            self.state.peers.drop_peer(handle);
        };
        Ok(())
    }

    /// BoltTorrent: whether this peer should still ask for `chunk` of the piece it was given.
    fn block_need(&self, chunk: &ChunkInfo) -> crate::Result<BlockNeed> {
        let g = self.state.lock_read("block_need");
        Ok(g.get_pieces()?.block_need(self.addr, chunk))
    }

    /// Acquire a piece for this peer: try steal (10x) → reserve → steal (3x).
    ///
    /// Returns the piece index to download, or None if no pieces are available.
    fn acquire_next_piece(&self) -> crate::Result<Option<ValidPieceIndex>> {
        if self.is_choked() {
            debug!("we are choked, can't acquire piece");
            return Ok(None);
        }

        // Steal info to process after releasing the peer lock
        let mut steal_info: Option<(SocketAddr, ValidPieceIndex)> = None;
        // BoltTorrent (issue #121): of files that cannot be written to now.
        let held = self.state.unwritable.held();

        let result = self
            .state
            .peers
            .with_live_mut(self.addr, "acquire_next_piece", |live| {
                let mut g = self.state.lock_write("acquire_next_piece");

                let bf = &live.bitfield;
                // Extract references to disjoint fields
                let TorrentStateLocked {
                    pieces,
                    file_priorities,
                    ..
                } = &mut **g;
                let pieces = pieces.as_mut().ok_or(Error::ChunkTrackerEmpty)?;
                let result = pieces.acquire_piece(AcquireRequest {
                    peer: self.addr,
                    peer_avg_time: self.time_of_a_piece(),
                    priority_pieces: self.state.streams.iter_next_pieces(&self.state.lengths),
                    file_priorities,
                    file_infos: &self.state.metadata.file_infos,
                    peer_has_piece: |p| {
                        bf.get(p.get() as usize).map(|v| *v) == Some(true) && !unwritable::is_held(&held, p)
                    },
                    can_steal: |p| {
                        self.state.piece_lock(p).try_write().is_some()
                    },
                });

                match result {
                    AcquireResult::Reserved(piece) => {
                        trace!("reserved piece {}", piece);
                        Ok(Some(piece))
                    }
                    AcquireResult::Stolen { piece, from_peer } => {
                        debug!("stole piece {} from {}", piece, from_peer);
                        // Store steal info to process after releasing peer lock to avoid deadlock
                        steal_info = Some((from_peer, piece));
                        Ok(Some(piece))
                    }
                    AcquireResult::NoneAvailable => Ok(None),
                }
            })
            .transpose()
            .map(|r| r.flatten());

        // Process steal notification outside the peer lock to avoid deadlock
        if let Some((from_peer, piece)) = steal_info {
            self.state.peers.on_steal(from_peer, self.addr, piece);
        }

        result
    }

    fn ensure_upload_ready(&self, chunk: &ChunkInfo) -> anyhow::Result<()> {
        if !self
            .state
            .lock_read("is_chunk_ready_to_upload")
            .get_chunks()?
            .is_chunk_ready_to_upload(chunk)
        {
            bail!("got request for a chunk that is not ready to upload. chunk {chunk:?}");
        }
        Ok(())
    }

    fn on_download_request(&self, request: Request) -> anyhow::Result<()> {
        if self.state.torrent().options.disable_upload() {
            anyhow::bail!("upload disabled, but peer requested a piece")
        }

        let piece_index = match self.state.lengths.validate_piece_index(request.index) {
            Some(p) => p,
            None => {
                anyhow::bail!(
                    "received {:?}, but it is not a valid chunk request (piece index is invalid). Ignoring.",
                    request
                );
            }
        };

        let chunk_info = match self.state.lengths.chunk_info_from_received_data(
            piece_index,
            request.begin,
            request.length,
        ) {
            Some(d) => d,
            None => {
                anyhow::bail!(
                    "received {:?}, but it is not a valid chunk request (chunk data is invalid). Ignoring.",
                    request
                );
            }
        };

        self.ensure_upload_ready(&chunk_info)?;

        // BoltTorrent upload slots: a choked peer's requests are dropped (BEP 3). Without the
        // fast extension (BEP 6, not negotiated by this client) there is no reject message.
        let Some(epoch) = self.state.upload_epoch(self.addr) else {
            trace!("request from a choked peer, dropped");
            return Ok(());
        };
        // BoltTorrent: the cap on the requests one peer may have waiting with us.
        if let Some(cap) = self.max_peer_requests()
            && self.queued_uploads.load(Ordering::Relaxed) >= cap
        {
            trace!(cap, "too many requests waiting from this peer, dropped");
            return Ok(());
        }
        self.queued_uploads.fetch_add(1, Ordering::Relaxed);
        self.block_asked(&chunk_info);
        // Asked for again after a cancel.
        self.state
            .peers
            .with_live_mut(self.addr, "cancelled_uploads", |live| {
                live.cancelled_uploads.remove(&chunk_info)
            });

        if self.rate_unlimited() {
            // BoltTorrent: "apply rate limit to µTP / to peers on LAN" is off for this peer.
            self.tx
                .send(WriterRequest::ReadChunkRequest(chunk_info, epoch))
                .ok()
                .context("peer writer closed")?;
            return Ok(());
        }
        self.state
            .peers
            .with_live_mut(self.addr, "last_requested_piece", |l| {
                l.last_requested_piece = Some(request.index)
            });
        let up = upload_queue::QueuedUpload { chunk: chunk_info, addr: self.addr, epoch };
        self.state.queue_upload(self.tx.clone(), up)?;
        Ok(())
    }

    /// BoltTorrent: the peer does not want a block any more (it came from another peer). rqbit sent
    /// it all the same, which costs most under an upload limit.
    fn on_cancel(&self, request: &Request) {
        let chunk = self
            .state
            .lengths
            .validate_piece_index(request.index)
            .and_then(|piece| {
                self.state.lengths.chunk_info_from_received_data(
                    piece,
                    request.begin,
                    request.length,
                )
            });
        if let Some(chunk) = &chunk {
            self.block_not_wanted(chunk);
        }
        let waiting = self.queued_uploads.load(Ordering::Relaxed);
        self.state
            .peers
            .with_live_mut(self.addr, "cancelled_uploads", |live| {
                if waiting == 0 {
                    // All that it asked for is sent: nothing to cancel.
                    live.cancelled_uploads.clear();
                } else if let Some(chunk) = chunk
                    && live.cancelled_uploads.len() < waiting
                {
                    live.cancelled_uploads.insert(chunk);
                }
            });
    }

    /// BoltTorrent: the session's peer rules exempt this peer from the rate limits.
    fn rate_unlimited(&self) -> bool {
        self.state.shared.session.upgrade().is_some_and(|s| {
            s.peer_rules
                .unlimited(self.addr.ip(), self.utp.load(Ordering::Relaxed))
        })
    }

    /// BoltTorrent: the headers of the messages count against the limits.
    fn counts_overhead(&self) -> bool {
        self.state.shared.session.upgrade().is_some_and(|s| s.peer_rules.count_overhead())
    }

    /// BoltTorrent (issue #158): `bytes` of a block came from this peer; waits until the download
    /// limits have let them in.
    async fn wait_for_limits(&self, bytes: u32) {
        if self.rate_unlimited() {
            return;
        }
        self.state.peers.with_live_mut(self.addr, "answered", |live| live.owed.answered(true));
        // A limit was set or lowered while much was on its way: the peer may still take it back.
        if let Some(share) = self.share_of_limits()
            && self.requested_inflight_count().is_some_and(|n| n > 2 * share + 4)
        {
            self.state
                .peers
                .with_live_mut(self.addr, "hold_requests", |live| live.hold_requests_beyond(share));
            self.on_requests_to_repeat.notify_one();
        }
        let header = if self.counts_overhead() { crate::peer_rules::PIECE_HEADER_BYTES } else { 0 };
        let Some(bytes) = NonZeroU32::new(bytes + header) else { return };
        for (limits, left) in self.state.limits().into_iter().zip(&self.portions) {
            limits.came(bytes, left).await;
        }
    }

    /// BoltTorrent: the blocks this peer may owe us under the download limits, if there are any.
    fn share_of_limits(&self) -> Option<usize> {
        if !self.state.has_download_limit() || self.rate_unlimited() {
            return None;
        }
        let silent = self.is_silent();
        self.state.limits().iter().filter_map(|l| l.share_of_a_peer(silent)).min()
    }

    /// BoltTorrent: the peer has not answered our requests yet, or not for a while.
    fn is_silent(&self) -> bool {
        self.state.peers.with_live(self.addr, |live| live.owed.is_silent()).unwrap_or(true)
    }

    /// BoltTorrent: how long a piece takes this peer, to tell from it which others are slow. When a
    /// limit makes them all slow, no piece is taken from one that only waits for its turn.
    fn time_of_a_piece(&self) -> Option<Duration> {
        let own = self.counters.average_piece_download_time()?;
        let size = self.state.lengths.default_piece_length();
        let limited = self.state.limits().iter().filter_map(|l| l.time_of_a_piece(size)).max();
        match limited {
            Some(limited) if !self.rate_unlimited() => Some(own.max(limited)),
            _ => Some(own),
        }
    }

    /// BoltTorrent: the cap on the requests one peer may have waiting with us.
    fn max_peer_requests(&self) -> Option<usize> {
        self.state
            .shared
            .session
            .upgrade()
            .map(|s| s.peer_rules.max_peer_requests())
            .filter(|&n| n > 0)
    }

    fn on_first_message(&self, is_bitfield: bool) {
        if !self.first_message_received.swap(true, Ordering::Relaxed) && !is_bitfield {
            // A peer with no pieces can omit the bitfield. Keep it unallocated until HAVE.
            self.state
                .peers
                .with_live_mut(self.addr, "on_first_message", |live| {
                    live.bitfield_known = true;
                });
            self.on_bitfield_notify.notify_waiters();
            self.state.superseed_offer_next(self.addr);
        }
    }

    fn on_have(&self, have: u32) {
        self.state
            .peers
            .with_live_mut(self.addr, "on_have", |live| {
                // If bitfield wasn't allocated yet, let's do it. Some clients start empty so they never
                // send bitfields.
                if live.bitfield.is_empty() {
                    live.bitfield = make_piece_bitfield(&self.state.lengths);
                }
                match live.bitfield.get_mut(have as usize) {
                    Some(mut v) => *v = true,
                    None => {
                        warn!(
                            id = self.state.shared.id,
                            info_hash = ?self.state.shared.info_hash,
                            addr = ?self.addr,
                            "received have {} out of range",
                            have
                        );
                        return;
                    }
                };
                let total_pieces = self.state.lengths.total_pieces() as usize;
                trace!("updated bitfield with have={}", have);
                self.state.peers.update_seeder_flag(live, total_pieces);
                if live.seeder {
                    debug!("peer has full torrent");
                }
            });
        self.on_bitfield_notify.notify_waiters();
        self.state.superseed_on_have(self.addr, have);
    }

    fn on_bitfield(&self, bitfield: ByteBufOwned) -> anyhow::Result<()> {
        if bitfield.as_ref().len() != self.state.lengths.piece_bitfield_bytes() {
            anyhow::bail!(
                "dropping peer as its bitfield has unexpected size. Got {}, expected {}",
                bitfield.as_ref().len(),
                self.state.lengths.piece_bitfield_bytes(),
            );
        }
        let bf = BF::from_boxed_slice(bitfield.0.to_vec().into_boxed_slice());
        if let Some(true) = bf
            .get(..self.state.lengths.total_pieces() as usize)
            .map(|s| s.all())
        {
            debug!("peer has full torrent");
        }
        self.state
            .peers
            .update_bitfield(self.addr, bf, self.state.lengths.total_pieces() as usize);
        self.on_bitfield_notify.notify_waiters();
        self.state.superseed_offer_next(self.addr);
        Ok(())
    }

    async fn wait_for_any_notify(&self, notify: &Notify, check: impl Fn() -> bool) {
        loop {
            // To remove possibility of races, we first grab a token, then check
            // if we need it, and only if so, await.
            let notified = notify.notified();
            if check() {
                return;
            }
            notified.await;
        }
    }

    async fn wait_for_bitfield(&self) {
        self.wait_for_any_notify(&self.on_bitfield_notify, || {
            self.state
                .peers
                .with_live(self.addr, |live| !live.bitfield.is_empty())
                .unwrap_or_default()
        })
        .await;
    }

    async fn wait_for_request_slot(&self) {
        loop {
            let Some(notify) = self.request_slots_changed() else {
                return;
            };
            let notified = notify.notified();
            if self.can_send_request() {
                return;
            }
            notified.await;
        }
    }

    /// BoltTorrent (issue #158): waits until the limits let us ask for a block. The block itself is
    /// paid for when it comes (`wait_for_limits`). True: the limits are not for this peer.
    async fn wait_to_ask(&self, chunk: &ChunkInfo) -> bool {
        if !self.state.has_limits() {
            return false;
        }
        if self.rate_unlimited() {
            return true;
        }
        let size = NonZeroU32::new(chunk.size).unwrap();
        let silent = self.is_silent();
        for (limits, left) in self.state.limits().into_iter().zip(&self.portions) {
            limits.ask(size, left, silent).await;
        }
        if self.counts_overhead() {
            let (torrent, session) = (&self.state.shared.ratelimits, &self.state.session_limits);
            crate::peer_rules::charge_upload(torrent, session, crate::peer_rules::REQUEST_BYTES).await;
        }
        false
    }

    /// BoltTorrent (issue #158): waits for a request slot, and gives the slots first to the requests
    /// that were made before and taken back or lost to a choke.
    async fn repeat_lost_requests(&self) -> crate::Result<()> {
        loop {
            self.wait_for_request_slot().await;
            let next = |live: &peer::LivePeerState| Some((live.next_lost_request()?, live.lost_may_still_come()));
            let Some((chunk, may_come)) = self.state.peers.with_live(self.addr, next).flatten() else {
                return Ok(());
            };
            if let Some(wait) = may_come {
                tokio::time::sleep(wait).await;
                continue;
            }
            let exempt = self.wait_to_ask(&chunk).await;
            self.wait_for_request_slot().await;
            // Lock order: peers, then state.
            let needed = self.block_need(&chunk)? == BlockNeed::Needed;
            self.state.peers.with_live_mut(self.addr, "repeat_request", |live| {
                live.owed.exempt = exempt;
                if needed {
                    live.repeat_request(chunk);
                } else {
                    live.forget_lost_request(&chunk);
                }
            });
        }
    }

    // The job of this is to request chunks and also to keep peer alive.
    // The moment this ends, the peer is disconnected.
    async fn task_peer_chunk_requester(&self) -> crate::Result<()> {
        let handle = self.addr;
        self.wait_for_bitfield().await;

        let mut update_interest = {
            let mut current = false;
            move |h: &PeerHandler, new_value: bool| -> crate::Result<()> {
                if new_value != current {
                    h.tx.send(if new_value {
                        WriterRequest::Message(Message::Interested)
                    } else {
                        WriterRequest::Message(Message::NotInterested)
                    })
                    .ok()
                    .ok_or(Error::PeerTaskDead)?;
                    current = new_value;
                    h.state
                        .peers
                        .with_live_mut(h.addr, "am_interested", |l| l.am_interested = new_value);
                }
                Ok(())
            }
        };

        loop {
            // If we have full torrent, we don't need to request more pieces.
            // However we might still need to seed them to the peer.
            if self.state.is_finished_and_no_active_streams() {
                update_interest(self, false)?;
                if self
                    .state
                    .peers
                    .is_peer_not_interested_and_has_full_torrent(
                        self.addr,
                        self.state.lengths.total_pieces() as usize,
                    )
                {
                    debug!("nothing left to do, neither of us is interested, disconnecting peer");
                    self.tx
                        .send(WriterRequest::Disconnect(Ok(())))
                        .ok()
                        .ok_or(Error::PeerTaskDead)?;
                    // wait until the receiver gets the message so that it doesn't finish with an error.
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    return Ok(());
                } else {
                    // TODO: wait for a notification of interest, e.g. update of selected files or new streams or change
                    // in peer interest.
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    continue;
                }
            }

            update_interest(self, true)?;
            aframe!(self.repeat_lost_requests()).await?;

            // Acquire a piece using the strategy: try steal (10x) → reserve → steal (3x).
            let new_piece_notify = self.state.new_pieces_notify.notified();
            // A HAVE from this peer can make a piece available too (a super seed tells
            // about its pieces only that way).
            let peer_has_more = self.on_bitfield_notify.notified();
            let next = match self.acquire_next_piece()? {
                Some(next) => next,
                None => {
                    debug!("no pieces to request");
                    tokio::select! {
                        _ = new_piece_notify => debug!("woken up, new pieces might be available"),
                        _ = peer_has_more => debug!("woken up, the peer has more pieces"),
                        _ = self.on_requests_to_repeat.notified() => debug!("woken up, requests wait to be repeated"),
                        // Half of default rw timeout not to race with it.
                        _ = tokio::time::sleep(Duration::from_secs(5)) => debug!("woken up by sleep timer"),
                    }
                    continue;
                }
            };

            for chunk in self.state.lengths.iter_chunk_infos(next) {
                aframe!(self.repeat_lost_requests()).await?;

                // BoltTorrent: the piece may have gone to another peer while this one waited,
                // and a piece taken from a peer has some of its blocks already.
                match self.block_need(&chunk)? {
                    BlockNeed::Needed => {}
                    BlockNeed::Written => continue,
                    BlockNeed::NotOurs => break,
                }

                // BoltTorrent: a peer the rules exempt is not rate limited.
                let exempt = self.wait_to_ask(&chunk).await;

                aframe!(self.wait_for_request_slot()).await;
                if self.block_need(&chunk)? == BlockNeed::NotOurs {
                    break;
                }

                match self
                    .state
                    .peers
                    .with_live_mut(handle, "add chunk request", |live| {
                        live.owed.exempt = exempt;
                        live.request_block(chunk)
                    }) {
                    Some(true) => {}
                    Some(false) => {
                        // This request was already in-flight for this peer for this chunk.
                        // This might happen in theory, but not very likely.
                        //
                        // Example:
                        // someone stole a piece from us, and then died, the piece became "needed" again, and we reserved it
                        // all before the piece request was processed by us.
                        warn!(
                            id = self.state.shared.id,
                            info_hash = ?self.state.shared.info_hash,
                            addr = ?self.addr,
                            "we already requested {:?} previously",
                            chunk
                        );
                        continue;
                    }
                    // peer died
                    None => return Ok(()),
                };
            }
        }
    }

    fn on_i_am_choked(&self) {
        self.lock_flow_control("i_am_choked = true").i_am_choked = true;
        self.set_peer_choking(true);
    }

    /// BoltTorrent: moves the requests the choke dropped, and opens the pieces of this peer to
    /// the others or closes them again.
    fn set_peer_choking(&self, choking: bool) {
        let limited = self.share_of_limits().is_some();
        let holds_pieces = self
            .state
            .lock_write("peer_choking")
            .get_pieces_mut()
            .is_ok_and(|p| p.set_choking(self.addr, choking));
        self.state
            .peers
            .with_live_mut(self.addr, "peer_choking", |l| l.set_peer_choking(choking, limited));
        if !choking && limited {
            self.on_requests_to_repeat.notify_one();
        }
        if choking && holds_pieces {
            self.state.new_pieces_notify.notify_waiters();
        }
    }

    fn on_peer_interested(&self) {
        trace!("peer is interested");
        self.state.peers.mark_peer_interested(self.addr, true);
        self.state.on_peer_interest(self.addr, true);
        self.state.superseed_offer_next(self.addr);
    }

    fn on_i_am_unchoked(&self) {
        trace!("we are unchoked");
        self.lock_flow_control("i_am_choked = false").i_am_choked = false;
        self.set_peer_choking(false);
    }

    async fn on_received_piece(&self, piece: Piece<ByteBuf<'_>>) -> anyhow::Result<()> {
        let piece_index = self
            .state
            .lengths
            .validate_piece_index(piece.index)
            .with_context(|| format!("peer sent an invalid piece {}", piece.index))?;
        let chunk_info = match self.state.lengths.chunk_info_from_received_data(
            piece_index,
            piece.begin,
            piece.len().try_into().context("bug")?,
        ) {
            Some(i) => i,
            None => {
                anyhow::bail!("peer sent us an invalid piece {:?}", piece,);
            }
        };

        // BoltTorrent (issue #158): nothing more is read from this peer until the block is paid for.
        // In a box, which a download without a limit does not need.
        if self.state.has_download_limit() {
            Box::pin(self.wait_for_limits(chunk_info.size)).await;
        }

        // Peer chunk/byte counters.
        self.counters
            .fetched_bytes
            .fetch_add(piece.len() as u64, Ordering::Relaxed);
        self.counters.fetched_chunks.fetch_add(1, Ordering::Relaxed);

        let should_process = self
            .state
            .peers
            .with_live_mut(self.addr, "inflight_requests.remove", |h| {
                match h.remove_inflight_request(&chunk_info) {
                    RemoveInflightRequestResult::Expected(waited) => {
                        self.state.on_session_counters(|c| {
                            c.request_latency_ms(u64::try_from(waited.as_millis()).unwrap_or(u64::MAX));
                            c.requests_answered(1);
                        });
                        Ok(true)
                    }
                    RemoveInflightRequestResult::LateCanceled => {
                        trace!(?piece, "peer sent us a chunk we did not ask for");
                        self.state
                            .on_session_counters(|c| c.wasted_bytes(piece.len() as u64));
                        Ok(false)
                    }
                    RemoveInflightRequestResult::Unexpected => anyhow::bail!(
                        "peer sent us a piece we did not ask. Inflight requests: {:?}. Got: {:?}",
                        h.inflight_requests_debug(),
                        piece,
                    ),
                }
            })
            .context("peer not found")??;

        if !should_process {
            return Ok(());
        }

        // This one is used to calculate download speed.
        self.state.add_fetched_bytes(piece.len() as u64);

        fn write_to_disk(
            state: &TorrentStateLive,
            addr: PeerHandle,
            counters: &AtomicPeerCounters,
            piece: &Piece<ByteBuf<'_>>,
            chunk_info: &ChunkInfo,
        ) -> anyhow::Result<()> {
            let index = piece.index;

            // If someone stole the piece by now, ignore it.
            // However if they didn't, don't let them steal it while we are writing.
            // So that by the time we are done writing AND if it was the last piece,
            // we can actually checksum etc.
            // Otherwise it might get into some weird state.
            let ppl_guard = {
                let g = state.lock_read("check_steal");

                let ppl = state.piece_lock(chunk_info.piece_index).read();

                match g.get_pieces()?.get_inflight(chunk_info.piece_index) {
                    Some(inflight) if inflight.peer == addr => {}
                    Some(inflight) => {
                        debug!(
                            "in-flight piece {} was stolen by {}, ignoring",
                            chunk_info.piece_index, inflight.peer
                        );
                        state.on_session_counters(|c| c.wasted_bytes(piece.len() as u64));
                        return Ok(());
                    }
                    None => {
                        debug!(
                            "in-flight piece {} not found. it was probably completed by someone else",
                            chunk_info.piece_index
                        );
                        state.on_session_counters(|c| c.wasted_bytes(piece.len() as u64));
                        return Ok(());
                    }
                };

                ppl
            };

            // While we hold per piece lock, noone can steal it.
            // So we can proceed writing knowing that the piece is ours now and will still be by the time
            // the write is finished.
            //

            state.on_piece_write(chunk_info.piece_index);
            if !cfg!(feature = "_disable_disk_write_net_benchmark") {
                match state.write_block(addr, piece, chunk_info) {
                    Ok(()) => state.block_written(chunk_info),
                    Err(e) => {
                        // The piece may go to another peer from here on.
                        drop(ppl_guard);
                        state.block_not_written(chunk_info, e)?;
                        state.on_session_counters(|c| c.wasted_bytes(piece.len() as u64));
                        state.give_back(addr, chunk_info.piece_index);
                        return Ok(());
                    }
                };
            }

            let full_piece_download_time = {
                let mut g = state.lock_write("mark_chunk_downloaded");
                let chunk_marking_result = g.get_pieces_mut()?.mark_chunk_downloaded(piece);
                trace!(?piece, chunk_marking_result=?chunk_marking_result);

                match chunk_marking_result {
                    Some(ChunkMarkingResult::Completed) => {
                        trace!("piece={} done, will write and checksum", piece.index);
                        // Remove from inflight to prevent others from stealing it during hash check.
                        let pieces = g.get_pieces_mut()?;
                        let mixed = pieces.is_mixed(chunk_info.piece_index);
                        pieces
                            .take_inflight(chunk_info.piece_index)
                            .map(|time| (time, mixed))
                    }
                    Some(ChunkMarkingResult::PreviouslyCompleted) => {
                        // TODO: we might need to send cancellations here.
                        debug!("piece={} was done by someone else, ignoring", piece.index);
                        state.on_session_counters(|c| c.wasted_bytes(piece.len() as u64));
                        return Ok(());
                    }
                    Some(ChunkMarkingResult::NotCompleted) => None,
                    None => {
                        anyhow::bail!(
                            "bogus data received: {:?}, cannot map this to a chunk, dropping peer",
                            piece
                        );
                    }
                }
            };

            // We don't care about per piece lock anymore, as it's removed from inflight pieces.
            // It shouldn't impact perf anyway, but dropping just in case.
            drop(ppl_guard);

            let (full_piece_download_time, mixed) = match full_piece_download_time {
                Some(t) => t,
                None => return Ok(()),
            };

            match state.check_written_piece(chunk_info.piece_index)? {
                true => {
                    // Per-peer piece counters.
                    let piece_len = state.lengths.piece_length(chunk_info.piece_index) as u64;
                    counters.on_piece_completed(piece_len, full_piece_download_time);
                    state.peers.reset_peer_backoff(addr);
                    if !mixed {
                        state.bad_senders.good_piece(addr.ip());
                    }

                    trace!(piece = index, "successfully downloaded and verified");

                    state.on_piece_verified(chunk_info.piece_index, full_piece_download_time)?;
                }
                false => {
                    warn!(
                        id = state.shared.id,
                        info_hash = ?state.shared.info_hash,
                        ?addr,
                        mixed,
                        "checksum for piece={} did not validate", index
                    );
                    state.shared.journal(
                        Some(addr),
                        JournalEvent::PieceBad {
                            piece: index,
                            mixed,
                        },
                    );
                    let piece_len = state.lengths.piece_length(chunk_info.piece_index) as u64;
                    state.on_session_counters(|c| c.wasted_bytes(piece_len));
                    state
                        .lock_write("mark_piece_broken")
                        .get_pieces_mut()?
                        .mark_piece_hash_failed(chunk_info.piece_index);
                    state.new_pieces_notify.notify_waiters();
                    if mixed {
                        // BoltTorrent: the bad block may be from the peer the piece was taken
                        // from. Whoever sent it will send a whole bad piece some day.
                        return Ok(());
                    }
                    state.useful.spoil(addr.ip());
                    let verified = state
                        .stats
                        .downloaded_and_checked_pieces
                        .load(Ordering::Relaxed);
                    if state.bad_senders.bad_piece(addr.ip(), verified)
                        && let Some(session) = state.shared.session.upgrade()
                    {
                        state.shared.journal(
                            Some(SocketAddr::new(addr.ip(), 0)),
                            JournalEvent::PeerDistrusted,
                        );
                        session.refuse_bad_sender(addr.ip());
                    }
                    return Err(crate::Error::BadData.into());
                }
            };
            Ok(())
        }

        self.state
            .shared
            .spawner
            .job(piece.len() as u64)
            .write(|| write_to_disk(&self.state, self.addr, &self.counters, &piece, &chunk_info))
            .await
            .with_context(|| format!("error processing received chunk {chunk_info:?}"))?;

        Ok(())
    }

    fn send_metadata_piece(&self, piece_id: u32) -> anyhow::Result<()> {
        let metadata = &self.state.metadata;
        let metadata_size = metadata.info_len();
        if metadata_size == 0 {
            anyhow::bail!("peer requested for info metadata but we don't have it")
        }
        let total_pieces: usize = (metadata_size as u64)
            .div_ceil(CHUNK_SIZE as u64)
            .try_into()?;

        if piece_id as usize >= total_pieces {
            bail!("piece out of bounds")
        }

        let total_size: u32 = metadata_size
            .try_into()
            .context("can't send metadata: len doesn't fit into u32")?;
        let offset = piece_id * CHUNK_SIZE;
        let end = (offset + CHUNK_SIZE).min(total_size);
        // BoltTorrent: the file may be read from the disk.
        let file = self.state.shared.spawner.block_in_place(|| metadata.torrent_file())?;
        let data = file.info_bytes.slice(offset as usize..end as usize);

        self.tx
            .send(WriterRequest::UtMetadata(UtMetadata::Data(
                UtMetadataData::from_bytes(piece_id, total_size, data.into()),
            )))
            .context("error sending UtMetadata: channel closed")?;
        Ok(())
    }

    /// BoltTorrent: whether a PEX message (of either kind: a peer uses one) may be taken from
    /// this peer now. They come once a minute (BEP 11); more than that is a flood.
    fn take_pex_message(&self) -> bool {
        let mut last = self.pex_taken_at.lock();
        let now = Instant::now();
        if last.is_some_and(|t| now.duration_since(t) < i2p_pex::MIN_INTERVAL) {
            debug!("PEX: a message too soon after the last one, ignored");
            return false;
        }
        *last = Some(now);
        true
    }

    fn on_pex_message(&self, msg: UtPex<ByteBuf<'_>>) {
        /// BEP 11: at most 50 in a message, here for each of IPv4 and IPv6.
        const MAX_TAKEN: usize = 100;
        if !self.take_pex_message() {
            return;
        }
        // The "dropped" ones are those the peer lost: no news for us.
        msg.added_peers()
            .take(MAX_TAKEN)
            .for_each(|peer| {
                self.state
                    .add_peer_if_not_seen(peer.addr)
                    .map_err(|error| {
                        warn!(
                            id = self.state.shared.id,
                            info_hash = ?self.state.shared.info_hash,
                            ?peer,
                            "failed to add peer: {error:#}"
                        );
                        error
                    })
                    .ok();
                self.state.peers.with_peer_mut(peer.addr, "pex_source", |p| {
                    p.sources |= peer::PEER_SOURCE_PEX;
                });
            });
    }

    fn is_choked(&self) -> bool {
        self.lock_flow_control("is_choked").i_am_choked
    }

    fn requested_inflight_count(&self) -> Option<usize> {
        self.state
            .peers
            .with_live(self.addr, |live| live.requested_inflight_count())
    }

    fn can_send_request(&self) -> bool {
        let (i_am_choked, request_window) = {
            let flow = self.lock_flow_control("can_send_request");
            (flow.i_am_choked, flow.request_window)
        };

        if i_am_choked {
            return false;
        }

        // BoltTorrent: under a limit every peer has a part of what may be on its way.
        let request_window = self.share_of_limits().map_or(request_window, |n| n.min(request_window));
        self.requested_inflight_count()
            .is_some_and(|requested| requested < request_window)
    }

    fn lock_flow_control(
        &self,
        reason: &'static str,
    ) -> TimedExistence<MutexGuard<'_, PeerFlowControl>> {
        TimedExistence::new(timeit(reason, || self.flow_control.lock()), reason)
    }

    fn request_slots_changed(&self) -> Option<Arc<Notify>> {
        self.state
            .peers
            .with_live(self.addr, |live| live.request_slots_changed())
    }

    fn notify_request_slots_changed(&self) {
        if let Some(notify) = self.request_slots_changed() {
            notify.notify_waiters();
        }
    }
}

fn format_peer_client_name(value: &ByteBuf<'_>) -> Option<String> {
    peer::stats::snapshot::clean_client_name(&String::from_utf8_lossy(value.as_ref()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Session, SessionOptions};

    #[tokio::test]
    async fn first_message_without_bitfield_makes_peer_progress_known() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("piece");
        std::fs::write(&file, b"piece").unwrap();
        let session = Session::new_with_opts(
            dir.path().to_owned(),
            SessionOptions {
                dht: None,
                disable_trackers: true,
                disable_local_service_discovery: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let (_, handle) = session
            .create_and_serve_torrent(&file, Default::default())
            .await
            .unwrap();
        let state = handle
            .live_wait_initializing(Duration::from_secs(5))
            .await
            .unwrap();
        let addr = "127.0.0.1:1234".parse().unwrap();
        let (tx, _rx) = crate::channel::channel();
        state.peers.add_if_not_seen(addr).unwrap();
        let counters = state
            .peers
            .with_peer_mut(addr, "test", |peer| {
                assert!(
                    peer.incoming_connection(
                        Id20::default(),
                        tx.clone(),
                        &state.peers,
                        ConnectionKind::Tcp
                    )
                    .is_ok()
                );
                peer.stats.counters().clone()
            })
            .unwrap();
        let handler = &PeerHandler {
            addr,
            incoming: true,
            on_bitfield_notify: Default::default(),
            flow_control: Mutex::new(PeerFlowControl::new(state.max_request_window())),
            state: state.clone(),
            tx,
            counters,
            first_message_received: AtomicBool::new(false),
            cancel_token: state.cancellation_token.child_token(),
            client_name_and_version: String::new(),
            utp: AtomicBool::new(false),
            queued_uploads: AtomicUsize::new(0),
            wants_pex: AtomicBool::new(false),
            told: Mutex::new(pex::Told::new()),
            i2p_pex_started: AtomicBool::new(false),
            bep52_queued: AtomicUsize::new(0),
            pex_taken_at: Mutex::new(None),
            read_ahead: state.cached.read_ahead(),
            portions: Default::default(),
            on_requests_to_repeat: Default::default(),
        };
        let text = addr.to_string();
        // The rows of the list (issue #63) and the list of peers say the same.
        let progress = || {
            let mut rows = Vec::new();
            state.each_connected_peer(|addr, progress, sent| rows.push((addr, progress, sent)));
            let all = state.per_peer_stats_snapshot(Default::default()).peers;
            assert_eq!(all.len(), 1);
            assert_eq!(rows, [(addr, all[&text].progress, all[&text].counters.uploaded_bytes)]);
            rows[0].1
        };

        assert_eq!(state.piece_availability(), [0]);
        assert_eq!(progress(), None);
        handler.on_received_message(Message::Choke).await.unwrap();
        assert_eq!(progress(), Some(0.0));
        handler.on_received_message(Message::Have(0)).await.unwrap();
        assert_eq!(progress(), Some(1.0));
        assert_eq!(state.piece_availability(), [1]);

        session.stop().await;
    }

    #[test]
    fn how_long_a_peer_may_stay_silent() {
        let s = Duration::from_secs;
        // Nothing to say: until a keep-alive is overdue, less when places are short.
        assert_eq!(silence_limit(s(0), None, false), s(150));
        assert_eq!(silence_limit(s(70), None, true), s(75));
        // It owes us blocks since the silence began.
        assert_eq!(silence_limit(s(5), Some(s(5)), false), s(60));
        assert_eq!(silence_limit(s(5), Some(s(30)), false), s(60));
        // Asked after 100 s of rightful silence: a minute from the request.
        assert_eq!(silence_limit(s(101), Some(s(1)), false), s(160));
        assert_eq!(silence_limit(s(130), Some(s(30)), true), s(160));
    }

    /// A peer refused by a new ban or blocklist is disconnected, and the piece it was
    /// downloading goes back to the queue for the other peers.
    #[tokio::test]
    async fn a_refused_peer_gives_back_the_pieces_it_had_in_flight() {
        let src = tempfile::tempdir().unwrap();
        let file = src.path().join("data.bin");
        std::fs::write(&file, vec![7u8; 256 * 1024]).unwrap();
        let created = crate::create_torrent(
            &file,
            crate::CreateTorrentOptions {
                piece_length: Some(16 * 1024),
                ..Default::default()
            },
            &crate::spawn_utils::BlockingSpawner::new(1),
        )
        .await
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let session = Session::new_with_opts(
            dir.path().to_owned(),
            SessionOptions {
                dht: None,
                disable_trackers: true,
                disable_local_service_discovery: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let handle = session
            .add_torrent(
                crate::AddTorrent::from_bytes(created.as_bytes().unwrap()),
                Some(crate::AddTorrentOptions {
                    overwrite: true,
                    ..Default::default()
                }),
            )
            .await
            .unwrap()
            .into_handle()
            .unwrap();
        let state = handle
            .live_wait_initializing(Duration::from_secs(5))
            .await
            .unwrap();
        assert!(!state.is_finished());

        let addr: SocketAddr = "127.0.0.1:1234".parse().unwrap();
        let (tx, mut rx) = crate::channel::channel();
        state.peers.add_if_not_seen(addr).unwrap();
        let counters = state
            .peers
            .with_peer_mut(addr, "test", |peer| {
                assert!(
                    peer.incoming_connection(
                        Id20::default(),
                        tx.clone(),
                        &state.peers,
                        ConnectionKind::Tcp
                    )
                    .is_ok()
                );
                peer.stats.counters().clone()
            })
            .unwrap();
        let handler = PeerHandler {
            addr,
            incoming: true,
            on_bitfield_notify: Default::default(),
            flow_control: Mutex::new(PeerFlowControl::new(state.max_request_window())),
            state: state.clone(),
            tx,
            counters,
            first_message_received: AtomicBool::new(false),
            cancel_token: state.cancellation_token.child_token(),
            client_name_and_version: String::new(),
            utp: AtomicBool::new(false),
            queued_uploads: AtomicUsize::new(0),
            wants_pex: AtomicBool::new(false),
            told: Mutex::new(pex::Told::new()),
            i2p_pex_started: AtomicBool::new(false),
            bep52_queued: AtomicUsize::new(0),
            pex_taken_at: Mutex::new(None),
            read_ahead: state.cached.read_ahead(),
            portions: Default::default(),
            on_requests_to_repeat: Default::default(),
        };
        let piece = {
            let mut g = state.lock_write("test");
            let TorrentStateLocked {
                pieces,
                file_priorities,
                ..
            } = &mut **g;
            let result = pieces.as_mut().unwrap().acquire_piece(AcquireRequest {
                peer: addr,
                peer_avg_time: None,
                priority_pieces: std::iter::empty(),
                file_priorities,
                file_infos: &state.metadata.file_infos,
                peer_has_piece: |_| true,
                can_steal: |_| true,
            });
            match result {
                AcquireResult::Reserved(piece) => piece,
                _ => panic!("no piece was reserved for the peer"),
            }
        };

        state.disconnect_peers_where(|ip| ip.is_loopback());
        assert!(matches!(
            rx.try_recv(),
            Ok(WriterRequest::Disconnect(Ok(())))
        ));
        // What the peer's task does once its writer stops on that disconnect.
        handler.on_peer_died(Some(Error::Disconnect)).unwrap();
        assert!(
            !state
                .lock_read("test")
                .get_pieces()
                .unwrap()
                .is_inflight(piece),
            "the piece went back to the queue"
        );
        assert_eq!(
            state.peers.with_peer(addr, |p| p.get_state().name()),
            Some("dead"),
            "an incoming peer is not called back"
        );

        session.stop().await;
    }
}
