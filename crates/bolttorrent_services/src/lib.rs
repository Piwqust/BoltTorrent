//! BoltTorrent app services shared by desktop windows.

mod achievements;
mod alerts;
mod automation;
mod backup;
pub mod behaviour;
pub mod log_file;
mod commands;
mod content;
mod downloads;
pub use downloads::downloads_folder;
mod dpapi;
mod feed;
mod find;
mod files;
/// Event-driven extensions in the data folder (`extensions`).
pub mod extensions;
mod limits;
mod logs;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(target_os = "linux")]
pub mod linux;
mod mailer;
mod netx;
mod i2p;
pub mod launch;
mod notify;
mod peerinfo;
mod pieces;
pub mod portable;
pub mod plugins;
mod qb_import;
/// The title of a release taken apart, and an RSS rule made of it.
pub mod release;
/// A qBittorrent on another computer, driven through its WebAPI (issue #16).
mod remote;
/// The way of BoltTorrent's own web requests: straight, or the system proxy when asked.
mod route;
mod power;
mod programs;
mod recent;
mod rss;
mod rss_match;
mod rss_qb;
mod schedule;
mod search;
mod server;
/// BoltTorrent without a window: `bolttorrent-server` and `bolttorrent --server` (issue #35).
pub mod server_mode;
mod state;
pub mod sys;
/// The background jobs, and the word to stop.
mod tasks;
pub mod update;
/// The VPN the torrents go through (issue #75).
mod vpn;
#[cfg(test)]
mod testserver;
mod watch;
mod webui;
/// Start with Windows, the .torrent / magnet handlers and the notification sender: shared with
/// the installer (`bolttorrent-setup`), so they live in a crate of their own.
use bolttorrent_winint as winint;
pub mod wire;

use std::{path::{Path, PathBuf}, sync::Arc, time::Duration};

use bolttorrent_core::{Engine, Snapshot, TorrentRow};
use tokio::{runtime::Handle, sync::broadcast};

pub use achievements::{
    Award, AwardGroup, AwardRule, AwardState, Book, Facts, Metric, Observed, RULES, Tier, Unit,
};
pub use alerts::{Alerts, Mail, MailSecurity};
pub use backup::{
    BackupChange, BackupDone, BackupLook, BackupMade, BackupNote, BackupPart, BackupParts,
    BackupService, BackupSource, BackupTake, FolderGap, FolderOf, OWN_WINDOW,
};
pub use commands::TorrentExport;
pub use content::MainFile;
pub use extensions::{
    CatalogEntry, ExtensionRow, Extensions, DIR as EXTENSIONS_DIR, catalog_entries as extension_catalog,
};
pub use bolttorrent_extensions::{Command as ExtensionCommand, Manifest as ExtensionManifest, Permission as ExtensionPermission};
pub use find::{ARCHIVE, SearchScope, archive_on};
pub use logs::{LogLine, Logging};
pub use notify::{APP_ID, ICON_PNG, check_program, program_warning, set_notification_localizer};
pub use plugins::{
    PluginSearchPage, PluginSettings, PluginUpdated, PluginsView, PythonState, PythonStatus,
    SavedFilter, SavedTab, SearchPlugin, SearchSession,
};
pub use qb_import::{QbImported, QbLook, QbLost, QbTake};
pub use remote::{
    CertTrouble, Remote, RemoteAct, RemoteAdd, RemoteAdded, RemoteAuth, RemoteCan, RemoteCategory,
    RemoteCert, RemoteConnected, RemoteDetails, RemoteEdit, RemoteFault, RemoteFile, RemotePeer,
    RemotePriority, RemoteProps, RemoteQueue, RemoteServer, RemoteServerAct, RemoteStatus,
    RemoteTab, RemoteTorrent, RemoteTracker, RemoteTrackerState, RemoteTransfer, RemoteView,
    RemoteWay, RemotesCarried, normalize_url as remote_url, remote_way,
};
pub use rss::{
    FOLDER_SEP, FeedOp, MAX_MAX_ARTICLES, PreviewItem, RssOptions, clean_folder, link_hash,
    rule_preview, validate_expr,
};
pub use rss::{NO_FEEDS, RssCarried, RssFeed, RssItem, Rule, validate_pattern};
pub use rss_match::{
    DEFAULT_SMART_FILTERS, RuleNames, has_name as rule_has_name, matches_episode_filter,
    name_of as rule_name_of, valid_episode_filter, validate_smart_filters, words_of as rule_words,
};
pub use rss_qb::{export as rules_to_qb, import as rules_from_qb};
pub use schedule::{Schedule, ScheduleNow};
pub use search::{Found, Hit, Indexer, IndexerError};
pub use server::is_media;
pub use state::DEFAULT_DISK_GUARD_MIN_GB;
pub use state::{
    AfterDone, AppSettings, RunMode, merge_settings, saved_log_level, update_window_json,
};
pub use webui::{
    AddressChoice, DynDnsService, Engines, SearchCategory, SearchFuture, SearchProvider, SearchRun,
    WebSearchPlugin, WebSearchResult, WebUiSettings,
    WebUiStatus,
    WebUiView,
};
pub use vpn::{Had, Hides, VpnScope, VpnSpan, VpnView, VpnWay, WEEK_SECS, WayKind, WayState};
pub use winint::Assoc;
/// Being asked to quit by the installer, on Linux by a signal or by the end of the session.
#[cfg(target_os = "linux")]
pub use linux::session as quit;
#[cfg(not(target_os = "linux"))]
pub use winint::quit;
/// Leaving the window standing until the next BoltTorrent's is there (Windows).
pub use winint::handover;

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
    /// What to do after the downloads is "nothing" again: the choice was used, or its countdown
    /// was cancelled by the user.
    AfterDoneOver,
    OpenItems(Vec<String>),
    DiskGuardPaused {
        volume: String,
    },
    ShowRequested,
    AppSettingsChanged,
    /// A copy of the settings was brought in: the window's own keys of `window.json` changed too.
    SettingsImported,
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
    /// Settings are loaded from the engine's data directory. Without a window (`RunMode::Server`,
    /// `RunMode::Check`) there are no desktop notifications and no changes to Windows
    /// integration; a check starts no programs either.
    pub fn new(
        engine: Arc<Engine>,
        rt: Handle,
        config_path: &Path,
        logging: Logging,
        mode: RunMode,
    ) -> Self {
        Self {
            state: Arc::new(AppState::new(engine, rt, config_path, mode, logging)),
        }
    }

    pub fn mode(&self) -> RunMode {
        self.state.mode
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

    /// The copy of `window.json` made at this start, because some of it could not be read and
    /// went back to the defaults.
    pub fn damaged_settings(&self) -> Option<std::path::PathBuf> {
        self.state.damaged.clone()
    }

    /// The ports of Air and Intake that config.toml sets.
    pub fn fixed_ports(&self) -> (Option<u16>, Option<u16>) {
        self.state.engine.fixed_ports()
    }

    pub fn network(&self) -> (bool, bool) {
        self.state.engine.network()
    }

    /// The name of Air's adapter: chosen in the window, else `interface` of config.toml.
    pub fn adapter_name(&self) -> String {
        self.state.engine.air_adapter()
    }

    pub fn set_watched(&self, watched: bool) {
        self.state.engine.set_watched(watched);
    }

    /// What the biggest chosen file of a torrent is.
    pub fn main_file(&self, torrent: &TorrentRow) -> MainFile {
        self.state.main_file(torrent)
    }

    /// Where it lies on the disk, once all of it is there.
    pub fn main_path(&self, hash: &str) -> Option<PathBuf> {
        self.state.engine.main_path(hash)
    }

    /// `shutdown` while Windows is closing, which gives a program a few seconds: the list is
    /// saved first, and the rest gets what is left of `wait`.
    pub async fn shutdown_within(&self, wait: Duration) {
        self.state.achievements.flush();
        self.state.vpns.save_week(true);
        let engine = &self.state.engine;
        // The engine's first step saves the list, before anything is waited for.
        let all = async {
            tokio::join!(engine.shutdown_with_timeout(wait), self.stop_jobs(wait.min(JOBS_END)))
        };
        if tokio::time::timeout(wait, all).await.is_err() {
            tracing::warn!("The system is closing: BoltTorrent did not finish in {wait:?}");
        }
    }

    /// Saves the torrent list and stops the engine's sessions before the runtime is dropped.
    pub async fn shutdown(&self) {
        self.stop_jobs(JOBS_END).await;
        self.state.achievements.flush();
        self.state.vpns.save_week(true);
        // "Session shutdown timeout" (Advanced): None waits as long as closing takes.
        let limit = self.state.settings.lock().behaviour.shutdown_timeout_secs;
        match limit {
            Some(secs) => {
                let wait = Duration::from_secs(u64::from(secs));
                self.state.engine.shutdown_with_timeout(wait).await;
            }
            None => self.state.engine.shutdown().await,
        }
    }

    /// Ends everything the services do by themselves: the jobs of `start_tasks` with the listeners
    /// on this computer, the Web UI and the power monitor. Each may take `wait`.
    async fn stop_jobs(&self, wait: Duration) {
        let state = &self.state;
        let monitor = state.power.lock().take();
        let power = async {
            if let Some(monitor) = monitor
                && tokio::time::timeout(wait, monitor.stop()).await.is_err()
            {
                tracing::warn!("The power monitor is still at work");
            }
        };
        let web = async {
            if tokio::time::timeout(wait, state.webui.stop_listening()).await.is_err() {
                tracing::warn!("The Web UI is still changing its settings");
            }
        };
        tokio::join!(state.tasks.stop(wait), power, web);
    }
}

/// How long the background jobs have to end what they began.
const JOBS_END: Duration = Duration::from_secs(2);

async fn start_tasks(state: &Arc<AppState>) -> anyhow::Result<()> {
    vpn::start(state);
    let token = server::token();
    let port = server::start_player(state.clone(), token.clone()).await?;
    *state.streams.lock() = Some(server::Streams { port, token });
    sync_save_path(state).await;
    state.tasks.spawn_careful(watch::run(state.clone()));
    {
        let _turn = state.settings_lock.lock().await;
        let settings = state.settings.lock().clone();
        if settings.api_enabled && state.api_task.lock().is_none() {
            match server::bind_api(settings.api_port).await {
                Ok(listener) => replace_api(state, Some(listener)).await,
                Err(e) => tracing::warn!("Could not start local API: {e:#}"),
            }
        }
    }
    automation::start(state);
    extensions::start(state);
    webui::sync(state).await;
    webui::start_jobs(state);
    // A server keeps the computer awake and minds the free space as the window does.
    if state.mode != RunMode::Check && !cfg!(test) && !state.tasks.are_stopping() {
        *state.power.lock() = Some(power::Monitor::start(state));
    }

    let st = state.clone();
    state.tasks.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let fresh = st.logging.buffer.take_fresh();
            if !fresh.is_empty() {
                let _ = st.events.send(ServiceEvent::Log(fresh));
            }
        }
    });
    let st = state.clone();
    state.tasks.spawn(async move {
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

/// Called under settings_lock with the replacement port already bound.
async fn replace_api(state: &Arc<AppState>, listener: Option<tokio::net::TcpListener>) {
    let old = state.api_task.lock().take();
    if let Some(listener) = listener {
        let token = state
            .streams
            .lock()
            .as_ref()
            .map(|s| s.token.clone())
            .unwrap_or_else(server::token);
        let port = state.settings.lock().api_port;
        let task = server::start_api(state.clone(), listener, token);
        *state.api_task.lock() = Some(task);
        tracing::info!("Local API: http://127.0.0.1:{port}/");
    }
    if let Some(task) = old {
        task.abort();
        let _ = task.await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bolttorrent_core::{Config, SystemProbe};

    fn offline(data: &Path) -> Services {
        let config = Config {
            data_dir: Some(data.into()),
            ..Config::default()
        };
        let rt = Handle::current();
        let probe = Arc::new(SystemProbe::new(config.interface.clone()));
        let engine = Arc::new(Engine::start_offline(config, probe, rt.clone()).unwrap());
        Services::new(
            engine,
            rt,
            &data.join("config.toml"),
            Logging::install("info"),
            RunMode::Check,
        )
    }

    #[tokio::test]
    async fn failed_window_save_leaves_running_settings_unchanged() {
        let data = tempfile::tempdir().unwrap();
        let services = offline(data.path());
        let file = data.path().join("window.json");
        std::fs::write(&file, b"{broken").unwrap();
        let before = services.app_settings();
        let next = AppSettings {
            after_done: AfterDone::Shutdown,
            watch_enabled: !before.watch_enabled,
            download_dir: "uncommitted".into(),
            ..before.clone()
        };
        assert!(services.set_app_settings(next).await.is_err());
        assert_eq!(
            serde_json::to_value(services.app_settings()).unwrap(),
            serde_json::to_value(before).unwrap()
        );
        assert_eq!(std::fs::read(file).unwrap(), b"{broken");
        services.shutdown().await;
    }

    /// Whatever the services do by themselves is over when they have closed: nobody listens on
    /// their ports, and no job holds the state (and with it the engine and the data folder).
    #[tokio::test(flavor = "multi_thread")]
    async fn nothing_goes_on_after_the_end() {
        for in_a_hurry in [false, true] {
            let data = tempfile::tempdir().unwrap();
            let services = offline(data.path());
            let port = testserver::free_port();
            let settings = AppSettings { api_enabled: true, api_port: port, ..services.app_settings() };
            services.set_app_settings(settings).await.unwrap();
            services.start().await.unwrap();
            let player = services.state.streams.lock().as_ref().unwrap().port;
            let reach = |port| tokio::net::TcpStream::connect(("127.0.0.1", port));
            // connections that say nothing hold nobody up
            let _open = (reach(player).await.unwrap(), reach(port).await.unwrap());
            let state = Arc::downgrade(&services.state);
            if in_a_hurry {
                services.shutdown_within(Duration::from_secs(5)).await;
            } else {
                services.shutdown().await;
            }
            assert!(reach(player).await.is_err() && reach(port).await.is_err());
            drop(services);
            for _ in 0..100 {
                if state.strong_count() == 0 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            assert_eq!(state.strong_count(), 0, "in a hurry: {in_a_hurry}");
        }
    }

    /// One bad value used to put every setting back to its default, and the next save wrote
    /// those over the file.
    #[tokio::test]
    async fn a_bad_value_in_window_json_costs_only_itself() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("window.json");
        let hash = crate::behaviour::hash_password("secret");
        let old = serde_json::json!({
            "lang": "ru",
            "download_dir": "D:\\Films",
            "notify_done": "yes",
            "watch_dirs": ["D:\\A", 5, "D:\\B"],
            "schedule": {"enabled": true, "from": "01:00", "to": 7, "days": [1, 2]},
            "behaviour": {"lock_hash": hash, "refresh_ms": "often", "confirm_remove": false},
        })
        .to_string();
        std::fs::write(&file, &old).unwrap();
        let services = offline(data.path());
        let s = services.app_settings();
        assert_eq!((s.download_dir.as_str(), s.notify_done), ("D:\\Films", false));
        assert_eq!(s.watch_dirs, ["D:\\A", "D:\\B"]);
        assert!(s.schedule.enabled && s.schedule.from == "01:00" && s.schedule.days == [1, 2]);
        assert_eq!(s.behaviour.lock_hash.as_ref(), Some(&hash), "the lock still locks");
        assert!(!s.behaviour.confirm_remove);
        let bad = services.damaged_settings().expect("the user is told");
        assert_eq!(std::fs::read_to_string(&bad).unwrap(), old);
        // The next save keeps the window's own keys.
        services
            .set_app_settings(AppSettings { notify_done: true, ..s })
            .await
            .unwrap();
        services.shutdown().await;
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!((&json["lang"], &json["notify_done"]), (&"ru".into(), &true.into()));
        assert!(offline(data.path()).damaged_settings().is_none(), "said once");
    }

    /// A power cut can leave a file of zeros: the settings can be saved again.
    #[tokio::test]
    async fn a_window_json_of_zeros_is_set_aside_and_saves_work() {
        let data = tempfile::tempdir().unwrap();
        std::fs::write(data.path().join("window.json"), [0u8; 64]).unwrap();
        let services = offline(data.path());
        assert!(services.damaged_settings().is_some());
        let s = services.app_settings();
        services
            .set_app_settings(AppSettings { notify_done: true, ..s })
            .await
            .unwrap();
        services.shutdown().await;
        assert!(offline(data.path()).app_settings().notify_done);
    }

    /// Two of them in one process, each on a data folder of its own: nothing one knows, does or is told of
    /// reaches the other.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn two_services_in_one_process_do_not_meet() {
        use bolttorrent_core::{EventKind, PeerDetail};

        let start = |lang: &str, port: u16, country: &str| {
            let data = tempfile::tempdir().unwrap();
            let saved = serde_json::json!({ "lang": lang, "api_port": port, "resolve_peer_countries": true });
            std::fs::write(data.path().join("window.json"), saved.to_string()).unwrap();
            let db = peerinfo::db_path(data.path());
            std::fs::create_dir_all(db.parent().unwrap()).unwrap();
            std::fs::write(db, peerinfo::tests::tiny_mmdb(&[([1, 1, 1, 0], 24, country)])).unwrap();
            (offline(data.path()), data)
        };
        let ((a, dir_a), (b, dir_b)) = (start("ru", 3131, "AU"), start("pt", 3232, "BR"));

        // The settings, changed side by side: the services' and the window's own.
        let changed = |s: &Services, folder: &str| AppSettings { download_dir: folder.into(), ..s.app_settings() };
        let (one, two) = tokio::join!(a.set_app_settings(changed(&a, "of a")), b.set_app_settings(changed(&b, "of b")));
        one.unwrap();
        two.unwrap();
        a.state.edit_window_json(|keys| drop(keys.insert("look".into(), "classic".into()))).unwrap();
        for (dir, lang, folder, port, look) in [(&dir_a, "ru", "of a", 3131, true), (&dir_b, "pt", "of b", 3232, false)] {
            let saved = std::fs::read(dir.path().join("window.json")).unwrap();
            let saved: serde_json::Value = serde_json::from_slice(&saved).unwrap();
            assert_eq!((&saved["download_dir"], &saved["api_port"]), (&folder.into(), &port.into()));
            assert_eq!((&saved["lang"], saved.get("look").is_some()), (&lang.into(), look));
        }

        // An import that runs in one.
        *a.state.qb_running.lock() = Some((3, 9));
        assert_eq!((a.qb_progress(), b.qb_progress()), (Some((3, 9)), None));

        // The country of a peer, by the database of its own folder, in turns.
        let country = |s: &Services| {
            let mut peers = [PeerDetail { addr: "1.1.1.1:6881".into(), ..PeerDetail::default() }];
            peerinfo::enrich(&s.state, "hash", &mut peers);
            peers[0].country.clone()
        };
        for _ in 0..2 {
            assert_eq!((country(&a).as_deref(), country(&b).as_deref()), (Some("AU"), Some("BR")));
        }

        // A program that is not started is told of in both journals, once in each.
        let line = "xargs two-services-in-one-process %N";
        for s in [&a, &b, &a, &b] {
            assert!(s.state.refused.refuses(&s.state.engine, "hash", line));
        }
        for s in [&a, &b] {
            let events = s.state.engine.events();
            let told = events.iter().filter(|e| e.kind == EventKind::TorrentError && e.text.contains("xargs"));
            assert_eq!(told.count(), 1);
        }
        assert!(!Arc::ptr_eq(&a.rule_names(), &b.rule_names()));

        // One of them gone, the other goes on.
        a.shutdown().await;
        drop(a);
        b.set_app_settings(changed(&b, "still here")).await.unwrap();
        assert_eq!(country(&b).as_deref(), Some("BR"));
        b.shutdown().await;
    }

    /// The window saves what it changed, not its whole copy: what the Web UI or the local API
    /// changed since the window read the settings stays.
    #[tokio::test]
    async fn a_window_with_old_settings_changes_only_what_it_meant_to() {
        let data = tempfile::tempdir().unwrap();
        let services = offline(data.path());
        let base = services.app_settings();
        let mut elsewhere = base.clone();
        elsewhere.download_dir = data.path().display().to_string();
        elsewhere.behaviour.confirm_remove = !base.behaviour.confirm_remove;
        services.set_app_settings(elsewhere.clone()).await.unwrap();

        let mut next = base.clone();
        next.notify_done = !base.notify_done;
        next.behaviour.speed_in_title = !base.behaviour.speed_in_title;
        next.watch_dirs = vec!["D:\\Watch".into()];
        services.change_app_settings(base.clone(), next).await.unwrap();
        let got = services.app_settings();
        assert_eq!(got.notify_done, !base.notify_done);
        assert_eq!(got.behaviour.speed_in_title, !base.behaviour.speed_in_title);
        assert_eq!(got.watch_dirs, ["D:\\Watch"]);
        assert_eq!(got.download_dir, elsewhere.download_dir, "changed elsewhere, kept");
        assert_eq!(got.behaviour.confirm_remove, !base.behaviour.confirm_remove);
        services.shutdown().await;
    }

    #[tokio::test]
    async fn a_log_off_saves_the_list_in_its_few_seconds() {
        let data = tempfile::tempdir().unwrap();
        let services = offline(data.path());
        let list = data.path().join("seeds.json");
        let _ = std::fs::remove_file(&list);
        services.shutdown_within(Duration::from_secs(3)).await;
        assert!(list.exists(), "saved");
        services.shutdown().await;
    }

    #[tokio::test]
    async fn api_stays_up_on_unrelated_edits_and_a_busy_replacement_port() {
        use std::net::{Ipv4Addr, SocketAddr};

        use testserver::free_port;
        use tokio::net::{TcpListener, TcpStream};
        let data = tempfile::tempdir().unwrap();
        let services = offline(data.path());
        let occupied = TcpListener::bind(("127.0.0.1", free_port())).await.unwrap();
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()));
        let mut settings = services.app_settings();
        settings.api_enabled = true;
        settings.api_port = addr.port();
        services.set_app_settings(settings.clone()).await.unwrap();
        let id = || services.state.api_task.lock().as_ref().unwrap().id();
        let original = id();
        settings.notify_done = !settings.notify_done;
        services.set_app_settings(settings.clone()).await.unwrap();
        assert_eq!(id(), original);
        settings.api_port = occupied.local_addr().unwrap().port();
        assert!(services.set_app_settings(settings.clone()).await.is_err());
        assert_eq!(id(), original);
        assert_eq!(services.app_settings().api_port, addr.port());
        let json = std::fs::read(data.path().join("window.json")).unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&json).unwrap()["api_port"],
            addr.port()
        );
        TcpStream::connect(addr).await.unwrap();
        drop(occupied);
        services.set_app_settings(settings.clone()).await.unwrap();
        assert_ne!(id(), original);
        TcpStream::connect(("127.0.0.1", settings.api_port))
            .await
            .unwrap();
        settings.api_enabled = false;
        services.set_app_settings(settings).await.unwrap();
        assert!(services.state.api_task.lock().is_none());
        services.shutdown().await;
    }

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
            RunMode::Check,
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

        // "Show notifications" off silences what the window says in one, too.
        assert!(services.tell("BoltTorrent", "Added".into()));
        let silent = Alerts { show: false, ..services.alerts() };
        services.set_alerts(silent, None).unwrap();
        assert!(!services.tell("BoltTorrent", "Added".into()));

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
