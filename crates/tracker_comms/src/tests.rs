//! The announces of a session against trackers that are a script. Nothing leaves this computer, and
//! hardly a test waits: the clock stands still and jumps to whatever comes next.

use std::{
    collections::{HashMap, HashSet},
    net::{IpAddr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use futures::{StreamExt, future::BoxFuture};
use librqbit_core::hash_id::Id20;
use parking_lot::Mutex;
use tokio::{task::JoinHandle, time::Instant};
use url::Url;

use crate::{
    HttpResponse, Reannounce, Scraped, TorrentStatsProvider, TorrentToAnnounce, TrackerComms, TrackerCommsConfig,
    TrackerCommsStats, TrackerEvent, TrackerNet, TrackerOptions, TrackerUrl, UdpTrackerClient,
};

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

async fn after(n: u64) {
    tokio::time::sleep(secs(n)).await;
}

/// How a host answers.
#[derive(Clone, Copy)]
struct Host {
    says: Says,
    /// So much later.
    after: Duration,
    interval: u64,
    min_interval: Option<u64>,
    /// None: it tells the numbers of seeds and peers; else whether it does when asked for them alone.
    silent: Option<bool>,
}

#[derive(Clone, Copy, PartialEq)]
enum Says {
    Peers,
    /// Nobody answers.
    Nothing,
    Status(u16),
    /// It has something against the torrents whose hash begins with this byte.
    No(u8),
}

const ANSWERS: Host = Host {
    says: Says::Peers,
    after: Duration::ZERO,
    interval: 3600,
    min_interval: None,
    silent: None,
};
/// A connection that is refused, as Windows takes its time over it.
const DEAD: Host = Host { says: Says::Nothing, after: Duration::from_secs(2), ..ANSWERS };
/// A connection that is taken and never answered.
const HANGS: Host = Host { says: Says::Nothing, after: Duration::from_secs(30), ..ANSWERS };

#[derive(Clone)]
struct Asked {
    at: Duration,
    host: String,
    query: String,
}

impl Asked {
    fn field(&self, name: &str) -> &str {
        let value = self.query.split('&').find_map(|p| p.strip_prefix(name)?.strip_prefix('='));
        value.unwrap_or("-")
    }
}

/// HTTP trackers by their hosts. One that is not named answers at once, with an interval of an hour
/// and one peer.
struct FakeNet {
    began: Instant,
    hosts: Mutex<HashMap<String, Host>>,
    asked: Arc<Mutex<Vec<Asked>>>,
    /// A "stopped" announce reaches the tracker (is put in `asked`) this late.
    stop_delay: Mutex<Duration>,
    /// Requests now, and the most at once; by host, and all together as "".
    busy: Arc<Mutex<HashMap<String, (usize, usize)>>>,
    /// The addresses of names.
    names: Mutex<HashMap<String, Vec<IpAddr>>>,
}

impl FakeNet {
    fn new(hosts: &[(&str, Host)]) -> Arc<Self> {
        Arc::new(Self {
            began: Instant::now(),
            hosts: Mutex::new(hosts.iter().map(|(name, h)| (name.to_string(), *h)).collect()),
            asked: Default::default(),
            stop_delay: Default::default(),
            busy: Default::default(),
            names: Default::default(),
        })
    }

    fn set(&self, host: &str, how: Host) {
        self.hosts.lock().insert(host.into(), how);
    }

    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().clone()
    }

    fn at(&self, host: &str) -> Vec<Asked> {
        self.asked().into_iter().filter(|a| a.host == host).collect()
    }

    /// The hosts asked, in order.
    fn order(&self) -> Vec<String> {
        self.asked().into_iter().map(|a| a.host).collect()
    }

    fn most_at_once(&self, host: &str) -> usize {
        self.busy.lock().get(host).map_or(0, |(_, most)| *most)
    }

    /// The seconds, whole ones, at which a host was asked.
    fn times(&self, host: &str) -> Vec<u64> {
        self.at(host).iter().map(|a| a.at.as_secs()).collect()
    }
}

/// Counts a request for as long as it is there.
struct Busy(Arc<Mutex<HashMap<String, (usize, usize)>>>, String);

impl Busy {
    fn new(net: &FakeNet, host: &str) -> Self {
        for name in ["", host] {
            let mut busy = net.busy.lock();
            let (now, most) = busy.entry(name.into()).or_default();
            *now += 1;
            *most = (*most).max(*now);
        }
        Self(net.busy.clone(), host.into())
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        for name in ["", &self.1] {
            self.0.lock().get_mut(name).unwrap().0 -= 1;
        }
    }
}

impl TrackerNet for FakeNet {
    fn http_get(&self, url: Url) -> BoxFuture<'static, anyhow::Result<HttpResponse>> {
        let name = url.host_str().unwrap_or_default().to_owned();
        let query = url.query().unwrap_or_default().to_owned();
        let busy = Busy::new(self, &name);
        let host = self.hosts.lock().get(&name).copied().unwrap_or(ANSWERS);
        let asked = |host: String| Asked { at: self.began.elapsed(), host, query: query.clone() };
        if url.path() == "/scrape" {
            self.asked.lock().push(asked(format!("{name}/scrape")));
            let mut body = b"d5:filesd20:".to_vec();
            body.extend_from_slice(&[7; 20]);
            body.extend_from_slice(b"d8:completei12e10:incompletei3eeee");
            let status = if host.silent == Some(true) { 200 } else { 404 };
            return Box::pin(async move { Ok(HttpResponse { status, body }) });
        }
        let asked = asked(name);
        let hash = urlencoding::decode_binary(asked.field("info_hash").as_bytes()).into_owned();
        let late = Some(*self.stop_delay.lock())
            .filter(|d| !d.is_zero() && asked.field("event") == "stopped")
            .map(|delay| (delay, self.asked.clone(), asked.clone()));
        if late.is_none() {
            self.asked.lock().push(asked);
        }
        let counts = if host.silent.is_some() { "" } else { "8:completei5e10:incompletei1e" };
        let min = host.min_interval.map_or(String::new(), |m| format!("12:min intervali{m}e"));
        let body = [
            format!("d{counts}8:intervali{}e{min}", host.interval).as_bytes(),
            b"5:peers6:\x7f\x00\x00\x01\x1a\xe1e",
        ]
        .concat();
        Box::pin(async move {
            let _busy = busy;
            if let Some((delay, log, asked)) = late {
                tokio::time::sleep(delay).await;
                log.lock().push(asked);
            }
            tokio::time::sleep(host.after).await;
            let answer = |status, body| Ok(HttpResponse { status, body });
            match host.says {
                Says::Nothing => anyhow::bail!("down"),
                Says::Status(status) => answer(status, Vec::new()),
                Says::No(byte) if hash.first() == Some(&byte) => {
                    answer(200, b"d14:failure reason20:unregistered torrente".to_vec())
                }
                Says::Peers | Says::No(_) => answer(200, body),
            }
        })
    }

    fn resolve(&self, host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>> {
        let known = self.names.lock().get(&host).cloned();
        Box::pin(async move { known.ok_or_else(|| anyhow::anyhow!("no DNS in this test")) })
    }
}

/// A torrent whose numbers a test sets, with what was heard of its trackers.
#[derive(Clone, Default)]
struct FakeTorrent {
    sent: Arc<AtomicUsize>,
    fetched: Arc<AtomicUsize>,
    complete: Arc<AtomicBool>,
    /// The trackers that are due or being asked.
    waits: Arc<Mutex<HashSet<String>>>,
    /// What was told of each: "due", "asked", "let go", "answered", an error, by its host.
    told: Arc<Mutex<Vec<(String, String)>>>,
    /// The numbers trackers told when asked for them alone, by host.
    counted: Arc<Mutex<Vec<(String, Scraped)>>>,
}

impl FakeTorrent {
    fn seed() -> Self {
        let this = Self::default();
        this.complete.store(true, Ordering::SeqCst);
        this
    }

    /// One like it, whose news go to the same place.
    fn another(&self) -> Self {
        Self { waits: Default::default(), ..self.clone() }
    }

    fn finish(&self) {
        self.fetched.store(600, Ordering::SeqCst);
        self.complete.store(true, Ordering::SeqCst);
    }

    /// What was told of one tracker, but for its turns.
    fn heard(&self, host: &str) -> Vec<String> {
        let told = self.told.lock();
        let of = told.iter().filter(|(h, what)| h == host && what != "due" && what != "asked");
        of.map(|(_, what)| what.clone()).collect()
    }

    fn answers(&self) -> usize {
        self.told.lock().iter().filter(|(_, what)| what == "answered").count()
    }
}

impl TorrentStatsProvider for FakeTorrent {
    fn get(&self) -> TrackerCommsStats {
        let complete = self.complete.load(Ordering::SeqCst);
        TrackerCommsStats {
            uploaded_bytes: self.sent.load(Ordering::SeqCst) as u64,
            fetched_bytes: self.fetched.load(Ordering::SeqCst) as u64,
            downloaded_bytes: if complete { 1000 } else { 400 },
            total_bytes: 1000,
            complete,
        }
    }

    fn on_tracker_event(&self, tracker: &TrackerUrl, event: TrackerEvent) {
        let host = tracker.host().to_string();
        let what = match event {
            TrackerEvent::Counted(n) => return self.counted.lock().push((host, n)),
            TrackerEvent::Due => "due".to_owned(),
            TrackerEvent::Asked => "asked".to_owned(),
            TrackerEvent::LetGo => "let go".to_owned(),
            TrackerEvent::Announced { .. } => "answered".to_owned(),
            TrackerEvent::Failed(e) => e.to_string(),
        };
        if matches!(&*what, "due" | "asked") {
            self.waits.lock().insert(host.clone());
        } else {
            assert!(self.waits.lock().remove(&host) || what == "down", "nobody waited: {what}");
        }
        self.told.lock().push((host, what));
    }
}

/// The announces of one session.
struct Session {
    net: Arc<FakeNet>,
    comms: TrackerComms,
}

/// A torrent whose stream is read.
struct Running {
    reader: JoinHandle<()>,
    now: Reannounce,
}

impl Running {
    async fn stop(self) {
        self.reader.abort();
        let _ = self.reader.await;
    }
}

const HASH: Id20 = librqbit_core::hash_id::Id([7; 20]);

fn url(tracker: &str) -> TrackerUrl {
    let tracker = match tracker.contains("://") {
        true => tracker.to_owned(),
        false => format!("http://{tracker}/announce"),
    };
    TrackerUrl::from(&Url::parse(&tracker).unwrap())
}

impl Session {
    async fn new(hosts: &[(&str, Host)], options: TrackerOptions) -> Self {
        Self::on(FakeNet::new(hosts), options).await
    }

    async fn on(net: Arc<FakeNet>, options: TrackerOptions) -> Self {
        let comms = TrackerComms::new(TrackerCommsConfig {
            peer_id: Id20::new([8; 20]),
            announce_port: 6881,
            net: net.clone(),
            udp_client: UdpTrackerClient::new(None, true).await.unwrap(),
            options,
            max_http_announces: None,
        });
        Self { net, comms }
    }

    /// `trackers`: hosts or addresses, with their tiers.
    fn start_as(
        &self,
        info_hash: Id20,
        torrent: impl TorrentStatsProvider + 'static,
        trackers: &[(&str, Option<u32>)],
    ) -> Running {
        let torrent = TorrentToAnnounce {
            info_hash,
            trackers: trackers.iter().map(|(t, tier)| (url(t), *tier)).collect(),
            about: Box::new(torrent),
            force_interval: None,
        };
        let mut peers = self.comms.start(torrent).unwrap();
        Running {
            reader: tokio::spawn(async move { while peers.next().await.is_some() {} }),
            now: self.comms.reannounce(info_hash),
        }
    }

    fn start(&self, torrent: &FakeTorrent, trackers: &[&str]) -> Running {
        let trackers: Vec<_> = trackers.iter().map(|t| (*t, None)).collect();
        self.start_as(HASH, torrent.clone(), &trackers)
    }

    /// `n` torrents of these trackers.
    fn start_many(&self, n: u32, torrent: &FakeTorrent, trackers: &[&str]) -> Vec<Running> {
        let trackers: Vec<_> = trackers.iter().map(|t| (*t, None)).collect();
        (0..n).map(|i| self.start_as(hash(i), torrent.another(), &trackers)).collect()
    }
}

fn hash(i: u32) -> Id20 {
    let mut hash = [0; 20];
    hash[..4].copy_from_slice(&i.to_be_bytes());
    Id20::new(hash)
}

fn stops() -> TrackerOptions {
    TrackerOptions { stop_timeout: secs(2), ..Default::default() }
}

/// The first tracker of a tier that answers.
fn tiers(all_tiers: bool) -> TrackerOptions {
    TrackerOptions { all_in_tier: false, all_tiers, ..Default::default() }
}

/// The events of the announces, with the bytes they told of.
fn told(net: &FakeNet) -> Vec<String> {
    let fields = ["event", "uploaded", "downloaded", "left"];
    net.asked().iter().map(|a| fields.map(|f| a.field(f)).join(" ")).collect()
}

fn events(asked: &[Asked]) -> Vec<&str> {
    asked.iter().map(|a| a.field("event")).collect()
}

#[tokio::test(start_paused = true)]
async fn tiers_follow_the_given_order_and_unknown_trackers_come_last() {
    let down = ["a", "b", "c", "z"].map(|h| (h, DEAD));
    let s = Session::new(&down, tiers(false)).await;
    let trackers = [("a", Some(1)), ("b", Some(0)), ("c", Some(0)), ("z", None)];
    let _t = s.start_as(HASH, (), &trackers);
    after(9).await;
    assert_eq!(s.net.order(), ["b", "c", "a", "z"]);
}

#[tokio::test(start_paused = true)]
async fn one_tracker_per_tier_and_first_tier_only() {
    let s = Session::new(&[("a1", DEAD)], tiers(false)).await;
    let trackers = [("a1", Some(0)), ("a2", Some(0)), ("a3", Some(0)), ("b1", Some(1))];
    let torrent = FakeTorrent::default();
    let _t = s.start_as(HASH, torrent.clone(), &trackers);
    after(600).await;
    // a1 failed, a2 answered: a3 and the second tier are left alone, and nobody waits for a1.
    assert_eq!(s.net.order(), ["a1", "a2"]);
    assert_eq!(events(&s.net.asked()), ["started"; 2]);
    // The one that worked fails: the others are asked then, the first in its turn.
    s.net.set("a2", DEAD);
    s.net.set("a3", DEAD);
    after(3600).await;
    assert_eq!(s.net.order()[..6], ["a1", "a2", "a2", "a3", "a1", "b1"]);
    assert_eq!(torrent.heard("b1"), ["answered"]);
}

#[tokio::test(start_paused = true)]
async fn every_tier_when_asked_and_announce_ip() {
    let options = TrackerOptions {
        announce_ip: Some("203.0.113.7".parse().unwrap()),
        ..tiers(true)
    };
    let s = Session::new(&[("a1", Host { after: secs(20), ..ANSWERS })], options).await;
    let _t = s.start_as(HASH, (), &[("a1", Some(0)), ("a2", Some(0)), ("b1", Some(1))]);
    after(5).await;
    // One tier does not wait for another.
    assert_eq!(s.net.order(), ["a1", "b1"]);
    assert!(s.net.asked().iter().all(|a| a.field("ip") == "203.0.113.7"));
}

/// In a tier whose trackers are all down each is tried again when its host's time comes, and the first
/// that answers is the one.
#[tokio::test(start_paused = true)]
async fn a_tier_that_is_down_comes_back() {
    let s = Session::new(&[("a1", DEAD), ("a2", DEAD)], tiers(true)).await;
    let torrents: Vec<_> = (0..20)
        .map(|i| s.start_as(hash(i), (), &[("a1", Some(0)), ("a2", Some(0))]))
        .collect();
    after(100).await;
    let (first, second) = (s.net.times("a1").len(), s.net.times("a2").len());
    assert!((4..=5).contains(&first) && (4..=5).contains(&second), "{first} {second}");
    s.net.set("a2", ANSWERS);
    after(200).await;
    assert_eq!(s.net.at("a2").len(), second + 20, "each torrent, once");
    let alone = s.net.at("a1").len();
    after(3000).await;
    assert_eq!(s.net.at("a1").len(), alone, "nobody needs it now");
    drop(torrents);
}

/// Issue #56: a tracker that says nothing of its numbers is asked for them alone, after an
/// announce and no oftener; one that has none to tell is asked once.
#[tokio::test(start_paused = true)]
async fn numbers_an_announce_left_out_are_asked_for_with_it() {
    let silent = |tells| Host { silent: Some(tells), ..ANSWERS };
    let s = Session::new(&[("tells", silent(true)), ("mute", silent(false))], Default::default()).await;
    let torrent = FakeTorrent::default();
    let t = s.start(&torrent, &["tells", "mute", "counts"]);
    for n in [1, 2] {
        after(1).await;
        let of = |kind: &str| s.net.at(kind).len();
        assert_eq!((of("tells"), of("tells/scrape")), (n, n));
        assert_eq!((of("mute"), of("mute/scrape")), (n, 1), "it has none to tell");
        assert_eq!((of("counts"), of("counts/scrape")), (n, 0), "it told them already");
        t.now.notify_waiters();
    }
    let told = ("tells".to_owned(), Scraped { seeders: 12, leechers: 3 });
    assert_eq!(*torrent.counted.lock(), vec![told; 2]);
}

/// Trackers announced together keep their own schedules: one that asks for an hour is not
/// called at another one's one-minute pace, and one that fails waits for its own back-off.
#[tokio::test(start_paused = true)]
async fn each_tracker_keeps_its_own_interval() {
    for all_tiers in [true, false] {
        let fast = Host { interval: 60, ..ANSWERS };
        let options = TrackerOptions { all_tiers, ..Default::default() };
        let s = Session::new(&[("fast", fast), ("down", Host { after: secs(0), ..DEAD })], options).await;
        let _t = s.start_as(HASH, (), &[("fast", Some(0)), ("slow", Some(0)), ("down", Some(0))]);
        after(130).await;
        assert_eq!(s.net.times("fast"), [0, 60, 120]);
        assert_eq!(s.net.times("slow"), [0]);
        // At once, after 10 s, 20 s and 40 s more (and a bit of jitter each time).
        let down = s.net.times("down");
        assert_eq!(down.len(), 4, "{down:?}");
        assert!((10..=11).contains(&down[1]) && (30..=33).contains(&down[2]), "{down:?}");
    }
}

/// "started" once, "completed" once and as soon as the download ends, and true numbers,
/// also in "stopped". With tiers and without.
#[tokio::test(start_paused = true)]
async fn a_tracker_hears_each_event_once() {
    for all_in_tier in [true, false] {
        let s = Session::new(&[], TrackerOptions { all_in_tier, ..stops() }).await;
        let torrent = FakeTorrent::default();
        let t = s.start(&torrent, &["ev"]);
        after(1).await;
        torrent.sent.store(50, Ordering::SeqCst);
        torrent.finish();
        t.now.notify_waiters();
        after(1).await;
        t.now.notify_waiters();
        after(1).await;
        after(3600).await;
        torrent.sent.store(70, Ordering::SeqCst);
        t.stop().await;
        after(1).await;
        let expected = [
            "started 0 0 600",
            "completed 50 600 0",
            "- 50 600 0",
            "- 50 600 0",
            "stopped 70 600 0",
        ];
        assert_eq!(told(&s.net), expected, "all in a tier: {all_in_tier}");
    }
}

/// The download ends while an announce is on its way: "completed" follows it at once.
#[tokio::test(start_paused = true)]
async fn the_end_of_a_download_during_an_announce_is_told_right_after_it() {
    let s = Session::new(&[("t", Host { after: secs(5), ..ANSWERS })], stops()).await;
    let torrent = FakeTorrent::default();
    let t = s.start(&torrent, &["t"]);
    after(2).await;
    torrent.finish();
    t.now.notify_waiters();
    after(9).await;
    assert_eq!(events(&s.net.asked()), ["started", "completed"]);
    assert_eq!(s.net.times("t"), [0, 5]);
    after(3000).await;
    assert_eq!(s.net.asked().len(), 2);
}

/// A torrent that was complete at the start, or turned out to be when its files were
/// checked, was not downloaded: no "completed". One that ends together with its stream is
/// told both.
#[tokio::test(start_paused = true)]
async fn completed_is_said_only_of_a_download() {
    for (complete_at_start, fetched) in [(true, 0), (false, 0), (false, 600)] {
        let s = Session::new(&[], stops()).await;
        let torrent = FakeTorrent::default();
        torrent.complete.store(complete_at_start, Ordering::SeqCst);
        let t = s.start(&torrent, &["seed"]);
        after(1).await;
        torrent.fetched.store(fetched, Ordering::SeqCst);
        torrent.complete.store(true, Ordering::SeqCst);
        t.stop().await;
        after(1).await;
        let asked = s.net.asked();
        if fetched == 0 {
            assert_eq!(events(&asked), ["started", "stopped"]);
        } else {
            assert_eq!(events(&asked), ["started", "completed", "stopped"]);
        }
    }
}

/// "Announce again" waits until the tracker allows it, the end of the download does not.
#[tokio::test(start_paused = true)]
async fn the_min_interval_holds_back_announces_by_hand() {
    for all_in_tier in [true, false] {
        let min = Host { min_interval: Some(300), interval: 1800, ..ANSWERS };
        let options = TrackerOptions { all_in_tier, ..Default::default() };
        let s = Session::new(&[("min", min)], options).await;
        let torrent = FakeTorrent::default();
        let t = s.start(&torrent, &["min"]);
        let asked = || s.net.asked().len();
        after(10).await;
        t.now.notify_waiters();
        after(100).await;
        assert_eq!(asked(), 1, "sooner than the tracker allows");
        after(200).await;
        assert_eq!(asked(), 2, "as soon as it allows");
        after(1700).await;
        assert_eq!(asked(), 2, "the interval, not the least one");
        after(100).await;
        assert_eq!(asked(), 3);
        t.now.notify_waiters();
        after(1).await;
        torrent.finish();
        t.now.notify_waiters();
        after(1).await;
        assert_eq!(asked(), 4, "completed");
        assert_eq!(s.net.asked()[3].field("event"), "completed");
    }
}

/// Issue #53: a download that wants more peers is told of them as soon as the tracker allows,
/// and a tracker that names no least interval keeps the one it gave.
#[tokio::test(start_paused = true)]
async fn wanting_more_peers_never_asks_sooner_than_the_tracker_allows() {
    for (all_in_tier, min_interval, times) in [
        (false, Some(300), [0, 300, 600]),
        (true, Some(300), [0, 300, 600]),
        (false, None, [0, 1800, 3600]),
        (true, None, [0, 1800, 3600]),
    ] {
        let min = Host { min_interval, interval: 1800, ..ANSWERS };
        let options = TrackerOptions { all_in_tier, ..Default::default() };
        let s = Session::new(&[("min", min)], options).await;
        let t = s.start(&FakeTorrent::default(), &["min"]);
        // They are wanted all the time, about once a minute.
        for _ in 0..61 {
            t.now.more_peers();
            after(60).await;
        }
        assert_eq!(s.net.times("min")[..3], times, "all in a tier: {all_in_tier}");
    }
}

/// Issue #36: the torrent can tell an announce on its way ("Updating…") for as long as the
/// tracker takes to answer, including a retry after a failure, and until it is called off.
#[tokio::test(start_paused = true)]
async fn an_announce_on_its_way_can_be_told() {
    let five = |host| Host { after: secs(5), ..host };
    let s = Session::new(&[("up", five(ANSWERS)), ("down", five(DEAD))], Default::default()).await;
    let torrent = FakeTorrent::default();
    let t = s.start(&torrent, &["up", "down"]);
    let waits = || torrent.waits.lock().len();
    after(1).await;
    assert_eq!(waits(), 2, "both trackers are being asked");
    after(5).await;
    assert_eq!(waits(), 0);
    assert_eq!(torrent.heard("up"), ["answered"]);
    assert_eq!(torrent.heard("down"), ["down"]);
    // The failed one is asked again at once on "reannounce now": updating again.
    t.now.notify_waiters();
    after(1).await;
    assert_eq!(waits(), 2);
    after(5).await;
    assert_eq!(waits(), 0);
    t.now.notify_waiters();
    after(1).await;
    assert_eq!(waits(), 2);
    t.stop().await;
    assert_eq!(waits(), 0, "the stream is gone, and its requests with it");
    assert_eq!(torrent.heard("up")[2], "let go");
    after(1).await;
    assert_eq!(s.net.busy.lock()[""].0, 0, "called off");
}

#[tokio::test(start_paused = true)]
async fn reannounce_cuts_a_failed_trackers_back_off_short() {
    let s = Session::new(&[("t", Host { after: secs(0), ..DEAD })], Default::default()).await;
    let torrent = FakeTorrent::default();
    let t = s.start(&torrent, &["t"]);
    after(200).await;
    let before = s.net.asked().len();
    s.net.set("t", ANSWERS);
    t.now.notify_waiters();
    after(1).await;
    assert_eq!(s.net.asked().len(), before + 1);
    assert_eq!(torrent.answers(), 1);
}

#[tokio::test(start_paused = true)]
async fn stopped_goes_to_trackers_that_answered() {
    let s = Session::new(&[("down", DEAD)], stops()).await;
    let t = s.start(&FakeTorrent::default(), &["t", "down"]);
    after(5).await;
    t.stop().await;
    after(1).await;
    assert_eq!(events(&s.net.at("t")), ["started", "stopped"]);
    assert_eq!(events(&s.net.at("down")), ["started"]);
    // None are sent when they are turned off.
    let s = Session::new(&[], Default::default()).await;
    let t = s.start(&FakeTorrent::default(), &["t"]);
    after(1).await;
    t.stop().await;
    after(1).await;
    assert_eq!(events(&s.net.asked()), ["started"]);
}

/// A torrent restarted at once (pause and resume, a changed tracker list): its new
/// "started" reaches the tracker after the old stream's "stopped", not before it.
#[tokio::test(start_paused = true)]
async fn a_new_start_waits_for_the_stopped_announce() {
    let s = Session::new(&[], stops()).await;
    *s.net.stop_delay.lock() = Duration::from_millis(1400);
    let t = s.start(&FakeTorrent::default(), &["seq", "other"]);
    after(1).await;
    t.stop().await;
    // Another tracker of the list has nothing to wait for.
    let _t = s.start(&FakeTorrent::default(), &["seq", "new"]);
    after(1).await;
    assert_eq!(events(&s.net.at("seq")), ["started"]);
    assert_eq!(events(&s.net.at("new")), ["started"]);
    after(2).await;
    assert_eq!(events(&s.net.at("seq")), ["started", "stopped", "started"]);
}

/// An announce that is on its way when the torrent stops does not come after its "stopped".
#[tokio::test(start_paused = true)]
async fn stopped_is_the_last_word() {
    let s = Session::new(&[], stops()).await;
    let t = s.start(&FakeTorrent::default(), &["t"]);
    after(1).await;
    s.net.set("t", HANGS);
    t.now.notify_waiters();
    after(1).await;
    assert_eq!(s.net.busy.lock()["t"].0, 1);
    s.net.set("t", ANSWERS);
    t.stop().await;
    s.comms.every_stopped_is_told().await;
    assert_eq!(events(&s.net.at("t")), ["started", "-", "stopped"]);
    assert_eq!(s.net.busy.lock()["t"].0, 0);
}

/// The end of a session waits for every "stopped" and no longer: not for a tracker that is known to
/// be down, and for one that says nothing any more only as long as it may take.
#[tokio::test(start_paused = true)]
async fn the_last_words_are_waited_for_and_no_longer() {
    let took = async |s: &Session| {
        let from = Instant::now();
        s.comms.every_stopped_is_told().await;
        from.elapsed()
    };
    let slow = Host { after: Duration::from_millis(100), ..ANSWERS };
    let s = Session::new(&[("t", slow)], stops()).await;
    assert_eq!(took(&s).await, Duration::ZERO, "nobody to tell");
    let torrents = s.start_many(500, &FakeTorrent::seed(), &["t"]);
    after(60).await;
    for t in torrents {
        t.stop().await;
    }
    let all = took(&s).await;
    assert_eq!(events(&s.net.at("t")).iter().filter(|e| **e == "stopped").count(), 500);
    assert!(all < Duration::from_millis(1500), "{all:?}");

    let t = s.start(&FakeTorrent::seed(), &["t"]);
    after(1).await;
    s.net.set("t", HANGS);
    t.stop().await;
    assert_eq!(took(&s).await, secs(2));

    let known = Session::new(&[], stops()).await;
    let t = known.start(&FakeTorrent::seed(), &["t"]);
    after(1).await;
    known.net.set("t", DEAD);
    for _ in 0..3 {
        t.now.notify_waiters();
        after(5).await;
    }
    t.stop().await;
    assert_eq!(took(&known).await, Duration::ZERO);
}

/// Nobody answers at a host: one torrent finds it out, the others are told, and until it is back one
/// of them at a time asks, less and less often. When it answers they all follow.
#[tokio::test(start_paused = true)]
async fn a_host_that_is_down_is_found_out_once_for_all() {
    let s = Session::new(&[("down", DEAD)], Default::default()).await;
    let torrents: Vec<FakeTorrent> = (0..1000).map(|_| FakeTorrent::default()).collect();
    let _running: Vec<Running> = (torrents.iter().zip(0..))
        .map(|(t, i)| s.start_as(hash(i), t.clone(), &[("down", None), ("up", None)]))
        .collect();
    after(1).await;
    assert_eq!(s.net.at("down").len(), 1);
    assert!(torrents.iter().all(|t| t.waits.lock().contains("down")), "their turn has come");
    after(4).await;
    assert!(torrents.iter().all(|t| t.heard("down") == ["down"]));
    assert!(torrents.iter().all(|t| t.waits.lock().is_empty()));
    assert!(torrents.iter().all(|t| t.answers() == 1), "the other tracker answered them all");

    // An hour: at 10, 20, 40 s and so on, then every ten minutes, whoever it is.
    after(3600).await;
    let asked = s.net.at("down");
    assert!((10..=12).contains(&asked.len()), "{:?}", s.net.times("down"));
    let who: HashSet<&str> = asked.iter().map(|a| a.field("info_hash")).collect();
    assert!(who.len() > 7, "not always the same one: {}", who.len());
    let heard: usize = torrents.iter().map(|t| t.heard("down").len()).sum();
    assert!(heard < 1000 + 12, "nobody else is told it again: {heard}");
    assert_eq!(s.net.most_at_once("down"), 1);

    s.net.set("down", Host { after: Duration::from_millis(100), ..ANSWERS });
    let from = s.net.at("down").len();
    after(601).await;
    let asked = s.net.at("down").split_off(from);
    assert_eq!(asked.len(), 1000, "each once");
    assert!(torrents.iter().all(|t| t.heard("down").last().unwrap() == "answered"));
    assert!(asked[999].at - asked[0].at < secs(5), "{:?}", asked[999].at - asked[0].at);
}

/// What a session of a thousand torrents with three dead trackers each does to the living one: it is
/// told of all of them in seconds, however the dead ones are dead. It used to stand behind them.
#[tokio::test(start_paused = true)]
async fn living_trackers_are_reached_at_once_among_the_dead() {
    for dead in [DEAD, HANGS] {
        let lives = Host { after: Duration::from_millis(50), ..ANSWERS };
        let hosts = [("d1", dead), ("d2", dead), ("d3", dead), ("lives", lives)];
        let s = Session::new(&hosts, Default::default()).await;
        let _running = s.start_many(1000, &FakeTorrent::seed(), &["d1", "d2", "d3", "lives"]);
        after(2).await;
        assert_eq!(s.net.at("lives").len(), 1000);
        assert_eq!(s.net.most_at_once("d1"), 1);
        assert!(s.net.most_at_once("") <= 50, "{}", s.net.most_at_once(""));
    }
}

/// The first announce to a tracker may lose a packet. The others wait for it, but not that long.
#[tokio::test(start_paused = true)]
async fn a_lost_packet_at_the_start_holds_nobody_up() {
    let s = Session::new(&[("t", HANGS)], Default::default()).await;
    let torrent = FakeTorrent::default();
    let _running = s.start_many(200, &torrent, &["t"]);
    after(1).await;
    s.net.set("t", ANSWERS);
    after(3).await;
    assert_eq!(torrent.answers(), 199);
    after(60).await;
    assert_eq!(torrent.answers(), 200);
}

/// A host that takes long for its answers never keeps others waiting, though it may have most of the
/// places while nobody else wants them.
#[tokio::test(start_paused = true)]
async fn a_slow_host_leaves_room_for_the_others() {
    let hosts = [("slow", Host { after: secs(10), ..ANSWERS }), ("quick", ANSWERS)];
    let s = Session::new(&hosts, Default::default()).await;
    let _slow = s.start_many(600, &FakeTorrent::default(), &["slow"]);
    after(60).await;
    let most = s.net.most_at_once("slow");
    assert!((30..=40).contains(&most), "{most}");
    let from = s.net.began.elapsed();
    let _quick: Vec<Running> =
        (1000..1300).map(|i| s.start_as(hash(i), FakeTorrent::default(), &[("quick", None)])).collect();
    after(1).await;
    let quick = s.net.at("quick");
    assert_eq!(quick.len(), 300);
    assert!(quick[299].at - from < secs(1));
    // Both want places, and both have as good a right to them: the slow one keeps to its share.
    s.net.set("too", Host { after: Duration::from_millis(500), ..ANSWERS });
    let _too: Vec<Running> =
        (2000..3000).map(|i| s.start_as(hash(i), FakeTorrent::default(), &[("too", None)])).collect();
    after(30).await;
    assert!(s.net.at("too").len() > 900, "{}", s.net.at("too").len());
}

/// First what was asked for by hand, then what needs peers.
#[tokio::test(start_paused = true)]
async fn downloads_go_before_seeds_and_by_hand_goes_before_all() {
    let s = Session::new(&[("t", Host { after: secs(1), ..ANSWERS })], Default::default()).await;
    let seeds = s.start_many(400, &FakeTorrent::seed(), &["t"]);
    let downloads: Vec<Running> =
        (1000..1100).map(|i| s.start_as(hash(i), FakeTorrent::default(), &[("t", None)])).collect();
    after(4).await;
    let before = s.net.asked().len();
    assert!(before < 100, "{before}");
    seeds[399].now.notify_waiters();
    tokio::time::sleep(Duration::from_millis(1)).await;
    let next = &s.net.asked()[before];
    assert_eq!(next.field("info_hash"), urlencoding::encode_binary(&hash(399).0));
    after(60).await;
    let lefts: Vec<bool> = s.net.asked().iter().map(|a| a.field("left") == "0").collect();
    assert_eq!(lefts.len(), 500);
    let last_download = lefts.iter().rposition(|seed| !seed).unwrap();
    assert!(last_download < 110, "{last_download}");
    drop(downloads);
}

/// A tracker that has something against one torrent is there for the others, and that one keeps its
/// own back-off.
#[tokio::test(start_paused = true)]
async fn a_refusal_is_of_one_torrent() {
    for refuses in [Says::No(1), Says::Status(404), Says::Status(500)] {
        let s = Session::new(&[("t", Host { says: refuses, ..ANSWERS })], Default::default()).await;
        let (refused, fine) = (FakeTorrent::default(), FakeTorrent::default());
        let _refused = s.start_as(Id20::new([1; 20]), refused.clone(), &[("t", None)]);
        after(100).await;
        let failures = refused.heard("t").len();
        assert_eq!(failures, 4, "{:?}", s.net.times("t"));
        let _fine = s.start_as(Id20::new([2; 20]), fine.clone(), &[("t", None)]);
        after(1).await;
        assert_eq!(s.net.at("t").len(), failures + 1, "it was asked for itself");
        let answered = refuses == Says::No(1);
        assert_eq!(fine.answers() == 1, answered);
        assert_eq!(refused.heard("t").len(), failures);
    }
}

/// A server in front of a tracker that is away answers, and says nothing of the torrent.
#[tokio::test(start_paused = true)]
async fn a_tracker_behind_a_server_is_down_when_the_server_says_so() {
    let s = Session::new(&[("t", Host { says: Says::Status(503), ..ANSWERS })], Default::default()).await;
    let torrent = FakeTorrent::default();
    let _running = s.start_many(500, &torrent, &["t"]);
    after(5).await;
    assert_eq!(s.net.at("t").len(), 1);
    let heard = torrent.told.lock().iter().filter(|(_, what)| what == "tracker responded with HTTP 503").count();
    assert_eq!(heard, 500);
}

/// One connection that breaks does not make a host that answers a dead one; a few in a row do.
#[tokio::test(start_paused = true)]
async fn a_lost_connection_is_no_dead_host() {
    let s = Session::new(&[], Default::default()).await;
    let _first = s.start_many(10, &FakeTorrent::default(), &["t"]);
    after(1).await;
    s.net.set("t", DEAD);
    let lost = FakeTorrent::default();
    let _lost = s.start_as(hash(100), lost.clone(), &[("t", None)]);
    after(3).await;
    assert_eq!(lost.heard("t"), ["down"]);
    s.net.set("t", ANSWERS);
    let next = FakeTorrent::default();
    let _next = s.start_as(hash(101), next.clone(), &[("t", None)]);
    after(1).await;
    assert_eq!(next.heard("t"), ["answered"], "it is asked all the same");
    after(10).await;
    assert_eq!(lost.heard("t"), ["down", "answered"], "after its own back-off");

    s.net.set("t", DEAD);
    let more = s.start_many(200, &FakeTorrent::default(), &["t"]);
    after(30).await;
    let asked = s.net.at("t").len() - 13;
    assert!(asked < 20, "{asked}");
    drop(more);
}

/// Whoever tries a host that is down may stop before anything comes of it: another one does then.
#[tokio::test(start_paused = true)]
async fn somebody_always_tries_a_host_that_is_down() {
    let s = Session::new(&[("t", Host { after: secs(0), ..DEAD })], Default::default()).await;
    let mut running: HashMap<Id20, Running> =
        (0..20).map(|i| (hash(i), s.start_as(hash(i), FakeTorrent::default(), &[("t", None)]))).collect();
    after(200).await;
    s.net.set("t", HANGS);
    // The next one hangs, and its torrent stops.
    let before = s.net.asked().len();
    while s.net.asked().len() == before {
        after(1).await;
    }
    let asks = s.net.asked().pop().unwrap();
    let who = urlencoding::decode_binary(asks.field("info_hash").as_bytes()).into_owned();
    running.remove(&Id20::from_bytes(&who).unwrap()).unwrap().stop().await;
    s.net.set("t", ANSWERS);
    after(25).await;
    assert_eq!(s.net.asked().len(), before + 1 + 19, "the others are asked");
}

/// A torrent that starts is a reason to look at a host again that was not tried for a while, and so is
/// another host that is back: perhaps it was our own network that was away.
#[tokio::test(start_paused = true)]
async fn a_host_is_tried_ahead_of_its_time_when_there_is_a_reason() {
    let s = Session::new(&[("a", DEAD), ("b", DEAD)], Default::default()).await;
    let first = FakeTorrent::default();
    let t = s.start(&first, &["a", "b"]);
    after(1000).await;
    // Ten minutes between two tries by now.
    let (a, b) = (s.net.at("a").len(), s.net.at("b").len());
    after(70).await;
    assert_eq!((s.net.at("a").len(), s.net.at("b").len()), (a, b));
    s.net.set("a", ANSWERS);
    s.net.set("b", ANSWERS);
    let new = FakeTorrent::default();
    let _new = s.start_as(hash(1), new.clone(), &[("a", None)]);
    after(1).await;
    assert_eq!(new.heard("a"), ["answered"]);
    assert_eq!(first.heard("a").last().unwrap(), "answered");
    assert_eq!(first.heard("b").last().unwrap(), "answered");
    drop(t);
}

/// What one session learns of a tracker is not another's.
#[tokio::test(start_paused = true)]
async fn sessions_do_not_share_what_they_learn() {
    let net = FakeNet::new(&[("t", DEAD)]);
    let one = Session::on(net.clone(), Default::default()).await;
    let other = Session::on(net.clone(), Default::default()).await;
    let _one = one.start(&FakeTorrent::default(), &["t"]);
    after(5).await;
    assert_eq!(net.asked().len(), 1);
    let _other = other.start(&FakeTorrent::default(), &["t"]);
    after(1).await;
    assert_eq!(net.asked().len(), 2);
}

/// A tracker that waits for its time is a few dozen bytes, and what a start needed is given back.
#[tokio::test(start_paused = true)]
async fn at_rest_there_are_records_only() {
    let s = Session::new(&[("down", DEAD)], Default::default()).await;
    let _running = s.start_many(1000, &FakeTorrent::seed(), &["up", "down"]);
    after(60).await;
    s.comms.assert_rests(1000);
    assert_eq!(s.net.busy.lock()[""].0, 0);
}

/// A UDP tracker that ignores the first `deaf` packets; the events it was told.
async fn udp_tracker(at: &str, deaf: usize) -> (SocketAddr, Arc<Mutex<Vec<u32>>>) {
    let sock = tokio::net::UdpSocket::bind(at).await.unwrap();
    let addr = sock.local_addr().unwrap();
    let events = Arc::new(Mutex::new(Vec::new()));
    let log = events.clone();
    tokio::spawn(async move {
        let mut buf = [0u8; 200];
        for n in 0.. {
            let (len, from) = sock.recv_from(&mut buf).await.unwrap();
            if n < deaf {
                continue;
            }
            let action = buf[8..12].to_vec();
            let mut answer = [&action[..], &buf[12..16]].concat();
            if action == [0, 0, 0, 0] {
                answer.extend_from_slice(&[9; 8]);
            } else {
                assert_eq!(len, 98);
                log.lock().push(u32::from_be_bytes(buf[80..84].try_into().unwrap()));
                for v in [1800u32, 2, 3] {
                    answer.extend_from_slice(&v.to_be_bytes());
                }
                // One peer, an address of the family that asked.
                if from.is_ipv6() {
                    answer.extend_from_slice(&std::net::Ipv6Addr::LOCALHOST.octets());
                } else {
                    answer.extend_from_slice(&[127, 0, 0, 1]);
                }
                answer.extend_from_slice(&[1, 1]);
            }
            sock.send_to(&answer, from).await.unwrap();
        }
    });
    (addr, events)
}

/// One lost packet does not cost an announce, and the events of UDP trackers are the same
/// as of the others.
#[tokio::test]
async fn a_udp_tracker_gets_the_request_again_and_each_event_once() {
    let (addr, events) = udp_tracker("127.0.0.1:0", 1).await;
    let s = Session::new(&[], stops()).await;
    let torrent = FakeTorrent::default();
    let mut peers = s
        .comms
        .start(TorrentToAnnounce {
            info_hash: HASH,
            trackers: vec![(url(&format!("udp://{addr}")), None)],
            about: Box::new(torrent.clone()),
            force_interval: None,
        })
        .unwrap();
    let now = s.comms.reannounce(HASH);
    let peer = tokio::time::timeout(secs(9), peers.next()).await;
    assert_eq!(peer.expect("the lost packet was not sent again").unwrap().port(), 257);
    let poll = tokio::spawn(async move { while peers.next().await.is_some() {} });
    let soon = || tokio::time::sleep(Duration::from_millis(300));
    soon().await;
    torrent.finish();
    now.notify_waiters();
    soon().await;
    now.notify_waiters();
    soon().await;
    poll.abort();
    let _ = poll.await;
    s.comms.every_stopped_is_told().await;
    use crate::tracker_comms_udp::*;
    assert_eq!(
        *events.lock(),
        vec![EVENT_STARTED, EVENT_COMPLETED, EVENT_NONE, EVENT_STOPPED]
    );
    assert_eq!(torrent.heard("127.0.0.1"), ["answered"; 3]);
}

/// A UDP tracker whose name does not resolve shows an error, and is tried again.
#[tokio::test(start_paused = true)]
async fn a_udp_tracker_without_an_address_shows_an_error() {
    let s = Session::new(&[], Default::default()).await;
    let torrent = FakeTorrent::default();
    let _t = s.start(&torrent, &["udp://nowhere.test:80"]);
    after(20).await;
    let errors = torrent.heard("nowhere.test");
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[0].contains("nowhere.test"), "{errors:?}");
}

/// Every torrent of a UDP tracker with two addresses hears from both, and one that never answers costs
/// them a moment once.
#[tokio::test]
async fn an_address_of_a_udp_tracker_that_is_silent_holds_up_nobody() {
    if tokio::net::UdpSocket::bind("[::1]:0").await.is_err() {
        return; // no IPv6 on this computer
    }
    for silent in [false, true] {
        let (four, on_four) = udp_tracker("127.0.0.1:0", if silent { usize::MAX } else { 0 }).await;
        let (six, on_six) = udp_tracker(&format!("[::1]:{}", four.port()), 0).await;
        let net = FakeNet::new(&[]);
        net.names.lock().insert("t.test".into(), vec![four.ip(), six.ip()]);
        let comms = TrackerComms::new(TrackerCommsConfig {
            peer_id: Id20::new([8; 20]),
            announce_port: 6881,
            net: net.clone(),
            udp_client: UdpTrackerClient::new(None, false).await.unwrap(),
            options: Default::default(),
            max_http_announces: None,
        });
        let s = Session { net, comms };
        let torrent = FakeTorrent::default();
        let from = std::time::Instant::now();
        let running = s.start_many(20, &torrent, &[&format!("udp://t.test:{}", six.port())]);
        while torrent.answers() < 20 && from.elapsed() < secs(9) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(torrent.answers(), 20, "{:?}", torrent.told.lock());
        assert_eq!(on_six.lock().len(), 20);
        assert_eq!(on_four.lock().len(), if silent { 0 } else { 20 });
        assert!(from.elapsed() < secs(3), "{:?}", from.elapsed());
        drop(running);
    }
}
