//! The engine side of `netx` (qBittorrent 5.3 network extras), all of it Intake's:
//!
//! * what Intake's session gets from the settings: anonymous mode, tracker tiers, announce IP
//!   and port, "stopped" announces, concurrent HTTP announces, HTTPS certificate checks;
//! * trackers added to new downloads, from the list and from a URL fetched over Intake's own
//!   network (`Session::fetch_torrent_url`: its adapter, its proxy), refreshed every 6 hours;
//! * a background loop that runs NAT-PMP for Intake's port (and the embedded tracker's), the
//!   embedded tracker itself, and the reannounce when Intake's address or port changes.
//!
//! Air gets none of it. NAT-PMP never asks a router behind Air's adapter, and the embedded
//! tracker refuses connections that arrive on Air's adapter.

use std::sync::Weak;

use librqbit::{EnvProxy, HttpRoute, TrackerOptions};
use librqbit_upnp::natpmp::{NatPmpForwarder, NatPmpState, Protocol};

use super::*;
use crate::{
    netx::{
        HttpUser, NetExtras, NetExtrasStatus, NetExtrasView, http_route, merge_trackers,
        parse_tracker_list,
    },
    tracker_server::{self, RefuseLocal, TrackerState},
};

/// How often the list from the URL is fetched again.
const URL_REFRESH: Duration = Duration::from_secs(6 * 3600);
/// The wait after a list that could not be fetched, at most.
const URL_RETRY: Duration = Duration::from_secs(600);
/// The loop's pace; a settings change wakes it at once.
const LOOP: Duration = Duration::from_secs(5);
/// Largest tracker list taken from a URL.
const MAX_LIST: usize = 1024 * 1024;
/// The list as it was fetched last; its first line names where it came from.
const URL_COPY: &str = "trackers-from-url.txt";

#[derive(Default)]
pub(super) struct Extras {
    status: Mutex<NetExtrasStatus>,
    /// The tiers fetched from `add_trackers_url`, and that URL.
    url_trackers: Mutex<Option<(String, Vec<Vec<String>>)>>,
    /// Downloads that were added while that list was not here yet: they get it when it comes (issue #79).
    without_list: Mutex<Vec<String>>,
    tracker: Arc<TrackerState>,
    task: Mutex<Option<JoinHandle<()>>>,
    /// Wakes the loop after a change of the settings.
    poke: tokio::sync::Notify,
    /// TCP ports of the app's own servers (the Web UI) to forward with Intake's port.
    app_ports: Mutex<Vec<u16>>,
    /// How many times the computer woke up: NAT-PMP starts again each time.
    woken: std::sync::atomic::AtomicU32,
}

impl Extras {
    /// With the list of the last run: a .torrent file that starts BoltTorrent is added before the
    /// network has answered (issue #79).
    pub(super) fn load(data_dir: &Path, net: &NetExtras) -> Self {
        let mut this = Self::default();
        if net.add_trackers_url_enabled
            && let Ok(text) = std::fs::read_to_string(data_dir.join(URL_COPY))
            && let Some(list) = text.strip_prefix(&copy_header(&net.add_trackers_url))
        {
            let tiers = parse_tracker_list(list);
            if !tiers.is_empty() {
                this.status.get_mut().url_trackers = tiers.iter().map(Vec::len).sum();
                *this.url_trackers.get_mut() = Some((net.add_trackers_url.clone(), tiers));
            }
        }
        this
    }

    /// The router may have dropped the forwarding while the computer slept.
    pub(super) fn forward_again(&self) {
        self.woken.fetch_add(1, Ordering::Relaxed);
        self.poke.notify_one();
    }

    /// The settings changed: the loop looks at them now.
    pub(super) fn wake(&self) {
        self.poke.notify_one();
    }
}

impl Engine {
    /// Intake's network extras and what they are doing now.
    pub fn net_extras(&self) -> NetExtrasView {
        let sh = &self.shared;
        let mut status = sh.extras.status.lock().clone();
        if status.tracker_listening.is_some() {
            (status.tracker_torrents, status.tracker_peers) = sh.extras.tracker.counts();
        }
        if let Some(session) = sh.session(Kind::Intake) {
            (status.incoming, status.up_secs) = (sh.intake_reached(), session.stats_snapshot().uptime_seconds);
        }
        NetExtrasView {
            settings: sh.store.lock().settings.net.clone(),
            status,
        }
    }

    /// The way of BoltTorrent's own web requests (search plugins, updates, DynDNS): straight out, or through the environment's proxies with "Use the system proxy".
    /// Read at each request, so a change needs no restart.
    pub fn app_http_route(&self) -> HttpRoute {
        self.shared.app_http_route()
    }

    /// The way of feeds and indexers: as `app_http_route`, or with "RSS and indexers through the
    /// proxy" through the SOCKS5 proxy of the downloads: the settings' one, else the one of the VPN
    /// they go through (`vpn`, which the engine does not know as a proxy). A proxy that is dead stays
    /// their way: they fail, they never go around it.
    pub fn feeds_http_route(&self, vpn: impl FnOnce(&str) -> Option<String>) -> HttpRoute {
        let (by_proxy, system, proxy, adapter) = {
            let store = self.shared.store.lock();
            let s = &store.settings;
            (s.net.feeds_by_proxy, s.net.system_proxy, s.intake_proxy.clone(), s.intake_adapter.clone())
        };
        let own = if by_proxy { proxy.or_else(|| vpn(&adapter?)) } else { None };
        http_route(HttpUser::Feeds, system, own.as_deref(), &EnvProxy::from_process())
    }

    /// Saves the extras. What Intake's session is built with restarts it (downloads go on
    /// from where they were); the rest applies within seconds.
    pub fn set_net_extras(
        &self,
        settings: NetExtras,
    ) -> impl Future<Output = anyhow::Result<()>> + Send + 'static + use<> {
        let sh = self.shared.clone();
        self.on_rt(async move { sh.set_net_extras(settings).await })
    }

    /// Fetches the tracker list from the web now, without waiting for its hour; how many trackers it has.
    pub fn load_tracker_list(&self) -> impl Future<Output = anyhow::Result<usize>> + Send + 'static + use<> {
        let sh = self.shared.clone();
        self.on_rt(async move {
            let url = sh.list_wanted().ok_or_else(|| anyhow!("There is no address of a tracker list"))?;
            let session = sh.require_session(Kind::Intake)?;
            tokio::select! {
                loaded = sh.load_tracker_list(&session, &url) => loaded,
                _ = sh.shutdown.cancelled() => Err(anyhow!("Engine stopped")),
            }
        })
    }

    /// The trackers of the list from the web as they were fetched last, an empty line between its groups; empty
    /// while the list is off or was never here.
    pub fn web_tracker_list(&self) -> String {
        let wanted = self.shared.list_wanted();
        let list = self.shared.extras.url_trackers.lock();
        match &*list {
            Some((url, tiers)) if wanted.as_deref() == Some(url) => tiers_text(tiers),
            _ => String::new(),
        }
    }

    /// TCP ports of the app's own servers (the Web UI) forwarded on the router with UPnP and
    /// NAT-PMP, like Intake's port: only while Intake's port forwarding is on, and never
    /// through a router behind Air's adapter. An empty list removes them.
    pub fn set_app_ports(&self, ports: Vec<u16>) {
        let mut cur = self.shared.extras.app_ports.lock();
        if *cur != ports {
            *cur = ports;
            self.shared.extras.poke.notify_one();
        }
    }

    /// Downloads `url` (http or https) for the app over Intake's network, as the tracker list
    /// is: Intake's adapter when it is bound to one, its SOCKS proxy when one is set; never
    /// Air's adapter. At most `max_bytes`, 5 redirects, 5 minutes. Fails while Intake is down.
    pub fn fetch_over_intake(
        &self,
        url: &str,
        max_bytes: usize,
    ) -> impl Future<Output = anyhow::Result<Bytes>> + Send + 'static + use<> {
        let sh = self.shared.clone();
        let url = url.to_owned();
        self.on_rt(async move {
            let session = sh.require_session(Kind::Intake)?;
            tokio::time::timeout(
                Duration::from_secs(300),
                session.fetch_torrent_url(&url, max_bytes, 5),
            )
            .await
            .map_err(|_| anyhow!("the server did not answer within 5 minutes"))?
        })
    }
}

/// Whether Intake's session has to be built again for the change.
fn session_changes(a: &NetExtras, b: &NetExtras) -> bool {
    a.anonymous != b.anonymous
        || a.announce_all_in_tier != b.announce_all_in_tier
        || a.announce_all_tiers != b.announce_all_tiers
        || a.announce_ip.trim() != b.announce_ip.trim()
        || a.announce_port != b.announce_port
        || a.max_http_announces != b.max_http_announces
        || a.stop_tracker_timeout_secs != b.stop_tracker_timeout_secs
        || a.validate_https_trackers != b.validate_https_trackers
        || a.system_proxy != b.system_proxy
        || a.system_dns != b.system_dns
}

/// 20 random letters and digits: no client prefix a tracker or peer could read.
fn anonymous_peer_id() -> Id20 {
    const ALNUM: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let mut id = [0u8; 20];
    for b in &mut id {
        *b = ALNUM[rand::random_range(0..ALNUM.len())];
    }
    Id20::new(id)
}

impl Shared {
    async fn set_net_extras(self: &Arc<Self>, mut next: NetExtras) -> anyhow::Result<()> {
        next.add_trackers_url = next.add_trackers_url.trim().to_owned();
        next.announce_ip = next.announce_ip.trim().to_owned();
        next.validate()?;
        let _options = self.options_lock.lock().await;
        let _guard = self.op_lock.lock().await;
        ensure!(!self.shutdown.is_cancelled(), "Engine stopped");
        let before = self.store.lock().settings.net.clone();
        if before == next {
            return Ok(());
        }
        self.edit_settings(|s| {
            s.net = next.clone();
            Ok(())
        })
        .await?;
        if self.net_extras_changed(&before, &next) {
            self.restart_session(Kind::Intake, "Changing the tracker settings")
                .await;
        }
        self.extras.wake();
        self.publish();
        Ok(())
    }

    /// The extras are `next` now: a list fetched from another address goes. True when Intake's
    /// session has to be built again for the change.
    pub(super) fn net_extras_changed(&self, before: &NetExtras, next: &NetExtras) -> bool {
        if before.add_trackers_url != next.add_trackers_url
            || before.add_trackers_url_enabled != next.add_trackers_url_enabled
        {
            *self.extras.url_trackers.lock() = None;
            let mut status = self.extras.status.lock();
            status.url_trackers = 0;
            status.url_fetched_unix = None;
            status.url_error = None;
        }
        session_changes(before, next)
    }

    pub(super) fn app_http_route(&self) -> HttpRoute {
        let on = self.store.lock().settings.net.system_proxy;
        http_route(HttpUser::App, on, None, &EnvProxy::from_process())
    }

    /// What Intake's session takes from the extras.
    pub(super) fn intake_extras(&self, opts: &mut SessionOptions, settings: &EngineSettings) {
        let net = &settings.net;
        if net.anonymous {
            // libtorrent's anonymous mode: no client name to peers (no "v" in the extension
            // handshake), web seeds and other sites, no client prefix in the peer id, no local peer
            // discovery, no announce IP. HTTP trackers are told a common name, libtorrent's own in
            // that mode (issue #131): some refuse a request without one, and it stands out.
            opts.peer_id = Some(anonymous_peer_id());
            opts.client_name_and_version = Some(String::new());
            opts.tracker_user_agent = Some(crate::identity::NOBODY.to_owned());
            opts.disable_local_service_discovery = true;
        }
        opts.tracker_options = TrackerOptions {
            all_in_tier: net.announce_all_in_tier,
            all_tiers: net.announce_all_tiers,
            announce_ip: if net.anonymous {
                None
            } else {
                net.announce_ip()
            },
            stop_timeout: Duration::from_secs(u64::from(net.stop_tracker_timeout_secs)),
        };
        opts.max_concurrent_http_announces = Some(net.max_http_announces.max(1) as usize);
        opts.accept_invalid_tracker_certs = !net.validate_https_trackers;
        // HTTP trackers, .torrent links and web seeds through the environment's proxies only
        // with "Use the system proxy", and never past the settings' proxy or adapter.
        let user = HttpUser::Intake {
            adapter: opts.bind_device_name.is_some(),
        };
        let own = settings.intake_proxy.as_deref();
        opts.env_proxy = match http_route(user, net.system_proxy, own, &EnvProxy::from_process()) {
            HttpRoute::Env(env) => Some(env),
            HttpRoute::Direct | HttpRoute::Own(_) | HttpRoute::OwnOutside(_) => None,
        };
        // Reported to trackers and the DHT only (libtorrent's `announce_port`); UPnP, NAT-PMP
        // and local discovery keep the port Intake really listens on.
        if net.announce_port != 0
            && let Some(listen) = opts.listen.as_mut()
        {
            listen.announce_port = Some(net.announce_port);
        }
    }

    /// The trackers to add to a new download: the list's, then the URL's.
    pub(super) fn extra_trackers(&self) -> Vec<Vec<String>> {
        let net = self.store.lock().settings.net.clone();
        let mut tiers = Vec::new();
        if net.add_trackers_enabled {
            tiers.extend(net.tracker_tiers());
        }
        if net.add_trackers_url_enabled
            && let Some((url, fetched)) = self.extras.url_trackers.lock().as_ref()
            && *url == net.add_trackers_url
        {
            tiers.extend(fetched.iter().cloned());
        }
        tiers
    }

    /// Adds the automatic trackers to a new download (never to a private torrent, whose
    /// tracker is the only one allowed to know it).
    pub(super) fn add_auto_trackers(&self, seed: &mut Seed, meta: &Metainfo) {
        if seed.kind != Kind::Intake || meta.private {
            return;
        }
        // Asked first: a list that comes in between is then in `extra`, or comes with `give_the_list`.
        if self.waits_for_list() {
            self.extras.without_list.lock().push(meta.info_hash.clone());
        }
        let extra = self.extra_trackers();
        if extra.is_empty() {
            return;
        }
        let (list, added) = merge_trackers(configured_trackers(seed, meta), &extra);
        if added {
            tracing::info!(
                "\"{}\": {} tracker(s) added automatically",
                seed.shown_name(),
                list.len() - configured_trackers(seed, meta).len()
            );
            seed.trackers = Some(list);
        }
    }

    /// The list from the URL is wanted and was never here.
    fn waits_for_list(&self) -> bool {
        let store = self.store.lock();
        let net = &store.settings.net;
        net.add_trackers_url_enabled
            && !net.add_trackers_url.is_empty()
            && (self.extras.url_trackers.lock().as_ref()).is_none_or(|(url, _)| *url != net.add_trackers_url)
    }

    /// The address of the list that is wanted now.
    fn list_wanted(&self) -> Option<String> {
        let store = self.store.lock();
        let net = &store.settings.net;
        (net.add_trackers_url_enabled && !net.add_trackers_url.is_empty()).then(|| net.add_trackers_url.clone())
    }

    /// Fetches the list from `url` and keeps it; how many trackers it has. What came for an address that is no
    /// longer the wanted one is thrown away.
    async fn load_tracker_list(self: &Arc<Self>, session: &Arc<Session>, url: &str) -> anyhow::Result<usize> {
        let fetched = fetch_tracker_list(session, url).await;
        ensure!(self.list_wanted().as_deref() == Some(url), "The address of the tracker list was changed meanwhile");
        let tiers = match fetched {
            Ok(tiers) => tiers,
            Err(e) => {
                let why = sanitize(&format!("{e:#}"));
                tracing::warn!("Could not load the tracker list: {why}");
                self.extras.status.lock().url_error = Some(why.clone());
                return Err(anyhow!(why));
            }
        };
        let count = tiers.iter().map(Vec::len).sum();
        tracing::info!("Tracker list loaded: {count} tracker(s)");
        if let Err(e) = keep_copy(&self.data_dir, url, &tiers) {
            tracing::warn!("Could not save a copy of the tracker list: {e:#}");
        }
        *self.extras.url_trackers.lock() = Some((url.to_owned(), tiers));
        // Beside the caller: it may have to wait for a long command.
        let to = self.clone();
        tokio::spawn(async move { to.give_the_list().await });
        let mut status = self.extras.status.lock();
        status.url_trackers = count;
        status.url_fetched_unix = Some(unix_now());
        status.url_error = None;
        Ok(count)
    }

    /// The list came: the downloads added before it get its trackers, as they would have.
    async fn give_the_list(&self) {
        // An add holds it from its look at the list until the download is in the store, so nothing
        // is asked before it: who waits may not have said so yet.
        let _guard = self.op_lock.lock().await;
        if self.shutdown.is_cancelled() || self.extras.without_list.lock().is_empty() {
            return;
        }
        let extra = self.extra_trackers();
        let waited = std::mem::take(&mut *self.extras.without_list.lock());
        for hash in waited {
            // Removed since, or gone to Air.
            let Ok(seed) = self.seed(&hash) else { continue };
            let Ok(meta) = self.metainfo(&hash) else { continue };
            if seed.kind != Kind::Intake || meta.private {
                continue;
            }
            let own = configured_trackers(&seed, &meta);
            let had = own.len();
            let (list, added) = merge_trackers(own, &extra);
            if !added {
                continue;
            }
            let more = list.len() - had;
            match self.apply_trackers(&seed, list).await {
                Ok(()) => tracing::info!("\"{}\": {more} tracker(s) added automatically", seed.shown_name()),
                Err(e) => tracing::warn!("\"{}\": the trackers of the list were not added: {e:#}", seed.shown_name()),
            }
        }
    }

    /// The tier of each tracker of a torrent, for the session.
    pub(super) fn tracker_tiers_of(seed: &Seed, meta: &Metainfo, urls: &[String]) -> Vec<usize> {
        let tiers: HashMap<String, u32> = configured_trackers(seed, meta)
            .into_iter()
            .map(|t| (t.url, t.tier))
            .collect();
        let unknown = tiers.values().max().map_or(0, |t| t + 1);
        urls.iter()
            .enumerate()
            .map(|(i, u)| tiers.get(u).copied().unwrap_or(unknown + i as u32) as usize)
            .collect()
    }

    async fn extras_shutdown(&self) {
        let task = self.extras.task.lock().take();
        if let Some(task) = task {
            // The loop sees `shutdown` and removes its port forwardings first.
            let _ = tokio::time::timeout(Duration::from_secs(5), task).await;
        }
    }
}

impl Engine {
    /// Starts the extras' loop; `shutdown` stops it.
    pub(super) fn start_extras(shared: &Arc<Shared>, handle: &tokio::runtime::Handle) {
        let task = handle.spawn(run(Arc::downgrade(shared), shared.shutdown.clone()));
        *shared.extras.task.lock() = Some(task);
    }

    /// Waits for the extras' loop to remove its port forwardings. Part of `shutdown`.
    pub(super) async fn stop_extras(&self) {
        self.shared.extras_shutdown().await;
    }
}

/// A background job the loop keeps while what it was started for stays the same.
struct Job<K: PartialEq> {
    key: K,
    stop: CancellationToken,
    task: JoinHandle<()>,
}

impl<K: PartialEq> Job<K> {
    /// Stops it and waits a little for it to clean up (remove a forwarding).
    async fn end(self) {
        self.stop.cancel();
        let _ = tokio::time::timeout(Duration::from_secs(5), self.task).await;
    }
}

/// Keeps `slot` running `start(key)` while `want` is `Some(key)`; a new key restarts it.
async fn keep<K: PartialEq + Clone>(
    slot: &mut Option<Job<K>>,
    want: Option<K>,
    start: impl FnOnce(K, CancellationToken) -> JoinHandle<()>,
) {
    if slot.as_ref().map(|j| &j.key) == want.as_ref()
        && slot.as_ref().is_none_or(|j| !j.task.is_finished())
    {
        return;
    }
    if let Some(job) = slot.take() {
        job.end().await;
    }
    if let Some(key) = want {
        let stop = CancellationToken::new();
        let task = start(key.clone(), stop.clone());
        *slot = Some(Job { key, stop, task });
    }
}

#[derive(Clone, PartialEq, Debug)]
struct NatKey {
    local: Ipv4Addr,
    gateway: Ipv4Addr,
    ports: Vec<(Protocol, u16)>,
    woken: u32,
}

#[derive(Clone, PartialEq, Debug)]
struct TrackerKey {
    /// The addresses it listens on (`tracker_binds`); a new set restarts it.
    binds: Vec<Ipv4Addr>,
    port: u16,
}

#[derive(Clone, PartialEq, Debug)]
struct UpnpKey {
    ports: Vec<u16>,
    adapter: Option<String>,
}

/// The extras' loop: every few seconds (and at once after a change) it brings the jobs in
/// line with the settings and Intake's session.
async fn run(sh: Weak<Shared>, shutdown: CancellationToken) {
    let mut natpmp: Option<Job<NatKey>> = None;
    let mut tracker: Option<Job<TrackerKey>> = None;
    let mut upnp: Option<Job<UpnpKey>> = None;
    let mut last_address: Option<(Option<Ipv4Addr>, Option<String>, Option<u16>)> = None;
    let mut next_url_fetch = tokio::time::Instant::now();
    let mut url_for: Option<String> = None;
    let mut url_misses = 0;
    loop {
        let Some(shared) = sh.upgrade() else { break };
        let poke = shared.clone();
        let wake = poke.extras.poke.notified();
        tokio::pin!(wake);
        wake.as_mut().enable();

        let settings = shared.store.lock().settings.clone();
        let net = settings.net.clone();
        let session = shared.session(Kind::Intake);
        let binding = shared.view.lock().intake_binding.clone();
        let intake = IntakeNet::of(&settings);

        // ---- The tracker list from a URL.
        let url = (net.add_trackers_url_enabled && !net.add_trackers_url.is_empty())
            .then(|| net.add_trackers_url.clone());
        if url != url_for {
            if url.is_none() {
                shared.extras.without_list.lock().clear();
            }
            url_for = url.clone();
            url_misses = 0;
            next_url_fetch = tokio::time::Instant::now();
        }
        if let (Some(url), Some(session)) = (&url, &session)
            && tokio::time::Instant::now() >= next_url_fetch
        {
            // A server that does not answer must not hold the program when it quits (issue #78).
            let loaded = tokio::select! {
                loaded = shared.load_tracker_list(session, url) => loaded,
                _ = shutdown.cancelled() => break,
            };
            next_url_fetch = tokio::time::Instant::now()
                + match loaded {
                    Ok(_) => {
                        url_misses = 0;
                        URL_REFRESH
                    }
                    Err(_) => {
                        let wait = url_retry(url_misses, !shared.waits_for_list());
                        url_misses += 1;
                        wait
                    }
                };
        }

        // ---- Air's addresses: nothing of Intake's answers or forwards there.
        // One of our own is none of the system's: nothing of its listeners is there, and its address can be
        // the same as one of this computer's.
        let air = shared.probe.probe().ok().filter(|a| a.of_ours().is_none());
        let air_ips: Vec<IpAddr> = air
            .iter()
            .flat_map(|a| {
                a.ipv4
                    .map(IpAddr::V4)
                    .into_iter()
                    .chain(a.ipv6.map(IpAddr::V6))
            })
            .collect();

        // ---- The embedded tracker: never listening on Air's adapter.
        let want_tracker = net.tracker_enabled.then(|| TrackerKey {
            binds: tracker_binds(&binding, air.as_ref()),
            port: net.tracker_port,
        });
        let refuse = refuse_air(shared.probe.clone(), air_ips.clone());
        let state = shared.extras.tracker.clone();
        let status_sh = sh.clone();
        keep(&mut tracker, want_tracker, |key, stop| {
            tokio::spawn(async move {
                let set = |listening: Option<u16>, error: Option<String>| {
                    if let Some(sh) = status_sh.upgrade() {
                        let mut s = sh.extras.status.lock();
                        s.tracker_listening = listening;
                        s.tracker_error = error;
                    }
                };
                let mut listeners = Vec::new();
                let mut failed = Vec::new();
                for ip in &key.binds {
                    match tokio::net::TcpListener::bind(SocketAddr::from((*ip, key.port))).await {
                        Ok(listener) => listeners.push(listener),
                        Err(e) => failed.push(format!("{ip}: {e}")),
                    }
                }
                if listeners.is_empty() {
                    let why = if failed.is_empty() {
                        "There is no IPv4 address to listen on".to_owned()
                    } else {
                        format!("port {} is not available: {}", key.port, failed.join("; "))
                    };
                    tracing::warn!("Embedded tracker: {why}");
                    set(None, Some(why));
                    stop.cancelled().await;
                } else {
                    if !failed.is_empty() {
                        tracing::warn!("Embedded tracker: not listening on {}", failed.join("; "));
                    }
                    tracing::info!(
                        "Embedded tracker listens on port {} ({} address(es))",
                        key.port,
                        listeners.len()
                    );
                    set(Some(key.port), None);
                    let serving = futures::future::join_all(
                        listeners
                            .into_iter()
                            .map(|l| tracker_server::serve(l, state.clone(), refuse.clone())),
                    );
                    tokio::select! {
                        _ = serving => {}
                        _ = stop.cancelled() => {}
                    }
                    tracing::info!("Embedded tracker stopped");
                }
                set(None, None);
            })
        })
        .await;

        // ---- Port forwarding: NAT-PMP for Intake's port (and the tracker's), UPnP for the
        // tracker's port (Intake's own UPnP is the session's).
        // Behind a network of our own is no router to ask: its own port is `VirtualState::port`.
        let ours = binding.as_ref().is_some_and(|b| b.adapter.of_ours().is_some());
        let forwarding = intake.upnp && session.is_some() && !ours;
        let listen_port = session
            .as_ref()
            .and_then(|s| s.listen_addr())
            .map(|a| a.port());
        let tracker_forward = net.tracker_enabled && net.tracker_port_forwarding;
        let mut ports = Vec::new();
        if let Some(port) = listen_port {
            ports.push((Protocol::Tcp, port));
            ports.push((Protocol::Udp, port));
        }
        if tracker_forward {
            ports.push((Protocol::Tcp, net.tracker_port));
        }
        let app_ports = shared.extras.app_ports.lock().clone();
        ports.extend(app_ports.iter().map(|&p| (Protocol::Tcp, p)));
        let want_nat = if forwarding && !ports.is_empty() {
            match natpmp_route(&binding, air.as_ref(), &shared.air_adapter()) {
                Ok((local, gateway)) => Some(NatKey {
                    local,
                    gateway,
                    ports,
                    woken: shared.extras.woken.load(Ordering::Relaxed),
                }),
                Err(why) => {
                    let mut s = shared.extras.status.lock();
                    s.natpmp_error = Some(why);
                    s.natpmp_mapped.clear();
                    s.natpmp_external_ip = None;
                    None
                }
            }
        } else {
            None
        };
        if want_nat.is_none() && !forwarding {
            let mut s = shared.extras.status.lock();
            s.natpmp_error = None;
            s.natpmp_mapped.clear();
            s.natpmp_external_ip = None;
        }
        let status_sh = sh.clone();
        keep(&mut natpmp, want_nat, |key, stop| {
            tokio::spawn(async move {
                let fwd = NatPmpForwarder::new(key.local, key.gateway, key.ports);
                let report = {
                    let status_sh = status_sh.clone();
                    move |s: &NatPmpState| {
                        if let Some(sh) = status_sh.upgrade() {
                            let mut st = sh.extras.status.lock();
                            st.natpmp_external_ip = s.external_ip.map(|ip| ip.to_string());
                            st.natpmp_mapped = s
                                .mapped
                                .iter()
                                .map(|(p, i, e)| format!("{} {i} → {e}", p.name()))
                                .collect();
                            st.natpmp_error = s.error.clone();
                        }
                    }
                };
                if let Err(e) = fwd.run_until(stop.cancelled(), report).await {
                    tracing::warn!("NAT-PMP: {e:#}");
                    if let Some(sh) = status_sh.upgrade() {
                        sh.extras.status.lock().natpmp_error = Some(format!("{e:#}"));
                    }
                    stop.cancelled().await;
                }
            })
        })
        .await;

        let mut upnp_ports: Vec<u16> = app_ports.clone();
        if tracker_forward {
            upnp_ports.insert(0, net.tracker_port);
        }
        let want_upnp = (forwarding && !upnp_ports.is_empty()).then(|| UpnpKey {
            ports: upnp_ports,
            adapter: binding.as_ref().map(|b| b.adapter.name.clone()),
        });
        // Its HTTP goes like the session's own UPnP: through Intake's adapter when bound.
        let upnp_http = session.as_ref().and_then(|s| s.upnp_http());
        keep(&mut upnp, want_upnp, |key, stop| {
            tokio::spawn(async move {
                let device = key
                    .adapter
                    .as_deref()
                    .and_then(|name| librqbit::dualstack::BindDevice::new_from_name(name).ok());
                match librqbit_upnp::UpnpPortForwarder::new(key.ports.clone(), None, device) {
                    Ok(mut pf) => {
                        if let Some(http) = upnp_http {
                            pf = pf.with_http(http);
                        }
                        tokio::select! {
                            r = pf.run_forever() => {
                                let r: anyhow::Result<()> = r;
                                if let Err(e) = r {
                                    tracing::debug!("UPnP for the embedded tracker and the Web UI: {e:#}");
                                }
                            }
                            _ = stop.cancelled() => {}
                        }
                    }
                    Err(e) => tracing::debug!("UPnP for the embedded tracker and the Web UI: {e:#}"),
                }
                stop.cancelled().await;
            })
        })
        .await;

        // ---- Reannounce when Intake's address or port changed.
        let external = shared.extras.status.lock().natpmp_external_ip.clone();
        let address = (intake_ipv4(&binding), external, listen_port);
        if session.is_some() {
            let changed = last_address.as_ref().is_some_and(|before| *before != address);
            if changed && let Some(dht) = session.as_ref().and_then(|s| s.get_dht()) {
                dht.wake();
            }
            if net.reannounce_on_address_change
                && changed
                && let Some(session) = &session
            {
                tracing::info!(
                    "The address or the port changed: announcing to every tracker again"
                );
                session.with_torrents(|all| {
                    for (_, handle) in all {
                        if handle.live().is_some() {
                            handle.reannounce();
                        }
                    }
                });
            }
            last_address = Some(address);
        } else {
            last_address = None;
        }

        drop(session);
        drop(shared);
        tokio::select! {
            _ = shutdown.cancelled() => break,
            _ = tokio::time::sleep(LOOP) => {}
            _ = wake => {}
        }
    }
    // Forwardings are removed, the tracker stops.
    let jobs = [
        natpmp.take().map(|j| (j.stop, j.task)),
        tracker.take().map(|j| (j.stop, j.task)),
        upnp.take().map(|j| (j.stop, j.task)),
    ];
    for (stop, task) in jobs.into_iter().flatten() {
        stop.cancel();
        let _ = tokio::time::timeout(Duration::from_secs(4), task).await;
    }
}

/// Intake's IPv4 address: its adapter's, or that of the adapter the system routes through.
fn intake_ipv4(binding: &Option<IntakeBinding>) -> Option<Ipv4Addr> {
    if let Some(b) = binding {
        return b.adapter.ipv4;
    }
    {
        let adapters = librqbit::dualstack::list_adapters().ok()?;
        let index = librqbit::dualstack::ipv4_default_route(&adapters).ok()??;
        adapters
            .iter()
            .find(|a| a.index == index)
            .and_then(|a| a.ipv4.first().copied())
    }
}

/// Where NAT-PMP asks: (this computer's address, the router), for Intake's adapter or the one
/// the system routes through. Never a router behind Air's adapter.
fn natpmp_route(
    binding: &Option<IntakeBinding>,
    air: Option<&AdapterInfo>,
    air_name: &str,
) -> Result<(Ipv4Addr, Ipv4Addr), String> {
    {
        let adapters = librqbit::dualstack::list_adapters().map_err(|e| e.to_string())?;
        let index = binding.as_ref().map(|b| b.adapter.index);
        let Some((index, gateway)) = librqbit::dualstack::ipv4_default_gateway(&adapters, index)
            .map_err(|e| e.to_string())?
        else {
            return Err("no router found on this network".to_owned());
        };
        let adapter = adapters
            .iter()
            .find(|a| a.index == index)
            .ok_or_else(|| "no router found on this network".to_owned())?;
        let is_air = air.is_some_and(|a| a.index == index)
            || adapter.is_called(air_name);
        if is_air {
            return Err(
                if cfg!(windows) {
                    "Windows routes downloads through Air's adapter: NAT-PMP is not used there"
                } else {
                    "The system routes downloads through Air's adapter: NAT-PMP is not used there"
                }.to_owned(),
            );
        }
        let local = adapter
            .ipv4
            .first()
            .copied()
            .ok_or_else(|| "the adapter has no IPv4 address".to_owned())?;
        Ok((local, gateway))
    }
}

/// Where the embedded tracker listens. Intake bound to an adapter: that adapter's IPv4
/// address only. Otherwise every IPv4 address of every adapter that is up but Air's (loopback
/// included), so a connection on Air's adapter is never even accepted; the loop recomputes it
/// every few seconds and a new set restarts the tracker. Where adapters cannot be listed, every
/// address, and `refuse_air` turns away what arrives on Air's.
fn tracker_binds(binding: &Option<IntakeBinding>, air: Option<&AdapterInfo>) -> Vec<Ipv4Addr> {
    if let Some(b) = binding {
        // None in a network of our own: the tracker is a listener of the system's.
        return b.adapter.ipv4.filter(|_| b.adapter.of_ours().is_none()).into_iter().collect();
    }
    if let Ok(adapters) = librqbit::dualstack::list_adapters() {
        return addresses_but_air(
            adapters
                .iter()
                .filter(|a| a.up && !a.of_ours)
                .map(|a| (a.index, a.ipv4.as_slice())),
            air,
        );
    }
    let _ = air;
    vec![Ipv4Addr::UNSPECIFIED]
}

/// The IPv4 addresses of `adapters` (index, addresses) without Air's adapter as the probe
/// sees it now, found by its index or its address. While Air's adapter is down Air carries
/// nothing; once it is up the loop sees it and the tracker leaves it.
#[cfg_attr(not(windows), allow(dead_code))]
fn addresses_but_air<'a>(
    adapters: impl Iterator<Item = (u32, &'a [Ipv4Addr])>,
    air: Option<&AdapterInfo>,
) -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = adapters
        .filter(|(index, _)| !air.is_some_and(|a| a.index == *index))
        .flat_map(|(_, ips)| ips.iter().copied())
        .filter(|ip| !ip.is_unspecified() && air.and_then(|a| a.ipv4) != Some(*ip))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Whether a connection that arrived on `local` came in on Air's adapter: Air's addresses as
/// the loop last saw them, and as they are now (asked again for every connection, so a new
/// address of Air's is refused at once).
fn refuse_air(probe: Arc<dyn AdapterProbe>, seen: Vec<IpAddr>) -> RefuseLocal {
    Arc::new(move |local| {
        if seen.contains(&local) {
            return true;
        }
        probe.probe().is_ok_and(|a| {
            a.of_ours().is_none() && (a.ipv4.map(IpAddr::V4) == Some(local) || a.ipv6.map(IpAddr::V6) == Some(local))
        })
    })
}

/// When a list that could not be fetched is asked for again. While there is none at all it is soon:
/// BoltTorrent may have started before the network, and downloads wait for it (issue #79).
fn url_retry(misses: u32, have_one: bool) -> Duration {
    if have_one {
        return URL_RETRY;
    }
    Duration::from_secs(10).saturating_mul(1 << misses.min(8)).min(URL_RETRY)
}

fn tiers_text(tiers: &[Vec<String>]) -> String {
    tiers.iter().map(|t| t.join("\n")).collect::<Vec<_>>().join("\n\n")
}

fn copy_header(url: &str) -> String {
    format!("# {url}\n")
}

/// Keeps a list that was fetched for the next start.
fn keep_copy(data_dir: &Path, url: &str, tiers: &[Vec<String>]) -> anyhow::Result<()> {
    let text = copy_header(url) + &tiers_text(tiers) + "\n";
    crate::store::write_atomic(&data_dir.join(URL_COPY), text.as_bytes())
}

/// Fetches a tracker list over Intake's network.
async fn fetch_tracker_list(session: &Arc<Session>, url: &str) -> anyhow::Result<Vec<Vec<String>>> {
    let bytes = tokio::time::timeout(
        Duration::from_secs(60),
        session.fetch_torrent_url(url, MAX_LIST, 5),
    )
    .await
    .map_err(|_| anyhow!("the server did not answer within 60 seconds"))??;
    let text = String::from_utf8_lossy(&bytes);
    let tiers = parse_tracker_list(&text);
    ensure!(!tiers.is_empty(), "the list has no tracker addresses");
    Ok(tiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anonymous_peer_ids_have_no_client_prefix() {
        let a = anonymous_peer_id();
        let b = anonymous_peer_id();
        assert_ne!(a, b);
        for id in [a, b] {
            assert!(id.0.iter().all(u8::is_ascii_alphanumeric));
            assert_ne!(id.0[0], b'-');
        }
    }

    fn air(index: u32, v4: [u8; 4]) -> AdapterInfo {
        AdapterInfo {
            name: "Air VPN".to_owned(),
            index,
            ipv4: Some(Ipv4Addr::from(v4)),
            ipv6: None,
        }
    }

    #[test]
    fn the_tracker_never_listens_on_airs_adapter() {
        let lan = [Ipv4Addr::new(192, 168, 1, 5)];
        let lo = [Ipv4Addr::LOCALHOST];
        let vpn = [Ipv4Addr::new(10, 8, 0, 2)];
        let other = [Ipv4Addr::new(10, 9, 0, 7)];
        let adapters = || {
            vec![
                (1, &lan[..]),
                (2, &lo[..]),
                (7, &vpn[..]),
                (9, &other[..]),
            ]
            .into_iter()
        };
        let mut sorted = vec![other[0], lan[0], lo[0]];
        sorted.sort();
        // By index, and by address (the probe saw another index).
        assert_eq!(addresses_but_air(adapters(), Some(&air(7, [10, 8, 0, 2]))), sorted);
        let renamed = AdapterInfo {
            index: 99,
            name: "x".into(),
            ..air(0, [10, 8, 0, 2])
        };
        assert_eq!(addresses_but_air(adapters(), Some(&renamed)), sorted);
        // Air down: it carries nothing, every address is listened on.
        assert_eq!(addresses_but_air(adapters(), None).len(), 4);
        // Intake bound to an adapter: only its address.
        let binding = Some(IntakeBinding {
            adapter: AdapterInfo {
                name: "Ethernet".into(),
                index: 1,
                ipv4: Some(lan[0]),
                ipv6: None,
            },
            dns: None,
            addresses: Vec::new(),
            vpn: false,
        });
        assert_eq!(tracker_binds(&binding, None), vec![lan[0]]);
    }

    struct FixedProbe(Mutex<Option<AdapterInfo>>);
    impl AdapterProbe for FixedProbe {
        fn probe(&self) -> Result<AdapterInfo, String> {
            self.0.lock().clone().ok_or_else(|| "down".to_owned())
        }

        fn look_at(&self, _name: &str) {}
    }

    #[test]
    fn airs_new_address_is_refused_at_once() {
        let probe = Arc::new(FixedProbe(Mutex::new(Some(air(7, [10, 8, 0, 2])))));
        let refuse = refuse_air(probe.clone(), vec![IpAddr::from([10, 8, 0, 2])]);
        assert!(refuse(IpAddr::from([10, 8, 0, 2])));
        assert!(!refuse(IpAddr::from([192, 168, 1, 5])));
        // Air got a new address after the tracker started.
        *probe.0.lock() = Some(air(7, [10, 8, 0, 9]));
        assert!(refuse(IpAddr::from([10, 8, 0, 9])));
        *probe.0.lock() = None;
        assert!(!refuse(IpAddr::from([10, 8, 0, 9])));
    }

    /// Issue #79: the list of the last run is there before the network is.
    #[test]
    fn the_list_from_the_url_is_kept_for_the_next_start() {
        let dir = tempfile::tempdir().unwrap();
        let url = "https://lists.example/all.txt";
        let tiers = parse_tracker_list("udp://a.example:1/announce\nudp://b.example:1/announce\n\nudp://c.example:1/announce");
        keep_copy(dir.path(), url, &tiers).unwrap();
        let mut net = NetExtras { add_trackers_url: url.into(), ..NetExtras::default() };
        let read = |net: &NetExtras| Extras::load(dir.path(), net).url_trackers.lock().clone();
        assert_eq!(read(&net), None, "it is not wanted");
        net.add_trackers_url_enabled = true;
        assert_eq!(read(&net), Some((url.to_owned(), tiers)));
        net.add_trackers_url = "https://lists.example/all.txt2".into();
        assert_eq!(read(&net), None, "it is of another address");
    }

    /// Issue #79: the list comes while a download is being added, which has looked and found none.
    #[tokio::test]
    async fn a_list_that_comes_during_an_add_reaches_it() {
        let dir = tempfile::tempdir().unwrap();
        let engine = offline_in(dir.path());
        let sh = engine.shared.clone();
        let add = sh.op_lock.lock().await;
        let gives = tokio::spawn({
            let sh = sh.clone();
            async move { sh.give_the_list().await }
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        sh.extras.without_list.lock().push("the one being added".into());
        drop(add);
        gives.await.unwrap();
        assert!(sh.extras.without_list.lock().is_empty(), "nobody looked at it");
    }

    #[test]
    fn a_list_that_is_not_here_is_asked_for_soon() {
        let waits: Vec<u64> = (0..8).map(|misses| url_retry(misses, false).as_secs()).collect();
        assert_eq!(waits, [10, 20, 40, 80, 160, 320, 600, 600]);
        assert_eq!(url_retry(u32::MAX, false), URL_RETRY);
        assert_eq!(url_retry(0, true), URL_RETRY, "the copy of last time will do meanwhile");
    }

    #[test]
    fn only_session_settings_restart_intake() {
        let a = NetExtras::default();
        let mut b = a.clone();
        b.add_trackers_enabled = true;
        b.tracker_enabled = true;
        b.reannounce_on_address_change = true;
        assert!(!session_changes(&a, &b));
        b.anonymous = true;
        assert!(session_changes(&a, &b));
        assert!(session_changes(&a, &NetExtras { system_dns: true, ..a.clone() }));
    }
}
