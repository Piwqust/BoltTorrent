//! The GPUI window's adapter to the shared BoltTorrent services.
//!
//! Here: `LiveBackend`, the services' events on their way to the window, and what runs a call
//! (`LiveCalls`). The calls are in `live/`, a file for a domain; `live/convert.rs` has the types of
//! the engine and the services as the window has them.

mod convert;
/// For a row the window makes itself (`model/under_way.rs`).
pub(crate) use convert::main_file;
#[cfg(test)]
mod tests;

mod achievements;
mod alerts;
mod backup;
mod disks;
mod extensions;
mod files;
mod journal;
mod network;
mod rss;
mod search;
mod settings;
mod stats;
mod swarm;
mod torrents;
mod updates;
mod vpn;

use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::Arc,
};

use bolttorrent_core as core;
use bolttorrent_services::{self as service, ServiceEvent, Services};
use tokio::{runtime::Handle, sync::broadcast::error::RecvError};

use super::*;
use crate::tray::WindowAction;

use convert::{KeptRecords, core_categories, indices, log_line, snapshot};

/// The services and the threads their calls run on: every domain's calls are made here.
struct LiveCalls {
    services: Services,
    rt: Handle,
}

pub struct LiveBackend {
    calls: Arc<LiveCalls>,
    events: async_channel::Receiver<BackendEvent>,
    remote: Arc<remote::LiveRemote>,
}

impl LiveBackend {
    pub fn new(
        services: Services,
        rt: Handle,
        window: async_channel::Sender<WindowAction>,
    ) -> Arc<Self> {
        let (tx, events) = async_channel::unbounded();
        let source = services.subscribe();
        let live = services.clone();
        let mut kept = KeptRecords::default();
        rt.spawn(relay(source, tx, window, move |s| snapshot(&live, s, &mut kept)));
        Arc::new(Self {
            remote: remote::LiveRemote::new(services.clone(), rt.clone()),
            calls: Arc::new(LiveCalls { services, rt }),
            events,
        })
    }
}

impl LiveCalls {
    fn call<T, F>(&self, f: impl FnOnce(Services) -> F + Send + 'static) -> Call<T>
    where
        T: Send + 'static,
        F: Future<Output = anyhow::Result<T>> + Send + 'static,
    {
        // The window is a picture by now, but its keys still work: nothing they ask for goes to an engine that closes.
        if crate::handover::standing() {
            return ready(Err(anyhow::anyhow!("BoltTorrent is restarting")));
        }
        let services = self.services.clone();
        let task = core::task::run_on(&self.rt, Box::pin(async move { f(services).await }));
        Box::pin(async move { task.await? })
    }
}

/// Passes the services' events on to the window, for as long as either of them lives.
async fn relay(
    mut source: tokio::sync::broadcast::Receiver<ServiceEvent>,
    tx: async_channel::Sender<BackendEvent>,
    window: async_channel::Sender<WindowAction>,
    mut snapshot_of: impl FnMut(&core::Snapshot) -> Snapshot,
) {
    loop {
        let event = tokio::select! {
            _ = tx.closed() => break,
            event = source.recv() => event,
        };
        let update = match event {
            Ok(ServiceEvent::Snapshot(s)) => {
                BackendEvent::Snapshot(Arc::new(snapshot_of(&s)))
            }
            Ok(ServiceEvent::Log(lines)) => {
                BackendEvent::Log(lines.into_iter().map(log_line).collect())
            }
            Ok(ServiceEvent::RssChanged) => BackendEvent::RssChanged,
            Ok(ServiceEvent::AfterDone { action, seconds }) => BackendEvent::AfterDone {
                action: action.into(),
                seconds,
            },
            Ok(ServiceEvent::AfterDoneCancelled) => BackendEvent::AfterDoneCancelled,
            Ok(ServiceEvent::AfterDoneOver) => BackendEvent::AfterDoneOver,
            Ok(ServiceEvent::OpenItems(items)) => BackendEvent::Opened(items),
            Ok(ServiceEvent::DiskGuardPaused { volume }) => {
                BackendEvent::DiskGuardPaused(volume)
            }
            Ok(ServiceEvent::ShowRequested) => {
                let _ = window.try_send(WindowAction::Show);
                continue;
            }
            Ok(ServiceEvent::AppSettingsChanged) => {
                let _ = window.try_send(WindowAction::SettingsChanged);
                continue;
            }
            Ok(ServiceEvent::SettingsImported) => {
                let _ = window.try_send(WindowAction::SettingsImported);
                continue;
            }
            Ok(ServiceEvent::ExitRequested) => {
                let _ = window.try_send(WindowAction::Exit);
                continue;
            }
            Ok(ServiceEvent::Achievements(list)) => BackendEvent::Achievements(list),
            Ok(ServiceEvent::Update(v)) => BackendEvent::Update(v),
            Err(RecvError::Lagged(n)) => {
                tracing::warn!("The window missed {n} service events");
                continue;
            }
            Err(RecvError::Closed) => break,
        };
        if tx.try_send(update).is_err() {
            break;
        }
    }
}

impl Backend for LiveBackend {
    fn is_demo(&self) -> bool {
        false
    }

    fn set_watched(&self, watched: bool) {
        self.calls.services.set_watched(watched);
    }

    fn events(&self) -> async_channel::Receiver<BackendEvent> {
        self.events.clone()
    }

    fn snapshot(&self) -> Call<Snapshot> {
        self.calls.call(async move |s| Ok(snapshot(&s, &s.snapshot(), &mut KeptRecords::default())))
    }

    fn busy(&self) -> bool {
        self.calls.services.busy()
    }

    fn moves_running(&self) -> bool {
        self.calls.services.moves_running()
    }

    fn hold_new_moves(&self) {
        self.calls.services.hold_new_moves();
    }

    fn cancel_after_done(&self) -> Call<()> {
        self.calls.call(async move |s| {
            s.cancel_after_done();
            Ok(())
        })
    }

    fn torrents(&self) -> Arc<dyn TorrentsApi> {
        self.calls.clone()
    }

    fn files(&self) -> Arc<dyn FilesApi> {
        self.calls.clone()
    }

    fn swarm(&self) -> Arc<dyn SwarmApi> {
        self.calls.clone()
    }

    fn stats(&self) -> Arc<dyn StatsApi> {
        self.calls.clone()
    }

    fn journal(&self) -> Arc<dyn JournalApi> {
        self.calls.clone()
    }

    fn settings(&self) -> Arc<dyn SettingsApi> {
        self.calls.clone()
    }

    fn network(&self) -> Arc<dyn NetworkApi> {
        self.calls.clone()
    }

    fn vpn(&self) -> Arc<dyn VpnApi> {
        self.calls.clone()
    }

    fn disks(&self) -> Arc<dyn DisksApi> {
        self.calls.clone()
    }

    fn backup(&self) -> Arc<dyn BackupApi> {
        self.calls.clone()
    }

    fn rss(&self) -> Arc<dyn RssApi> {
        self.calls.clone()
    }

    fn search(&self) -> Arc<dyn SearchApi> {
        self.calls.clone()
    }

    fn extensions(&self) -> Arc<dyn ExtensionsApi> {
        self.calls.clone()
    }

    fn alerts(&self) -> Arc<dyn AlertsApi> {
        self.calls.clone()
    }

    fn achievements(&self) -> Arc<dyn AchievementsApi> {
        self.calls.clone()
    }

    fn updates(&self) -> Arc<dyn UpdatesApi> {
        self.calls.clone()
    }

    fn remote(&self) -> Arc<dyn RemoteApi> {
        self.remote.clone()
    }
}
