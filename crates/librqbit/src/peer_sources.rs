//! Where the session learned of each peer of a torrent: the trackers, DHT or local discovery
//! (qBittorrent's H and L flags; PEX is kept on the peer itself). The session's peer stream
//! mixes these sources, so each one is noted as it goes by.

use std::{collections::HashMap, hash::Hash, net::SocketAddr};

use librqbit_core::hash_id::Id20;
use parking_lot::RwLock;

/// Past this many addresses new ones are not noted: a busy DHT can name very many peers.
const MAX_NOTED: usize = 200_000;

#[derive(Default)]
pub(crate) struct PeerSources {
    noted: RwLock<Noted>,
}

#[derive(Default)]
struct Noted {
    by_torrent: HashMap<Id20, Addresses>,
    /// Of all torrents together.
    count: usize,
}

/// The addresses of a torrent as they go over the wire, 6 and 18 bytes, each with its sources: a `SocketAddr` is 32
/// bytes, and with the hash of its torrent an address took seven times as much.
#[derive(Default)]
struct Addresses {
    v4: HashMap<[u8; 6], u8>,
    v6: HashMap<[u8; 18], u8>,
}

fn wire<const IP: usize, const N: usize>(ip: [u8; IP], port: u16) -> [u8; N] {
    let mut out = [0; N];
    out[..IP].copy_from_slice(&ip);
    out[IP..].copy_from_slice(&port.to_be_bytes());
    out
}

impl Addresses {
    fn of(&self, addr: SocketAddr) -> u8 {
        let known = match addr {
            SocketAddr::V4(a) => self.v4.get(&wire(a.ip().octets(), a.port())),
            SocketAddr::V6(a) => self.v6.get(&wire(a.ip().octets(), a.port())),
        };
        known.copied().unwrap_or(0)
    }

    /// Whether the address is a new one; with `full` it is not taken then.
    fn note(&mut self, addr: SocketAddr, source: u8, full: bool) -> bool {
        fn add<K: Hash + Eq>(to: &mut HashMap<K, u8>, addr: K, source: u8, full: bool) -> bool {
            if let Some(mask) = to.get_mut(&addr) {
                *mask |= source;
                return false;
            }
            if !full {
                to.insert(addr, source);
            }
            !full
        }
        match addr {
            SocketAddr::V4(a) => add(&mut self.v4, wire(a.ip().octets(), a.port()), source, full),
            SocketAddr::V6(a) => add(&mut self.v6, wire(a.ip().octets(), a.port()), source, full),
        }
    }
}

impl PeerSources {
    pub fn note(&self, info_hash: Id20, addr: SocketAddr, source: u8) {
        let mut noted = self.noted.write();
        let full = noted.count >= MAX_NOTED;
        let new = match noted.by_torrent.get_mut(&info_hash) {
            Some(of) => of.note(addr, source, full),
            None if full => false,
            None => noted.by_torrent.entry(info_hash).or_default().note(addr, source, full),
        };
        noted.count += usize::from(new);
    }

    pub fn of(&self, info_hash: Id20, addr: SocketAddr) -> u8 {
        self.noted.read().by_torrent.get(&info_hash).map_or(0, |of| of.of(addr))
    }

    pub fn forget(&self, info_hash: Id20) {
        let mut noted = self.noted.write();
        if let Some(gone) = noted.by_torrent.remove(&info_hash) {
            noted.count -= gone.v4.len() + gone.v6.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::torrent_state::live::peer::{PEER_SOURCE_DHT, PEER_SOURCE_TRACKER};

    #[test]
    fn sources_add_up_and_go_with_the_torrent() {
        let s = PeerSources::default();
        let h = Id20::new([1; 20]);
        for (i, a) in ["1.2.3.4:5", "[2001:db8::7]:5"].into_iter().enumerate() {
            let a: SocketAddr = a.parse().unwrap();
            s.note(h, a, PEER_SOURCE_DHT);
            s.note(h, a, PEER_SOURCE_TRACKER);
            assert_eq!(s.of(h, a), PEER_SOURCE_DHT | PEER_SOURCE_TRACKER);
            assert_eq!(s.of(Id20::new([2; 20]), a), 0);
            assert_eq!(s.noted.read().count, i + 1);
        }
        assert_eq!(s.of(h, "1.2.3.4:6".parse().unwrap()), 0);
        s.forget(h);
        assert_eq!(s.of(h, "1.2.3.4:5".parse().unwrap()), 0);
        assert_eq!(s.noted.read().count, 0);
    }
}
