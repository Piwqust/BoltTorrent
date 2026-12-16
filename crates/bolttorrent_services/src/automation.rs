//! RSS and speed schedule jobs, completion hooks, pause and resume all, and Windows integration.

use std::{sync::Arc, time::Duration};

use bolttorrent_core::{EventKind, PauseReason};

use crate::{
    ServiceEvent, Services,
    files::now_unix,
    notify::{self, DoneWatch},
    state::AppState,
    winint::{self, Assoc, Root},
};

pub fn start(state: &Arc<AppState>) {
    let rt = state.rt.clone();
    rt.spawn(crate::rss::run(state.clone()));
    rt.spawn(crate::schedule::run(state.clone()));

    // `rss-changed` to the window, a burst of changes as one event
    let (events, mut rx) = (state.events.clone(), state.rss.changed.subscribe());
    rt.spawn(async move {
        while rx.changed().await.is_ok() {
            tokio::time::sleep(Duration::from_millis(250)).await;
            rx.borrow_and_update();
            let _ = events.send(ServiceEvent::RssChanged);
        }
    });
    let starts_with_notifications = {
        let settings = state.settings.lock();
        let a = state.alerts.get();
        settings.notify_done
            || settings.notify_adapter
            || settings.disk_guard
            || (a.show && (a.added || a.io_errors || a.tracker_errors))
    };
    if starts_with_notifications {
        notify::register_sender(state, true);
    }
    let st = state.clone();
    let mut adapter_rev = st.engine.snapshot().events_rev;
    rt.spawn(async move {
        let mut done = DoneWatch::new(now_unix());
        let mut alerts = crate::alerts::EventWatch::new(now_unix());
        let mut rx = st.engine.subscribe();
        loop {
            let rev = rx.borrow_and_update().events_rev;
            for e in done.take(rev, || st.engine.events()) {
                tracing::info!(
                    "Download complete: {}",
                    e.name.as_deref().unwrap_or_default()
                );
                notify::on_done(&st, &e);
            }
            for e in alerts.take(rev, || st.engine.events()) {
                crate::alerts::on_event(&st, &e);
            }
            if rev > adapter_rev {
                let (latest, events) = st.engine.events_since(adapter_rev);
                adapter_rev = latest;
                for e in events.iter().rev() {
                    if e.kind == EventKind::AdapterLost {
                        notify::on_adapter_lost(&st);
                    }
                }
            }
            if rx.changed().await.is_err() {
                break;
            }
        }
    });
}

/// Pauses every torrent, or resumes every one paused by hand. Returns how many changed.
pub async fn pause_everything(state: &Arc<AppState>, pause: bool) -> usize {
    let snap = state.engine.snapshot();
    let targets: Vec<String> = snap
        .torrents
        .iter()
        .filter(|t| (t.pause_reason == Some(PauseReason::Manual)) != pause)
        .map(|t| t.info_hash.clone())
        .collect();
    let mut changed = 0;
    for hash in &targets {
        match state.engine.set_paused(hash, pause).await {
            Ok(()) => changed += 1,
            Err(e) => tracing::warn!(
                "Could not {} {hash}: {e:#}",
                if pause { "pause" } else { "resume" }
            ),
        }
    }
    tracing::info!(
        "{} {changed} of {} torrents",
        if pause { "Paused" } else { "Resumed" },
        targets.len()
    );
    changed
}

/// Keeps the settings, then changes what lives in Windows only where the user changed it:
/// "start with Windows" and the notification sender's name in the registry.
pub fn apply_settings(
    state: &AppState,
    edit: impl FnOnce(&crate::AppSettings) -> anyhow::Result<crate::AppSettings>,
) -> anyhow::Result<()> {
    let (cur, next) = state.update_settings(edit)?;
    let mut problem = None;
    if !state.background && !cfg!(test) {
        let root = Root::user();
        if next.start_with_windows != cur.start_with_windows {
            let exe = std::env::current_exe()?;
            if let Err(e) = winint::set_autostart(&root, next.start_with_windows, &exe) {
                problem = Some(format!("Could not change \"Start with Windows\": {e}"));
            }
            state.settings.lock().start_with_windows = winint::autostart(&root);
        }
        if next.notify_done != cur.notify_done
            || next.notify_adapter != cur.notify_adapter
            || next.disk_guard != cur.disk_guard
        {
            notify::register_sender(
                state,
                next.notify_done || next.notify_adapter || next.disk_guard,
            );
        }
    }
    #[cfg(windows)]
    if next.keep_awake != cur.keep_awake
        || next.behaviour.keep_awake_seeding != cur.behaviour.keep_awake_seeding
        || next.disk_guard != cur.disk_guard
        || next.disk_guard_min_gb != cur.disk_guard_min_gb
    {
        state.power_wake.notify_one();
    }
    let _ = state.events.send(ServiceEvent::AppSettingsChanged);
    state.schedule.wake.notify_one();
    if next.rss_refresh_mins != cur.rss_refresh_mins {
        state.rss.wake.notify_one();
    }
    match problem {
        Some(p) => anyhow::bail!(p),
        None => Ok(()),
    }
}

impl Services {
    pub async fn pause_all(&self) {
        pause_everything(&self.state, true).await;
    }

    pub async fn resume_all(&self) {
        pause_everything(&self.state, false).await;
    }

    pub fn associations(&self) -> anyhow::Result<Assoc> {
        Ok(winint::associations(&Root::user(), &exe()?))
    }

    pub fn set_associations(&self, torrent: bool, magnet: bool) -> anyhow::Result<Assoc> {
        if self.state.background || cfg!(test) {
            anyhow::bail!("Not changed in a background check");
        }
        let (root, exe) = (Root::user(), exe()?);
        winint::set_associations(&root, &exe, Assoc { torrent, magnet })
            .map_err(|e| anyhow::anyhow!("Could not change the file associations: {e}"))?;
        winint::refresh_shell();
        tracing::info!("File associations: .torrent {torrent}, magnet {magnet}");
        Ok(winint::associations(&root, &exe))
    }
}

fn exe() -> anyhow::Result<std::path::PathBuf> {
    std::env::current_exe().map_err(|e| anyhow::anyhow!("Could not find BoltTorrent's own file: {e}"))
}
