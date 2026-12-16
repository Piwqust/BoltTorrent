//! A Web UI and a WebAPI compatible with qBittorrent 5.3.1 (WebAPI v2.16.2), so that
//! qBittorrent clients work against BoltTorrent: alternative web UIs such as VueTorrent, the
//! "qBittorrent" download client of Sonarr, Radarr and Prowlarr, phone apps.
//!
//! Off by default. It is an app service on the regular network: it never binds to Air's
//! adapter unless the user picks that address himself, and with "all addresses" it refuses
//! connections that came in on Air's adapter. Everything it changes goes through the engine's
//! own calls, so Air's checks apply exactly as in the window.
//!
//! * `settings` — what Settings → Access → Web UI keeps (`webui.json` in the data folder).
//! * `password` — PBKDF2-SHA512 hashes as qBittorrent keeps them; the password itself is
//!   never stored.
//! * `auth` — sessions (SID cookie), bans after failed logins, bypass rules, CSRF, Host
//!   header and reverse-proxy checks.
//! * `http` — the listener (HTTP or HTTPS), headers, static files.
//! * `api*` — the WebAPI endpoints; `qb` maps BoltTorrent's data to qBittorrent's fields.
//! * `dyndns` — DynDNS / No-IP updates.

mod api;
mod api_app;
mod api_extra;
mod api_torrents;
pub(crate) mod auth;
mod bencode;
mod dyndns;
mod form;
mod http;
pub(crate) mod password;
mod qb;
mod search;
mod settings;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::state::AppState;

pub use search::{
    Engines, SearchCategory, SearchFuture, SearchProvider, SearchRun, WebSearchPlugin,
    WebSearchResult,
};
pub use settings::{AddressChoice, DynDnsService, WebUiSettings, WebUiStatus, WebUiView};

/// The WebAPI version qBittorrent 5.3.1 reports.
pub const WEBAPI_VERSION: &str = "2.16.2";
/// The application version reported to clients: they enable features by it.
pub const QBT_VERSION: &str = "v5.3.1";

/// What `webui.json` holds.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    settings: WebUiSettings,
    /// Tags created through the WebAPI (qBittorrent keeps a list of tags apart from torrents).
    tags: Vec<String>,
}

/// The Web UI's state inside the app.
pub struct WebUi {
    pub settings: Mutex<WebUiSettings>,
    pub tags: Mutex<Vec<String>>,
    file: PathBuf,
    pub(crate) auth: auth::Auth,
    pub(crate) status: Mutex<WebUiStatus>,
    /// The running listener: stopping the token ends it and every connection.
    running: Mutex<Option<http::Running>>,
    /// One start or stop at a time.
    turn: tokio::sync::Mutex<()>,
    /// What does not change for a torrent (file layout, privacy, pieces), by info hash.
    pub(crate) info: Mutex<HashMap<String, qb::StaticInfo>>,
    /// When each torrent last moved data, by info hash (qBittorrent's `last_activity`).
    pub(crate) activity: Mutex<HashMap<String, u64>>,
    pub(crate) search: Mutex<Arc<dyn SearchProvider>>,
    pub(crate) searches: Mutex<api_extra::SearchJobs>,
    pub(crate) creator: Arc<Mutex<api_extra::CreatorTasks>>,
    /// Air's addresses, looked up at most every few seconds (`air_addresses`).
    air_cache: Mutex<Option<(std::time::Instant, Vec<IpAddr>)>>,
    /// Air's adapter as last listed for `arrived_on_air`.
    air_link: Mutex<Option<AirLinkCache>>,
}

impl WebUi {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("webui.json");
        let saved: Saved = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let mut settings = saved.settings.normalized();
        // an older file kept the DynDNS password in plain text: encrypt it and rewrite the file.
        // When DPAPI fails the password stays as it was, in memory and in the file, and the
        // file is not rewritten: it is tried again when the settings are saved next.
        let mut plain_on_disk = !settings.dyndns_password.is_empty();
        if plain_on_disk && let Err(e) = settings.seal_dyndns_password("") {
            tracing::warn!(
                "Web UI: could not encrypt the saved DynDNS password, it stays as it was: {e:#}"
            );
            plain_on_disk = false;
        }
        let web = Self {
            settings: Mutex::new(settings),
            tags: Mutex::new(saved.tags),
            file,
            auth: auth::Auth::default(),
            status: Mutex::new(WebUiStatus::default()),
            running: Mutex::new(None),
            turn: tokio::sync::Mutex::new(()),
            info: Mutex::new(HashMap::new()),
            activity: Mutex::new(HashMap::new()),
            search: Mutex::new(Arc::new(search::BoltTorrent)),
            searches: Mutex::new(Default::default()),
            creator: Arc::new(Mutex::new(Default::default())),
            air_cache: Mutex::new(None),
            air_link: Mutex::new(None),
        };
        if plain_on_disk && let Err(e) = web.save() {
            tracing::warn!("Web UI: could not rewrite webui.json: {e:#}");
        }
        web
    }

    fn save(&self) -> anyhow::Result<()> {
        let saved = Saved {
            settings: self.settings.lock().clone(),
            tags: self.tags.lock().clone(),
        };
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut json = serde_json::to_value(&saved)?;
        if let Some(plain) = saved.settings.dyndns_unsealed() {
            // DPAPI could not encrypt an old file's plain password: it is written back as it
            // was rather than lost
            json["settings"]["dyndns_password"] = serde_json::Value::String(plain.to_owned());
        }
        let tmp = self.file.with_extension("json.tmp");
        {
            use std::io::Write as _;
            let mut f = std::fs::File::create(&tmp)?;
            f.write_all(&serde_json::to_vec_pretty(&json)?)?;
            f.sync_all()?;
        }
        std::fs::rename(&tmp, &self.file)?;
        Ok(())
    }

    /// Keeps the settings (the password only as its hash) and restarts the listener when it
    /// has to.
    pub(crate) fn store_settings(&self, next: WebUiSettings) -> anyhow::Result<bool> {
        let mut next = next.normalized();
        next.validate()?;
        let (saved, unsealed) = {
            let cur = self.settings.lock();
            (
                cur.dyndns_password_dpapi.clone(),
                cur.dyndns_unsealed().map(str::to_owned),
            )
        };
        match unsealed {
            // no new password, and the old plain one is not encrypted yet: try again, and
            // keep it as it was when DPAPI still fails
            Some(plain) if next.dyndns_password.is_empty() || next.dyndns_password == plain => {
                next.dyndns_password = plain;
                if let Err(e) = next.seal_dyndns_password(&saved) {
                    tracing::warn!(
                        "Web UI: could not encrypt the saved DynDNS password, it stays as it was: {e:#}"
                    );
                }
            }
            _ => next.seal_dyndns_password(&saved)?,
        }
        let mut cur = self.settings.lock();
        let restart = cur.listener_changed(&next);
        let bypass_changed = cur.bypass_changed(&next);
        let before = std::mem::replace(&mut *cur, next);
        drop(cur);
        if let Err(e) = self.save() {
            *self.settings.lock() = before;
            return Err(e);
        }
        if bypass_changed {
            // clients let in by the old rules keep nothing
            self.auth.clear_clients();
        }
        Ok(restart)
    }

    pub(crate) fn save_tags(&self) {
        if let Err(e) = self.save() {
            tracing::warn!("Web UI: could not save the tags: {e:#}");
        }
    }

    /// Replaces the search behind `search/*` (by default the Python plugins and Torznab).
    pub fn set_search_provider(&self, provider: Arc<dyn SearchProvider>) {
        *self.search.lock() = provider;
    }

    /// The addresses of Air's adapter: the Web UI never answers there unless the user picked
    /// one of them himself.
    pub(crate) fn air_addresses(&self, state: &AppState) -> Vec<IpAddr> {
        let mut cache = self.air_cache.lock();
        if let Some((at, ips)) = cache.as_ref()
            && at.elapsed() < Duration::from_secs(5)
        {
            return ips.clone();
        }
        let ips = air_addresses_now(state);
        *cache = Some((std::time::Instant::now(), ips.clone()));
        ips
    }

    /// A connection with this local end came in through Air's adapter. Asked for every
    /// connection: the addresses the engine's link has now, every address the adapter has
    /// (IPv4 and every IPv6 one, link-local by its interface; listed again after a second, or
    /// at once when Air's link changed), and the addresses seen in the last few seconds. It
    /// may block on the adapter list: call it off the async threads.
    pub(crate) fn arrived_on_air(&self, state: &AppState, local: std::net::SocketAddr) -> bool {
        let ip = auth::canonical(local.ip());
        let up = match &state.engine.snapshot().link {
            bolttorrent_core::Link::Up { adapter, .. } => Some(adapter.clone()),
            _ => None,
        };
        if let Some(adapter) = &up
            && (adapter.ipv4.map(IpAddr::V4) == Some(ip) || adapter.ipv6.map(IpAddr::V6) == Some(ip))
        {
            return true;
        }
        let air_name = state.engine.config().interface.clone();
        let key = AirLinkKey {
            interface: air_name.clone(),
            up: up.map(|a| (a.name, a.index, a.ipv4, a.ipv6)),
        };
        let addrs = {
            // one lookup at a time: connections arriving together wait for it and share it
            let mut cache = self.air_link.lock();
            match cache.as_ref() {
                Some(c) if c.fresh(&key, std::time::Instant::now()) => c.addrs.clone(),
                _ => {
                    let addrs = bolttorrent_core::adapter::adapter_addresses(&air_name);
                    *cache = Some(AirLinkCache {
                        at: std::time::Instant::now(),
                        key,
                        addrs: addrs.clone(),
                    });
                    addrs
                }
            }
        };
        if addrs.is_some_and(|a| a.holds(local)) {
            return true;
        }
        // and what was seen in the last few seconds (also where adapters cannot be listed)
        self.air_addresses(state).contains(&ip)
    }
}

/// What Air's link is: a change of it makes the adapter list be read again at once.
#[derive(Clone, PartialEq, Eq, Debug)]
struct AirLinkKey {
    interface: String,
    up: Option<(String, u32, Option<std::net::Ipv4Addr>, Option<std::net::Ipv6Addr>)>,
}

/// Air's adapter as last listed (`arrived_on_air`).
struct AirLinkCache {
    at: std::time::Instant,
    key: AirLinkKey,
    addrs: Option<bolttorrent_core::adapter::AdapterAddresses>,
}

/// How long the adapter list of Air is used before it is read again.
const AIR_LINK_FRESH: Duration = Duration::from_secs(1);

impl AirLinkCache {
    fn fresh(&self, key: &AirLinkKey, now: std::time::Instant) -> bool {
        self.key == *key && now.saturating_duration_since(self.at) < AIR_LINK_FRESH
    }
}

fn air_addresses_now(state: &AppState) -> Vec<IpAddr> {
    let mut ips = Vec::new();
    if let bolttorrent_core::Link::Up { adapter, .. } = &state.engine.snapshot().link {
        ips.extend(adapter.ipv4.map(IpAddr::V4));
        ips.extend(adapter.ipv6.map(IpAddr::V6));
    }
    let air_name = state.engine.config().interface.trim().to_owned();
    if let Some(all) = bolttorrent_core::adapter::adapter_addresses(&air_name) {
        for ip in all.addresses {
            if !ips.contains(&ip) {
                ips.push(ip);
            }
        }
    }
    if !air_name.is_empty()
        && let Ok(rows) = state.engine.adapters()
    {
        for row in rows {
            if row.name.eq_ignore_ascii_case(&air_name)
                && let Some(ip) = row.ipv4
                && !ips.contains(&IpAddr::V4(ip))
            {
                ips.push(IpAddr::V4(ip));
            }
        }
    }
    ips
}

/// Turns the Web UI on or off to match its settings (also after a change of address, port or
/// certificate). Errors are kept in the status for Settings.
pub(crate) async fn sync(state: &Arc<AppState>) {
    let web = &state.webui;
    let _turn = web.turn.lock().await;
    let settings = web.settings.lock().clone();
    let old = web.running.lock().take();
    if let Some(old) = old {
        old.stop().await;
        // a new address, port or password: everybody signs in again
        web.auth.clear();
    }
    state.engine.set_app_ports(Vec::new());
    {
        let mut st = web.status.lock();
        st.listening.clear();
        st.error = None;
    }
    if !settings.enabled {
        return;
    }
    match http::start(state.clone(), &settings).await {
        Ok(running) => {
            let addrs = running.addresses();
            tracing::info!(
                "Web UI: listening on {}",
                addrs
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            web.status.lock().listening = addrs;
            *web.running.lock() = Some(running);
            if settings.upnp {
                state.engine.set_app_ports(vec![settings.port]);
            }
        }
        Err(e) => {
            tracing::warn!("Web UI: could not start: {e:#}");
            web.status.lock().error = Some(format!("{e:#}"));
        }
    }
}

/// Restarts the listener after `delay` (a WebAPI call that changed it gets its answer first).
/// A plain function with a boxed future: the listener's own future type contains the call that
/// asks for this, so it cannot be awaited there.
pub(crate) fn restart_later(state: Arc<AppState>, delay: Duration) {
    let rt = state.rt.clone();
    let fut: std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> =
        Box::pin(async move {
            tokio::time::sleep(delay).await;
            sync(&state).await;
        });
    rt.spawn(fut);
}

/// Background work of the Web UI: Dynamic DNS and the expiry of old sessions.
pub(crate) fn start_jobs(state: &Arc<AppState>) {
    state.rt.spawn(dyndns::run(state.clone()));
    let st = state.clone();
    state.rt.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            let timeout = st.webui.settings.lock().session_timeout_secs;
            st.webui.auth.expire(timeout);
        }
    });
}

impl crate::Services {
    /// The Web UI's settings (the password hash left out) and what it is doing.
    pub fn webui(&self) -> WebUiView {
        let web = &self.state.webui;
        let settings = web.settings.lock().clone();
        let status = web.status.lock().clone();
        let addresses = settings::address_choices(&self.state, &web.air_addresses(&self.state));
        WebUiView::new(settings, status, addresses)
    }

    /// Saves the Web UI's settings. `password`: a new password to keep (as its hash only);
    /// None keeps the current one. The listener restarts when its address, port, HTTPS or
    /// folder changed.
    pub async fn set_webui(
        &self,
        mut settings: WebUiSettings,
        password: Option<String>,
    ) -> anyhow::Result<()> {
        let web = &self.state.webui;
        settings.password_hash = match password {
            Some(p) => {
                password::validate_new(&p)?;
                password::hash_blocking(p).await?
            }
            None => web.settings.lock().password_hash.clone(),
        };
        let restart = web.store_settings(settings)?;
        if restart {
            let state = self.state.clone();
            self.state
                .rt
                .spawn(async move { sync(&state).await })
                .await?;
        }
        Ok(())
    }

    /// Replaces what the Web UI's `search/*` searches with.
    pub fn set_webui_search(&self, provider: Arc<dyn SearchProvider>) {
        self.state.webui.set_search_provider(provider);
    }
}
