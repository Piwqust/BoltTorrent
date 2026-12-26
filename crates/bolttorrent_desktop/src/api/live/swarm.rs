//! `SwarmApi` over the services.

use super::*;

impl SwarmApi for LiveCalls {
    fn peers(&self, hash: &str) -> Call<Vec<PeerDetail>> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.peers(&hash)?.into_iter().map(Into::into).collect()))
    }

    fn add_peers(&self, hash: &str, peers: Vec<String>) -> Call<u32> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.add_peers(&hash, peers).await?.try_into()?))
    }

    fn ban_peer(&self, addr: &str) -> Call<()> {
        let addr = addr.to_owned();
        self.call(async move |s| s.ban_peer(&addr).await)
    }

    fn unban_peer(&self, ip: &str) -> Call<()> {
        let ip = ip.to_owned();
        self.call(async move |s| s.unban_peer(&ip).await)
    }

    fn piece_availability(&self, hash: &str) -> Call<Vec<u32>> {
        let hash = hash.to_owned();
        self.call(async move |s| s.piece_availability(&hash))
    }

    fn trackers(&self, hash: &str) -> Call<Vec<TrackerRow>> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.trackers(&hash)?.into_iter().map(Into::into).collect()))
    }

    fn add_trackers(&self, hash: &str, urls: Vec<String>) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.add_trackers(&hash, urls).await)
    }

    fn remove_tracker(&self, hash: &str, id: u64) -> Call<RemovedTracker> {
        let hash = hash.to_owned();
        self.call(async move |s| s.remove_tracker(&hash, id).await)
    }

    fn restore_tracker(&self, hash: &str, tracker: RemovedTracker) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.restore_tracker(&hash, tracker).await)
    }

    fn replace_trackers(&self, hashes: Vec<String>, from: String, to: String) -> Call<TrackerReplace> {
        self.call(async move |s| s.replace_tracker_prefix(Some(hashes), &from, &to).await)
    }

    fn reannounce(&self, hash: &str) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.reannounce(&hash))
    }

    fn search_dht(&self, hash: &str) -> Call<DhtSearch> {
        let hash = hash.to_owned();
        self.call(async move |s| s.search_dht(&hash))
    }

    fn web_seeds(&self, hash: &str) -> Call<Vec<HttpSource>> {
        let hash = hash.to_owned();
        self.call(async move |s| s.web_seeds(&hash))
    }

    fn set_web_seeds(&self, hash: &str, urls: Vec<HttpSource>) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_web_seeds(&hash, urls).await)
    }
}
