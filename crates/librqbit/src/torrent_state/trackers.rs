//! The trackers of a torrent and what they said last.
//!
//! With thousands of torrents there are many thousands of these records, so each is small and all of
//! a torrent's are in one piece. The address is shared with every torrent that has it, and an error
//! with all those it goes for.

use std::{
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, SystemTime},
};

use tracker_comms::{TrackerEvent, TrackerUrl};

use super::{ManagedTorrent, ManagedTorrentShared};
use crate::{JournalEvent, SwarmReport};

/// A number a tracker may not have told, in four bytes. (The last one there is, nobody counts to.)
#[derive(Clone, Copy, Debug, Default)]
struct Told(Option<NonZeroU32>);

impl Told {
    fn new(n: u32) -> Self {
        Self(NonZeroU32::new(n.saturating_add(1)))
    }

    fn get(self) -> Option<u32> {
        self.0.map(|n| n.get() - 1)
    }
}

/// What is known about one tracker of a torrent.
#[derive(Clone, Debug)]
pub struct TrackerStatus {
    /// It may hold a personal key: show the host only.
    pub url: TrackerUrl,
    /// None: it comes after those that have one (see `TrackerOptions`).
    tier: Told,
    /// The run of the torrent that asks it now, or waits for its turn to; 0 for none.
    asked_by: u32,
    seeders: Told,
    leechers: Told,
    sent_peers: Told,
    pub last_ok: Option<SystemTime>,
    /// When it is announced to again, as it was reckoned at the last answer.
    next: Option<SystemTime>,
    /// The last error, cleared by the next successful announce.
    pub error: Option<Arc<str>>,
    /// Few have one.
    warning: Option<Box<Arc<str>>>,
    /// BoltTorrent (issue #37): the seeds and peers of one answer, and when it came: the last
    /// announce or scrape that told both.
    pub swarm: Option<SwarmReport>,
}

impl TrackerStatus {
    fn new(url: TrackerUrl, tier: Option<u32>) -> Self {
        Self {
            url,
            tier: tier.map(Told::new).unwrap_or_default(),
            asked_by: 0,
            seeders: Told::default(),
            leechers: Told::default(),
            sent_peers: Told::default(),
            last_ok: None,
            next: None,
            error: None,
            warning: None,
            swarm: None,
        }
    }

    pub fn seeders(&self) -> Option<u32> {
        self.seeders.get()
    }

    pub fn leechers(&self) -> Option<u32> {
        self.leechers.get()
    }

    /// BoltTorrent (issue #56): how many addresses of peers its last answer brought.
    pub fn sent_peers(&self) -> Option<u32> {
        self.sent_peers.get()
    }

    /// The "warning message" of the last successful announce, if it had one.
    pub fn warning(&self) -> Option<&Arc<str>> {
        self.warning.as_deref()
    }

    /// An announce was tried, whatever came of it.
    pub fn is_contacted(&self) -> bool {
        self.last_ok.is_some() || self.error.is_some()
    }

    /// It is being asked, or its turn has come and it waits for its place.
    pub fn is_updating(&self) -> bool {
        self.asked_by != 0
    }

    /// How long until it is announced to again. None: it has not answered yet, or failed since.
    pub fn next_announce(&self, now: SystemTime) -> Option<Duration> {
        let next = self.next.filter(|_| self.error.is_none())?;
        Some(next.duration_since(now).unwrap_or_default())
    }

    fn record(&mut self, run: u32, event: &TrackerEvent, now: SystemTime) {
        if matches!(event, TrackerEvent::Due | TrackerEvent::Asked) {
            self.asked_by = run;
            return;
        }
        // The torrent may have been started anew meanwhile, and be asking already.
        if self.asked_by == run {
            self.asked_by = 0;
        }
        match event {
            TrackerEvent::Due | TrackerEvent::Asked | TrackerEvent::LetGo => {}
            TrackerEvent::Announced { seeders, leechers, peers, interval, warning } => {
                self.last_ok = Some(now);
                self.next = now.checked_add(*interval);
                self.error = None;
                self.warning = warning.clone().map(Box::new);
                self.sent_peers = Told::new(u32::try_from(*peers).unwrap_or(u32::MAX));
                self.count(*seeders, *leechers, now, true);
            }
            TrackerEvent::Failed(error) => self.error = Some(error.clone()),
            // The rest of the announce before it. It found us in the swarm, as an announce's own
            // numbers do.
            TrackerEvent::Counted(n) => self.count(Some(n.seeders), Some(n.leechers), now, true),
        }
    }

    /// The size of the swarm as the tracker tells it. `announced`: in answer to our announce.
    pub(crate) fn count(
        &mut self,
        seeders: Option<u32>,
        leechers: Option<u32>,
        at: SystemTime,
        announced: bool,
    ) {
        self.seeders = seeders.map_or(self.seeders, Told::new);
        self.leechers = leechers.map_or(self.leechers, Told::new);
        if let (Some(seeders), Some(leechers)) = (seeders, leechers) {
            self.swarm = Some(SwarmReport { seeders, leechers, at, announced });
        }
    }
}

/// The trackers a torrent has: each once, in the order of their addresses.
#[derive(Default)]
pub(crate) struct Trackers(Box<[TrackerStatus]>);

impl Trackers {
    /// Of two that are the same the last one's tier counts.
    pub fn new(list: impl IntoIterator<Item = (TrackerUrl, Option<u32>)>) -> Self {
        let mut all: Vec<_> = list.into_iter().map(|(t, tier)| TrackerStatus::new(t, tier)).collect();
        all.sort_by(|a, b| a.url.cmp(&b.url));
        all.dedup_by(|next, kept| {
            let is_same = next.url == kept.url;
            if is_same {
                kept.tier = next.tier;
            }
            is_same
        });
        Self(all.into())
    }

    /// Another list takes the place of this one. Of those that stay it is still known what they said.
    pub fn replace(&mut self, list: impl IntoIterator<Item = (TrackerUrl, Option<u32>)>) {
        let mut new = Self::new(list);
        for tracker in &mut new.0 {
            if let Some(known) = self.get_mut(tracker.url.as_str()) {
                let tier = tracker.tier;
                *tracker = TrackerStatus { tier, ..known.clone() };
            }
        }
        *self = new;
    }

    pub fn iter(&self) -> impl Iterator<Item = &TrackerUrl> {
        self.0.iter().map(|t| &t.url)
    }

    pub fn with_tiers(&self) -> Vec<(TrackerUrl, Option<u32>)> {
        self.0.iter().map(|t| (t.url.clone(), t.tier.get())).collect()
    }

    pub fn statuses(&self) -> &[TrackerStatus] {
        &self.0
    }

    pub fn get_mut(&mut self, url: &str) -> Option<&mut TrackerStatus> {
        let at = self.0.binary_search_by(|t| t.url.as_str().cmp(url)).ok()?;
        self.0.get_mut(at)
    }
}

/// Failures of trackers nobody has asked for yet that are kept (`take_tracker_failures`).
const MOST_FAILURES: usize = 300;

impl ManagedTorrentShared {
    /// `run`: a number of its own for each start of the torrent.
    pub(crate) fn record_tracker_event(&self, run: u32, tracker: &TrackerUrl, event: &TrackerEvent) {
        // One of the session's own trackers is not on the torrent's list: the journal alone tells
        // of it, as of a detail.
        let mut was_failing = true;
        if let Some(status) = self.trackers.write().get_mut(tracker.as_str()) {
            was_failing = status.error.is_some();
            status.record(run, event, SystemTime::now());
        }
        if let TrackerEvent::Failed(error) = event
            && !was_failing
        {
            let mut failures = self.tracker_failures.lock();
            if failures.len() == MOST_FAILURES {
                failures.remove(0);
            }
            failures.push((tracker.clone(), error.clone()));
        }
        self.journal_tracker(tracker, event, was_failing);
    }

    /// A tracker by its host only: its path and query may hold a key.
    fn journal_tracker(&self, tracker: &TrackerUrl, event: &TrackerEvent, was_failing: bool) {
        let host = || tracker.host().clone();
        match event {
            TrackerEvent::Asked => self.journal(None, JournalEvent::TrackerAsked { host: host() }),
            TrackerEvent::Announced { seeders, leechers, peers, warning, .. } => {
                self.journal(
                    None,
                    JournalEvent::TrackerAnswered {
                        host: host(),
                        peers: u32::try_from(*peers).unwrap_or(u32::MAX),
                        swarm: seeders.zip(*leechers),
                    },
                );
                if let Some(text) = warning {
                    let text = text.clone();
                    self.journal(None, JournalEvent::TrackerWarned { host: host(), text });
                }
            }
            TrackerEvent::Failed(error) => {
                let error = error.clone();
                let again = was_failing;
                self.journal(None, JournalEvent::TrackerFailed { host: host(), error, again });
            }
            TrackerEvent::Due | TrackerEvent::LetGo | TrackerEvent::Counted(_) => {}
        }
    }
}

impl ManagedTorrent {
    /// Trackers of this torrent with what they answered so far, in the order of their addresses.
    /// Those that have not been contacted yet (the torrent is not live) are listed without data.
    pub fn tracker_statuses(&self) -> Vec<TrackerStatus> {
        self.read_trackers(TrackerStatus::clone)
    }

    /// BoltTorrent: what `f` makes of each of them. It must not ask the torrent for its trackers.
    pub fn read_trackers<T>(&self, f: impl FnMut(&TrackerStatus) -> T) -> Vec<T> {
        self.shared.trackers.read().statuses().iter().map(f).collect()
    }

    /// The trackers that went from a healthy state to an error since the last call.
    pub fn take_tracker_failures(&self) -> Vec<(TrackerUrl, Arc<str>)> {
        std::mem::take(&mut *self.shared.tracker_failures.lock())
    }

    /// The trackers this torrent announces to, sorted.
    pub fn trackers(&self) -> Vec<url::Url> {
        self.shared.trackers.read().iter().map(TrackerUrl::url).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_small() {
        assert!(size_of::<TrackerStatus>() <= 96 + 6 * size_of::<SystemTime>().saturating_sub(8));
        for n in [0, 1, 7_000_000] {
            assert_eq!(Told::new(n).get(), Some(n));
        }
    }

    fn url(text: &str) -> TrackerUrl {
        TrackerUrl::from(&url::Url::parse(text).unwrap())
    }

    fn answer(interval: u64, warning: Option<&str>) -> TrackerEvent {
        TrackerEvent::Announced {
            seeders: Some(3),
            leechers: Some(2),
            peers: 5,
            interval: Duration::from_secs(interval),
            warning: warning.map(Into::into),
        }
    }

    #[test]
    fn a_changed_list_keeps_what_is_known_of_those_that_stay() {
        let [a, b, c] = ["http://a.test/1", "http://b.test/1", "udp://c.test:1"].map(url);
        let mut all = Trackers::new([(b.clone(), Some(1)), (a.clone(), Some(0)), (b.clone(), Some(2))]);
        assert_eq!(all.with_tiers(), [(a.clone(), Some(0)), (b.clone(), Some(2))]);
        let now = SystemTime::now();
        for url in ["http://a.test/1", "http://b.test/1"] {
            all.get_mut(url).unwrap().record(1, &answer(60, None), now);
        }
        all.replace([(c.clone(), None), (b.clone(), Some(0))]);
        assert_eq!(all.with_tiers(), [(b, Some(0)), (c, None)]);
        assert_eq!(all.statuses()[0].sent_peers(), Some(5));
        assert!(!all.statuses()[1].is_contacted());
        assert!(all.get_mut("http://a.test/1").is_none());
    }

    #[test]
    fn the_next_announce_is_reckoned_from_the_last_answer() {
        let mut t = TrackerStatus::new(url("http://a.test/1"), None);
        let at = SystemTime::now();
        let after = |secs| at + Duration::from_secs(secs);
        assert_eq!(t.next_announce(at), None);
        t.record(1, &answer(60, Some("low ratio")), at);
        assert_eq!(t.next_announce(after(25)), Some(Duration::from_secs(35)));
        assert_eq!(t.next_announce(after(61)), Some(Duration::ZERO));
        t.record(1, &TrackerEvent::Failed("refused".into()), after(60));
        assert_eq!(t.next_announce(after(70)), None);
        // What it said before is still there, next to the error.
        let warning = t.warning().map(|w| &**w);
        assert_eq!((t.seeders(), t.last_ok, warning), (Some(3), Some(at), Some("low ratio")));
        t.record(1, &answer(60, None), after(100));
        assert_eq!((t.error.as_deref(), t.warning()), (None, None));
        assert_eq!(t.next_announce(after(100)), Some(Duration::from_secs(60)));
    }

    /// The end of the old run may come when the new one asks already.
    #[test]
    fn a_torrent_started_anew_shows_that_it_asks() {
        let mut t = TrackerStatus::new(url("http://a.test/1"), None);
        let now = SystemTime::now();
        t.record(1, &TrackerEvent::Due, now);
        t.record(2, &TrackerEvent::Due, now);
        t.record(1, &TrackerEvent::LetGo, now);
        assert!(t.is_updating() && !t.is_contacted());
        t.record(2, &TrackerEvent::Asked, now);
        t.record(2, &answer(60, None), now);
        assert!(!t.is_updating() && t.is_contacted());
    }
}
