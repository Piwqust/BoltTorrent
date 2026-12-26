//! `SwarmApi` of the demo.

use super::*;

impl SwarmApi for DemoCalls {
    fn peers(&self, hash: &str) -> Call<Vec<PeerDetail>> {
        #[cfg(test)]
        self.peers_asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.now(|s| s.peers(hash))
    }

    fn add_peers(&self, _hash: &str, peers: Vec<String>) -> Call<u32> {
        ready(Ok(peers.iter().filter(|p| is_peer_addr(p)).count() as u32))
    }

    fn ban_peer(&self, addr: &str) -> Call<()> {
        self.now(|s| {
            // A range or CIDR as the engine keeps it; a peer's address as before.
            let ip = match BanRule::parse(addr) {
                Ok(rule @ BanRule::Range(..)) => rule.to_text(),
                _ => ip_of(addr),
            };
            if !s.settings.banned.contains(&ip) {
                s.settings.banned.push(ip);
            }
            s.emit();
            Ok(())
        })
    }

    fn unban_peer(&self, ip: &str) -> Call<()> {
        self.now(|s| {
            s.settings.banned.retain(|x| x != ip);
            s.emit();
            Ok(())
        })
    }

    fn piece_availability(&self, hash: &str) -> Call<Vec<u32>> {
        self.now(|s| {
            let t = s.find(hash)?;
            Ok(demo_piece_availability(&t.t, t.pieces))
        })
    }

    fn trackers(&self, hash: &str) -> Call<Vec<TrackerRow>> {
        self.now(|s| s.trackers(hash))
    }

    fn add_trackers(&self, hash: &str, urls: Vec<String>) -> Call<()> {
        self.now(|s| {
            let name = s.find(hash)?.t.name.clone();
            let scheme_ok = |u: &str| {
                let l = u.to_lowercase();
                ["http://", "https://", "udp://"]
                    .iter()
                    .any(|p| l.starts_with(p))
            };
            if let Some(bad) = urls.iter().find(|u| !scheme_ok(u)) {
                bail!("Not a tracker address: {bad}. Use http://, https:// or udp://");
            }
            let n = urls.len();
            s.extra_trackers
                .entry(hash.to_owned())
                .or_default()
                .extend(urls);
            s.add_log(
                LogLevel::Info,
                "bolttorrent_core::engine",
                format!("{name}: {n} tracker(s) added"),
            );
            Ok(())
        })
    }

    fn remove_tracker(&self, hash: &str, id: u64) -> Call<RemovedTracker> {
        self.now(|s| s.remove_tracker(hash, id))
    }

    fn restore_tracker(&self, hash: &str, tracker: RemovedTracker) -> Call<()> {
        self.now(|s| s.restore_tracker(hash, tracker))
    }

    fn replace_trackers(&self, hashes: Vec<String>, from: String, to: String) -> Call<TrackerReplace> {
        self.now(move |s| s.replace_trackers(&hashes, from.trim(), to.trim()))
    }

    fn reannounce(&self, hash: &str) -> Call<()> {
        self.now(|s| {
            let t = s.find(hash)?;
            for tr in &mut t.t.trackers {
                tr.next_announce_secs = Some(1);
            }
            let name = t.t.name.clone();
            s.add_log(
                LogLevel::Info,
                "tracker_comms",
                format!("{name}: announcing now"),
            );
            s.emit();
            Ok(())
        })
    }

    fn search_dht(&self, hash: &str) -> Call<DhtSearch> {
        self.now(|s| {
            let r = s.search_dht(hash)?;
            if r.line.is_some() {
                let name = s.find(hash)?.t.name.clone();
                s.add_log(LogLevel::Info, "dht", format!("{name}: searching the DHT now"));
            }
            Ok(r)
        })
    }

    fn web_seeds(&self, hash: &str) -> Call<Vec<HttpSource>> {
        self.now(|s| Ok(qb::demo_web_seeds(&s.find(hash)?.t)))
    }

    fn set_web_seeds(&self, hash: &str, urls: Vec<HttpSource>) -> Call<()> {
        self.now(|s| {
            anyhow::ensure!(
                s.find(hash)?.t.kind == Kind::Intake,
                "Air does not use web seeds: they would go around the adapter"
            );
            let (web, http) = bolttorrent_core::web_seeds::clean_sources(urls)?;
            let n = (web.len() + http.len()) as u32;
            qb::demo_set_web_seeds(hash, bolttorrent_core::web_seeds::join(&web, &http));
            if let Ok(t) = s.find(hash) {
                t.t.web_seeds = n;
            }
            Ok(())
        })
    }
}
