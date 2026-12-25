//! BoltTorrent: what the peers of a torrent are told of each other (BEP 11). In rqbit each connected peer had a task of
//! its own for that, and a set of all the peers it had been told of: 40,000 addresses for a torrent with 200 of them.
//! Here the comings and goings stand in one list, each with its number, and of a peer it is known up to which number
//! it was told.

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use peer_binary_protocol::extended::ut_pex::UtPex;

use crate::type_aliases::PeerHandle;

/// Before the first message, to be sure that the peer stays.
const FIRST_AFTER: Duration = Duration::from_secs(10);
/// BEP 11: a message a minute at most, with 50 addresses that came and 50 that went.
const EVERY: Duration = Duration::from_secs(60);
const MOST: usize = 50;
/// As many of those that went are remembered. A peer that was not told in time tries one address in vain.
const GONE_KEPT: usize = 500;

/// The peers of a torrent that we are connected to at the address where anybody can reach them.
#[derive(Default)]
pub(crate) struct Reachable(Mutex<Option<Box<Lists>>>);

#[derive(Default)]
struct Lists {
    next: u64,
    here: BTreeMap<u64, PeerHandle>,
    came: HashMap<PeerHandle, u64>,
    gone: VecDeque<Gone>,
}

struct Gone {
    number: u64,
    /// The number it had come with.
    came: u64,
    addr: PeerHandle,
}

impl Lists {
    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

impl Reachable {
    pub fn came(&self, addr: PeerHandle) {
        let mut lists = self.0.lock();
        let lists = lists.get_or_insert_default();
        if !lists.came.contains_key(&addr) {
            let number = lists.number();
            lists.came.insert(addr, number);
            lists.here.insert(number, addr);
        }
    }

    pub fn went(&self, addr: &PeerHandle) {
        let mut lists = self.0.lock();
        let Some(lists) = lists.as_mut() else { return };
        let Some(came) = lists.came.remove(addr) else { return };
        lists.here.remove(&came);
        let number = lists.number();
        if lists.gone.len() == GONE_KEPT {
            lists.gone.pop_front();
        }
        lists.gone.push_back(Gone { number, came, addr: *addr });
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.0.lock().as_ref().is_none_or(|l| l.here.is_empty())
    }
}

/// What one connected peer was told.
pub(super) struct Told {
    next_at: Instant,
    /// Everybody who came, and everybody who went, up to these numbers.
    came: u64,
    gone: u64,
}

impl Told {
    pub fn new() -> Self {
        Self { next_at: Instant::now() + FIRST_AFTER, came: 0, gone: 0 }
    }

    /// When there may be something to tell.
    pub fn next_at(&self) -> Instant {
        self.next_at
    }

    /// Not now: this peer does not want to hear of others.
    pub fn later(&mut self) {
        self.next_at = Instant::now() + EVERY;
    }

    /// The news for the peer at `to`, if there are any.
    pub fn news(&mut self, reachable: &Reachable, to: SocketAddr) -> Option<UtPex<buffers::ByteBufOwned>> {
        self.later();
        let lists = reachable.0.lock();
        let lists = lists.as_deref()?;
        let may_know = |addr: &SocketAddr| *addr != to && may_know(to.ip(), addr);
        // Of a peer that was gone and is back there is nothing to say, unless this one never heard of it.
        let went = lists.gone.iter().filter(|g| g.number > self.gone && g.came <= self.came);
        let dropped: Vec<_> = went
            .filter(|g| may_know(&g.addr) && !lists.came.contains_key(&g.addr))
            .take(MOST)
            .collect();
        self.gone = if dropped.len() == MOST { dropped[MOST - 1].number } else { lists.next };
        let new = lists.here.range(self.came + 1..).filter(|(_, addr)| may_know(addr));
        let added: Vec<_> = new.take(MOST).collect();
        self.came = if added.len() == MOST { *added[MOST - 1].0 } else { lists.next };
        if added.is_empty() && dropped.is_empty() {
            return None;
        }
        Some(UtPex::from_addrs(added.iter().map(|(_, a)| **a), dropped.iter().map(|g| g.addr)))
    }
}

/// Whether the peer at `to` is told of `addr`: the addresses of our own network mean nothing outside it, and I2P peers
/// have their own message (`i2p_pex.rs`).
fn may_know(to: IpAddr, addr: &SocketAddr) -> bool {
    let to_is_local = match to {
        IpAddr::V4(a) => a.is_loopback() || a.is_private(),
        IpAddr::V6(a) => a.is_loopback() || a.is_unique_local(),
    };
    let is_local = match addr.ip() {
        IpAddr::V4(a) => a.is_loopback() || a.is_private(),
        IpAddr::V6(a) => a.is_loopback() || a.is_unicast_link_local() || a.is_unique_local(),
    };
    !crate::i2p::is_i2p_addr(addr) && (to_is_local || !is_local)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(i: u8) -> SocketAddr {
        SocketAddr::from(([93, 184, 216, i], 6881))
    }

    fn tell(told: &mut Told, of: &Reachable, to: SocketAddr) -> (Vec<u8>, Vec<u8>) {
        let last = |a: SocketAddr| match a.ip() {
            IpAddr::V4(a) => a.octets()[3],
            IpAddr::V6(_) => unreachable!(),
        };
        let Some(news) = told.news(of, to) else { return Default::default() };
        let news = news.as_borrowed();
        let mut all = (Vec::new(), Vec::new());
        all.0.extend(news.added_peers().map(|p| last(p.addr)));
        all.1.extend(news.dropped_peers().map(|p| last(p.addr)));
        all
    }

    #[test]
    fn a_peer_hears_of_each_coming_and_going_once() {
        let reachable = Reachable::default();
        let (mut one, mut other) = (Told::new(), Told::new());
        assert!(one.news(&reachable, addr(200)).is_none());
        for i in 1..=3 {
            reachable.came(addr(i));
        }
        reachable.came(addr(2));
        assert_eq!(tell(&mut one, &reachable, addr(200)), (vec![1, 2, 3], vec![]));
        assert!(one.news(&reachable, addr(200)).is_none());
        reachable.went(&addr(1));
        reachable.went(&addr(9));
        reachable.came(addr(4));
        // Gone and back between two messages.
        reachable.went(&addr(2));
        reachable.came(addr(2));
        assert_eq!(tell(&mut one, &reachable, addr(200)), (vec![4, 2], vec![1]));
        // One that comes now hears only of those who are here, and never of itself.
        assert_eq!(tell(&mut other, &reachable, addr(3)), (vec![4, 2], vec![]));
        for i in 2..=4 {
            reachable.went(&addr(i));
        }
        assert_eq!(tell(&mut one, &reachable, addr(200)), (vec![], vec![2, 3, 4]));
        assert!(reachable.is_empty() && one.news(&reachable, addr(200)).is_none());
    }

    #[test]
    fn many_are_told_in_parts() {
        let reachable = Reachable::default();
        let mut told = Told::new();
        for i in 0..120 {
            reachable.came(addr(i));
        }
        let parts: Vec<usize> = (0..4).map(|_| tell(&mut told, &reachable, addr(200)).0.len()).collect();
        assert_eq!(parts, [50, 50, 20, 0]);
        for i in 0..120 {
            reachable.went(&addr(i));
        }
        let parts: Vec<usize> = (0..4).map(|_| tell(&mut told, &reachable, addr(200)).1.len()).collect();
        assert_eq!(parts, [50, 50, 20, 0]);
    }

    #[test]
    fn our_own_network_is_not_told_outside() {
        let reachable = Reachable::default();
        reachable.came(([192, 168, 1, 7], 6881).into());
        assert!(Told::new().news(&reachable, addr(200)).is_none());
        let at_home = ([192, 168, 1, 9], 6881).into();
        assert_eq!(tell(&mut Told::new(), &reachable, at_home), (vec![7], vec![]));
    }
}
