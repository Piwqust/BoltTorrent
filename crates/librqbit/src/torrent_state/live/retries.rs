//! BoltTorrent: the peers that were lost, or never answered, by the time each is tried again. rqbit had a task asleep
//! for every one of them, and a torrent that downloads has hundreds: most of the addresses the DHT names do not answer.

use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use tracing::{debug, trace};

use crate::type_aliases::PeerHandle;

use super::{TorrentStateLive, peer::PeerState};

#[derive(Default)]
pub(super) struct Retries(Mutex<BinaryHeap<Reverse<(Instant, PeerHandle)>>>);

impl Retries {
    fn add(&self, at: Instant, addr: PeerHandle) {
        self.0.lock().push(Reverse((at, addr)));
    }

    /// When the first of them is tried.
    pub fn next(&self) -> Option<Instant> {
        self.0.lock().peek().map(|Reverse((at, _))| *at)
    }

    /// One whose time has come by `now`.
    fn take_due(&self, now: Instant) -> Option<PeerHandle> {
        let mut waiting = self.0.lock();
        let due = waiting.peek().is_some_and(|Reverse((at, _))| *at <= now);
        let Reverse((_, addr)) = due.then(|| waiting.pop())??;
        if waiting.len() < waiting.capacity() / 4 {
            waiting.shrink_to_fit();
        }
        Some(addr)
    }
}

impl TorrentStateLive {
    /// `addr`, lost a moment ago, is tried again after `pause`, unless it is back or not needed by then.
    pub(super) fn retry_in(&self, addr: PeerHandle, pause: Duration) {
        debug!(%addr, ?pause, "will be tried again");
        self.peers.with_peer_mut(addr, "retrying", |p| p.retrying = p.is_idle());
        self.retries.add(Instant::now() + pause, addr);
        self.mind_the_calls();
    }

    /// Queues those whose time has come.
    pub(super) fn retry_due(&self) -> crate::Result<()> {
        let now = Instant::now();
        while let Some(addr) = self.retries.take_due(now) {
            let lost = self.peers.with_peer_mut(addr, "dead_to_queued", |peer| match peer.get_state() {
                PeerState::Dead => {
                    peer.set_state(PeerState::Queued, &self.peers);
                    true
                }
                // It came back by itself, is queued by somebody else, or nobody needs it any more.
                state => {
                    trace!(%addr, state = state.name(), "not tried again");
                    false
                }
            });
            if lost.unwrap_or(false) {
                self.dial(addr, false)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_has_its_time() {
        let (retries, now) = (Retries::default(), Instant::now());
        let addr = |i: u8| PeerHandle::from(([10, 0, 0, i], 6881));
        let after = |secs| now + Duration::from_secs(secs);
        assert!(retries.next().is_none() && retries.take_due(after(100)).is_none());
        for (i, secs) in [(1, 30), (2, 10), (3, 20), (4, 10)] {
            retries.add(after(secs), addr(i));
        }
        assert_eq!(retries.next(), Some(after(10)));
        assert!(retries.take_due(after(9)).is_none());
        let due = |by| std::iter::from_fn(|| retries.take_due(after(by))).collect::<Vec<_>>();
        assert_eq!(due(20), [addr(2), addr(4), addr(3)]);
        assert_eq!(retries.next(), Some(after(30)));
        assert_eq!(due(30), [addr(1)]);
        assert_eq!(retries.0.lock().capacity(), 0);
    }
}
