//! BoltTorrent (issue #225): peers that take much from us and report little of it. Some programs do
//! that to go on taking for ever from seeds that serve those who have least.
//!
//! What a peer reports are its bitfield and its HAVE messages. Both it and what we sent it are counted
//! within one connection, from the first look at it, so a peer that came with half of the torrent, or
//! was here before, is measured by what it took since. The rule is made so that it holds for honest ones:
//!
//! * it took a lot: bytes, a part of the torrent and many whole pieces. What lies in pieces not yet
//!   complete, for all the pieces a client has open, is far less than that;
//! * what it reports is held against what it had taken a while **before**: a fast peer, one whose disk is
//!   slow and one that tells of its pieces in batches (BiglyBT, once a minute) have had the time;
//! * it reports less than half of it. Pieces that came damaged, or from several peers at once, take less;
//! * a peer that has everything by now is left alone, and one we super seed to, one in I2P (no address to
//!   ban) and one on the local network, where everybody may be who comes through a VPN or a proxy;
//! * programs known not to tell a seed of the pieces it has itself are left alone, whatever they report:
//!   rqbit up to 8.1 and BoltTorrent up to 2.9.5. So is a peer without a name, which may be one of them in
//!   anonymous mode. libtorrent (qBittorrent, Deluge), Transmission, BiglyBT, rTorrent, aria2, anacrolix's
//!   and WebTorrent tell everybody; their sources were read in January 2027.
//!
//! Nothing runs per block, and nothing is kept for a torrent: the looks are seldom, and only a connected
//! peer has a [`Watch`].

use std::{
    net::SocketAddr,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use librqbit_core::hash_id::Id20;

use super::TorrentStateLive;
use crate::{Session, peer_rules::is_public};

/// When a peer hides its progress.
#[derive(Clone, Copy, Debug)]
pub struct TakerRule {
    /// It took at least this much…
    pub min_bytes: u64,
    /// …as much as this many pieces have, and a fiftieth of the torrent.
    pub min_pieces: u64,
    /// How long it may keep what it took to itself.
    pub patience: Duration,
    /// Peers on the local network are looked at too (for tests).
    pub lan: bool,
}

impl Default for TakerRule {
    fn default() -> Self {
        Self { min_bytes: 64 << 20, min_pieces: 64, patience: Duration::from_secs(120), lan: false }
    }
}

/// A peer that hides its progress: the bytes it took from us, and those it reported meanwhile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenTaker {
    pub addr: SocketAddr,
    pub taken: u64,
    pub told: u64,
}

/// What is known of one connection from the first look at it on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Watch {
    sent: u64,
    had: u64,
    /// When it had taken a lot, and how much that was.
    mark: Option<(Instant, u64)>,
}

impl Watch {
    fn new(sent: u64, had: u64) -> Self {
        Self { sent, had, mark: None }
    }

    /// `sent`: the bytes we sent the peer, `had`: the pieces it says it has, both by now. Returns what it
    /// took and what it told of, when it hides that.
    fn look(
        &mut self,
        now: Instant,
        (sent, had): (u64, u64),
        (piece, total): (u64, u64),
        rule: &TakerRule,
    ) -> Option<(u64, u64)> {
        let taken = sent.saturating_sub(self.sent);
        let told = had.saturating_sub(self.had) * piece;
        if taken < rule.min_bytes.max(rule.min_pieces * piece).max(total / 50) {
            return None;
        }
        match self.mark {
            Some((at, _)) if now.saturating_duration_since(at) < rule.patience => None,
            Some((_, before)) if told < before / 2 => Some((taken, told)),
            _ => {
                self.mark = Some((now, taken));
                None
            }
        }
    }
}

/// Whether the client tells everybody of its pieces, as far as it is known.
fn tells_seeds(client: Option<&str>) -> bool {
    client.is_some_and(|name| {
        let name = name.to_lowercase();
        !["rqbit", "bolttorrent", "bolttorrent"].iter().any(|quiet| name.contains(quiet))
    })
}

impl TorrentStateLive {
    fn peers_that_hide(&self, rule: &TakerRule) -> Vec<HiddenTaker> {
        let mut found = Vec::new();
        if self.nobody_is_connected() {
            return found;
        }
        let pieces = self.lengths.total_pieces() as usize;
        let size = (u64::from(self.lengths.default_piece_length()), self.lengths.total_length());
        let now = Instant::now();
        for mut entry in self.peers.states.iter_mut() {
            let addr = *entry.key();
            if crate::i2p::is_i2p_addr(&addr) || !(rule.lan || is_public(addr.ip())) {
                continue;
            }
            let sent = entry.value().stats.counted().uploaded_bytes.load(Ordering::Relaxed);
            let Some(live) = entry.value_mut().get_live_mut() else {
                continue;
            };
            if live.seeder || live.superseed_hidden {
                continue;
            }
            let Some(had) = live.pieces_have(pieces).map(|n| n as u64) else {
                continue;
            };
            let hides = live.taker.get_or_insert(Watch::new(sent, had)).look(now, (sent, had), size, rule);
            if let Some((taken, told)) = hides
                && tells_seeds(live.client().as_deref())
            {
                found.push(HiddenTaker { addr, taken, told });
            }
        }
        found
    }
}

impl Session {
    /// BoltTorrent: the connected peers that hide their progress by `rule`, with their torrents. Asked now
    /// and then, for each look goes by the one before; whoever asks decides what becomes of them.
    pub fn peers_that_hide(&self, rule: &TakerRule) -> Vec<(Id20, HiddenTaker)> {
        let live: Vec<_> = self.with_torrents(|all| all.filter_map(|(_, t)| Some((t.info_hash(), t.live()?))).collect());
        live.iter().flat_map(|(hash, t)| t.peers_that_hide(rule).into_iter().map(|p| (*hash, p))).collect()
    }
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)] // Whole numbers of a made-up transfer.
mod tests {
    use super::*;

    const MIB: u64 = 1 << 20;

    /// Looks every half minute at a peer that has `at(minute)` = (bytes taken, pieces told of).
    fn hides(piece: u64, total: u64, minutes: u32, at: impl Fn(f64) -> (u64, u64)) -> Option<(u64, u64)> {
        let start = Instant::now();
        let mut watch = Watch::new(at(0.).0, at(0.).1);
        (0..minutes * 2).find_map(|i| {
            let minute = f64::from(i) / 2.;
            let now = start + Duration::from_secs_f64(minute * 60.);
            watch.look(now, at(minute), (piece, total), &TakerRule::default())
        })
    }

    #[test]
    fn a_peer_that_tells_of_nothing_is_found() {
        // 10 MiB/s, a torrent of 4 GiB in pieces of 1 MiB.
        let (piece, total) = (MIB, 4096 * MIB);
        let taken = |m: f64| (m * 600.) as u64 * MIB;
        let (took, told) = hides(piece, total, 10, |m| (taken(m), 0)).unwrap();
        assert!(took >= total / 50 && told == 0);
        // One that came with a bitfield of a half and never adds to it, and one that tells of a third.
        assert!(hides(piece, total, 10, |m| (taken(m), 2000)).is_some());
        assert!(hides(piece, total, 10, |m| (taken(m), (m * 200.) as u64)).is_some());
        // It takes little: nothing is said.
        assert_eq!(hides(piece, total, 10, |m| ((m * 5.) as u64 * MIB, 0)), None);
        // It was here before with a gigabyte of its own: only what it takes now counts.
        assert_eq!(hides(piece, total, 10, |_| (1024 * MIB, 3)), None);
    }

    #[test]
    fn honest_peers_are_left_alone() {
        let (piece, total) = (MIB, 4096 * MIB);
        let taken = |m: f64| (m * 600.) as u64 * MIB;
        // Everything comes from us, and is told of a minute and a half late, as a slow disk makes it.
        let late = |m: f64| (taken(m), ((m - 1.5).max(0.) * 600.) as u64);
        assert_eq!(hides(piece, total, 7, late), None);
        // In batches, once a minute.
        assert_eq!(hides(piece, total, 7, |m| (taken(m), m.floor() as u64 * 600)), None);
        // Forty in a hundred of what it took was damaged or came from others too.
        assert_eq!(hides(piece, total, 7, |m| (taken(m), (m * 360.) as u64)), None);
        // 200 MiB of what it took lie in pieces that are not complete.
        assert_eq!(hides(piece, total, 7, |m| (taken(m), (taken(m) / MIB).saturating_sub(200))), None);
        // Huge pieces, 128 MiB each, 30 of them open at a time.
        let huge = 128 * MIB;
        let at = |m: f64| (taken(m), (taken(m) / huge).saturating_sub(30));
        assert_eq!(hides(huge, 400 * huge, 80, at), None);
        // At 300 MiB/s it takes the whole minimum in an instant, and its HAVEs come ten seconds later.
        let fast = |m: f64| ((m * 18_000.) as u64 * MIB, ((m - 0.17).max(0.) * 18_000.) as u64);
        assert_eq!(hides(piece, 60_000 * MIB, 3, fast), None);
    }

    #[test]
    fn programs_that_keep_quiet_to_seeds_are_known() {
        for quiet in [None, Some("rqbit 8.1.1"), Some("BoltTorrent/2.9.5"), Some("BoltTorrent 1.0.0")] {
            assert!(!tells_seeds(quiet), "{quiet:?}");
        }
        assert!(tells_seeds(Some("qBittorrent/5.1.2")) && tells_seeds(Some("XX 1.0.0")));
    }
}
