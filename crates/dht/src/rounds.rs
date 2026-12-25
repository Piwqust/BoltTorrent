//! BoltTorrent: the rounds in which the DHT is asked for the peers of the torrents.
//!
//! rqbit gave every torrent two tasks of its own, one for IPv4 and one for IPv6, that slept between their rounds,
//! kept the nodes of the last one and woke every second while there was no node to ask, which with a network
//! without IPv6 is always. A list of a thousand was two thousand lookups at once, each with a hundred requests that
//! waited to be sent. Now one task has the schedule of them all, at most [`ROUNDS_AT_ONCE`] ask at a time, and of a
//! search between its rounds there is nothing but its place in the schedule ([`Schedule`]).

use std::{
    collections::BTreeMap,
    str::FromStr,
    sync::{Arc, Weak, atomic::Ordering},
    time::{Duration, Instant},
};

use futures::{StreamExt, TryFutureExt, stream::FuturesUnordered};
use librqbit_core::{hash_id::Id20, spawn_utils::spawn};
use parking_lot::{Mutex, RwLock};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc::unbounded_channel};
use tracing::{Instrument, debug, debug_span};

use crate::{
    REQUERY_INTERVAL, REQUERY_INTERVAL_LATER,
    dht::{DhtState, RecursiveRequest, RecursiveRequestCallbacksGetPeers, Request},
    search::{ByHand, Round, Search},
};

/// How many scheduled rounds ask nodes at one time. A round is over in some ten seconds, so a thousand torrents have
/// theirs within a quarter of an hour, the time between two rounds of one.
const ROUNDS_AT_ONCE: usize = 16;

/// While there is no node to ask, whether one has turned up is looked at this often.
const NOBODY_TO_ASK: Duration = Duration::from_secs(1);

/// When to ask for a torrent's peers again after `round` rounds: every minute at
/// first, then every 15 minutes, give or take, as other clients do. Every round asks up to
/// hundreds of nodes, and a hundred torrents did that each minute.
fn requery_in(round: u32) -> Duration {
    let interval = (REQUERY_INTERVAL * 2u32.pow(round.clamp(4, 8) - 4)).min(REQUERY_INTERVAL_LATER);
    interval.mul_f32(rand::random_range(0.9..1.1))
}

/// The searches of one address family that wait for their round.
#[derive(Default)]
struct Waiting {
    /// Never asked yet, or asked last in another network. The newest goes first: somebody waits for the peers of a
    /// torrent just added, while a list of thousands still has its first round.
    first: Vec<Weak<Search>>,
    /// By the time they are due; the number keeps those of one moment apart.
    later: BTreeMap<(Instant, u64), Weak<Search>>,
}

/// Which searches have their next round when.
#[derive(Default)]
pub(crate) struct Schedule {
    v4: Waiting,
    v6: Waiting,
    by_hand: Vec<(Arc<Search>, bool, ByHand)>,
    last_number: u64,
}

impl Schedule {
    fn of(&mut self, is_v4: bool) -> &mut Waiting {
        if is_v4 { &mut self.v4 } else { &mut self.v6 }
    }

    pub fn add(&mut self, search: &Arc<Search>) {
        self.v4.first.push(Arc::downgrade(search));
        self.v6.first.push(Arc::downgrade(search));
    }

    pub fn take_by_hand(&mut self) -> Vec<(Arc<Search>, bool, ByHand)> {
        std::mem::take(&mut self.by_hand)
    }

    pub fn add_by_hand(&mut self, search: Arc<Search>, is_v4: bool, hand: ByHand) {
        self.by_hand.push((search, is_v4, hand));
    }

    fn put_off(&mut self, search: &Arc<Search>, is_v4: bool, until: Instant) {
        self.last_number += 1;
        let number = self.last_number;
        self.of(is_v4).later.insert((until, number), Arc::downgrade(search));
    }

    /// Everybody anew, as if none had been asked.
    pub fn start_over<'a>(&mut self, all: impl Iterator<Item = &'a Arc<Search>>) {
        (self.v4, self.v6) = Default::default();
        for search in all {
            search.v4.rounds.store(0, Ordering::Relaxed);
            search.v6.rounds.store(0, Ordering::Relaxed);
            self.add(search);
        }
    }

    /// When the next round is due: None when nobody waits for one. `has_nodes`: whether the IPv4 and the IPv6 table
    /// have anybody to ask.
    fn next_at(&self, now: Instant, has_nodes: [bool; 2]) -> Option<Instant> {
        [&self.v4, &self.v6]
            .into_iter()
            .zip(has_nodes)
            .filter_map(|(waiting, has_nodes)| {
                let at = match waiting.later.first_key_value() {
                    _ if !waiting.first.is_empty() => now,
                    Some(((at, _), _)) => *at,
                    None => return None,
                };
                Some(if has_nodes { at } else { at.max(now + NOBODY_TO_ASK) })
            })
            .min()
    }

    /// The search whose round is due and first in turn, and its family.
    fn take(&mut self, now: Instant, has_nodes: [bool; 2]) -> Option<(Arc<Search>, bool)> {
        let families = || [true, false].into_iter().zip(has_nodes).filter(|(_, has)| *has);
        for (is_v4, _) in families() {
            // Those that are gone since are passed over.
            while let Some(search) = self.of(is_v4).first.pop() {
                if let Some(search) = search.upgrade() {
                    return Some((search, is_v4));
                }
            }
        }
        loop {
            let (key, is_v4) = families()
                .filter_map(|(is_v4, _)| Some((*self.of(is_v4).later.first_key_value()?.0, is_v4)))
                .min()?;
            if key.0 > now {
                return None;
            }
            let search = self.of(is_v4).later.remove(&key)?;
            if let Some(search) = search.upgrade() {
                return Some((search, is_v4));
            }
        }
    }
}

/// A round that asks nodes: counted (`DhtStats::lookups_running`) until it is over, however it ends.
struct Running {
    dht: Arc<DhtState>,
    search: Arc<Search>,
    is_v4: bool,
}

impl Running {
    fn new(dht: Arc<DhtState>, search: Arc<Search>, is_v4: bool) -> Self {
        search.family(is_v4).busy.store(true, Ordering::Relaxed);
        dht.counters.running.fetch_add(1, Ordering::Relaxed);
        Self { dht, search, is_v4 }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.search.family(self.is_v4).busy.store(false, Ordering::Relaxed);
        self.dht.counters.running.fetch_sub(1, Ordering::Relaxed);
    }
}

impl DhtState {
    /// Starts the rounds of all searches, each in its time.
    pub(crate) async fn keep_schedule(self: Arc<Self>) -> crate::Result<()> {
        let places = Arc::new(Semaphore::new(ROUNDS_AT_ONCE));
        let has_nodes = || [&self.routing_table_v4, &self.routing_table_v6].map(|t| t.read().len() > 0);
        loop {
            // One started by hand waits for nobody.
            let by_hand = self.searches.schedule.lock().take_by_hand();
            for (search, is_v4, hand) in by_hand {
                self.start_round(search, is_v4, Some(hand), None);
            }
            let changed = self.searches.changed.notified();
            let now = Instant::now();
            let next = self.searches.schedule.lock().next_at(now, has_nodes());
            match next {
                Some(at) if at <= now => {
                    let place = tokio::select! {
                        biased;
                        () = changed => continue,
                        place = places.clone().acquire_owned() => place.ok(),
                    };
                    let due = self.searches.schedule.lock().take(Instant::now(), has_nodes());
                    if let Some((search, is_v4)) = due {
                        self.start_round(search, is_v4, None, place);
                    }
                }
                Some(at) => tokio::select! {
                    () = changed => {}
                    () = tokio::time::sleep_until(at.into()) => {}
                },
                None => changed.await,
            }
        }
    }

    /// Asks the nodes nearest to the torrent, and those they name. Without `by_hand` it is the round of the schedule,
    /// and the next one is put into it.
    fn start_round(
        self: &Arc<Self>,
        search: Arc<Search>,
        is_v4: bool,
        by_hand: Option<ByHand>,
        place: Option<OwnedSemaphorePermit>,
    ) {
        let family = search.family(is_v4);
        let table = if is_v4 { &self.routing_table_v4 } else { &self.routing_table_v6 };
        let now = Instant::now();
        if by_hand.is_none() && family.busy.load(Ordering::Relaxed) {
            // The round before is not over: the network changed, or somebody asked by hand.
            let soon = now + REQUERY_INTERVAL / 8;
            return self.searches.schedule.lock().put_off(&search, is_v4, soon);
        }
        let nearest: Vec<_> = table
            .read()
            .sorted_by_distance_from(search.info_hash, now)
            .iter()
            .map(|n| (Some(n.id()), n.addr(), 0))
            .take(8)
            .collect();
        let count = u32::try_from(nearest.len()).unwrap_or(u32::MAX);
        if by_hand.is_none() {
            let wait = match count {
                0 => NOBODY_TO_ASK,
                // Hardly anybody is known yet.
                1..8 => REQUERY_INTERVAL / 8 * count,
                _ => requery_in(family.rounds.fetch_add(1, Ordering::Relaxed).saturating_add(1)),
            };
            self.searches.schedule.lock().put_off(&search, is_v4, now + wait);
        }
        if count == 0 {
            // The table has emptied since: nobody is asked.
            return;
        }
        self.counters.rounds.fetch_add(1, Ordering::Relaxed);
        if by_hand.as_ref().is_some_and(|h| h.by_person) {
            self.counters.manual_rounds.fetch_add(1, Ordering::Relaxed);
        }
        let span = debug_span!(parent: None, "get_peers", is_v4, info_hash = ?search.info_hash);
        // From this moment on, not from when the task gets to it: a second click finds it running.
        let running = Running::new(self.clone(), search.clone(), is_v4);
        let dht = self.clone();
        spawn(span, "get_peers", async move {
            let _place = place;
            let _running = running;
            tokio::select! {
                () = search.gone() => {}
                () = dht.ask_for_peers(&search, nearest, by_hand) => {}
            }
            Ok::<_, crate::Error>(())
        });
    }

    async fn ask_for_peers(
        self: &Arc<Self>,
        search: &Arc<Search>,
        nearest: Vec<(Option<Id20>, std::net::SocketAddr, usize)>,
        by_hand: Option<ByHand>,
    ) {
        let (node_tx, mut node_rx) = unbounded_channel();
        let request = RecursiveRequest {
            max_depth: 4,
            info_hash: search.info_hash,
            useful_nodes_limit: 256,
            request: Request::GetPeers(search.info_hash),
            dht: self.clone(),
            useful_nodes: RwLock::new(Vec::new()),
            node_tx,
            callbacks: RecursiveRequestCallbacksGetPeers {
                min_distance_to_announce: Id20::from_str("0000ffffffffffffffffffffffffffffffffffff")
                    .expect("40 digits"),
                search: search.clone(),
                round: Mutex::new(Round::new(by_hand)),
            },
        };
        let ask = |(id, addr, depth)| {
            request
                .request_one(id, addr, depth)
                .map_err(|e| debug!("error: {e:#}"))
                .instrument(debug_span!("addr", %addr))
        };
        let mut asked: FuturesUnordered<_> = nearest.into_iter().map(ask).collect();
        while asked.next().await.is_some() {
            // The nodes an answer named.
            while let Ok(node) = node_rx.try_recv() {
                asked.push(ask(node));
            }
        }
        drop(asked);
        if let Some(found) = request.callbacks.round.into_inner().scheduled()
            && let Some(told) = &search.told
        {
            told(found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search(b: u8) -> Arc<Search> {
        Search::new(Id20::new([b; 20]), None, None)
    }

    fn name(taken: Option<(Arc<Search>, bool)>) -> Option<(u8, bool)> {
        taken.map(|(search, is_v4)| (search.info_hash.0[0], is_v4))
    }

    #[test]
    fn the_rounds_grow_rare() {
        let mins = |round| (requery_in(round).as_secs_f32() / 60.).round() as u32;
        let rounds: Vec<u32> = [1, 4, 5, 6].into_iter().map(mins).collect();
        assert_eq!(rounds, [1, 1, 2, 4]);
        for round in [8, 9, 100, u32::MAX] {
            assert!((13..=17).contains(&mins(round)), "{}", mins(round));
        }
    }

    #[test]
    fn the_newest_is_asked_for_first_and_then_who_waited_longest() {
        let mut schedule = Schedule::default();
        let all: Vec<_> = (0..4).map(search).collect();
        all.iter().for_each(|s| schedule.add(s));
        let now = Instant::now();
        let v4 = [true, false];
        assert_eq!(schedule.next_at(now, v4), Some(now));
        assert_eq!(name(schedule.take(now, v4)), Some((3, true)));
        assert_eq!(name(schedule.take(now, v4)), Some((2, true)));
        let secs = |s| now + Duration::from_secs(s);
        schedule.put_off(&all[3], true, secs(60));
        schedule.put_off(&all[2], true, secs(50));
        assert_eq!(name(schedule.take(secs(70), v4)), Some((1, true)), "it was never asked for");
        assert_eq!(name(schedule.take(secs(70), v4)), Some((0, true)));
        assert_eq!(schedule.next_at(now, v4), Some(now + NOBODY_TO_ASK), "IPv6 has no nodes yet");
        let v6: Vec<_> = (0..4).filter_map(|_| name(schedule.take(now, [true, true]))).collect();
        assert_eq!(v6, [(3, false), (2, false), (1, false), (0, false)]);
        assert_eq!(schedule.next_at(now, v4), Some(secs(50)));
        assert_eq!(name(schedule.take(secs(49), v4)), None);
        assert_eq!(name(schedule.take(secs(70), v4)), Some((2, true)));
        assert_eq!(name(schedule.take(secs(70), v4)), Some((3, true)));
        assert_eq!(schedule.next_at(now, v4), None);
    }

    #[test]
    fn who_is_gone_is_passed_over_and_a_new_network_begins_anew() {
        let mut schedule = Schedule::default();
        let (a, b) = (search(1), search(2));
        schedule.add(&a);
        schedule.add(&b);
        drop(b);
        let now = Instant::now();
        let both = [true, true];
        assert_eq!(name(schedule.take(now, both)), Some((1, true)));
        a.v4.rounds.store(9, Ordering::Relaxed);
        schedule.put_off(&a, true, now + REQUERY_INTERVAL_LATER);
        assert_eq!(name(schedule.take(now, both)), Some((1, false)));
        assert_eq!(name(schedule.take(now, both)), None);
        schedule.start_over([&a].into_iter());
        assert_eq!(a.v4.rounds.load(Ordering::Relaxed), 0);
        assert_eq!(name(schedule.take(now, both)), Some((1, true)));
        assert_eq!(name(schedule.take(now, both)), Some((1, false)));
        assert_eq!(schedule.next_at(now, both), None);
    }
}
