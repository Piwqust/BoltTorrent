//! `JournalApi` of the demo.

use super::*;

impl JournalApi for DemoCalls {
    fn engine_events(&self) -> Call<Journal> {
        self.now(|s| Ok((s.events_rev, s.log.clone())))
    }

    fn hide_events(&self, ids: Vec<u64>, hidden: bool) -> Call<u64> {
        self.now(|s| {
            let ids: HashSet<_> = ids.into_iter().collect();
            let mut changed = false;
            for e in s.log.iter_mut().filter(|e| ids.contains(&e.id)) {
                changed |= e.hidden != hidden;
                e.hidden = hidden;
            }
            if changed {
                s.events_rev += 1;
            }
            Ok(s.events_rev)
        })
    }

    fn torrent_log(
        &self,
        hash: &str,
        peer: Option<String>,
        after: Option<u64>,
    ) -> Call<Vec<JournalLine>> {
        self.now(|s| s.torrent_log(hash, peer.as_deref(), after))
    }

    fn logs(&self) -> Call<Vec<LogLine>> {
        self.now(|s| Ok(s.log_lines.clone()))
    }
}
