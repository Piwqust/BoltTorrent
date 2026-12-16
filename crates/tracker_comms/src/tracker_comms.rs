use std::collections::HashMap;
use std::collections::HashSet;
use std::net::IpAddr;
use std::net::SocketAddr;
use std::net::SocketAddrV4;
use std::net::SocketAddrV6;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use anyhow::bail;
use backon::ExponentialBuilder;
use backon::Retryable;
use futures::FutureExt;
use futures::StreamExt;
use futures::future::BoxFuture;
use futures::stream::BoxStream;
use futures::stream::FuturesUnordered;
use tokio::sync::futures::Notified;
use tracing::Instrument;
use tracing::debug;
use tracing::debug_span;
use tracing::trace;
use tracing::trace_span;
use url::Url;

use crate::net::TrackerNet;
use crate::tracker_comms_http;
use crate::tracker_comms_udp;
use crate::tracker_comms_udp::UdpTrackerClient;
use librqbit_core::hash_id::Id20;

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

pub struct TrackerComms {
    info_hash: Id20,
    peer_id: Id20,
    stats: Box<dyn TorrentStatsProvider>,
    force_tracker_interval: Option<Duration>,
    tx: Sender,
    // This MUST be set as trackers don't work with 0 port.
    announce_port: u16,
    net: Arc<dyn TrackerNet>,
    key: u32,
    /// Cuts the wait before the next announce short ("reannounce now").
    reannounce: Option<Arc<tokio::sync::Notify>>,
    opts: TrackerOptions,
    /// Trackers that answered at least once: they are told "stopped" when the torrent stops.
    announced: parking_lot::Mutex<HashSet<Url>>,
}

/// What happened on the last contact with one tracker.
#[derive(Clone, Debug)]
pub enum TrackerEvent {
    Announced {
        seeders: Option<u32>,
        leechers: Option<u32>,
        peers: usize,
        interval: Duration,
        /// The tracker's "warning message" (BEP 3): the announce worked, with a remark.
        warning: Option<String>,
    },
    Failed(String),
}

#[derive(Default)]
pub enum TrackerCommsStatsState {
    #[default]
    None,
    Initializing,
    Paused,
    Live,
}

#[derive(Default)]
pub struct TrackerCommsStats {
    pub uploaded_bytes: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub torrent_state: TrackerCommsStatsState,
}

impl TrackerCommsStats {
    pub fn get_left_to_download_bytes(&self) -> u64 {
        let total = self.total_bytes;
        let down = self.downloaded_bytes;
        if total >= down {
            return total - down;
        }
        0
    }

    pub fn is_completed(&self) -> bool {
        self.downloaded_bytes >= self.total_bytes
    }
}

pub trait TorrentStatsProvider: Send + Sync {
    fn get(&self) -> TrackerCommsStats;

    /// Called after every announce attempt. The default does nothing.
    fn on_tracker_event(&self, _tracker: &Url, _event: TrackerEvent) {}
}

impl TorrentStatsProvider for () {
    fn get(&self) -> TrackerCommsStats {
        Default::default()
    }
}

type Sender = tokio::sync::mpsc::Sender<SocketAddr>;

enum SupportedTracker {
    Udp(Url),
    Http(Url),
}

impl SupportedTracker {
    fn url(&self) -> &Url {
        match self {
            SupportedTracker::Udp(u) | SupportedTracker::Http(u) => u,
        }
    }
}

impl std::fmt::Debug for SupportedTracker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self.url(), f)
    }
}

#[derive(Clone, Copy, Debug)]
enum UdpTrackerResolveResult {
    One(SocketAddr),
    Two(SocketAddrV4, SocketAddrV6),
}

async fn udp_tracker_to_socket_addrs(
    host: url::Host<&str>,
    port: u16,
    net: &dyn TrackerNet,
) -> anyhow::Result<UdpTrackerResolveResult> {
    let res = match host {
        url::Host::Domain(name) => {
            // Use the first IPv4 and the first IPv6 addresses only.

            let mut v4: Option<SocketAddrV4> = None;
            let mut v6: Option<SocketAddrV6> = None;
            for ip in net
                .resolve(name.to_owned())
                .await
                .with_context(|| format!("error looking up hostname {name}"))?
            {
                match (v4, v6, SocketAddr::new(ip, port)) {
                    (None, _, SocketAddr::V4(addr)) => v4 = Some(addr),
                    (_, None, SocketAddr::V6(addr)) => v6 = Some(addr),
                    _ => continue,
                }
            }
            let res = match (v4, v6) {
                (Some(v4), Some(v6)) => UdpTrackerResolveResult::Two(v4, v6),
                (Some(v4), None) => UdpTrackerResolveResult::One(v4.into()),
                (None, Some(v6)) => UdpTrackerResolveResult::One(v6.into()),
                _ => anyhow::bail!("zero addresses returned looking up {name}"),
            };
            trace!(?res, "resolved");
            res
        }
        url::Host::Ipv4(addr) => UdpTrackerResolveResult::One((addr, port).into()),
        url::Host::Ipv6(addr) => UdpTrackerResolveResult::One((addr, port).into()),
    };
    Ok(res)
}

/// The trackers in tiers: by the tier given for each URL, then in the order they came; a
/// tracker without a tier gets one of its own after the others.
fn group_tiers(
    trackers: Vec<SupportedTracker>,
    tiers: &HashMap<Url, usize>,
) -> Vec<Vec<SupportedTracker>> {
    let mut keyed: Vec<(usize, usize, SupportedTracker)> = trackers
        .into_iter()
        .enumerate()
        .map(|(i, t)| {
            let tier = tiers
                .get(t.url())
                .copied()
                .unwrap_or(usize::MAX / 2 + i);
            (tier, i, t)
        })
        .collect();
    keyed.sort_by_key(|(tier, i, _)| (*tier, *i));
    let mut out: Vec<Vec<SupportedTracker>> = Vec::new();
    let mut last = None;
    for (tier, _, t) in keyed {
        if last == Some(tier)
            && let Some(group) = out.last_mut()
        {
            group.push(t);
        } else {
            out.push(vec![t]);
        }
        last = Some(tier);
    }
    out
}

/// The wait after an announce that failed `failures` times in a row: 10 s, doubling, up to
/// 10 minutes, with a little jitter.
fn retry_delay(failures: u32) -> Duration {
    let base = Duration::from_secs(10)
        .saturating_mul(1u32 << failures.saturating_sub(1).min(6))
        .min(Duration::from_secs(600));
    base + Duration::from_millis(rand::random_range(0..1000))
}

/// A "reannounce now" signal armed before an announce starts, so one asked for while the
/// request is on its way is not lost.
type Armed<'a> = Option<Pin<Box<Notified<'a>>>>;

/// One torrent (as one peer: peer id and announced port) at one tracker. Two sessions (Air and
/// Intake) never share a key: they listen on different ports.
type StopKey = (Id20, Id20, u16, Url);

/// "Stopped" announces on their way, across the process. A new announce of the same torrent by
/// the same peer to the same tracker waits for it (a pause and resume, a tracker list or web
/// seed change, a magnet that resolved: the old tracker stream ends just before a new one
/// starts), so the tracker never sees "stopped" after the new "started". The entry ends when
/// the announce is answered, fails or runs out of the stop timeout.
static STOPPING: std::sync::LazyLock<
    parking_lot::Mutex<HashMap<StopKey, tokio::sync::watch::Receiver<()>>>,
> = std::sync::LazyLock::new(Default::default);

/// Holds a "stopped" announce's place in [`STOPPING`] while it runs.
struct StopInFlight {
    key: StopKey,
    rx: tokio::sync::watch::Receiver<()>,
    _tx: tokio::sync::watch::Sender<()>,
}

impl StopInFlight {
    fn start(key: StopKey) -> Self {
        let (tx, rx) = tokio::sync::watch::channel(());
        STOPPING.lock().insert(key.clone(), rx.clone());
        Self { key, rx, _tx: tx }
    }
}

impl Drop for StopInFlight {
    fn drop(&mut self) {
        let mut map = STOPPING.lock();
        if map.get(&self.key).is_some_and(|r| r.same_channel(&self.rx)) {
            map.remove(&self.key);
        }
    }
}

/// Waits until a "stopped" announce of this torrent to this tracker, if one is on its way, is
/// done.
async fn wait_for_stopped(key: &StopKey) {
    let pending = STOPPING.lock().get(key).cloned();
    if let Some(mut rx) = pending {
        debug!(tracker = %key.3, "waiting for the \"stopped\" announce before this one");
        // Nothing is ever sent: this ends when the sender is dropped.
        let _ = rx.changed().await;
    }
}

/// Sends "stopped" to the trackers that answered when the torrent's tracker stream ends.
struct StopGuard {
    comms: Arc<TrackerComms>,
    udp: UdpTrackerClient,
}

impl Drop for StopGuard {
    fn drop(&mut self) {
        let timeout = self.comms.opts.stop_timeout;
        if timeout.is_zero() {
            return;
        }
        let announced: Vec<Url> = self.comms.announced.lock().drain().collect();
        if announced.is_empty() {
            return;
        }
        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            return;
        };
        let comms = self.comms.clone();
        let udp = self.udp.clone();
        // Registered before the spawn: a new stream started right after this one ends sees
        // them.
        let in_flight: Vec<StopInFlight> = announced
            .iter()
            .map(|url| StopInFlight::start(comms.stop_key(url)))
            .collect();
        rt.spawn(async move {
            let all = announced.iter().zip(in_flight).map(|(url, guard)| {
                let comms = &comms;
                let udp = &udp;
                async move {
                    comms.send_stopped(url, udp).await;
                    drop(guard);
                }
            });
            if tokio::time::timeout(timeout, futures::future::join_all(all))
                .await
                .is_err()
            {
                debug!("not every tracker answered \"stopped\" within {timeout:?}");
            }
        });
    }
}

impl TrackerComms {
    // TODO: fix too many args
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        info_hash: Id20,
        peer_id: Id20,
        trackers: HashSet<Url>,
        stats: Box<dyn TorrentStatsProvider>,
        force_interval: Option<Duration>,
        announce_port: u16,
        net: Arc<dyn TrackerNet>,
        udp_client: UdpTrackerClient,
        reannounce: Option<Arc<tokio::sync::Notify>>,
        opts: TrackerOptions,
        tiers: HashMap<Url, usize>,
    ) -> Option<BoxStream<'static, SocketAddr>> {
        let mut trackers = trackers
            .into_iter()
            .filter_map(|t| match t.scheme() {
                "http" | "https" => Some(SupportedTracker::Http(t)),
                "udp" => Some(SupportedTracker::Udp(t)),
                _ => {
                    debug!("unsupported tracker URL: {}", t);
                    None
                }
            })
            .collect::<Vec<_>>();
        if trackers.is_empty() {
            debug!(?info_hash, "trackers list is empty");
            return None;
        }
        trackers.sort_by(|a, b| a.url().cmp(b.url()));

        tracing::trace!(?trackers);

        let (tx, mut rx) = tokio::sync::mpsc::channel::<SocketAddr>(16);

        let s = async_stream::stream! {
            use futures::StreamExt;
            let comms = Arc::new(Self {
                info_hash,
                peer_id,
                stats,
                force_tracker_interval: force_interval,
                tx,
                announce_port,
                net,
                key: rand::random(),
                reannounce,
                opts,
                announced: Default::default(),
            });
            let _stop = StopGuard { comms: comms.clone(), udp: udp_client.clone() };
            let mut futures: FuturesUnordered<BoxFuture<'_, anyhow::Result<()>>> =
                FuturesUnordered::new();
            if comms.opts.all_in_tier && comms.opts.all_tiers {
                for tracker in trackers {
                    futures.push(comms.add_tracker(tracker, &udp_client));
                }
            } else {
                let tiers = group_tiers(trackers, &tiers);
                futures.push(comms.run_tiered(tiers, udp_client.clone()).boxed());
            }
            while !(futures.is_empty()) {
                tokio::select! {
                    addr = rx.recv() => {
                        if let Some(addr) = addr {
                            yield addr;
                        }
                    }
                    e = futures.next(), if !futures.is_empty() => {
                        if let Some(Err(e)) = e {
                            debug!("error: {e}");
                        }
                    }
                }
            }
        };

        Some(s.boxed())
    }

    fn add_tracker<'a>(
        &'a self,
        url: SupportedTracker,
        client: &UdpTrackerClient,
    ) -> BoxFuture<'a, anyhow::Result<()>> {
        let info_hash = self.info_hash;
        match url {
            SupportedTracker::Udp(url) => {
                let span = debug_span!(parent: None, "udp_tracker", tracker = %url, info_hash = ?info_hash);
                self.task_single_tracker_monitor_udp(url, client.clone())
                    .instrument(span)
                    .boxed()
            }
            SupportedTracker::Http(url) => {
                let span = debug_span!(
                    parent: None,
                    "http_tracker",
                    tracker = %url,
                    info_hash = ?info_hash
                );
                self.task_single_tracker_monitor_http(url)
                    .instrument(span)
                    .boxed()
            }
        }
    }

    fn stop_key(&self, tracker: &Url) -> StopKey {
        (
            self.info_hash,
            self.peer_id,
            self.announce_port,
            tracker.clone(),
        )
    }

    /// Arms the "reannounce now" signal: a call to `reannounce` from now on ends the wait.
    fn arm(&self) -> Armed<'_> {
        let mut armed = self.reannounce.as_ref().map(|n| Box::pin(n.notified()));
        if let Some(n) = armed.as_mut() {
            n.as_mut().enable();
        }
        armed
    }

    /// Waits `duration`, or less if a reannounce was asked for since `armed` was armed. True
    /// when the wait ended for a reannounce.
    async fn wait(&self, duration: Duration, armed: Armed<'_>) -> bool {
        match armed {
            Some(now) => {
                tokio::select! {
                    _ = tokio::time::sleep(duration) => false,
                    _ = now => {
                        debug!("announcing now, as asked");
                        true
                    }
                }
            }
            None => {
                tokio::time::sleep(duration).await;
                false
            }
        }
    }

    async fn task_single_tracker_monitor_http(&self, tracker_url: Url) -> anyhow::Result<()> {
        trace!(url=%tracker_url, "starting monitor");
        let mut event = Some(tracker_comms_http::TrackerRequestEvent::Started);
        let mut failures = 0u32;

        loop {
            // Armed before the request: "reannounce now" also ends a wait after a failure,
            // which used to sit out up to 10 minutes of back-off.
            let armed = self.arm();
            let wait = match self.tracker_one_request_http(&tracker_url, event).await {
                Ok(interval) => {
                    event = None;
                    failures = 0;
                    self.force_tracker_interval.unwrap_or(interval)
                }
                Err(err) => {
                    failures = failures.saturating_add(1);
                    let retry_in = retry_delay(failures);
                    debug!(?retry_in, "error calling tracker: {err:#}");
                    self.stats
                        .on_tracker_event(&tracker_url, TrackerEvent::Failed(format!("{err:#}")));
                    retry_in
                }
            };
            debug!("sleeping for {:?} after calling tracker", wait);
            self.wait(wait, armed).await;
        }
    }

    async fn tracker_one_request_http(
        &self,
        tracker_url: &Url,
        event: Option<tracker_comms_http::TrackerRequestEvent>,
    ) -> anyhow::Result<Duration> {
        if !matches!(
            event,
            Some(tracker_comms_http::TrackerRequestEvent::Stopped)
        ) {
            wait_for_stopped(&self.stop_key(tracker_url)).await;
        }
        let _in_flight = crate::AnnounceInFlight::start();
        let stats = self.stats.get();
        let request = tracker_comms_http::TrackerRequest {
            info_hash: &self.info_hash,
            peer_id: &self.peer_id,
            port: self.announce_port,
            uploaded: stats.uploaded_bytes,
            downloaded: stats.downloaded_bytes,
            left: stats.get_left_to_download_bytes(),
            compact: true,
            no_peer_id: false,
            event,
            ip: self.opts.announce_ip,
            numwant: None,
            key: Some(self.key),
            trackerid: None,
        };

        let mut url = tracker_url.clone();

        let mut queries = request.as_querystring();
        if let Some(url_query) = url.query() {
            queries.push_str(&format!("&{}", url_query));
        }
        url.set_query(Some(&queries));

        let response = self.net.http_get(url).await?;
        if !(200..300).contains(&response.status) {
            anyhow::bail!("tracker responded with HTTP {}", response.status);
        }
        let bytes = response.body;
        if let Ok((error, _)) =
            bencode::from_bytes_with_rest::<tracker_comms_http::TrackerError>(&bytes)
        {
            anyhow::bail!(
                "tracker returned failure. Failure reason: {}",
                error.failure_reason
            )
        };
        let response = bencode::from_bytes_with_rest::<tracker_comms_http::TrackerResponse>(&bytes)
            .map_err(|e| {
                tracing::trace!("error deserializing TrackerResponse: {e:#}");
                e.into_kind()
            })?
            .0;

        let interval = Duration::from_secs(response.min_interval.unwrap_or(response.interval));
        self.announced.lock().insert(tracker_url.clone());
        if matches!(
            event,
            Some(tracker_comms_http::TrackerRequestEvent::Stopped)
        ) {
            return Ok(interval);
        }
        let mut peers = 0;
        for peer in response.iter_peers() {
            peers += 1;
            self.tx.send(peer).await?;
        }
        self.stats.on_tracker_event(
            tracker_url,
            TrackerEvent::Announced {
                seeders: response.complete.map(|v| v.min(u32::MAX as u64) as u32),
                leechers: response.incomplete.map(|v| v.min(u32::MAX as u64) as u32),
                peers,
                interval,
                warning: response
                    .warning_message
                    .as_ref()
                    .map(|w| String::from_utf8_lossy(w.0).trim().to_owned())
                    .filter(|w| !w.is_empty()),
            },
        );
        Ok(interval)
    }

    async fn task_single_tracker_monitor_udp(
        &self,
        url: Url,
        client: UdpTrackerClient,
    ) -> anyhow::Result<()> {
        if url.scheme() != "udp" {
            bail!("expected UDP scheme in {}", url);
        }
        let (host, port) = (
            url.host().context("missing host")?,
            url.port().context("missing port")?,
        );

        let mut sleep_interval: Option<Duration> = None;
        let mut prev_addrs: Option<UdpTrackerResolveResult> = None;
        let mut armed = None;
        loop {
            if let Some(i) = sleep_interval {
                trace!(interval=?sleep_interval, "sleeping");
                self.wait(i, armed.take()).await;
            }
            armed = self.arm();

            // This should retry forever until the addrs are resolved.
            let addrs = (async || {
                udp_tracker_to_socket_addrs(host.clone(), port, self.net.as_ref())
                    .instrument(trace_span!("resolve", ?host))
                    .await
                    .or_else(|err| prev_addrs.ok_or(err))
            })
            .retry(
                ExponentialBuilder::new()
                    .without_max_times()
                    .with_max_delay(Duration::from_secs(60))
                    .with_jitter(),
            )
            .notify(|err, retry| debug!(retry_in=?retry, "error resolving tracker: {err:#}"))
            .await
            .context("this shouldn't happen: failed resolving tracker addrs")?;

            prev_addrs = Some(addrs);

            let result = self.udp_announce_to(&url, addrs, &client, None).await;
            sleep_interval = Some(match result {
                Ok(sleep) => self.force_tracker_interval.unwrap_or(sleep),
                Err(_) => sleep_interval.unwrap_or(Duration::from_secs(60)),
            });
        }
    }

    /// One UDP announce to the tracker's addresses (both families at once when it has both);
    /// the interval of the first that answered.
    async fn udp_announce_to(
        &self,
        url: &Url,
        addrs: UdpTrackerResolveResult,
        client: &UdpTrackerClient,
        event: Option<u32>,
    ) -> anyhow::Result<Duration> {
        match addrs {
            UdpTrackerResolveResult::One(addr) => {
                self.tracker_one_request_udp(url, addr, client, event)
                    .instrument(trace_span!("udp request", ?addr))
                    .await
            }
            UdpTrackerResolveResult::Two(v4, v6) => {
                let (r4, r6) = tokio::join!(
                    self.tracker_one_request_udp(url, v4.into(), client, event)
                        .instrument(trace_span!("udp request", addr=?v4)),
                    self.tracker_one_request_udp(url, v6.into(), client, event)
                        .instrument(trace_span!("udp request", addr=?v6))
                );
                r4.or(r6)
            }
        }
    }

    async fn tracker_one_request_udp(
        &self,
        tracker_url: &Url,
        addr: SocketAddr,
        client: &UdpTrackerClient,
        event: Option<u32>,
    ) -> anyhow::Result<Duration> {
        use tracker_comms_udp::*;

        let stopping = event == Some(EVENT_STOPPED);
        if !stopping {
            wait_for_stopped(&self.stop_key(tracker_url)).await;
        }
        let _in_flight = crate::AnnounceInFlight::start();
        let stats = self.stats.get();
        let request = AnnounceFields {
            info_hash: self.info_hash,
            peer_id: self.peer_id,
            downloaded: stats.downloaded_bytes,
            left: stats.get_left_to_download_bytes(),
            uploaded: stats.uploaded_bytes,
            event: event.unwrap_or(match stats.torrent_state {
                TrackerCommsStatsState::None => EVENT_NONE,
                TrackerCommsStatsState::Initializing => EVENT_STARTED,
                TrackerCommsStatsState::Paused => EVENT_STOPPED,
                TrackerCommsStatsState::Live => {
                    if stats.is_completed() {
                        EVENT_COMPLETED
                    } else {
                        EVENT_STARTED
                    }
                }
            }),
            key: self.key,
            port: self.announce_port,
            ip: match self.opts.announce_ip {
                Some(IpAddr::V4(ip)) if addr.is_ipv4() => ip.to_bits(),
                _ => 0,
            },
        };

        match client.announce(addr, request).await {
            Ok(response) => {
                trace!(len = response.addrs.len(), "received announce response");
                let sleep = response.interval.max(5);
                let sleep = Duration::from_secs(sleep as u64);
                self.announced.lock().insert(tracker_url.clone());
                if stopping {
                    return Ok(sleep);
                }
                self.stats.on_tracker_event(
                    tracker_url,
                    TrackerEvent::Announced {
                        seeders: Some(response.seeders),
                        leechers: Some(response.leechers),
                        peers: response.addrs.len(),
                        interval: sleep,
                        warning: None,
                    },
                );
                for addr in response.addrs {
                    self.tx.send(addr).await.context("rx closed")?;
                }
                Ok(sleep)
            }
            Err(e) => {
                debug!(?addr, "error reading announce response: {e:#}");
                if !stopping {
                    self.stats
                        .on_tracker_event(tracker_url, TrackerEvent::Failed(format!("{e:#}")));
                }
                Err(e)
            }
        }
    }

    /// One announce to one tracker, without retries; the interval it asked for.
    async fn announce_once(
        &self,
        tracker: &SupportedTracker,
        client: &UdpTrackerClient,
        first: bool,
    ) -> anyhow::Result<Duration> {
        match tracker {
            SupportedTracker::Http(url) => {
                let event = first.then_some(tracker_comms_http::TrackerRequestEvent::Started);
                let result = self.tracker_one_request_http(url, event).await;
                if let Err(err) = &result {
                    self.stats
                        .on_tracker_event(url, TrackerEvent::Failed(format!("{err:#}")));
                }
                result
            }
            SupportedTracker::Udp(url) => {
                let host = url.host().context("missing host")?;
                let port = url.port().context("missing port")?;
                let addrs = match udp_tracker_to_socket_addrs(host, port, self.net.as_ref()).await
                {
                    Ok(addrs) => addrs,
                    Err(err) => {
                        self.stats
                            .on_tracker_event(url, TrackerEvent::Failed(format!("{err:#}")));
                        return Err(err);
                    }
                };
                self.udp_announce_to(url, addrs, client, None).await
            }
        }
    }

    /// Tiers as libtorrent has them when "announce to all trackers in a tier" or "to all
    /// tiers" is off: within a tier the first tracker that answers is used until it fails,
    /// then the next; without "all tiers", only the first tier with a working tracker.
    ///
    /// Each tracker keeps its own schedule: the next announce comes after the interval it
    /// asked for, or after its own back-off when it failed, never at another tracker's pace.
    async fn run_tiered(
        &self,
        tiers: Vec<Vec<SupportedTracker>>,
        client: UdpTrackerClient,
    ) -> anyhow::Result<()> {
        use tokio::time::Instant;

        #[derive(Clone, Copy, Default)]
        struct Schedule {
            /// When the next announce is due; None = now.
            due: Option<Instant>,
            failures: u32,
            /// The last announce was answered.
            ok: bool,
            /// It was told "started".
            started: bool,
        }

        impl Schedule {
            fn is_due(&self, now: Instant) -> bool {
                self.due.is_none_or(|d| d <= now)
            }
        }

        let record = |s: &mut Schedule, result: anyhow::Result<Duration>| {
            let now = Instant::now();
            match result {
                Ok(interval) => {
                    s.ok = true;
                    s.started = true;
                    s.failures = 0;
                    s.due = Some(now + self.force_tracker_interval.unwrap_or(interval));
                }
                Err(_) => {
                    s.ok = false;
                    s.failures = s.failures.saturating_add(1);
                    s.due = Some(now + retry_delay(s.failures));
                }
            }
        };

        let mut schedules: Vec<Vec<Schedule>> = tiers
            .iter()
            .map(|t| vec![Schedule::default(); t.len()])
            .collect();
        let mut working = vec![0usize; tiers.len()];
        loop {
            let armed = self.arm();
            let now = Instant::now();
            for (ti, tier) in tiers.iter().enumerate() {
                let sched = &mut schedules[ti];
                if self.opts.all_in_tier {
                    let due: Vec<usize> =
                        (0..tier.len()).filter(|&i| sched[i].is_due(now)).collect();
                    let results = futures::future::join_all(
                        due.iter()
                            .map(|&i| self.announce_once(&tier[i], &client, !sched[i].started)),
                    )
                    .await;
                    for (&i, r) in due.iter().zip(results) {
                        record(&mut sched[i], r);
                    }
                } else {
                    let n = tier.len();
                    for k in 0..n {
                        let idx = (working[ti] + k) % n;
                        if !sched[idx].is_due(now) {
                            if sched[idx].ok {
                                // The working tracker, not due yet.
                                break;
                            }
                            // Backing off: the next one in the tier, if it is due.
                            continue;
                        }
                        let r = self
                            .announce_once(&tier[idx], &client, !sched[idx].started)
                            .await;
                        let ok = r.is_ok();
                        record(&mut sched[idx], r);
                        if ok {
                            working[ti] = idx;
                            break;
                        }
                    }
                }
                if !self.opts.all_tiers && sched.iter().any(|s| s.ok) {
                    break;
                }
            }
            // The next wake-up: the earliest tracker due among those the next pass may call.
            let now = Instant::now();
            let mut wake: Option<Instant> = None;
            for (ti, sched) in schedules.iter().enumerate() {
                let tier_ok = sched.iter().any(|s| s.ok);
                for (i, s) in sched.iter().enumerate() {
                    if !self.opts.all_in_tier && tier_ok && i != working[ti] {
                        continue;
                    }
                    let due = s.due.unwrap_or(now);
                    wake = Some(wake.map_or(due, |w| w.min(due)));
                }
                if !self.opts.all_tiers && tier_ok {
                    break;
                }
            }
            let wait = wake
                .unwrap_or(now + Duration::from_secs(60))
                .saturating_duration_since(now);
            if self.wait(wait, armed).await {
                // "Reannounce now": every tracker is due.
                for s in schedules.iter_mut().flatten() {
                    s.due = None;
                }
            }
        }
    }

    /// Tells one tracker the torrent stopped.
    async fn send_stopped(&self, url: &Url, client: &UdpTrackerClient) {
        let result = match url.scheme() {
            "http" | "https" => self
                .tracker_one_request_http(
                    url,
                    Some(tracker_comms_http::TrackerRequestEvent::Stopped),
                )
                .await
                .map(|_| ()),
            "udp" => {
                let addrs = match (url.host(), url.port()) {
                    (Some(host), Some(port)) => {
                        udp_tracker_to_socket_addrs(host, port, self.net.as_ref()).await
                    }
                    _ => Err(anyhow::anyhow!("missing host or port")),
                };
                match addrs {
                    Ok(addrs) => self
                        .udp_announce_to(url, addrs, client, Some(tracker_comms_udp::EVENT_STOPPED))
                        .await
                        .map(|_| ()),
                    Err(e) => Err(e),
                }
            }
            _ => Ok(()),
        };
        match result {
            Ok(()) => debug!(tracker = %url.host_str().unwrap_or_default(), "told the tracker the torrent stopped"),
            Err(e) => debug!(tracker = %url.host_str().unwrap_or_default(), "\"stopped\" announce failed: {e:#}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{
        collections::{HashMap, HashSet},
        net::IpAddr,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        time::Duration,
    };

    use futures::{StreamExt, future::BoxFuture};
    use librqbit_core::hash_id::Id20;
    use parking_lot::Mutex;
    use tokio_util::sync::CancellationToken;
    use url::Url;

    use super::{SupportedTracker, TrackerComms, TrackerOptions, group_tiers};
    use crate::{HttpResponse, TrackerNet, UdpTrackerClient};

    /// Answers announces from a script: the URLs that fail, everything else with an
    /// interval of an hour and one peer.
    struct FakeNet {
        failing: Mutex<HashSet<String>>,
        asked: Arc<Mutex<Vec<String>>>,
        calls: AtomicUsize,
        /// A "stopped" announce reaches the tracker (is put in `asked`) this late.
        stop_delay: Mutex<Duration>,
        /// The interval a host answers with, seconds (an hour when not given).
        intervals: Mutex<HashMap<String, u64>>,
    }

    impl FakeNet {
        fn new(failing: &[&str]) -> Arc<Self> {
            Arc::new(Self {
                failing: Mutex::new(failing.iter().map(|s| s.to_string()).collect()),
                asked: Arc::new(Mutex::new(Vec::new())),
                calls: AtomicUsize::new(0),
                stop_delay: Mutex::new(Duration::ZERO),
                intervals: Mutex::new(HashMap::new()),
            })
        }

        fn asked(&self) -> Vec<String> {
            self.asked.lock().clone()
        }
    }

    impl TrackerNet for FakeNet {
        fn http_get(&self, url: Url) -> BoxFuture<'static, anyhow::Result<HttpResponse>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            let host = url.host_str().unwrap_or_default().to_owned();
            let query = url.query().unwrap_or_default().to_owned();
            let asked = format!("{host}?{query}");
            let delay = if query.contains("event=stopped") {
                *self.stop_delay.lock()
            } else {
                Duration::ZERO
            };
            let late = (!delay.is_zero()).then(|| (self.asked.clone(), asked.clone()));
            if late.is_none() {
                self.asked.lock().push(asked);
            }
            let fail = self.failing.lock().contains(&host);
            let interval = self.intervals.lock().get(&host).copied().unwrap_or(3600);
            Box::pin(async move {
                if let Some((log, asked)) = late {
                    tokio::time::sleep(delay).await;
                    log.lock().push(asked);
                }
                if fail {
                    anyhow::bail!("down");
                }
                Ok(HttpResponse {
                    status: 200,
                    body: [
                        format!("d8:intervali{interval}e").as_bytes(),
                        b"5:peers6:\x7f\x00\x00\x01\x1a\xe1e".as_slice(),
                    ]
                    .concat(),
                })
            })
        }

        fn resolve(&self, _host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>> {
            Box::pin(async { anyhow::bail!("no DNS in this test") })
        }
    }

    fn urls(list: &[&str]) -> HashSet<Url> {
        list.iter()
            .map(|h| Url::parse(&format!("http://{h}/announce")).unwrap())
            .collect()
    }

    async fn udp() -> UdpTrackerClient {
        UdpTrackerClient::new(CancellationToken::new(), None, true)
            .await
            .unwrap()
    }

    fn start(
        net: Arc<FakeNet>,
        trackers: &[&str],
        tiers: &[(&str, usize)],
        opts: TrackerOptions,
        reannounce: Option<Arc<tokio::sync::Notify>>,
        udp: UdpTrackerClient,
    ) -> futures::stream::BoxStream<'static, std::net::SocketAddr> {
        let tiers: HashMap<Url, usize> = tiers
            .iter()
            .map(|(h, t)| (Url::parse(&format!("http://{h}/announce")).unwrap(), *t))
            .collect();
        TrackerComms::start(
            Id20::new([7; 20]),
            Id20::new([8; 20]),
            urls(trackers),
            Box::new(()),
            None,
            6881,
            net,
            udp,
            reannounce,
            opts,
            tiers,
        )
        .unwrap()
    }

    #[test]
    fn tiers_follow_the_given_order_and_unknown_trackers_come_last() {
        let t = |h: &str| SupportedTracker::Http(Url::parse(&format!("http://{h}/a")).unwrap());
        let tiers: HashMap<Url, usize> = [("b", 0), ("a", 1), ("c", 0)]
            .iter()
            .map(|(h, n)| (Url::parse(&format!("http://{h}/a")).unwrap(), *n))
            .collect();
        let grouped = group_tiers(vec![t("a"), t("b"), t("c"), t("z")], &tiers);
        let hosts: Vec<Vec<&str>> = grouped
            .iter()
            .map(|g| g.iter().map(|t| t.url().host_str().unwrap()).collect())
            .collect();
        assert_eq!(hosts, vec![vec!["b", "c"], vec!["a"], vec!["z"]]);
    }

    #[tokio::test]
    async fn one_tracker_per_tier_and_first_tier_only() {
        let net = FakeNet::new(&["a1"]);
        let mut rx = start(
            net.clone(),
            &["a1", "a2", "a3", "b1"],
            &[("a1", 0), ("a2", 0), ("a3", 0), ("b1", 1)],
            TrackerOptions {
                all_in_tier: false,
                all_tiers: false,
                ..Default::default()
            },
            None,
            udp().await,
        );
        let peer = tokio::time::timeout(Duration::from_secs(5), rx.next())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(peer.port(), 6881);
        tokio::time::sleep(Duration::from_millis(200)).await;
        let hosts: Vec<String> = net
            .asked()
            .iter()
            .map(|a| a.split('?').next().unwrap().to_owned())
            .collect();
        // a1 failed, a2 answered: a3 and the second tier are left alone.
        assert_eq!(hosts, vec!["a1", "a2"]);
        assert!(net.asked()[1].contains("event=started"));
    }

    #[tokio::test]
    async fn every_tier_when_asked_and_announce_ip() {
        let net = FakeNet::new(&[]);
        let mut rx = start(
            net.clone(),
            &["a1", "a2", "b1"],
            &[("a1", 0), ("a2", 0), ("b1", 1)],
            TrackerOptions {
                all_in_tier: false,
                all_tiers: true,
                announce_ip: Some("203.0.113.7".parse().unwrap()),
                ..Default::default()
            },
            None,
            udp().await,
        );
        for _ in 0..2 {
            tokio::time::timeout(Duration::from_secs(5), rx.next())
                .await
                .unwrap()
                .unwrap();
        }
        let asked = net.asked();
        let hosts: Vec<&str> = asked.iter().map(|a| a.split('?').next().unwrap()).collect();
        assert_eq!(hosts, vec!["a1", "b1"]);
        assert!(asked.iter().all(|a| a.contains("&ip=203.0.113.7")));
    }

    /// Trackers announced together keep their own schedules: one that asks for an hour is not
    /// called at another one's one-second pace, and one that fails waits for its own back-off.
    #[tokio::test]
    async fn each_tracker_keeps_its_own_interval() {
        let net = FakeNet::new(&["down"]);
        net.intervals.lock().insert("fast".into(), 1);
        let mut rx = start(
            net.clone(),
            &["fast", "slow", "down"],
            &[("fast", 0), ("slow", 0), ("down", 0)],
            TrackerOptions {
                all_in_tier: true,
                all_tiers: false,
                ..Default::default()
            },
            None,
            udp().await,
        );
        let poll = tokio::spawn(async move { while rx.next().await.is_some() {} });
        tokio::time::sleep(Duration::from_millis(2500)).await;
        poll.abort();
        let count = |h: &str| {
            net.asked()
                .iter()
                .filter(|a| a.split('?').next() == Some(h))
                .count()
        };
        assert!(count("fast") >= 2, "{:?}", net.asked());
        assert_eq!(count("slow"), 1, "{:?}", net.asked());
        assert_eq!(count("down"), 1, "{:?}", net.asked());
    }

    #[tokio::test]
    async fn reannounce_cuts_a_failed_trackers_back_off_short() {
        let net = FakeNet::new(&["t"]);
        let now = Arc::new(tokio::sync::Notify::new());
        let mut rx = start(
            net.clone(),
            &["t"],
            &[],
            TrackerOptions::default(),
            Some(now.clone()),
            udp().await,
        );
        let poll = tokio::spawn(async move { while rx.next().await.is_some() {} });
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(net.calls.load(Ordering::SeqCst), 1);
        // The tracker is back; without the fix the next try came only after the back-off.
        net.failing.lock().clear();
        now.notify_waiters();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(net.calls.load(Ordering::SeqCst), 2);
        poll.abort();
    }

    #[tokio::test]
    async fn stopped_goes_to_trackers_that_answered() {
        let net = FakeNet::new(&[]);
        let mut rx = start(
            net.clone(),
            &["t"],
            &[],
            TrackerOptions {
                stop_timeout: Duration::from_secs(2),
                ..Default::default()
            },
            None,
            udp().await,
        );
        tokio::time::timeout(Duration::from_secs(5), rx.next())
            .await
            .unwrap()
            .unwrap();
        drop(rx);
        tokio::time::sleep(Duration::from_millis(300)).await;
        let asked = net.asked();
        assert_eq!(asked.len(), 2, "{asked:?}");
        assert!(asked[1].contains("event=stopped"));
    }

    /// A torrent restarted at once (pause and resume, a changed tracker list): its new
    /// "started" reaches the tracker after the old stream's "stopped", not before it.
    #[tokio::test]
    async fn a_new_start_waits_for_the_stopped_announce() {
        let net = FakeNet::new(&[]);
        *net.stop_delay.lock() = Duration::from_millis(400);
        let opts = TrackerOptions {
            stop_timeout: Duration::from_secs(2),
            ..Default::default()
        };
        let mut rx = start(net.clone(), &["seq"], &[], opts.clone(), None, udp().await);
        tokio::time::timeout(Duration::from_secs(5), rx.next())
            .await
            .unwrap()
            .unwrap();
        drop(rx);
        let mut rx = start(net.clone(), &["seq"], &[], opts, None, udp().await);
        tokio::time::timeout(Duration::from_secs(5), rx.next())
            .await
            .unwrap()
            .unwrap();
        let asked = net.asked();
        let events: Vec<&str> = asked
            .iter()
            .map(|a| {
                if a.contains("event=started") {
                    "started"
                } else if a.contains("event=stopped") {
                    "stopped"
                } else {
                    "other"
                }
            })
            .collect();
        assert_eq!(events, vec!["started", "stopped", "started"]);
    }
}
