//! The demo engine as the window calls it: [`Backend`], and in `backend/` the calls of each domain, most of
//! them a line that changes the state and answers. Those of `UpdatesApi` are in `demo/update.rs`.

use super::*;
use crate::api::{
    CatalogEntry, CompleteReport, ExtensionsApi, SearchScope, AchievementsApi, AlertsApi, BackupApi, DisksApi,
    FilesApi, JournalApi, NetworkApi, RssApi, SearchApi, SettingsApi, StatsApi, SwarmApi,
    TorrentsApi, UpdatesApi, VpnApi,
};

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
mod vpn;

impl Backend for DemoBackend {
    fn is_demo(&self) -> bool {
        true
    }

    fn events(&self) -> async_channel::Receiver<BackendEvent> {
        self.rx.clone()
    }

    fn snapshot(&self) -> Call<Snapshot> {
        self.calls.now(|s| Ok(s.snap()))
    }

    #[cfg(test)]
    fn moves_running(&self) -> bool {
        MOVES_RUNNING.get()
    }

    fn cancel_after_done(&self) -> Call<()> {
        ready(Ok(()))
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
