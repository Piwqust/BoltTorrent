//! Whom a torrent exchanges data with and how it finds them: peers, trackers, DHT, web seeds.

use super::{Call, DhtSearch, HttpSource, PeerDetail, RemovedTracker, TrackerReplace, TrackerRow};

pub trait SwarmApi: Send + Sync + 'static {
    /// Full peer list of a torrent: address, client, TCP/uTP, state, traffic.
    fn peers(&self, hash: &str) -> Call<Vec<PeerDetail>>;
    /// "ip:port" per line; returns how many were accepted.
    fn add_peers(&self, hash: &str, peers: Vec<String>) -> Call<u32>;
    fn ban_peer(&self, addr: &str) -> Call<()>;
    fn unban_peer(&self, ip: &str) -> Call<()>;
    /// How many connected peers have each piece; empty while the torrent is not running.
    fn piece_availability(&self, hash: &str) -> Call<Vec<u32>>;
    fn trackers(&self, hash: &str) -> Call<Vec<TrackerRow>>;
    fn add_trackers(&self, hash: &str, urls: Vec<String>) -> Call<()>;
    /// By its address (`TrackerRow::id`); gives back what `restore_tracker` puts in its place.
    fn remove_tracker(&self, hash: &str, id: u64) -> Call<RemovedTracker>;
    fn restore_tracker(&self, hash: &str, tracker: RemovedTracker) -> Call<()>;
    /// `from` at the start of the tracker addresses of `hashes` becomes `to`; the rest of each
    /// address (its path, its key) stays. One save for all of them (issue #28).
    fn replace_trackers(&self, hashes: Vec<String>, from: String, to: String) -> Call<TrackerReplace>;
    fn reannounce(&self, hash: &str) -> Call<()>;
    /// "Search DHT now": a round of DHT lookups for this public torrent, out of turn.
    fn search_dht(&self, hash: &str) -> Call<DhtSearch>;
    /// The torrent's HTTP sources: BEP 19 web seeds and BEP 17 HTTP seeds in one list.
    fn web_seeds(&self, hash: &str) -> Call<Vec<HttpSource>>;
    /// Replaces them (Intake only); each keeps its kind.
    fn set_web_seeds(&self, hash: &str, urls: Vec<HttpSource>) -> Call<()>;
}
