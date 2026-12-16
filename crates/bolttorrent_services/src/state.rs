//! What the window keeps besides the engine: its own settings and the "after all downloads"
//! countdown.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use parking_lot::Mutex;
use bolttorrent_core::{Engine, Kind, PauseReason, SeedState, Snapshot, TorrentRow};
use serde::{Deserialize, Serialize};
use tokio::sync::{OnceCell, broadcast};

use crate::{ServiceEvent, content::ContentCache, schedule::Schedule, sys};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum AfterDone {
    #[default]
    Nothing,
    Sleep,
    Shutdown,
}

/// The settings the window sends and receives; the last three are shown, not changed here.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppSettings {
    pub theme: String,
    pub after_done: AfterDone,
    pub download_dir: String,
    pub interface: String,
    pub config_path: String,
    pub data_dir: String,
    #[serde(default)]
    pub watch_enabled: bool,
    #[serde(default)]
    pub watch_dir: String,
    #[serde(default)]
    pub api_enabled: bool,
    #[serde(default = "default_api_port")]
    pub api_port: u16,
    #[serde(default = "default_log_level")]
    pub log_level: String,
    /// Keep BoltTorrent in the tray: the icon is shown and the close button hides the window.
    #[serde(default)]
    pub tray: bool,
    #[serde(default)]
    pub start_minimized: bool,
    /// Read from the registry, written only when the user changes it.
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default)]
    pub notify_done: bool,
    #[serde(default = "enabled")]
    pub notify_adapter: bool,
    #[serde(default = "enabled")]
    pub keep_awake: bool,
    #[serde(default = "enabled")]
    pub disk_guard: bool,
    #[serde(default = "default_disk_guard_min_gb")]
    pub disk_guard_min_gb: u32,
    /// Started when a download finishes; %N name, %F folder, %H info hash.
    #[serde(default)]
    pub run_on_done: Option<String>,
    /// Watch folders; `watch_dir` above is the first of them, for older pages.
    #[serde(default)]
    pub watch_dirs: Vec<String>,
    #[serde(default)]
    pub schedule: Schedule,
    #[serde(default = "default_rss_mins")]
    pub rss_refresh_mins: u32,
    /// Show each peer's country: the DB-IP country database is fetched monthly over the
    /// regular network (off by default, as in qBittorrent 5.3).
    #[serde(default)]
    pub resolve_peer_countries: bool,
    /// Show the host names of Intake's peers (reverse DNS through the system resolver; never
    /// for Air's peers, whose lookups would leave the adapter).
    #[serde(default)]
    pub resolve_peer_hosts: bool,
    /// Times left with seconds ("1 min 20 s") instead of whole minutes.
    #[serde(default)]
    pub eta_seconds: bool,
    /// Confirmations, the lock, the title's speeds, the log file and the rest of
    /// qBittorrent's Behaviour that the window keeps (`behaviour.rs`).
    #[serde(default)]
    pub behaviour: crate::behaviour::WindowBehaviour,
}

fn enabled() -> bool {
    true
}

pub const DEFAULT_DISK_GUARD_MIN_GB: u32 = 2;

fn default_disk_guard_min_gb() -> u32 {
    DEFAULT_DISK_GUARD_MIN_GB
}

fn default_api_port() -> u16 {
    3030
}

fn default_rss_mins() -> u32 {
    crate::rss::DEFAULT_REFRESH_MINS
}

/// The page's settings laid over the current ones: keys the page does not send keep their
/// values, so a page that predates a setting never wipes it.
pub fn merge_settings(
    cur: &AppSettings,
    incoming: serde_json::Value,
) -> anyhow::Result<AppSettings> {
    let serde_json::Value::Object(incoming) = incoming else {
        anyhow::bail!("The settings must be an object");
    };
    let mut merged = serde_json::to_value(cur)?;
    let one_folder_page = !incoming.contains_key("watch_dirs");
    if let Some(obj) = merged.as_object_mut() {
        obj.extend(incoming);
    }
    let mut next: AppSettings = serde_json::from_value(merged)?;
    if one_folder_page && next.watch_dir != cur.watch_dir {
        // a page that knows a single watch folder changed it: that is the first of the list
        let mut dirs = cur.watch_dirs.clone();
        if dirs.is_empty() {
            dirs.push(String::new());
        }
        dirs[0] = next.watch_dir.clone();
        next.watch_dirs = dirs;
    }
    Ok(next)
}

/// Trimmed, without empties and repeats (Windows paths ignore case).
fn clean_dirs(dirs: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in dirs {
        let d = d.trim();
        if !d.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(d)) {
            out.push(d.to_owned());
        }
    }
    out
}

fn default_log_level() -> String {
    "info".to_owned()
}

/// The part kept on disk (`window.json` in the data folder). "After all downloads" is not
/// kept: shutting the computer down must not survive a restart unnoticed.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    theme: Option<String>,
    download_dir: Option<String>,
    watch_enabled: bool,
    watch_dir: Option<String>,
    api_enabled: bool,
    api_port: Option<u16>,
    log_level: Option<String>,
    tray: bool,
    start_minimized: bool,
    notify_done: bool,
    notify_adapter: Option<bool>,
    keep_awake: Option<bool>,
    disk_guard: Option<bool>,
    disk_guard_min_gb: Option<u32>,
    run_on_done: Option<String>,
    watch_dirs: Option<Vec<String>>,
    schedule: Option<Schedule>,
    rss_refresh_mins: Option<u32>,
    resolve_peer_countries: bool,
    resolve_peer_hosts: bool,
    eta_seconds: bool,
    behaviour: Option<crate::behaviour::WindowBehaviour>,
}

/// Serialises every read-modify-write of `window.json` across `AppState` and `Prefs`.
static WINDOW_JSON_LOCK: Mutex<()> = Mutex::new(());

/// Atomically updates `window.json` while keeping every unknown key intact. Fails instead of
/// dropping keys if an existing file cannot be read or parsed.
pub fn update_window_json(
    path: &Path,
    edit: impl FnOnce(&mut serde_json::Map<String, serde_json::Value>),
) -> anyhow::Result<()> {
    let _guard = WINDOW_JSON_LOCK.lock();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut map = match std::fs::read(path) {
        Ok(bytes) if bytes.trim_ascii().is_empty() => serde_json::Map::new(),
        Ok(bytes) => match serde_json::from_slice::<serde_json::Value>(&bytes)? {
            serde_json::Value::Object(m) => m,
            _ => anyhow::bail!("{} is not a JSON object", path.display()),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => serde_json::Map::new(),
        Err(e) => return Err(e.into()),
    };
    edit(&mut map);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_vec_pretty(&serde_json::Value::Object(map))?,
    )?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// The log level the window last chose, read before anything logs.
pub fn saved_log_level(data_dir: &Path) -> String {
    std::fs::read(data_dir.join("window.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Saved>(&b).ok())
        .and_then(|s| s.log_level)
        .unwrap_or_else(default_log_level)
}

/// What to do about new versions, read before the services start (`update::install_at_start`).
pub fn saved_update_mode(data_dir: &Path) -> crate::update::UpdateMode {
    std::fs::read(data_dir.join("window.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Saved>(&b).ok())
        .and_then(|s| s.behaviour)
        .unwrap_or_default()
        .updates
}

pub struct AppState {
    pub engine: Arc<Engine>,
    pub rt: tokio::runtime::Handle,
    pub settings: Mutex<AppSettings>,
    pub content: ContentCache,
    pub quiet_upload_bps: u64,
    pub background: bool,
    pub events: broadcast::Sender<ServiceEvent>,
    pub started: OnceCell<()>,
    pub settings_lock: tokio::sync::Mutex<()>,
    #[cfg(windows)]
    pub power: Mutex<Option<crate::power::Monitor>>,
    #[cfg(windows)]
    pub power_wake: tokio::sync::Notify,
    /// Bumped to cancel a running countdown.
    pub after_gen: AtomicU64,
    /// Downloads seen under way and not finished yet; the countdown starts when all of them are.
    pub waiting: Mutex<HashSet<String>>,
    /// Whether the last snapshot had a download under way (rechecked when the countdown ends).
    pub busy_now: AtomicBool,
    /// A countdown is running.
    pub counting: AtomicBool,
    /// Serialises turning the local API on and off.
    pub api_lock: tokio::sync::Mutex<()>,
    pub logging: crate::logs::Logging,
    /// The loopback server for players: its port and path secret.
    pub streams: Mutex<Option<crate::server::Streams>>,
    /// Files a player is being sent now.
    pub playing: std::sync::atomic::AtomicUsize,
    /// The local API listener, while it is on.
    pub api_task: Mutex<Option<tokio::task::JoinHandle<()>>>,
    /// Feeds and Torznab go over the regular network with this client, never Air's.
    pub http: reqwest::Client,
    pub rss: crate::rss::Rss,
    pub indexers: crate::search::Indexers,
    pub schedule: crate::schedule::Scheduler,
    pub achievements: crate::achievements::Achievements,
    settings_file: PathBuf,
    /// The qBittorrent-compatible Web UI and WebAPI (`webui`).
    pub webui: crate::webui::WebUi,
    /// Notifications, e-mail and the "on added" program (`alerts.json`).
    pub alerts: crate::alerts::AlertStore,
    /// Search plugins in qBittorrent's format (`plugins`).
    pub plugins: crate::plugins::Plugins,
    /// New versions of BoltTorrent itself (`update`).
    pub updates: crate::update::Updates,
}

fn default_download_dir() -> String {
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Downloads"))
        .unwrap_or_else(|| PathBuf::from("."))
        .display()
        .to_string()
}

impl AppState {
    pub fn new(
        engine: Arc<Engine>,
        rt: tokio::runtime::Handle,
        config_path: &Path,
        background: bool,
        logging: crate::logs::Logging,
    ) -> Self {
        let data_dir = engine.data_dir().to_path_buf();
        let settings_file = data_dir.join("window.json");
        let saved: Saved = std::fs::read(&settings_file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        let cfg = engine.config();
        let watch_dir = saved.watch_dir.unwrap_or_default();
        // one watch folder before there were several
        let watch_dirs = clean_dirs(&saved.watch_dirs.unwrap_or_else(|| vec![watch_dir.clone()]));
        let settings = AppSettings {
            theme: saved.theme.unwrap_or_else(|| "system".to_owned()),
            after_done: AfterDone::Nothing,
            download_dir: saved.download_dir.unwrap_or_else(default_download_dir),
            interface: cfg.interface.clone(),
            config_path: config_path.display().to_string(),
            data_dir: data_dir.display().to_string(),
            watch_enabled: saved.watch_enabled,
            watch_dir: watch_dirs.first().cloned().unwrap_or_default(),
            api_enabled: saved.api_enabled,
            api_port: saved.api_port.unwrap_or_else(default_api_port),
            log_level: saved.log_level.unwrap_or_else(default_log_level),
            tray: saved.tray,
            start_minimized: saved.start_minimized,
            start_with_windows: crate::winint::autostart(&crate::winint::Root::user()),
            notify_done: saved.notify_done,
            notify_adapter: saved.notify_adapter.unwrap_or_else(enabled),
            keep_awake: saved.keep_awake.unwrap_or_else(enabled),
            disk_guard: saved.disk_guard.unwrap_or_else(enabled),
            disk_guard_min_gb: saved
                .disk_guard_min_gb
                .unwrap_or_else(default_disk_guard_min_gb)
                .max(1),
            run_on_done: saved.run_on_done,
            watch_dirs,
            schedule: saved
                .schedule
                .and_then(|s| s.normalized().ok())
                .unwrap_or_default(),
            rss_refresh_mins: saved
                .rss_refresh_mins
                .unwrap_or_else(default_rss_mins)
                .clamp(1, MAX_RSS_MINS),
            resolve_peer_countries: saved.resolve_peer_countries,
            resolve_peer_hosts: saved.resolve_peer_hosts,
            eta_seconds: saved.eta_seconds,
            behaviour: saved
                .behaviour
                .and_then(|b| b.tidied().ok())
                .unwrap_or_default(),
        };
        if let Err(e) = logging
            .buffer
            .file
            .configure(&settings.behaviour.log_file, &data_dir)
        {
            tracing::warn!("Could not open the log file: {e:#}");
        }
        let quiet_upload_bps = u64::from(cfg.quiet_upload_kib) * 1024;
        let events = broadcast::channel(64).0;
        Self {
            updates: crate::update::Updates::load(&data_dir, config_path, events.clone()),
            engine,
            rt,
            settings: Mutex::new(settings),
            content: ContentCache::default(),
            quiet_upload_bps,
            background,
            events,
            started: OnceCell::new(),
            settings_lock: tokio::sync::Mutex::new(()),
            #[cfg(windows)]
            power: Mutex::new(None),
            #[cfg(windows)]
            power_wake: tokio::sync::Notify::new(),
            after_gen: AtomicU64::new(0),
            waiting: Mutex::new(HashSet::new()),
            busy_now: AtomicBool::new(false),
            counting: AtomicBool::new(false),
            api_lock: tokio::sync::Mutex::new(()),
            logging,
            streams: Mutex::new(None),
            playing: std::sync::atomic::AtomicUsize::new(0),
            api_task: Mutex::new(None),
            http: crate::feed::client(),
            rss: crate::rss::Rss::load(&data_dir),
            indexers: crate::search::Indexers::load(&data_dir),
            schedule: crate::schedule::Scheduler::load(&data_dir),
            achievements: crate::achievements::Achievements::load(&data_dir),
            settings_file,
            webui: crate::webui::WebUi::load(&data_dir),
            alerts: crate::alerts::AlertStore::load(&data_dir),
            plugins: crate::plugins::Plugins::load(&data_dir),
        }
    }

    /// Lays the page's settings over the current ones and keeps them, all under one lock, so two
    /// quick saves never undo each other. Returns the settings before and the merged ones.
    pub fn update_settings(
        &self,
        edit: impl FnOnce(&AppSettings) -> anyhow::Result<AppSettings>,
    ) -> anyhow::Result<(AppSettings, AppSettings)> {
        let mut cur = self.settings.lock();
        let before = cur.clone();
        let next = edit(&before)?;
        self.store_settings(&mut cur, next.clone())?;
        Ok((before, next))
    }

    /// Keeps the window's settings. "Start with Windows" is left to the caller: it lives in the
    /// registry, not here.
    fn store_settings(&self, cur: &mut AppSettings, next: AppSettings) -> anyhow::Result<()> {
        let theme = match next.theme.as_str() {
            "dark" | "light" | "system" => next.theme.clone(),
            _ => "system".to_owned(),
        };
        let schedule = next.schedule.clone().normalized()?;
        // Checked before anything changes; a log file that cannot be opened is refused.
        let behaviour = next.behaviour.clone().tidied()?;
        if behaviour.log_file != cur.behaviour.log_file {
            let data_dir = PathBuf::from(&cur.data_dir);
            self.logging
                .buffer
                .file
                .configure(&behaviour.log_file, &data_dir)?;
        }
        let watch_dirs = clean_dirs(&next.watch_dirs);
        let run_on_done = next
            .run_on_done
            .map(|c| c.trim().to_owned())
            .filter(|c| !c.is_empty());
        if run_on_done != cur.run_on_done
            && let Some(program) = &run_on_done
        {
            crate::notify::check_program(program).map_err(anyhow::Error::msg)?;
        }
        if cur.after_done != next.after_done {
            // a new choice starts from scratch: no countdown left from the old one
            self.after_gen.fetch_add(1, Ordering::SeqCst);
        }
        cur.theme = theme;
        cur.after_done = next.after_done;
        cur.download_dir = next.download_dir;
        cur.watch_enabled = next.watch_enabled;
        cur.watch_dir = watch_dirs.first().cloned().unwrap_or_default();
        cur.watch_dirs = watch_dirs;
        cur.tray = next.tray;
        cur.start_minimized = next.start_minimized;
        cur.notify_done = next.notify_done;
        cur.notify_adapter = next.notify_adapter;
        let disk_guard_min_gb = next.disk_guard_min_gb.max(1);
        cur.run_on_done = run_on_done;
        cur.schedule = schedule;
        cur.rss_refresh_mins = next.rss_refresh_mins.clamp(1, MAX_RSS_MINS);
        cur.api_enabled = next.api_enabled;
        cur.resolve_peer_countries = next.resolve_peer_countries;
        cur.resolve_peer_hosts = next.resolve_peer_hosts;
        cur.eta_seconds = next.eta_seconds;
        cur.behaviour = behaviour;
        if next.api_port >= 1024 {
            cur.api_port = next.api_port;
        }
        if cur.log_level != next.log_level {
            self.logging.set_level(&next.log_level)?;
            cur.log_level = next.log_level;
        }
        let saved = Saved {
            theme: Some(cur.theme.clone()),
            download_dir: Some(cur.download_dir.clone()),
            watch_enabled: cur.watch_enabled,
            watch_dir: Some(cur.watch_dir.clone()),
            api_enabled: cur.api_enabled,
            api_port: Some(cur.api_port),
            log_level: Some(cur.log_level.clone()),
            tray: cur.tray,
            start_minimized: cur.start_minimized,
            notify_done: cur.notify_done,
            notify_adapter: Some(cur.notify_adapter),
            keep_awake: Some(next.keep_awake),
            disk_guard: Some(next.disk_guard),
            disk_guard_min_gb: Some(disk_guard_min_gb),
            run_on_done: cur.run_on_done.clone(),
            watch_dirs: Some(cur.watch_dirs.clone()),
            schedule: Some(cur.schedule.clone()),
            rss_refresh_mins: Some(cur.rss_refresh_mins),
            resolve_peer_countries: cur.resolve_peer_countries,
            resolve_peer_hosts: cur.resolve_peer_hosts,
            eta_seconds: cur.eta_seconds,
            behaviour: Some(cur.behaviour.clone()),
        };
        let value = serde_json::to_value(&saved)?;
        let serde_json::Value::Object(fields) = value else {
            anyhow::bail!("unexpected serialized settings");
        };
        update_window_json(&self.settings_file, |map| {
            for (k, v) in fields {
                map.insert(k, v);
            }
        })?;
        cur.keep_awake = next.keep_awake;
        cur.disk_guard = next.disk_guard;
        cur.disk_guard_min_gb = disk_guard_min_gb;
        Ok(())
    }
}

/// A week; feeds are fetched at least that often.
const MAX_RSS_MINS: u32 = 7 * 24 * 60;

const COUNTDOWN: u64 = 60;

fn busy(t: &TorrentRow) -> bool {
    t.kind == Kind::Intake
        && matches!(
            t.state,
            SeedState::Downloading | SeedState::Queued | SeedState::Checking { .. }
        )
}

/// True once every download that was seen under way has really finished. Pausing a download by
/// hand takes it out of the count; removing it too. One that stopped on an error keeps the
/// countdown from starting: the computer should not sleep over a failed download.
pub fn downloads_done(waiting: &mut HashSet<String>, snap: &Snapshot) -> bool {
    for t in &snap.torrents {
        if busy(t) && !t.finished {
            waiting.insert(t.info_hash.clone());
        }
    }
    waiting.retain(|h| {
        snap.torrents
            .iter()
            .any(|t| &t.info_hash == h && t.pause_reason != Some(PauseReason::Manual))
    });
    if snap.torrents.iter().any(busy) || waiting.is_empty() {
        return false;
    }
    let all = waiting.iter().all(|h| {
        snap.torrents
            .iter()
            .any(|t| &t.info_hash == h && t.finished)
    });
    if all {
        waiting.clear();
    }
    all
}

/// Starts the countdown when Intake is up and the last download has finished.
pub fn watch_after_done(state: &Arc<AppState>, snap: &Snapshot) {
    if !snap.intake_link.is_up() {
        return;
    }
    let busy_any = snap.torrents.iter().any(busy);
    state.busy_now.store(busy_any, Ordering::SeqCst);
    // a new download during the countdown cancels it: the computer waits for that one too
    if busy_any && state.counting.swap(false, Ordering::SeqCst) {
        state.after_gen.fetch_add(1, Ordering::SeqCst);
        let _ = state.events.send(ServiceEvent::AfterDoneCancelled);
    }
    let done = downloads_done(&mut state.waiting.lock(), snap);
    let action = state.settings.lock().after_done;
    if !done || action == AfterDone::Nothing {
        return;
    }
    let generation = state.after_gen.fetch_add(1, Ordering::SeqCst) + 1;
    state.counting.store(true, Ordering::SeqCst);
    let _ = state.events.send(ServiceEvent::AfterDone {
        action,
        seconds: COUNTDOWN,
    });
    let state = state.clone();
    state.rt.clone().spawn(async move {
        tokio::time::sleep(Duration::from_secs(COUNTDOWN)).await;
        // the last look before acting: nothing started, nothing waiting (a failed download
        // stays in `waiting`), the choice unchanged
        let cancelled = state.after_gen.load(Ordering::SeqCst) != generation;
        state.counting.store(false, Ordering::SeqCst);
        if cancelled
            || !state.engine.snapshot().intake_link.is_up()
            || state.settings.lock().after_done != action
            || state.busy_now.load(Ordering::SeqCst)
            || !state.waiting.lock().is_empty()
        {
            return;
        }
        match action {
            AfterDone::Sleep => {
                if !sys::sleep() {
                    tracing::warn!("sleep was refused by Windows");
                }
            }
            AfterDone::Shutdown => {
                // save the list and stop announcing before Windows closes us
                state.updates.hold();
                state.engine.shutdown().await;
                if let Err(e) = sys::shutdown() {
                    tracing::warn!("shutdown failed: {e}");
                }
                let _ = state.events.send(ServiceEvent::ExitRequested);
            }
            AfterDone::Nothing => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(hash: &str, state: SeedState, finished: bool) -> TorrentRow {
        TorrentRow {
            info_hash: hash.to_owned(),
            kind: Kind::Intake,
            state,
            finished,
            ..Default::default()
        }
    }

    fn snap(rows: Vec<TorrentRow>) -> Snapshot {
        Snapshot {
            torrents: rows,
            ..Snapshot::empty("")
        }
    }

    #[test]
    fn fires_once_when_the_downloads_finish() {
        let mut w = HashSet::new();
        assert!(!downloads_done(
            &mut w,
            &snap(vec![row("a", SeedState::Downloading, false)])
        ));
        assert!(downloads_done(
            &mut w,
            &snap(vec![row("a", SeedState::Seeding, true)])
        ));
        assert!(!downloads_done(
            &mut w,
            &snap(vec![row("a", SeedState::Seeding, true)])
        ));
    }

    #[test]
    fn pause_remove_and_error_do_not_count_as_done() {
        let mut w = HashSet::new();
        downloads_done(&mut w, &snap(vec![row("a", SeedState::Downloading, false)]));
        let mut paused = row("a", SeedState::Paused, false);
        paused.pause_reason = Some(PauseReason::Manual);
        assert!(!downloads_done(&mut w, &snap(vec![paused])));

        downloads_done(&mut w, &snap(vec![row("b", SeedState::Downloading, false)]));
        assert!(!downloads_done(&mut w, &snap(vec![])), "removed");

        downloads_done(&mut w, &snap(vec![row("c", SeedState::Downloading, false)]));
        assert!(!downloads_done(
            &mut w,
            &snap(vec![row("c", SeedState::Error, false)])
        ));
    }

    #[test]
    fn a_queue_promotion_glimpse_is_not_done() {
        let mut w = HashSet::new();
        downloads_done(
            &mut w,
            &snap(vec![
                row("a", SeedState::Downloading, false),
                row("b", SeedState::Queued, false),
            ]),
        );
        // one snapshot catches b between "queued" and "downloading"
        assert!(!downloads_done(
            &mut w,
            &snap(vec![
                row("a", SeedState::Seeding, true),
                row("b", SeedState::Paused, false)
            ])
        ));
        assert!(downloads_done(
            &mut w,
            &snap(vec![
                row("a", SeedState::Seeding, true),
                row("b", SeedState::Seeding, true)
            ])
        ));
    }

    fn settings() -> AppSettings {
        serde_json::from_value(serde_json::json!({
            "theme": "dark", "after_done": "nothing", "download_dir": "D:\\dl", "interface": "",
            "config_path": "", "data_dir": "", "watch_dir": "D:\\w1",
            "watch_dirs": ["D:\\w1", "D:\\w2"], "tray": true
        }))
        .unwrap()
    }

    #[test]
    fn a_page_without_the_new_settings_keeps_them() {
        let cur = settings();
        assert_eq!(cur.rss_refresh_mins, 30);
        assert!(cur.notify_adapter);
        let disabled = merge_settings(&cur, serde_json::json!({"notify_adapter": false})).unwrap();
        assert!(
            !merge_settings(&disabled, serde_json::json!({}))
                .unwrap()
                .notify_adapter
        );
        assert!(!cur.schedule.enabled);
        // an older page sends what it knows: the tray and the second folder stay
        let next = merge_settings(
            &cur,
            serde_json::json!({"theme": "light", "watch_dir": "D:\\w1"}),
        )
        .unwrap();
        assert!(next.tray);
        assert_eq!(next.watch_dirs, ["D:\\w1", "D:\\w2"]);
        assert_eq!(next.theme, "light");
        // ... and its one folder is the first of the list
        let next = merge_settings(&cur, serde_json::json!({"watch_dir": "E:\\new"})).unwrap();
        assert_eq!(next.watch_dirs, ["E:\\new", "D:\\w2"]);
        // a newer page sends the list, which wins
        let next = merge_settings(
            &cur,
            serde_json::json!({"watch_dir": "D:\\w1", "watch_dirs": [], "schedule": {"enabled": true, "from": "22:00", "to": "06:00", "days": [5], "up_kib": 100, "down_kib": null}}),
        )
        .unwrap();
        assert!(next.watch_dirs.is_empty());
        assert_eq!(next.schedule.from, "22:00");
        assert!(merge_settings(&cur, serde_json::json!([1])).is_err());
    }

    #[test]
    fn watch_folders_are_tidied() {
        assert_eq!(
            clean_dirs(&[
                " D:\\a ".into(),
                String::new(),
                "d:\\A".into(),
                "E:\\b".into()
            ]),
            ["D:\\a", "E:\\b"]
        );
    }

    #[test]
    fn rechecking_a_finished_download_is_not_a_download() {
        let mut w = HashSet::new();
        assert!(!downloads_done(
            &mut w,
            &snap(vec![row("a", SeedState::Checking { fraction: 0.5 }, true)])
        ));
        assert!(!downloads_done(
            &mut w,
            &snap(vec![row("a", SeedState::Seeding, true)])
        ));
    }

    #[test]
    fn update_window_json_preserves_unknown_keys_and_refuses_corrupt_json() {
        let dir = std::env::temp_dir().join(format!("sb-wjson-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("window.json");
        std::fs::write(&file, r#"{"lang":"ru","custom":42}"#).unwrap();
        update_window_json(&file, |m| {
            m.insert("theme".into(), serde_json::json!("dark"));
        })
        .unwrap();
        let out: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(out["theme"], "dark");
        assert_eq!(out["lang"], "ru");
        assert_eq!(out["custom"], 42);

        std::fs::write(&file, "{broken").unwrap();
        assert!(
            update_window_json(&file, |m| {
                m.insert("theme".into(), serde_json::json!("light"));
            })
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
