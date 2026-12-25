//! BoltTorrent: what the DHT tells about itself (issue #37) and the search for one torrent's peers
//! started by hand.
//!
//! A lookup is one info hash in one address family: a torrent asks the IPv4 and the IPv6 tables
//! apart, and a hybrid torrent asks for its v1 hash and its truncated v2 hash. A torrent on a
//! dual-stack session is then two lookups, a hybrid one four.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering},
    },
    task::{Context, Poll},
    time::{Duration, Instant},
};

use futures::task::AtomicWaker;
use librqbit_core::hash_id::Id20;
use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::{
    Notify,
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};

use crate::rounds::Schedule;

/// The shortest time between two searches of one torrent started by hand: clicks before it are
/// taken as the same search.
pub const MANUAL_SEARCH_GAP: Duration = Duration::from_secs(20);

/// The most searches started by hand that ask at one time: each asks up to hundreds of nodes, and
/// a click on "all torrents" must not become a flood.
pub const MANUAL_SEARCHES_AT_ONCE: usize = 16;

/// What a search started by hand did (`DhtState::search_now`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum SearchNow {
    /// A round was started in this many lookups.
    Started { lookups: usize },
    /// A round of this torrent is still asking nodes: the click joins it.
    Running,
    /// The last search by hand was a moment ago; the next one may start after this.
    TooSoon { wait_secs: u64 },
    /// `MANUAL_SEARCHES_AT_ONCE` searches by hand are asking already.
    TooMany,
    /// The routing tables are empty: there is nobody to ask yet.
    NoNodes,
    /// The DHT is not looking for this hash (a private torrent, one that is not running).
    NotSearching,
}

/// The counters of one DHT (`DhtStats`).
#[derive(Default)]
pub(crate) struct Counters {
    pub sent_bytes: AtomicU64,
    pub sent_packets: AtomicU64,
    pub received_bytes: AtomicU64,
    pub received_packets: AtomicU64,
    /// Rounds of get_peers started, in all lookups.
    pub rounds: AtomicU64,
    /// Of them, started by hand.
    pub manual_rounds: AtomicU64,
    /// Lookups that are asking nodes now.
    pub running: AtomicUsize,
}

impl Counters {
    pub fn sent(&self, bytes: usize) {
        self.sent_bytes.fetch_add(bytes as u64, Ordering::Relaxed);
        self.sent_packets.fetch_add(1, Ordering::Relaxed);
    }

    pub fn received(&self, bytes: usize) {
        self.received_bytes
            .fetch_add(bytes as u64, Ordering::Relaxed);
        self.received_packets.fetch_add(1, Ordering::Relaxed);
    }
}

/// The peers a search started by hand finds, an address as often as nodes name it. It ends when
/// the last lookup of the search has heard everybody out, or stopped with its torrent.
pub struct FoundByHand(UnboundedReceiver<SocketAddr>);

impl FoundByHand {
    pub async fn next(&mut self) -> Option<SocketAddr> {
        self.0.recv().await
    }
}

/// One of the `MANUAL_SEARCHES_AT_ONCE` places, given back when the search ends.
struct Place(Arc<AtomicUsize>);

impl Drop for Place {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Held by every lookup of a search started by hand for as long as its round asks.
#[derive(Clone)]
pub(crate) struct ByHand {
    found: UnboundedSender<SocketAddr>,
    /// A person asked for it, and not the program for a slow download (issue #53).
    pub by_person: bool,
    _place: Arc<Place>,
}

/// What a round of a lookup has found so far.
pub(crate) struct Round {
    found: HashSet<SocketAddr>,
    by_hand: Option<ByHand>,
}

impl Round {
    pub fn new(by_hand: Option<ByHand>) -> Self {
        Self { found: HashSet::new(), by_hand }
    }

    /// Whether nobody named this one before.
    pub fn add(&mut self, peer: SocketAddr) -> bool {
        if let Some(hand) = &self.by_hand {
            let _ = hand.found.send(peer);
        }
        self.found.insert(peer)
    }

    /// How many peers a round of the lookup's own schedule found; None for one started by hand,
    /// whose starter hears of them.
    pub fn scheduled(&self) -> Option<usize> {
        self.by_hand.is_none().then_some(self.found.len())
    }
}

/// Told after every round of a lookup that nobody started by hand: how many peers it found.
pub type RoundTold = Arc<dyn Fn(usize) + Send + Sync>;

/// One family's rounds of a peer search.
#[derive(Default)]
pub(crate) struct Family {
    /// A round asks nodes now.
    pub busy: AtomicBool,
    /// Rounds of the schedule so far.
    pub rounds: AtomicU32,
}

/// One torrent's peer search (one `RequestPeersStream`).
pub(crate) struct Search {
    pub info_hash: Id20,
    pub announce_port: Option<u16>,
    pub told: Option<RoundTold>,
    pub v4: Family,
    pub v6: Family,
    last_manual: Mutex<Option<Instant>>,
    /// What was found and the torrent has not taken yet.
    found: Mutex<VecDeque<SocketAddr>>,
    taker: AtomicWaker,
    is_over: AtomicBool,
    over: Notify,
}

impl Search {
    pub fn new(info_hash: Id20, announce_port: Option<u16>, told: Option<RoundTold>) -> Arc<Self> {
        Arc::new(Self {
            info_hash,
            announce_port,
            told,
            v4: Family::default(),
            v6: Family::default(),
            last_manual: Mutex::default(),
            found: Mutex::default(),
            taker: AtomicWaker::new(),
            is_over: AtomicBool::new(false),
            over: Notify::new(),
        })
    }

    pub fn family(&self, is_v4: bool) -> &Family {
        if is_v4 { &self.v4 } else { &self.v6 }
    }

    fn busy(&self) -> bool {
        self.v4.busy.load(Ordering::Relaxed) || self.v6.busy.load(Ordering::Relaxed)
    }

    pub fn found(&self, peer: SocketAddr) {
        self.found.lock().push_back(peer);
        self.taker.wake();
    }

    /// The next peer that was found, for the one task that asks for them.
    pub fn poll_found(&self, cx: &Context<'_>) -> Poll<SocketAddr> {
        let next = || {
            let mut found = self.found.lock();
            let peer = found.pop_front();
            if found.is_empty() {
                *found = VecDeque::new();
            }
            peer
        };
        if let Some(peer) = next() {
            return Poll::Ready(peer);
        }
        self.taker.register(cx.waker());
        next().map_or(Poll::Pending, Poll::Ready)
    }

    /// Nobody takes what is found any more.
    fn end(&self) {
        self.is_over.store(true, Ordering::Release);
        self.over.notify_waiters();
    }

    pub async fn gone(&self) {
        let mut over = std::pin::pin!(self.over.notified());
        over.as_mut().enable();
        if !self.is_over.load(Ordering::Acquire) {
            over.await;
        }
    }
}

/// The running searches by info hash.
#[derive(Default)]
pub(crate) struct Searches {
    by_hash: Mutex<HashMap<Id20, Vec<Arc<Search>>>>,
    /// Searches started by hand that ask now.
    by_hand: Arc<AtomicUsize>,
    begun: AtomicU64,
    /// Locked after `by_hash` where both are.
    pub schedule: Mutex<Schedule>,
    /// Whoever keeps the schedule (`DhtState::keep_schedule`) looks at it again.
    pub changed: Notify,
}

impl Searches {
    pub fn add(&self, search: &Arc<Search>) {
        self.by_hash.lock().entry(search.info_hash).or_default().push(search.clone());
        self.begun.fetch_add(1, Ordering::Relaxed);
        self.schedule.lock().add(search);
        self.changed.notify_one();
    }

    pub fn remove(&self, search: &Arc<Search>) {
        search.end();
        let mut map = self.by_hash.lock();
        if let Some(list) = map.get_mut(&search.info_hash) {
            list.retain(|s| !Arc::ptr_eq(s, search));
            if list.is_empty() {
                map.remove(&search.info_hash);
            }
        }
    }

    /// The network is another one: all of them ask again now.
    pub fn start_over(&self) {
        let map = self.by_hash.lock();
        self.schedule.lock().start_over(map.values().flatten());
        self.changed.notify_one();
    }

    /// How many there were so far.
    pub fn begun(&self) -> u64 {
        self.begun.load(Ordering::Relaxed)
    }

    /// Info hashes searched for.
    pub fn hashes(&self) -> usize {
        self.by_hash.lock().len()
    }

    /// Starts a round of the searches of `hash` (`families`: which tables have nodes to ask). What they
    /// find comes with `Started` only.
    pub fn search_now(
        &self,
        hash: Id20,
        families: [bool; 2],
        now: Instant,
        by_person: bool,
    ) -> (SearchNow, Option<FoundByHand>) {
        let map = self.by_hash.lock();
        let Some(list) = map.get(&hash).filter(|l| !l.is_empty()) else {
            return (SearchNow::NotSearching, None);
        };
        let lookups = families.iter().filter(|f| **f).count() * list.len();
        if lookups == 0 {
            return (SearchNow::NoNodes, None);
        }
        if list.iter().any(|s| s.busy()) {
            return (SearchNow::Running, None);
        }
        let last = list.iter().filter_map(|s| *s.last_manual.lock()).max();
        if let Some(wait) = last
            .map(|at| MANUAL_SEARCH_GAP.saturating_sub(now.saturating_duration_since(at)))
            .filter(|w| !w.is_zero())
        {
            let wait_secs = wait.as_secs_f64().ceil() as u64;
            return (SearchNow::TooSoon { wait_secs }, None);
        }
        // Counted under `by_hash`: two clicks at once cannot both take the last place.
        if self.by_hand.load(Ordering::Relaxed) >= MANUAL_SEARCHES_AT_ONCE {
            return (SearchNow::TooMany, None);
        }
        self.by_hand.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = unbounded_channel();
        let hand = ByHand {
            found: tx,
            by_person,
            _place: Arc::new(Place(self.by_hand.clone())),
        };
        let mut schedule = self.schedule.lock();
        for s in list {
            *s.last_manual.lock() = Some(now);
            for (is_v4, has_nodes) in [(true, families[0]), (false, families[1])] {
                if has_nodes {
                    schedule.add_by_hand(s.clone(), is_v4, hand.clone());
                }
            }
        }
        self.changed.notify_one();
        (SearchNow::Started { lookups }, Some(FoundByHand(rx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(b: u8) -> Arc<Search> {
        Search::new(Id20::new([b; 20]), None, None)
    }

    #[test]
    fn a_search_by_hand_wakes_only_its_own_torrent() {
        let searches = Searches::default();
        let (a, b) = (search(1), search(2));
        searches.add(&a);
        searches.add(&b);
        let now = Instant::now();
        let ask = |h, families, at| searches.search_now(Id20::new([h; 20]), families, at, true).0;
        let started = || {
            let by_hand = searches.schedule.lock().take_by_hand();
            Vec::from_iter(by_hand.iter().map(|(s, is_v4, _)| (s.info_hash.0[0], *is_v4)))
        };
        assert_eq!(ask(1, [true, false], now), SearchNow::Started { lookups: 1 });
        assert_eq!(started(), [(1, true)], "no nodes in the IPv6 table: nobody to ask");
        // clicks right after are the same search
        assert_eq!(
            ask(1, [true, false], now + Duration::from_secs(5)),
            SearchNow::TooSoon { wait_secs: 15 }
        );
        assert_eq!(
            ask(1, [true, true], now + MANUAL_SEARCH_GAP),
            SearchNow::Started { lookups: 2 }
        );
        assert_eq!(started(), [(1, true), (1, false)]);
        assert_eq!(ask(3, [true, true], now), SearchNow::NotSearching);
        assert_eq!(ask(2, [false, false], now), SearchNow::NoNodes);
        a.v6.busy.store(true, Ordering::Relaxed);
        assert_eq!(ask(1, [true, true], now + MANUAL_SEARCH_GAP * 3), SearchNow::Running);
        assert!(started().is_empty());
        searches.remove(&b);
        assert_eq!(searches.hashes(), 1);
    }

    /// "Search DHT now" on a thousand torrents starts sixteen; the next may go when one of them
    /// is done, also when its torrent stopped before the search came to its turn.
    #[tokio::test]
    async fn only_so_many_searches_by_hand_ask_at_once() {
        let searches = Searches::default();
        let all: Vec<_> = (0..30).map(search).collect();
        for s in &all {
            searches.add(s);
        }
        let now = Instant::now();
        let mut started = Vec::new();
        for s in &all {
            match searches.search_now(s.info_hash, [true, true], now, true) {
                (SearchNow::Started { lookups: 2 }, Some(found)) => started.push(found),
                (SearchNow::TooMany, None) => {}
                (other, _) => panic!("{other:?}"),
            }
        }
        assert_eq!(started.len(), MANUAL_SEARCHES_AT_ONCE);
        let more = || searches.search_now(all[20].info_hash, [true, true], now, true).0;

        // The first one's two lookups ask, one after the other ends.
        let peer: SocketAddr = "10.0.0.1:1".parse().unwrap();
        let mut asking = searches.schedule.lock().take_by_hand().into_iter();
        let mut round = || {
            let (_, _, hand) = asking.next().unwrap();
            let mut round = Round::new(Some(hand));
            assert!(round.add(peer));
            assert!(!round.add(peer), "named again");
            assert_eq!(round.scheduled(), None);
            round
        };
        drop(round());
        assert_eq!(more(), SearchNow::TooMany, "its other lookup still asks");
        drop(round());
        for _ in 0..4 {
            assert_eq!(started[0].next().await, Some(peer));
        }
        assert_eq!(started[0].next().await, None, "both are done");
        assert_eq!(more(), SearchNow::Started { lookups: 2 });

        // The second one's torrent stops before its search asked anybody.
        searches.remove(&all[1]);
        drop(asking);
        assert_eq!(started[1].next().await, None);
    }

    #[tokio::test]
    async fn what_was_found_waits_for_the_torrent() {
        let s = search(1);
        let peer = |i: u8| SocketAddr::from(([10, 0, 0, i], 1));
        s.found(peer(1));
        s.found(peer(2));
        let next = || std::future::poll_fn(|cx| s.poll_found(cx));
        assert_eq!((next().await, next().await), (peer(1), peer(2)));
        let (later, ()) = tokio::join!(next(), async {
            tokio::task::yield_now().await;
            s.found(peer(3));
        });
        assert_eq!(later, peer(3));
    }

    #[tokio::test]
    async fn a_round_hears_that_its_torrent_is_gone() {
        let searches = Searches::default();
        let s = search(1);
        searches.add(&s);
        let short = Duration::from_millis(20);
        assert!(tokio::time::timeout(short, s.gone()).await.is_err());
        let (over, ()) = tokio::join!(tokio::time::timeout(short * 100, s.gone()), async {
            tokio::task::yield_now().await;
            searches.remove(&s);
        });
        assert!(over.is_ok());
        s.gone().await;
    }
}
