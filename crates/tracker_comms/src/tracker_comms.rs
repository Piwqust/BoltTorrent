//! The announces of a session.
//!
//! [`TrackerComms`] has them all: one [`Schedule`], and one task that wakes when something is due. A
//! torrent takes part from the first poll of the stream [`TrackerComms::start`] gives until the
//! stream is dropped. An announce is a task of its own, and only while it has a place.

use std::{
    collections::{HashMap, VecDeque},
    net::{IpAddr, SocketAddr, SocketAddrV4, SocketAddrV6},
    pin::Pin,
    sync::{
        Arc, Weak,
        atomic::{AtomicU32, Ordering},
    },
    task::{Context, Poll, Waker},
    time::Duration,
};

use futures::Stream;
use librqbit_core::hash_id::Id20;
use parking_lot::Mutex;
use tokio::{sync::Notify, time::Instant};
use tracing::{Instrument, debug, debug_span};

use crate::{
    address::TrackerUrl,
    announce::{Announced, Event},
    net::{BadAnswer, TrackerNet},
    schedule::{Ask, Call, End, Ms, News, Schedule, Stop, Told, Turn},
    scrape::Scraped,
    tracker_comms_udp::UdpTrackerClient,
};

/// How a session talks to its trackers (qBittorrent's "Advanced" tracker settings). The
/// default is what rqbit always did: every tracker of every tier at once, nothing extra.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackerOptions {
    /// Announce to every tracker of a tier. Off: to the first one that answers, the next only
    /// when it fails.
    pub all_in_tier: bool,
    /// Announce to every tier. Off: only to the first tier that has a working tracker.
    pub all_tiers: bool,
    /// Sent as `ip=` to HTTP trackers and in the IP field to UDP trackers (IPv4 only).
    pub announce_ip: Option<IpAddr>,
    /// When the torrent stops, how long "stopped" announces may take. Zero: none are sent.
    pub stop_timeout: Duration,
}

impl Default for TrackerOptions {
    fn default() -> Self {
        Self {
            all_in_tier: true,
            all_tiers: true,
            announce_ip: None,
            stop_timeout: Duration::ZERO,
        }
    }
}

/// HTTP announces at once when the session does not say (libtorrent's default too).
const HTTP_PLACES: usize = 50;
/// How long a tracker has to tell its numbers alone. In tiers the next tracker waits for it.
const SCRAPE_TIMEOUT: Duration = Duration::from_secs(15);
/// Addresses that wait for a torrent to take them. It takes them at once, as long as it runs.
const MOST_PEERS: usize = 20_000;

/// What happened between a torrent and one of its trackers.
#[derive(Clone, Debug)]
pub enum TrackerEvent {
    /// Its turn has come: it is asked, or will be as soon as there is a place for the announce.
    Due,
    /// The announce goes out.
    Asked,
    /// The torrent stopped before anything came of it.
    LetGo,
    Announced {
        seeders: Option<u32>,
        leechers: Option<u32>,
        peers: usize,
        interval: Duration,
        /// The tracker's "warning message" (BEP 3): the announce worked, with a remark.
        warning: Option<Arc<str>>,
    },
    /// The announce failed, or was not made: somebody else's just found nobody at the host.
    Failed(Arc<str>),
    /// BoltTorrent (issue #56): the announce that just worked came without the numbers of seeds
    /// and peers, and the tracker told them when it was asked for them alone.
    Counted(Scraped),
}

#[derive(Default)]
pub struct TrackerCommsStats {
    /// Sent to peers since the trackers were told "started".
    pub uploaded_bytes: u64,
    /// BoltTorrent: downloaded and checked since then; not what was there before.
    pub fetched_bytes: u64,
    /// The wanted bytes that are here.
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    /// BoltTorrent: every piece of the torrent is here.
    pub complete: bool,
}

impl TrackerCommsStats {
    pub fn get_left_to_download_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.downloaded_bytes)
    }

    fn wants_peers(&self) -> bool {
        self.downloaded_bytes < self.total_bytes
    }

    /// The download ended since the trackers were told "started". Files that were there all along
    /// and had only to be checked were not downloaded.
    fn is_downloaded(&self) -> bool {
        self.complete && self.fetched_bytes > 0
    }
}

pub trait TorrentStatsProvider: Send + Sync {
    fn get(&self) -> TrackerCommsStats;

    /// The default does nothing. Whoever drops the torrent's stream waits until this is over: it must
    /// not wait for a lock that they may hold.
    fn on_tracker_event(&self, _tracker: &TrackerUrl, _event: TrackerEvent) {}
}

impl TorrentStatsProvider for () {
    fn get(&self) -> TrackerCommsStats {
        Default::default()
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum UdpTrackerResolveResult {
    One(SocketAddr),
    Two(SocketAddrV4, SocketAddrV6),
}

/// A torrent that runs, as the schedule and its announces know it.
pub(crate) struct Torrent {
    pub id: u32,
    pub key: u32,
    pub info_hash: Id20,
    pub about: Box<dyn TorrentStatsProvider>,
    force_interval: Option<Duration>,
    peers: Mutex<Peers>,
    /// Its stream is over: it hears nothing more.
    is_gone: Mutex<bool>,
}

/// On their way from the trackers to whoever reads the stream.
#[derive(Default)]
struct Peers {
    found: VecDeque<SocketAddr>,
    reader: Option<Waker>,
}

impl Torrent {
    fn tell(&self, tracker: &TrackerUrl, event: TrackerEvent) {
        // Held all the while: what is told last is that the torrent let go of its trackers.
        let is_gone = self.is_gone.lock();
        if !*is_gone {
            self.about.on_tracker_event(tracker, event);
        }
    }

    /// Its stream is over.
    fn let_go(&self, trackers: &[TrackerUrl]) {
        let mut is_gone = self.is_gone.lock();
        for tracker in trackers {
            self.about.on_tracker_event(tracker, TrackerEvent::LetGo);
        }
        *is_gone = true;
    }

    fn give(&self, found: Vec<SocketAddr>) {
        if found.is_empty() {
            return;
        }
        let reader = {
            let mut peers = self.peers.lock();
            let room = MOST_PEERS.saturating_sub(peers.found.len());
            peers.found.extend(found.into_iter().take(room));
            peers.reader.take()
        };
        if let Some(reader) = reader {
            reader.wake();
        }
    }
}

/// A torrent to announce.
pub struct TorrentToAnnounce {
    pub info_hash: Id20,
    /// The trackers in tiers: by the tier given, then in this order. One without a tier gets one of
    /// its own after the others.
    pub trackers: Vec<(TrackerUrl, Option<u32>)>,
    pub about: Box<dyn TorrentStatsProvider>,
    pub force_interval: Option<Duration>,
}

/// What the announces of a session have in common.
pub struct TrackerCommsConfig {
    pub peer_id: Id20,
    // This MUST be set as trackers don't work with 0 port.
    pub announce_port: u16,
    pub net: Arc<dyn TrackerNet>,
    pub udp_client: UdpTrackerClient,
    pub options: TrackerOptions,
    /// libtorrent's `max_concurrent_http_announces`.
    pub max_http_announces: Option<usize>,
}

/// The announces of a session. Air and Intake are two sessions: what one learns of a tracker is not
/// the other's.
pub struct TrackerComms {
    shared: Arc<Shared>,
}

pub(crate) struct Shared {
    pub config: TrackerCommsConfig,
    began: Instant,
    /// Never held while a torrent is asked or told anything: torrents call for announces with their
    /// own locks held (`Reannounce`).
    schedule: Mutex<Schedule>,
    /// What torrents called for since the last turn. A lock of its own, for the same reason.
    calls: Mutex<HashMap<Id20, Call>>,
    next_id: AtomicU32,
    /// Something is to be done before the next thing is due.
    wake: Arc<Notify>,
    all_stopped: Notify,
    runtime: tokio::runtime::Handle,
}

impl TrackerComms {
    /// Called in a tokio runtime, which everything runs on.
    pub fn new(config: TrackerCommsConfig) -> Self {
        let places = config.max_http_announces.unwrap_or(HTTP_PLACES);
        let shared = Arc::new(Shared {
            schedule: Mutex::new(Schedule::new(&config.options, places)),
            config,
            began: Instant::now(),
            calls: Default::default(),
            next_id: AtomicU32::new(0),
            wake: Default::default(),
            all_stopped: Default::default(),
            runtime: tokio::runtime::Handle::current(),
        });
        tokio::spawn(drive(Arc::downgrade(&shared), shared.wake.clone()));
        Self { shared }
    }

    /// The peers that the torrent's trackers name, from the first poll on: the trackers hear
    /// "started" then, and "stopped" when the stream is dropped. None: it has no tracker that can be
    /// asked.
    pub fn start(&self, torrent: TorrentToAnnounce) -> Option<TrackerPeers> {
        let TorrentToAnnounce { info_hash, mut trackers, about, force_interval } = torrent;
        trackers.retain(|(t, _)| {
            let known = ["http:", "https:", "udp:"].iter().any(|s| t.as_str().starts_with(s));
            if !known {
                debug!("unsupported tracker URL: {t}");
            }
            known
        });
        if trackers.is_empty() {
            debug!(?info_hash, "trackers list is empty");
            return None;
        }
        // The number of a slot is a u16. Nobody has as many trackers.
        trackers.truncate(usize::from(u16::MAX));
        let torrent = Arc::new(Torrent {
            id: self.shared.next_id.fetch_add(1, Ordering::Relaxed),
            key: rand::random(),
            info_hash,
            about,
            force_interval,
            peers: Default::default(),
            is_gone: Mutex::new(false),
        });
        Some(TrackerPeers { shared: self.shared.clone(), torrent, trackers: Some(trackers) })
    }

    #[cfg(test)]
    pub(crate) fn assert_rests(&self, torrents: usize) {
        self.shared.schedule.lock().assert_rests(torrents);
    }

    /// Where the torrents with this hash call for an announce.
    pub fn reannounce(&self, info_hash: Id20) -> Reannounce {
        Reannounce { shared: Arc::downgrade(&self.shared), info_hash }
    }

    /// BoltTorrent (issue #78): waits until every "stopped" announce that is on its way was sent,
    /// or given up.
    pub async fn every_stopped_is_told(&self) {
        loop {
            let mut over = std::pin::pin!(self.shared.all_stopped.notified());
            over.as_mut().enable();
            if self.shared.schedule.lock().all_stopped() {
                return;
            }
            over.await;
        }
    }
}

/// How a torrent calls for its trackers out of turn. Does nothing while it does not run.
pub struct Reannounce {
    shared: Weak<Shared>,
    info_hash: Id20,
}

impl Reannounce {
    fn call(&self, call: Call) {
        let Some(shared) = self.shared.upgrade() else { return };
        {
            let mut calls = shared.calls.lock();
            let known = calls.entry(self.info_hash).or_insert(call);
            *known = call.max(*known);
        }
        shared.wake.notify_one();
    }

    /// Announces to every tracker now; to one that asked not to be announced to so soon, as soon as
    /// it allows, unless it is to be told that the download ended.
    pub fn notify_waiters(&self) {
        self.call(Call::Now);
    }

    /// BoltTorrent (issue #53): the torrent could use more peers. A tracker that named a "min
    /// interval" is announced to as soon as that is over; the others keep their interval.
    pub fn more_peers(&self) {
        self.call(Call::MorePeers);
    }
}

/// The peers a torrent's trackers name (`TrackerComms::start`).
pub struct TrackerPeers {
    shared: Arc<Shared>,
    torrent: Arc<Torrent>,
    /// Until the first poll.
    trackers: Option<Vec<(TrackerUrl, Option<u32>)>>,
}

impl Stream for TrackerPeers {
    type Item = SocketAddr;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<SocketAddr>> {
        let this = self.get_mut();
        if let Some(trackers) = this.trackers.take() {
            let wants_peers = this.torrent.about.get().wants_peers();
            let (shared, torrent) = (&this.shared, this.torrent.clone());
            shared.schedule.lock().join(torrent, &trackers, wants_peers, shared.now());
            shared.wake.notify_one();
        }
        let mut peers = this.torrent.peers.lock();
        if let Some(peer) = peers.found.pop_front() {
            if peers.found.is_empty() {
                peers.found = VecDeque::new();
            }
            return Poll::Ready(Some(peer));
        }
        if !peers.reader.as_ref().is_some_and(|r| r.will_wake(cx.waker())) {
            peers.reader = Some(cx.waker().clone());
        }
        Poll::Pending
    }
}

impl Drop for TrackerPeers {
    fn drop(&mut self) {
        if self.trackers.is_some() {
            return;
        }
        let shared = &self.shared;
        let within = shared.config.options.stop_timeout;
        let let_go = shared.schedule.lock().leave(self.torrent.id, within, shared.now());
        self.torrent.let_go(&let_go);
        shared.wake.notify_one();
    }
}

/// Does what is due, and sleeps until something else is. Ends with the last user of the announces,
/// but not before every tracker heard that its torrents stopped.
async fn drive(shared: Weak<Shared>, wake: Arc<Notify>) {
    loop {
        let Some(at_work) = shared.upgrade() else { return };
        let next = at_work.turn();
        let is_told = at_work.schedule.lock().all_stopped();
        let _until_told = (!is_told).then_some(at_work);
        let sleep = async {
            match next {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = sleep => {}
            () = wake.notified() => {}
        }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.wake.notify_one();
    }
}

impl Shared {
    fn now(&self) -> Ms {
        u64::try_from(self.began.elapsed().as_millis()).unwrap_or(Ms::MAX)
    }

    /// Does what is due now. Gives when the next thing is.
    fn turn(self: &Arc<Self>) -> Option<Instant> {
        self.heed_calls();
        let Turn { news, asks, stops } = self.schedule.lock().turn(self.now());
        // Before the announces go: what comes of one is told after this.
        for (torrent, tracker, news) in news {
            torrent.tell(
                &tracker,
                match news {
                    News::Due => TrackerEvent::Due,
                    News::HostDown(error) => TrackerEvent::Failed(error),
                },
            );
        }
        let mut schedule = self.schedule.lock();
        for ask in asks {
            let key = ask.key;
            // Called off meanwhile.
            if !schedule.is_asked(key) {
                continue;
            }
            let span = debug_span!(parent: None, "tracker", tracker = %ask.url, info_hash = ?ask.torrent.info_hash);
            let task = self.runtime.spawn(self.clone().announce(ask).instrument(span));
            // The lock is still held: the end of the announce comes after this.
            schedule.flies(key, task);
        }
        for (id, stop) in stops {
            self.runtime.spawn(self.clone().tell_stopped(id, stop));
        }
        let next = schedule.next();
        let is_quiet = schedule.all_stopped();
        drop(schedule);
        if is_quiet {
            self.all_stopped.notify_waiters();
        }
        Some(self.began + Duration::from_millis(next?))
    }

    fn heed_calls(&self) {
        let calls = std::mem::take(&mut *self.calls.lock());
        if calls.is_empty() {
            return;
        }
        let called = self.schedule.lock().with_hashes(|hash| calls.contains_key(hash));
        for torrent in called {
            let Some(call) = calls.get(&torrent.info_hash) else { continue };
            let stats = torrent.about.get();
            let mut schedule = self.schedule.lock();
            schedule.call(torrent.id, *call, stats.is_downloaded(), stats.wants_peers(), self.now());
        }
    }

    /// One announce, and what comes of it.
    async fn announce(self: Arc<Self>, ask: Ask) {
        let Ask { key, torrent, url, host, told, mut no_scrape } = ask;
        let stats = torrent.about.get();
        let event = match told {
            None => Some(Event::Started),
            Some(told) if stats.is_downloaded() && !told.completed => Some(Event::Completed),
            Some(_) => None,
        };
        let sent = self.now();
        {
            let mut schedule = self.schedule.lock();
            schedule.set_wants_peers(key.torrent, stats.wants_peers());
            if event == Some(Event::Completed) {
                // Now, not when it was answered: a torrent that stops meanwhile does not say it twice.
                schedule.set_told(key, Told { completed: true });
            }
        }
        torrent.tell(&url, TrackerEvent::Asked);
        let result = self.request(&torrent, &url, host, event, &stats).await;
        let end = match result {
            Ok(a) => {
                let at = self.now();
                {
                    let mut schedule = self.schedule.lock();
                    if event == Some(Event::Started) {
                        schedule.set_told(key, Told { completed: stats.complete });
                    }
                    // The others at this host need not wait for the rest.
                    schedule.host_answered(host, sent, at);
                }
                self.wake.notify_one();
                let Announced { interval, min_interval, seeders, leechers, peers, warning } = a;
                let next = torrent.force_interval.unwrap_or(interval);
                torrent.tell(
                    &url,
                    TrackerEvent::Announced { seeders, leechers, peers: peers.len(), interval: next, warning },
                );
                torrent.give(peers);
                if seeders.is_none() && leechers.is_none() && !no_scrape {
                    no_scrape = !self.ask_counts(&torrent, &url).await;
                }
                End::Answered { at, next, least: min_interval, no_scrape }
            }
            Err(e) => {
                let text: Arc<str> = format!("{e:#}").into();
                debug!("error calling tracker: {text}");
                torrent.tell(&url, TrackerEvent::Failed(text.clone()));
                let mut schedule = self.schedule.lock();
                if event == Some(Event::Completed) {
                    schedule.set_told(key, Told { completed: false });
                }
                if e.is::<BadAnswer>() {
                    schedule.host_answered(host, sent, self.now());
                    End::Refused
                } else {
                    End::Nobody(text)
                }
            }
        };
        self.schedule.lock().finish(key, end, self.now());
        self.wake.notify_one();
    }

    /// BoltTorrent (issue #56): the tracker answered without saying how many seeds and peers
    /// there are. Where it can be asked for them alone it is, once for each such announce and by
    /// the same way out. False: it does not tell them, and is left alone while the torrent runs.
    async fn ask_counts(&self, torrent: &Torrent, tracker: &TrackerUrl) -> bool {
        let url = tracker.url();
        if crate::scrape::scrape_url(&url).is_none() {
            return false;
        }
        let hash = [torrent.info_hash];
        let asked = crate::scrape::scrape(&url, &hash, self.config.net.as_ref(), &self.config.udp_client);
        let told = match tokio::time::timeout(SCRAPE_TIMEOUT, asked).await {
            Ok(Ok(told)) => told.get(&torrent.info_hash).copied(),
            Ok(Err(e)) => {
                debug!("the tracker does not tell its numbers: {e:#}");
                None
            }
            Err(_) => None,
        };
        if let Some(numbers) = told {
            torrent.tell(tracker, TrackerEvent::Counted(numbers));
        }
        told.is_some()
    }

    /// Tells one tracker the torrent stopped, and before that that it was finished if the
    /// tracker does not know (the end of the download may be what ended the stream).
    async fn tell_stopped(self: Arc<Self>, id: u32, stop: Stop) {
        let Stop { torrent, url, told, host, until, after } = stop;
        let until = self.began + Duration::from_millis(until);
        let telling = async {
            if let Some(after) = after {
                let _ = after.await;
            }
            let stats = torrent.about.get();
            let owes = stats.is_downloaded() && !told.completed;
            for event in owes.then_some(Event::Completed).into_iter().chain([Event::Stopped]) {
                let result = self.request(&torrent, &url, host, Some(event), &stats).await;
                match &result {
                    Ok(_) => debug!(tracker = %url.host(), ?event, "told the tracker"),
                    Err(e) => debug!(tracker = %url.host(), ?event, "announce failed: {e:#}"),
                }
                if let Err(e) = result
                    && !e.is::<BadAnswer>()
                {
                    return Err(format!("{e:#}").into());
                }
            }
            Ok(())
        };
        let end = tokio::time::timeout_at(until, telling).await.ok();
        self.schedule.lock().stopped(id, end, self.now());
        self.wake.notify_one();
    }

    pub(crate) fn with_udp_addresses<R>(
        &self,
        host: u32,
        f: impl FnOnce(&mut crate::schedule::UdpAddresses, Ms) -> R,
    ) -> Option<R> {
        let now = self.now();
        self.schedule.lock().udp_addresses(host).map(|found| f(found, now))
    }
}
