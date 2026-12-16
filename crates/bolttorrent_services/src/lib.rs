//! BoltTorrent app services shared by desktop windows.

mod achievements;
mod alerts;
mod automation;
pub mod behaviour;
pub mod log_file;
mod commands;
mod content;
mod dpapi;
mod feed;
mod files;
mod limits;
mod logs;
mod mailer;
mod netx;
mod i2p;
mod notify;
mod peerinfo;
mod pieces;
pub mod plugins;
#[cfg(windows)]
mod power;
mod programs;
mod rss;
mod rss_match;
mod rss_qb;
mod schedule;
mod search;
mod server;
mod state;
pub mod sys;
pub mod update;
#[cfg(test)]
mod testserver;
mod watch;
mod webui;
/// Start with Windows, the .torrent / magnet handlers and the notification sender: shared with
/// the installer (`bolttorrent-setup`), so they live in a crate of their own.
use bolttorrent_winint as winint;
pub mod wire;

use std::{path::Path, sync::Arc, time::Duration};

use bolttorrent_core::{Engine, Snapshot, TorrentRow};
use tokio::{runtime::Handle, sync::broadcast};

pub use achievements::{
    Award, AwardGroup, AwardRule, AwardState, Book, Facts, Metric, Observed, RULES, Tier, Unit,
};
pub use alerts::{Alerts, Mail, MailSecurity};
pub use commands::TorrentExport;
pub use logs::{LogLine, Logging};
pub use notify::{APP_ID, ICON_PNG, check_program, program_warning, set_notification_localizer};
pub use plugins::{
    PluginSearchPage, PluginSettings, PluginUpdated, PluginsView, PythonState, PythonStatus,
    SavedFilter, SavedTab, SearchPlugin, SearchSession,
};
pub use rss::{
    FOLDER_SEP, FeedOp, MAX_MAX_ARTICLES, PreviewItem, RssOptions, clean_folder, rule_preview,
    validate_expr,
};
pub use rss::{RssFeed, RssItem, Rule, validate_pattern};
pub use rss_match::{
    DEFAULT_SMART_FILTERS, matches_episode_filter, valid_episode_filter, validate_smart_filters,
};
pub use rss_qb::{export as rules_to_qb, import as rules_from_qb};
pub use schedule::Schedule;
pub use search::{Found, Hit, Indexer, IndexerError};
pub use server::is_media;
pub use state::DEFAULT_DISK_GUARD_MIN_GB;
pub use state::{AfterDone, AppSettings, merge_settings, saved_log_level, update_window_json};
pub use webui::{
    AddressChoice, DynDnsService, Engines, SearchCategory, SearchFuture, SearchProvider, SearchRun,
    WebSearchPlugin, WebSearchResult, WebUiSettings,
    WebUiStatus,
    WebUiView,
};
pub use winint::Assoc;

use state::AppState;

#[derive(Clone)]
pub enum ServiceEvent {
    Snapshot(Arc<Snapshot>),
    Log(Vec<LogLine>),
    RssChanged,
    AfterDone {
        action: AfterDone,
        seconds: u64,
    },
    AfterDoneCancelled,
    OpenItems(Vec<String>),
    DiskGuardPaused {
        volume: String,
    },
    ShowRequested,
    AppSettingsChanged,
    ExitRequested,
    /// Every achievement, when an unlock or a progress changed.
    Achievements(Vec<AwardState>),
    /// What is known of a new version of BoltTorrent changed.
    Update(Box<update::UpdateView>),
}

/// Shared application state. Background tasks use the supplied runtime for their lifetime.
#[derive(Clone)]
pub struct Services {
    state: Arc<AppState>,
}

impl Services {
    /// Settings are loaded from the engine's data directory. Background mode suppresses
    /// desktop notifications, completion programs and changes to Windows integration.
    pub fn new(
        engine: Arc<Engine>,
        rt: Handle,
        config_path: &Path,
        logging: Logging,
        background: bool,
    ) -> Self {
        Self {
            state: Arc::new(AppState::new(engine, rt, config_path, background, logging)),
        }
    }

    /// Starts the loopback listeners and background jobs. Call subscribe first to receive the
    /// initial snapshot and startup events. Repeated calls share the same listeners and jobs.
    pub async fn start(&self) -> anyhow::Result<()> {
        let state = self.state.clone();
        self.state
            .rt
            .spawn(async move {
                state
                    .started
                    .get_or_try_init(|| start_tasks(&state))
                    .await?;
                Ok(())
            })
            .await?
    }

    pub fn subscribe(&self) -> broadcast::Receiver<ServiceEvent> {
        self.state.events.subscribe()
    }

    /// Forwards paths and magnets received from a launch to the attached window.
    pub fn open_items(&self, items: Vec<String>) {
        if !items.is_empty() {
            let _ = self.state.events.send(ServiceEvent::OpenItems(items));
        }
    }

    pub fn quiet_upload_bps(&self) -> u64 {
        self.state.quiet_upload_bps
    }

    pub fn network(&self) -> (bool, bool) {
        self.state.engine.network()
    }

    /// The name of Air's adapter as config.toml sets it (`interface`).
    pub fn adapter_name(&self) -> String {
        self.state.engine.config().interface.clone()
    }

    pub fn content_hint(&self, torrent: &TorrentRow) -> &'static str {
        self.state.content_hint(torrent)
    }

    /// Saves the torrent list and stops the engine's sessions before the runtime is dropped.
    pub async fn shutdown(&self) {
        #[cfg(windows)]
        {
            let monitor = self.state.power.lock().take();
            if let Some(monitor) = monitor {
                monitor.stop().await;
            }
        }
        self.state.achievements.flush();
        // "Session shutdown timeout" (Advanced): None waits as long as closing takes.
        let limit = self.state.settings.lock().behaviour.shutdown_timeout_secs;
        match limit {
            Some(secs) => {
                // The list is saved first, so a cut-short close never loses it.
                self.state.engine.save_now();
                let wait = Duration::from_secs(u64::from(secs));
                if tokio::time::timeout(wait, self.state.engine.shutdown())
                    .await
                    .is_err()
                {
                    tracing::warn!("The sessions did not close in {secs} s: quitting anyway");
                }
            }
            None => self.state.engine.shutdown().await,
        }
    }
}

async fn start_tasks(state: &Arc<AppState>) -> anyhow::Result<()> {
    let token = server::token();
    let (port, _) = server::start_player(state.clone(), token.clone()).await?;
    *state.streams.lock() = Some(server::Streams { port, token });
    sync_save_path(state).await;
    state.rt.spawn(watch::run(state.clone()));
    if let Err(e) = sync_api(state).await {
        tracing::warn!("Could not start local API: {e:#}");
    }
    automation::start(state);
    webui::sync(state).await;
    webui::start_jobs(state);
    #[cfg(windows)]
    if !state.background && !cfg!(test) {
        *state.power.lock() = Some(power::Monitor::start(state));
    }

    let st = state.clone();
    state.rt.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let fresh = st.logging.buffer.take_fresh();
            if !fresh.is_empty() {
                let _ = st.events.send(ServiceEvent::Log(fresh));
            }
        }
    });
    let st = state.clone();
    state.rt.spawn(async move {
        let mut rx = st.engine.subscribe();
        loop {
            let snap = rx.borrow_and_update().clone();
            state::watch_after_done(&st, &snap);
            let _ = st.events.send(ServiceEvent::Snapshot(snap));
            if rx.changed().await.is_err() {
                break;
            }
        }
    });
    achievements::start(state);
    update::start(state);
    Ok(())
}

/// Tells the engine the download folder, where downloads in automatic mode without a category
/// folder go (it acts only when the folder changed).
async fn sync_save_path(state: &Arc<AppState>) {
    let dir = state.settings.lock().download_dir.clone();
    let dir = (!dir.trim().is_empty()).then(|| std::path::PathBuf::from(dir.trim()));
    if let Err(e) = state.engine.set_save_path(dir).await {
        tracing::warn!("Downloads in automatic mode did not follow the new download folder: {e:#}");
    }
}

/// Turns the local API on or off to match the settings (also after a port change).
async fn sync_api(state: &Arc<AppState>) -> anyhow::Result<()> {
    let _turn = state.api_lock.lock().await;
    let (on, port) = {
        let s = state.settings.lock();
        (s.api_enabled, s.api_port)
    };
    let old = state.api_task.lock().take();
    if let Some(task) = old {
        task.abort();
        // Let the old listener close before the port is taken again.
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    if on {
        let token = state
            .streams
            .lock()
            .as_ref()
            .map(|s| s.token.clone())
            .unwrap_or_else(server::token);
        let task = server::start_api(state.clone(), port, token).await?;
        *state.api_task.lock() = Some(task);
        tracing::info!("Local API: http://127.0.0.1:{port}/");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bolttorrent_core::{Config, SystemProbe};

    #[tokio::test]
    async fn startup_publishes_to_subscribers_and_reuses_the_player() {
        let data = tempfile::tempdir().unwrap();
        let settings_path = data.path().join("window.json");
        std::fs::write(&settings_path, r#"{"lang":"ru"}"#).unwrap();
        let config = Config {
            data_dir: Some(data.path().into()),
            ..Config::default()
        };
        let rt = Handle::current();
        let probe = Arc::new(SystemProbe::new(config.interface.clone()));
        let engine = Arc::new(Engine::start_offline(config, probe, rt.clone()).unwrap());
        let services = Services::new(
            engine,
            rt,
            &data.path().join("config.toml"),
            Logging::install("info"),
            true,
        );
        let mut events = services.subscribe();
        services.start().await.unwrap();
        assert!(matches!(
            tokio::time::timeout(Duration::from_secs(2), events.recv())
                .await
                .unwrap()
                .unwrap(),
            ServiceEvent::Snapshot(_)
        ));

        let url = services.stream_url("hash", 0).unwrap();
        services.clone().start().await.unwrap();
        assert_eq!(services.stream_url("hash", 0).unwrap(), url);

        let mut events = services.subscribe();
        let items = vec!["a.torrent".to_owned(), "magnet:?xt=1".to_owned()];
        services.open_items(items.clone());
        assert!(matches!(
            events.try_recv().unwrap(),
            ServiceEvent::OpenItems(opened) if opened == items
        ));

        let settings = services.app_settings();
        assert!(settings.keep_awake && settings.disk_guard);
        assert_eq!(settings.disk_guard_min_gb, 2);
        services
            .set_app_settings(AppSettings {
                keep_awake: false,
                disk_guard: false,
                disk_guard_min_gb: 5,
                ..settings
            })
            .await
            .unwrap();
        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(settings_path).unwrap()).unwrap();
        assert_eq!(saved["lang"], "ru");
        assert_eq!(saved["keep_awake"], false);
        assert_eq!(saved["disk_guard"], false);
        assert_eq!(saved["disk_guard_min_gb"], 5);
        services.shutdown().await;
    }
}
