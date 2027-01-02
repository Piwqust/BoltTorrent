//! Issue #225: peers that take much and report little are banned, when the user wants that
//! (`PeerRules::ban_hidden_progress`; the rule itself is `librqbit`'s `takers.rs`).
//!
//! Such a ban is for this run of the program alone, in both sessions: an address is shared by many behind
//! one router and goes to somebody else tomorrow. So it does not stand in the settings. One that the user
//! lifts does not come back before the next start.

use std::net::IpAddr;

use librqbit::{HiddenTaker, JournalEvent, JournalScope, TakerRule};

use super::*;
use crate::netx::BanRule;

#[derive(Default)]
pub(super) struct ForNow {
    pub(super) banned: Vec<IpAddr>,
    /// Those the user let in again.
    spared: HashSet<IpAddr>,
}

impl ForNow {
    /// The user bans the addresses of `add` for good and lets in those of `remove`. Whether one was banned
    /// for now.
    pub(super) fn user_says(&mut self, add: &[String], remove: &[String]) -> bool {
        let of = |list: &[String]| -> HashSet<IpAddr> {
            let one = |t: &String| match BanRule::parse(t) {
                Ok(BanRule::Ip(ip)) => Some(ip.to_canonical()),
                _ => None,
            };
            list.iter().filter_map(one).collect()
        };
        let (add, remove) = (of(add), of(remove));
        let before = self.banned.len();
        self.banned.retain(|ip| !add.contains(ip) && !remove.contains(ip));
        self.spared.extend(remove);
        before != self.banned.len()
    }
}

impl Shared {
    /// Runs every half minute.
    pub(super) fn look_for_hidden_takers(&self) {
        if !self.store.lock().settings.rules.ban_hidden_progress {
            return;
        }
        let sessions = self.view.lock().sessions.clone();
        let sessions = [sessions.air, sessions.intake].into_iter().flatten();
        let found = sessions.flat_map(|s| s.peers_that_hide(&TakerRule::default())).collect();
        self.ban_for_now(found);
    }

    fn ban_for_now(&self, found: Vec<(Id20, HiddenTaker)>) {
        let mut some = false;
        for (hash, HiddenTaker { addr, taken, told }) in found {
            let ip = addr.ip().to_canonical();
            {
                let mut now = self.for_now.lock();
                if now.spared.contains(&ip) || now.banned.contains(&ip) {
                    continue;
                }
                now.banned.push(ip);
            }
            some = true;
            tracing::info!("Banned {ip} until the restart: it took {taken} bytes and reported {told}");
            let event = JournalEvent::PeerHidesProgress { taken, told };
            self.journal.push(JournalScope::Torrent(hash), Some(addr), event);
        }
        if some {
            self.apply_filters_to_sessions();
            self.publish();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_ban_for_now_is_told_lifted_once_and_never_saved() {
        let dir = tempfile::tempdir().unwrap();
        let engine = offline_in(dir.path());
        let sh = &engine.shared;
        let hash = Id20::new([5; 20]);
        let one = |ip: &str| {
            let addr = format!("{ip}:6881").parse().unwrap();
            vec![(hash, HiddenTaker { addr, taken: 300 << 20, told: 2 << 20 })]
        };
        let banned = || {
            sh.publish();
            engine.snapshot().banned_for_now.iter().map(|ip| ip.to_string()).collect::<Vec<_>>()
        };
        sh.ban_for_now(one("203.0.113.7"));
        sh.ban_for_now(one("203.0.113.7"));
        sh.ban_for_now(one("203.0.113.8"));
        assert_eq!(banned(), ["203.0.113.7", "203.0.113.8"]);
        let said = sh.journal.query(&Default::default());
        assert_eq!(said.iter().filter(|e| matches!(e.event, JournalEvent::PeerHidesProgress { .. })).count(), 2);

        // Lifted, it is not banned again in this run; banned by hand, it is so for good.
        engine.unban_peer("203.0.113.7").await.unwrap();
        sh.ban_for_now(one("203.0.113.7"));
        assert_eq!(banned(), ["203.0.113.8"]);
        assert!(engine.snapshot().settings.banned.is_empty(), "nothing of it is saved");
        engine.ban_peer("203.0.113.8").await.unwrap();
        assert!(banned().is_empty());
        assert_eq!(engine.snapshot().settings.banned, ["203.0.113.8"]);
    }
}
