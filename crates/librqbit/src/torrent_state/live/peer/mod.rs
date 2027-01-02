pub mod stats;

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::{Arc, atomic::Ordering};
use std::time::{Duration, Instant};

use librqbit_core::hash_id::Id20;
use librqbit_core::lengths::{ChunkInfo, ValidPieceIndex};
use peer_binary_protocol::{Message, Request};

use tokio::sync::Notify;
use tracing::debug;

use crate::channel::{Receiver, Sender, channel};
use crate::limits::{FOR_THE_SILENT, Owed};
use crate::peer_connection::WriterRequest;
use crate::stream_connect::ConnectionKind;
use crate::type_aliases::BF;

use super::PeerStates;

pub(crate) type InflightRequest = ChunkInfo;
pub(crate) type PeerRx = Receiver<WriterRequest>;
pub(crate) type PeerTx = Sender<WriterRequest>;

#[derive(Debug)]
pub(crate) struct Peer {
    pub addr: SocketAddr,
    state: PeerState,
    pub stats: stats::atomic::PeerStats,
    /// Where it is called: at `addr`, at another address ([`Self::call_address`]), or nowhere.
    called_here: bool,
    called_at: Option<Box<SocketAddr>>,
    /// Where we learned of this peer outside the session's peer stream (PEX); the stream's
    /// sources are kept by the session (`Session::peer_sources`). A mask of `PEER_SOURCE_*`.
    pub sources: u8,
    /// BoltTorrent: since when we neither talk to the peer nor plan to.
    idle_since: Option<Instant>,
    /// BoltTorrent: the peer had everything when we last talked to it.
    was_seed: bool,
    /// BoltTorrent: a broken connection to it is being retried after a pause.
    pub retrying: bool,
    /// BoltTorrent: how many times it was called back with nothing coming of it, and the bytes
    /// moved until the last of them ([`Self::call_back`]).
    call_backs: u32,
    moved_before: u64,
    /// BoltTorrent (issue #51): the peer ID and the client of its last connection.
    last: Option<Box<LastMet>>,
}

#[derive(Debug)]
struct LastMet {
    id: Id20,
    client: Option<String>,
}

/// BoltTorrent (issue #158): so long after requests were taken back, and after each block that comes of them, more may
/// be on their way.
const OLD_BLOCKS_COME: Duration = Duration::from_millis(1500);

/// BoltTorrent: the least time before a peer that is named again is called back; it doubles each
/// time nothing comes of it, up to about an hour.
const CALL_BACK_AFTER: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 120 });

/// Where a peer came from, as a bit mask (qBittorrent's H, X, L flags and the tracker).
pub const PEER_SOURCE_TRACKER: u8 = 1;
pub const PEER_SOURCE_DHT: u8 = 2;
pub const PEER_SOURCE_PEX: u8 = 4;
pub const PEER_SOURCE_LSD: u8 = 8;
/// BoltTorrent: it connected to us by itself. Only in the lists of useful peers (`peer_book`).
pub const PEER_SOURCE_INCOMING: u8 = 16;

impl Peer {
    pub fn new_live_for_incoming_connection(
        addr: SocketAddr,
        peer_id: Id20,
        tx: PeerTx,
        counters: &PeerStates,
        connection_kind: ConnectionKind,
    ) -> Self {
        let live = LivePeerState::new(peer_id, tx, true, connection_kind);
        let state = PeerState::Live(Box::new(live));
        for counter in [&counters.session_stats, &counters.stats] {
            counter.inc(&state);
        }
        Self { state, ..Self::known(addr, false) }
    }

    pub fn new_with_outgoing_address(addr: SocketAddr) -> Self {
        Self::known(addr, true)
    }

    fn known(addr: SocketAddr, called_here: bool) -> Self {
        Self {
            addr,
            called_here,
            called_at: None,
            stats: Default::default(),
            state: Default::default(),
            sources: 0,
            idle_since: None,
            was_seed: false,
            retrying: false,
            call_backs: 0,
            moved_before: 0,
            last: None,
        }
    }

    /// The address we connect to it at. None: it came to us, and we do not know where it listens.
    pub fn call_address(&self) -> Option<SocketAddr> {
        self.called_at.as_deref().copied().or_else(|| self.called_here.then_some(self.addr))
    }

    pub fn call_at(&mut self, addr: SocketAddr) {
        self.called_here = addr == self.addr;
        self.called_at = (!self.called_here).then(|| Box::new(addr));
    }

    /// BoltTorrent: a tracker, the DHT or another peer names this peer again. Queues it, and
    /// returns true, if we let it go a while ago and it may want something from us, or has
    /// something for us. rqbit ignored every address it had seen before, so a finished torrent
    /// never came back to a peer whose connection broke once.
    pub(crate) fn call_back(
        &mut self,
        counters: &PeerStates,
        finished: impl FnOnce() -> bool,
    ) -> bool {
        !self.retrying && self.call_again(counters, finished)
    }

    /// The same also for one that is to be tried again later by itself.
    pub(crate) fn call_again(
        &mut self,
        counters: &PeerStates,
        finished: impl FnOnce() -> bool,
    ) -> bool {
        if !self.is_idle() {
            return false;
        }
        let moved = self.moved();
        if moved > self.moved_before {
            self.call_backs = 0;
        }
        let pause = CALL_BACK_AFTER * 2u32.pow(self.call_backs.min(5));
        if self.idle_since.is_some_and(|t| t.elapsed() < pause) || (self.was_seed && finished()) {
            return false;
        }
        self.call_backs += 1;
        self.moved_before = moved;
        self.call_at(self.addr);
        self.set_state(PeerState::Queued, counters);
        true
    }

    /// BoltTorrent: the bytes of blocks that went between us, both ways.
    pub(crate) fn moved(&self) -> u64 {
        let c = self.stats.counted();
        c.uploaded_bytes.load(Ordering::Relaxed) + c.fetched_bytes.load(Ordering::Relaxed)
    }

    /// BoltTorrent: we have connected to it at its address.
    pub(crate) fn reached(&self) -> bool {
        self.stats.counted().outgoing_connections.load(Ordering::Relaxed) > 0
    }

    /// BoltTorrent: it has connected to us.
    pub(crate) fn came_by_itself(&self) -> bool {
        self.stats.counted().incoming_connections.load(Ordering::Relaxed) > 0
    }

    /// BoltTorrent: we have been connected, whoever had connected to whom.
    pub(crate) fn was_met(&self) -> bool {
        self.reached() || self.came_by_itself()
    }

    /// BoltTorrent (issue #53): it was not called again so often in vain that only somebody who
    /// names it is a reason to try once more. The pauses reach an hour, so these are about a day.
    pub(crate) fn may_yet_answer(&self) -> bool {
        self.call_backs < 25
    }

    pub(crate) fn was_seed(&self) -> bool {
        self.was_seed
    }

    pub(crate) fn last_id(&self) -> Option<Id20> {
        Some(self.last.as_ref()?.id)
    }

    pub(crate) fn last_client(&self) -> Option<String> {
        self.last.as_ref()?.client.clone()
    }

    /// BoltTorrent (issue #51): this peer, gone from the port it had come from, as it waits at the
    /// address it is called at. Not counted in any statistics yet.
    pub(crate) fn waiting_at(self, addr: SocketAddr) -> Self {
        Self {
            addr,
            state: PeerState::Dead,
            called_here: true,
            called_at: None,
            idle_since: Some(Instant::now()),
            retrying: false,
            ..self
        }
    }

    /// BoltTorrent (issue #51): `gone` was this very peer on another port. What is known of it
    /// goes on here, unless this entry is busy with a connection.
    pub(crate) fn take_over(&mut self, gone: Self, counters: &PeerStates) {
        if !self.is_idle() {
            return;
        }
        let (all, more) = (self.stats.counters(), gone.stats.counted());
        for (all, more) in [
            (&all.uploaded_bytes, &more.uploaded_bytes),
            (&all.fetched_bytes, &more.fetched_bytes),
        ] {
            all.fetch_add(more.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        let came = more.incoming_connections.load(Ordering::Relaxed);
        all.incoming_connections.fetch_add(came, Ordering::Relaxed);
        self.sources |= gone.sources;
        self.was_seed = gone.was_seed;
        self.last = gone.last;
        self.call_at(self.addr);
        self.set_state(PeerState::Dead, counters);
    }

    /// We neither talk to the peer nor are about to.
    pub(crate) fn is_idle(&self) -> bool {
        matches!(self.state, PeerState::Dead | PeerState::NotNeeded)
    }

    /// Which idle peers to forget first when there are too many: the least worth, then the ones
    /// idle for longest.
    pub(crate) fn worth(&self) -> Option<(u8, Instant)> {
        if !self.is_idle() {
            return None;
        }
        let connected = self.reached();
        let worth = match (connected, self.was_seed && matches!(self.state, PeerState::NotNeeded)) {
            // It never answered, or it came from a port nobody can connect to.
            (false, _) => 0,
            (true, true) => 1,
            (true, false) => 2,
        };
        Some((worth, self.idle_since?))
    }

    pub(crate) fn reconnect_not_needed_peer(
        &mut self,
        counters: &PeerStates,
    ) -> Option<SocketAddr> {
        if let PeerState::NotNeeded = self.get_state() {
            match self.call_address() {
                None => None,
                Some(socket_addr) if self.addr == socket_addr => {
                    self.set_state(PeerState::Queued, counters);
                    Some(socket_addr)
                }
                Some(socket_addr) => {
                    debug!(
                        peer = %self.addr,
                        outgoing_addr = %socket_addr,
                        "peer will by retried on different address",
                    );
                    Some(socket_addr)
                }
            }
        } else {
            None
        }
    }
}

#[derive(Debug, Default)]
pub(crate) enum PeerState {
    #[default]
    // Will be tried to be connected as soon as possible.
    Queued,
    Connecting(PeerTx),
    Live(Box<LivePeerState>),
    // There was an error, and it's waiting for exponential backoff.
    Dead,
    // We don't need to do anything with the peer any longer.
    // The peer has the full torrent, and we have the full torrent, so no need
    // to keep talking to it.
    NotNeeded,
}

impl std::fmt::Display for PeerState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

impl PeerState {
    pub fn name(&self) -> &'static str {
        match self {
            PeerState::Queued => "queued",
            PeerState::Connecting(_) => "connecting",
            PeerState::Live(_) => "live",
            PeerState::Dead => "dead",
            PeerState::NotNeeded => "not needed",
        }
    }

    pub fn take_live_no_counters(self) -> Option<LivePeerState> {
        match self {
            PeerState::Live(l) => Some(*l),
            _ => None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IncomingConnectionResult {
    #[error("peer already active")]
    AlreadyActive,
}

impl Peer {
    pub fn get_state(&self) -> &PeerState {
        &self.state
    }

    pub fn take_state(&mut self, counters: &PeerStates) -> PeerState {
        self.set_state(Default::default(), counters)
    }

    pub fn destroy(self, counters: &PeerStates) {
        for counter in [&counters.session_stats, &counters.stats] {
            counter.dec(&self.state);
        }
        if let (Some(addr), PeerState::Live(..)) = (self.call_address(), &self.state) {
            counters.reachable.went(&addr);
        }
    }

    pub fn set_state(&mut self, new: PeerState, counters: &PeerStates) -> PeerState {
        for counter in [&counters.session_stats, &counters.stats] {
            counter.incdec(&self.state, &new);
        }
        if let PeerState::Live(l) = &self.state {
            self.was_seed = l.seeder;
            self.last = Some(Box::new(LastMet { id: l.peer_id, client: l.client() }));
        }
        match &new {
            PeerState::Dead | PeerState::NotNeeded => self.idle_since = Some(Instant::now()),
            _ => self.retrying = false,
        }
        if let Some(addr) = self.call_address() {
            if matches!(&self.state, PeerState::Live(..)) {
                counters.reachable.went(&addr);
            }
            if matches!(&new, PeerState::Live(..)) && self.reached() {
                counters.reachable.came(addr);
            }
        }

        std::mem::replace(&mut self.state, new)
    }

    pub fn get_live(&self) -> Option<&LivePeerState> {
        match &self.state {
            PeerState::Live(l) => Some(l),
            _ => None,
        }
    }

    pub fn get_live_mut(&mut self) -> Option<&mut LivePeerState> {
        match &mut self.state {
            PeerState::Live(l) => Some(l),
            _ => None,
        }
    }

    pub fn idle_to_connecting(&mut self, counters: &PeerStates) -> Option<(PeerRx, PeerTx)> {
        match &self.state {
            PeerState::Queued | PeerState::NotNeeded => {
                let (tx, rx) = channel();
                let tx_2 = tx.clone();
                self.set_state(PeerState::Connecting(tx), counters);
                Some((rx, tx_2))
            }
            _ => None,
        }
    }

    pub fn incoming_connection(
        &mut self,
        peer_id: Id20,
        tx: PeerTx,
        counters: &PeerStates,
        connection_kind: ConnectionKind,
    ) -> Result<(), IncomingConnectionResult> {
        if matches!(&self.state, PeerState::Connecting(..) | PeerState::Live(..)) {
            return Err(IncomingConnectionResult::AlreadyActive);
        }
        match self.take_state(counters) {
            PeerState::Queued | PeerState::Dead | PeerState::NotNeeded => {
                self.set_state(
                    PeerState::Live(Box::new(LivePeerState::new(
                        peer_id,
                        tx,
                        true,
                        connection_kind,
                    ))),
                    counters,
                );
            }
            PeerState::Connecting(..) | PeerState::Live(..) => unreachable!(),
        }
        Ok(())
    }

    pub fn connecting_to_live(
        &mut self,
        peer_id: Id20,
        counters: &PeerStates,
        conn_kind: ConnectionKind,
    ) -> Option<&mut LivePeerState> {
        if let PeerState::Connecting(_) = &self.state {
            let tx = match self.take_state(counters) {
                PeerState::Connecting(tx) => tx,
                _ => unreachable!(),
            };
            self.set_state(
                PeerState::Live(Box::new(LivePeerState::new(peer_id, tx, false, conn_kind))),
                counters,
            );
            self.get_live_mut()
        } else {
            None
        }
    }

    pub fn set_not_needed(&mut self, counters: &PeerStates) -> PeerState {
        self.set_state(PeerState::NotNeeded, counters)
    }
}

#[derive(Debug)]
pub(crate) struct LivePeerState {
    pub peer_id: Id20,
    /// BoltTorrent: since when it is connected.
    pub since: Instant,

    pub client_name: Option<String>,

    pub peer_interested: bool,

    // This is used to track the pieces the peer has.
    pub bitfield: BF,
    pub bitfield_known: bool,

    // Whether the bitfield above covers the whole torrent, i.e. the peer is a seeder.
    // Cached so that the aggregate seeder counter can be maintained on transitions
    // instead of scanning every peer's bitfield on each stats call. Kept in sync
    // with the bitfield by PeerStates::update_seeder_flag.
    pub seeder: bool,

    // When the peer sends us data this is used to track if we asked for it; with the time the
    // request went out (the request latency of the statistics).
    inflight_requests: HashMap<InflightRequest, Instant>,

    // BoltTorrent: requests the peer dropped when it choked us (BEP 3). They take no place in the
    // request window and are sent again when it unchokes us. Also those we took back because a
    // download limit was set or lowered (`hold_requests_beyond`).
    lost_requests: HashMap<InflightRequest, Instant>,
    /// BoltTorrent (issue #158): when requests were taken back, and since when no block has come that was asked for
    /// before that.
    taken_back: Option<(Instant, Instant)>,

    /// BoltTorrent (issue #158): the requests on their way, as the download limits count them.
    pub owed: Owed,

    // Bounded tolerance for chunks that arrive after we cancel requests.
    // This is intentionally approximate: we track a count instead of storing every
    // canceled chunk, so a peer is not disconnected for racing our cancel messages.
    late_cancelled_request_tolerance: u32,

    request_slots_changed: Arc<Notify>,

    // The main channel to send requests to peer.
    pub tx: PeerTx,

    pub connection_kind: ConnectionKind,

    /// The connection's payload is RC4-encrypted (MSE).
    pub encrypted: bool,

    /// Super seeding (BEP 16): this peer got no bitfield from us.
    pub superseed_hidden: bool,
    /// Super seeding: the piece we told this peer about and wait to see spread.
    pub superseed_offer: Option<ValidPieceIndex>,
    /// Super seeding: every piece we announced to this peer with HAVE.
    pub superseed_announced: HashSet<u32>,

    /// The peer connected to us.
    pub incoming: bool,
    /// We told the peer we are interested (we want pieces it has).
    pub am_interested: bool,
    /// The peer chokes us: it does not answer our requests now.
    pub peer_choking: bool,
    /// The piece the peer last asked us for.
    pub last_requested_piece: Option<u32>,
    /// BoltTorrent upload slots: we choke this peer (its requests are not served).
    pub am_choking: bool,
    /// BoltTorrent upload slots: the peer said "interested" and not "not interested" since.
    pub interested_msg: bool,
    /// BoltTorrent upload slots: how many times we choked this peer. A request is served only if
    /// no choke came between it and its turn (a choke discards outstanding requests, BEP 3).
    pub choke_epoch: u32,
    /// BoltTorrent: blocks the peer asked for and cancelled while they waited for their turn.
    pub cancelled_uploads: HashSet<ChunkInfo>,
    /// BoltTorrent (issue #225): what it takes and what it reports, once somebody looks (`takers.rs`).
    pub taker: Option<super::takers::Watch>,
}

impl LivePeerState {
    pub fn new(
        peer_id: Id20,
        tx: PeerTx,
        initial_interested: bool,
        connection_kind: ConnectionKind,
    ) -> Self {
        LivePeerState {
            peer_id,
            since: Instant::now(),
            client_name: None,
            peer_interested: initial_interested,
            bitfield: BF::default(),
            bitfield_known: false,
            seeder: false,
            inflight_requests: Default::default(),
            lost_requests: Default::default(),
            taken_back: None,
            owed: Default::default(),
            late_cancelled_request_tolerance: 0,
            request_slots_changed: Default::default(),
            tx,
            connection_kind,
            encrypted: false,
            superseed_hidden: false,
            superseed_offer: None,
            superseed_announced: HashSet::new(),
            // An incoming peer is the one that starts as interested (see the callers).
            incoming: initial_interested,
            am_interested: false,
            peer_choking: true,
            last_requested_piece: None,
            am_choking: false,
            interested_msg: false,
            choke_epoch: 0,
            cancelled_uploads: HashSet::new(),
            taker: None,
        }
    }

    /// The client by the name it gave itself, or else by its peer ID.
    pub fn client(&self) -> Option<String> {
        let by_id = || stats::snapshot::client_from_peer_id(self.peer_id);
        self.client_name.clone().or_else(by_id)
    }

    pub fn has_full_torrent(&self, total_pieces: usize) -> bool {
        self.bitfield.get(0..total_pieces).is_some_and(|s| s.all())
    }

    pub fn pieces_have(&self, total_pieces: usize) -> Option<usize> {
        if !self.bitfield_known {
            return None;
        }
        if self.bitfield.is_empty() {
            return Some(0);
        }
        Some(self.bitfield.get(..total_pieces)?.count_ones())
    }

    /// Its part of the pieces, from 0 to 1. None while it has not said.
    pub fn progress(&self, total_pieces: usize) -> Option<f32> {
        if total_pieces == 0 {
            return None;
        }
        self.pieces_have(total_pieces).map(|have| have as f32 / total_pieces as f32)
    }

    /// Adds one to the count of every piece it has. By bytes, eight counts at a time: it is asked of
    /// each connected peer for every snapshot of the list, and bit by bit that was most of its row.
    pub fn count_pieces(&self, counts: &mut [u32]) {
        if self.bitfield.len() < counts.len() {
            return;
        }
        let bytes = self.bitfield.as_raw_slice();
        let (eights, rest) = counts.as_chunks_mut::<8>();
        for (eight, byte) in eights.iter_mut().zip(bytes) {
            for (i, count) in eight.iter_mut().enumerate() {
                *count += u32::from(byte >> (7 - i) & 1);
            }
        }
        for (i, count) in rest.iter_mut().enumerate() {
            *count += u32::from(bytes[eights.len()] >> (7 - i) & 1);
        }
    }

    pub fn request_slots_changed(&self) -> Arc<Notify> {
        self.request_slots_changed.clone()
    }

    pub fn requested_inflight_count(&self) -> usize {
        self.inflight_requests.len()
    }

    /// BoltTorrent: since when the oldest unanswered request waits.
    pub fn oldest_request_age(&self) -> Option<Duration> {
        self.inflight_requests.values().min().map(|t| t.elapsed())
    }

    /// Asks the peer for a block. If it choked us a moment ago, the request waits for the
    /// unchoke (BoltTorrent). Returns false if the block was requested already.
    pub fn request_block(&mut self, chunk: ChunkInfo) -> bool {
        if self.inflight_requests.contains_key(&chunk) || self.lost_requests.contains_key(&chunk) {
            return false;
        }
        if self.peer_choking {
            self.lost_requests.insert(chunk, Instant::now());
        } else {
            self.send_request(chunk);
        }
        true
    }

    fn send_request(&mut self, chunk: ChunkInfo) {
        self.inflight_requests.insert(chunk, Instant::now());
        self.owed.set(self.inflight_requests.len());
        let _ = self.tx.send(WriterRequest::Message(Message::Request(Request {
            index: chunk.piece_index.get(),
            begin: chunk.offset,
            length: chunk.size,
        })));
    }

    /// BoltTorrent: the peer choked or unchoked us. A choke drops the requests it has not
    /// answered; rqbit kept waiting for them, with the window full of requests nobody would
    /// answer and their pieces never finished.
    ///
    /// `one_by_one`: under a download limit they are not all sent again at once, but as it allows
    /// ([`Self::next_lost_request`]).
    pub fn set_peer_choking(&mut self, choking: bool, one_by_one: bool) {
        self.peer_choking = choking;
        if choking {
            self.lost_requests.extend(self.inflight_requests.drain());
            self.owed.set(0);
        } else if !one_by_one && !self.lost_requests.is_empty() {
            let mut again: Vec<ChunkInfo> = self.lost_requests.drain().map(|(c, _)| c).collect();
            again.sort_unstable_by_key(|c| c.absolute_index);
            // A peer that kept them after all answers twice.
            self.late_cancelled_request_tolerance += u32::try_from(again.len()).unwrap_or(0);
            for chunk in again {
                self.send_request(chunk);
            }
        }
        self.request_slots_changed.notify_waiters();
    }

    /// BoltTorrent (issue #158): takes back all requests but the `keep` oldest, to be made again when
    /// the download limit has room for them. A block that comes all the same is taken.
    pub fn hold_requests_beyond(&mut self, keep: usize) {
        let mut asked: Vec<_> = self.inflight_requests.iter().map(|(c, t)| (*t, c.absolute_index, *c)).collect();
        asked.sort_unstable_by_key(|(t, index, _)| (*t, *index));
        if asked.len() > keep {
            let now = Instant::now();
            self.taken_back = Some((now, now));
        }
        for (sent, _, chunk) in asked.into_iter().skip(keep) {
            self.inflight_requests.remove(&chunk);
            self.lost_requests.insert(chunk, sent);
            let _ = self.tx.send(WriterRequest::Message(Message::Cancel(Request {
                index: chunk.piece_index.get(),
                begin: chunk.offset,
                length: chunk.size,
            })));
        }
        self.owed.set(self.inflight_requests.len());
    }

    /// Under a download limit, every few seconds: a peer that does not answer keeps only as many
    /// requests as one that has not answered yet, for the others to have the rest.
    pub fn look_for_silence(&mut self, after: Duration) {
        let waits = self.oldest_request_age().is_some_and(|age| age >= after);
        if !self.owed.exempt && self.owed.look(waits) && waits {
            self.hold_requests_beyond(FOR_THE_SILENT);
        }
    }

    /// How long to wait before they are made again. A fast peer had sent the blocks of many before it heard of our
    /// cancel: they are on their way, and asked for now they would come twice and use up the limit twice.
    pub fn lost_may_still_come(&self) -> Option<Duration> {
        let (_, since) = self.taken_back?;
        if self.owed.is_paying() {
            return Some(OLD_BLOCKS_COME);
        }
        OLD_BLOCKS_COME.checked_sub(since.elapsed()).filter(|d| !d.is_zero())
    }

    /// The first of the requests that wait to be made again.
    pub fn next_lost_request(&self) -> Option<ChunkInfo> {
        self.lost_requests.keys().min_by_key(|c| c.absolute_index).copied()
    }

    /// Makes it again, if it still waits and the peer does not choke us.
    pub fn repeat_request(&mut self, chunk: ChunkInfo) {
        if !self.peer_choking && self.lost_requests.remove(&chunk).is_some() {
            // A peer that kept it after all answers twice.
            self.late_cancelled_request_tolerance += 1;
            self.send_request(chunk);
        }
    }

    /// Nobody needs its block any more, which may still come.
    pub fn forget_lost_request(&mut self, chunk: &ChunkInfo) {
        if self.lost_requests.remove(chunk).is_some() {
            self.late_cancelled_request_tolerance += 1;
        }
    }

    pub fn remove_inflight_request(&mut self, chunk: &ChunkInfo) -> RemoveInflightRequestResult {
        self.owed.answered(false);
        if let Some(sent) = self
            .inflight_requests
            .remove(chunk)
            .or_else(|| self.lost_requests.remove(chunk))
        {
            match &mut self.taken_back {
                Some((at, since)) if sent <= *at => *since = Instant::now(),
                // Blocks come in the order they were asked for: after this one nothing older does.
                over => *over = None,
            }
            self.owed.set(self.inflight_requests.len());
            self.request_slots_changed.notify_waiters();
            return RemoveInflightRequestResult::Expected(sent.elapsed());
        }

        if self.late_cancelled_request_tolerance > 0 {
            // This may be any unexpected chunk, not necessarily the exact canceled
            // one, but the tolerance is bounded by cancels we sent.
            self.late_cancelled_request_tolerance -= 1;
            RemoveInflightRequestResult::LateCanceled
        } else {
            RemoveInflightRequestResult::Unexpected
        }
    }

    pub fn cancel_inflight_requests_for_piece(&mut self, piece: ValidPieceIndex) {
        let tx = &self.tx;
        let late_cancelled_request_tolerance = &mut self.late_cancelled_request_tolerance;
        let before = self.inflight_requests.len();
        self.inflight_requests.retain(|req, _| {
            if req.piece_index == piece {
                let _ = tx.send(WriterRequest::Message(Message::Cancel(Request {
                    index: piece.get(),
                    begin: req.offset,
                    length: req.size,
                })));
                *late_cancelled_request_tolerance += 1;
                false
            } else {
                true
            }
        });

        if self.inflight_requests.len() != before {
            self.owed.set(self.inflight_requests.len());
            self.request_slots_changed.notify_waiters();
        }

        let lost = self.lost_requests.len();
        self.lost_requests.retain(|req, _| req.piece_index != piece);
        // Their blocks may still be on the way.
        self.late_cancelled_request_tolerance +=
            u32::try_from(lost - self.lost_requests.len()).unwrap_or(0);
    }

    pub fn inflight_requests(&self) -> impl Iterator<Item = &InflightRequest> {
        self.inflight_requests.keys()
    }

    pub fn inflight_requests_debug(&self) -> Vec<&InflightRequest> {
        self.inflight_requests.keys().collect()
    }
}

pub(crate) enum RemoveInflightRequestResult {
    /// With how long the request waited for its answer.
    Expected(Duration),
    LateCanceled,
    Unexpected,
}

#[cfg(test)]
mod tests {
    use super::*;
    use librqbit_core::lengths::Lengths;

    /// The blocks the peer is asked for, from what was queued to it.
    /// Issue #158: a limit takes requests back, and the peer had sent some of their blocks before it heard of it.
    #[test]
    fn what_was_taken_back_waits_until_the_old_blocks_are_in() {
        let (tx, mut rx) = channel();
        let mut live = LivePeerState::new(Id20::new([0; 20]), tx, false, ConnectionKind::Tcp);
        live.set_peer_choking(false, true);
        for i in 0..5 {
            assert!(live.request_block(block(i)));
        }
        assert_eq!(live.lost_may_still_come(), None);
        live.hold_requests_beyond(2);
        assert_eq!((live.requested_inflight_count(), requested(&mut rx).len()), (2, 5));
        let quiet = |live: &mut LivePeerState| live.taken_back.as_mut().unwrap().1 -= OLD_BLOCKS_COME;
        assert!(live.lost_may_still_come().is_some(), "nobody knows yet what is on its way");
        quiet(&mut live);
        assert_eq!(live.lost_may_still_come(), None);
        // One of those taken back comes all the same: there may be more.
        assert!(matches!(live.remove_inflight_request(&block(2)), RemoveInflightRequestResult::Expected(_)));
        assert!(live.lost_may_still_come().is_some());
        quiet(&mut live);
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(live.next_lost_request(), Some(block(3)));
        live.repeat_request(block(3));
        assert_eq!(requested(&mut rx), vec![3]);
        // The answer to a newer request: whatever was older is in, or never comes.
        live.remove_inflight_request(&block(3));
        assert!(live.taken_back.is_none() && live.next_lost_request() == Some(block(4)));
        assert_eq!(live.late_cancelled_request_tolerance, 1);
    }

    /// The one block of piece `i`.
    fn block(i: u32) -> ChunkInfo {
        let lengths = Lengths::new(16384 * 8, 16384).unwrap();
        let p = lengths.validate_piece_index(i).unwrap();
        lengths.iter_chunk_infos(p).next().unwrap()
    }

    fn requested(rx: &mut PeerRx) -> Vec<u32> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter_map(|m| match m {
                WriterRequest::Message(Message::Request(r)) => Some(r.index),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn requests_lost_to_a_choke_are_sent_again() {
        let chunk = block;
        let (tx, mut rx) = channel();
        let mut live = LivePeerState::new(Id20::new([0; 20]), tx, false, ConnectionKind::Tcp);
        live.set_peer_choking(false, false);
        for i in 0..5 {
            assert!(live.request_block(chunk(i)));
        }
        assert_eq!(requested(&mut rx), vec![0, 1, 2, 3, 4]);

        live.set_peer_choking(true, false);
        assert_eq!(live.requested_inflight_count(), 0, "the window is free");
        assert!(live.oldest_request_age().is_none());
        // A block that was on the way is taken.
        assert!(matches!(
            live.remove_inflight_request(&chunk(0)),
            RemoveInflightRequestResult::Expected(_)
        ));
        // Another peer took piece 1; its block may still come.
        live.cancel_inflight_requests_for_piece(chunk(1).piece_index);
        assert!(matches!(
            live.remove_inflight_request(&chunk(1)),
            RemoveInflightRequestResult::LateCanceled
        ));
        // A request made while the choke was on its way waits too.
        assert!(live.request_block(chunk(5)));
        assert!(!live.request_block(chunk(2)));
        assert!(requested(&mut rx).is_empty());

        live.set_peer_choking(false, false);
        assert_eq!(requested(&mut rx), vec![2, 3, 4, 5]);
        assert_eq!(live.requested_inflight_count(), 4);
        // Answered twice: once for the old request, once for the new one.
        assert!(matches!(
            live.remove_inflight_request(&chunk(2)),
            RemoveInflightRequestResult::Expected(_)
        ));
        assert!(matches!(
            live.remove_inflight_request(&chunk(2)),
            RemoveInflightRequestResult::LateCanceled
        ));
    }

    #[test]
    fn peer_piece_count_requires_a_bitfield_and_ignores_padding() {
        let (tx, _) = channel();
        let mut live = LivePeerState::new(Id20::new([0; 20]), tx, false, ConnectionKind::Tcp);
        assert_eq!(live.pieces_have(10), None);

        live.bitfield = BF::from_boxed_slice(Box::new([0, 0]));
        assert_eq!(live.pieces_have(10), None);
        live.bitfield_known = true;
        assert_eq!(live.pieces_have(10), Some(0));
        live.bitfield = BF::from_boxed_slice(Box::new([0xff, 0xff]));
        assert_eq!(live.pieces_have(10), Some(10));
    }

    /// Issue #63: counted by bytes, the pieces are those of the bits, whatever their number and
    /// whatever stands behind the last one.
    #[test]
    fn the_pieces_of_a_peer_are_counted_as_its_bits_say() {
        let (tx, _) = channel();
        let mut live = LivePeerState::new(Id20::new([0; 20]), tx, false, ConnectionKind::Tcp);
        let mut counts = vec![3; 5];
        live.count_pieces(&mut counts);
        assert_eq!(counts, [3; 5], "it has not said");
        for total in [1usize, 7, 8, 9, 16, 23, 600, 1501] {
            let bytes: Vec<u8> = (0..total.div_ceil(8)).map(|i| (i * 151 + 89).to_le_bytes()[0]).collect();
            live.bitfield = BF::from_boxed_slice(bytes.into_boxed_slice());
            let mut counts = vec![2; total];
            live.count_pieces(&mut counts);
            let by_bits: Vec<u32> = live.bitfield[..total].iter().map(|b| 2 + u32::from(*b)).collect();
            assert_eq!(counts, by_bits, "{total} pieces");
        }
    }
}
