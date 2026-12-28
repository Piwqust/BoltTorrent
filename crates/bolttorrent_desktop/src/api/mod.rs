//! Everything the window asks of the engine: ui/src/app/api/api.ts as traits, one for a domain, each in
//! a file of its own (`torrents`, `files`, `rss`, …). `Backend` hands them out and has what belongs to
//! none of them. Two implementations: `DemoBackend` (made-up data, `--demo`) and `LiveBackend` over
//! bolttorrent_services, each with a file for a domain too (`demo/backend/`, `live/`).
//!
//! Every engine call returns a `'static` future: the live backend runs it on its tokio runtime,
//! the window awaits it from a GPUI task (`AppModel::act`). Window controls and file pickers are
//! not here: the window uses GPUI for those (`cx.prompt_for_paths`, `cx.prompt_for_new_path`), and
//! the calls that needed a picker in api.ts (`saveTorrent`, `saveCachedTorrent`) take the chosen
//! path instead.

pub mod demo;
pub mod dir_look;
pub mod live;
pub mod remote;
pub mod types;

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

use std::sync::Arc;

use futures::future::BoxFuture;

pub use bolttorrent_core::{Batch, CompleteFile, CompleteReport, TorrentMeta};
pub use bolttorrent_services::{
    CatalogEntry, ExtensionManifest, ExtensionRow, RuleNames, SearchScope, sys::Shown,
};
pub use dir_look::DirLook;
pub use achievements::AchievementsApi;
pub use alerts::AlertsApi;
pub use backup::BackupApi;
pub use disks::DisksApi;
pub use extensions::ExtensionsApi;
use disks::already_there;
pub use files::FilesApi;
pub use journal::{Journal, JournalApi};
pub use network::NetworkApi;
pub use rss::RssApi;
pub use search::SearchApi;
pub use settings::SettingsApi;
pub use stats::StatsApi;
pub use swarm::SwarmApi;
pub use torrents::TorrentsApi;
pub use updates::UpdatesApi;
pub use vpn::VpnApi;
pub use remote::{RemoteApi, RemoteCall};
pub use types::*;

/// What every engine call returns.
pub type Call<T> = BoxFuture<'static, anyhow::Result<T>>;

/// Everything the engine tells the window without being asked, in one stream
/// (`Backend::events`). api.ts had a callback per kind of news.
#[derive(Clone, Debug)]
pub enum BackendEvent {
    /// About once a second: a fresh snapshot (`onSnapshot`).
    Snapshot(Arc<Snapshot>),
    /// New log lines (`onLog`).
    Log(Vec<LogLine>),
    /// Feeds or their items changed (`onRssChanged`).
    RssChanged,
    /// Paths and magnet links passed on the command line of a second launch (`onOpen`).
    Opened(Vec<String>),
    DiskGuardPaused(String),
    /// All downloads are done and the computer will sleep or shut down, or BoltTorrent quit, in
    /// `seconds` (`onAfterDone`).
    AfterDone {
        action: AfterDone,
        seconds: u64,
    },
    /// Downloads, network status or the selected power action changed during the countdown.
    AfterDoneCancelled,
    /// The power action was used, or its countdown was cancelled by hand: the choice is
    /// "nothing" again.
    AfterDoneOver,
    /// Every achievement, after an unlock or a change of progress.
    Achievements(Vec<AwardState>),
    /// What is known of a new version of BoltTorrent changed.
    Update(Box<UpdateView>),
}

/// The engine as the window knows it. A call is asked of its domain: `backend.rss().feeds()`. Whoever
/// needs one domain takes that one, not all of this. The domains are kept ready: handing one out is a
/// clone of an `Arc`.
pub trait Backend: Send + Sync + 'static {
    /// `demo` of api.ts: the window runs on made-up data.
    fn is_demo(&self) -> bool;

    /// Whether anybody can see the window or a part of it: nobody, and a snapshot a second is
    /// enough. Told with every snapshot.
    fn set_watched(&self, _watched: bool) {}

    /// The news stream. There is one subscriber, the `AppModel`: receivers of one channel share
    /// its messages rather than each getting a copy.
    fn events(&self) -> async_channel::Receiver<BackendEvent>;
    fn snapshot(&self) -> Call<Snapshot>;
    /// A restart would cut something off: a file sent to a player, a move of files.
    fn busy(&self) -> bool {
        false
    }
    /// Whether files are being moved or deleted now: quitting waits for that.
    fn moves_running(&self) -> bool {
        false
    }
    /// Quitting: no finished download starts its move any more.
    fn hold_new_moves(&self) {}
    /// Stops the countdown of `BackendEvent::AfterDone`.
    fn cancel_after_done(&self) -> Call<()>;

    /// The list of torrents and what is done with its rows.
    fn torrents(&self) -> Arc<dyn TorrentsApi>;
    /// A torrent's files and its folder.
    fn files(&self) -> Arc<dyn FilesApi>;
    /// Peers, trackers, DHT and web seeds.
    fn swarm(&self) -> Arc<dyn SwarmApi>;
    /// What was given and taken, by time.
    fn stats(&self) -> Arc<dyn StatsApi>;
    /// What happened: the journals and the log.
    fn journal(&self) -> Arc<dyn JournalApi>;
    /// The settings and the categories.
    fn settings(&self) -> Arc<dyn SettingsApi>;
    /// Speed limits, ports, adapters, I2P, the Web UI.
    fn network(&self) -> Arc<dyn NetworkApi>;
    fn vpn(&self) -> Arc<dyn VpnApi>;
    /// This computer's folders and drives.
    fn disks(&self) -> Arc<dyn DisksApi>;
    /// The settings as a file, and the import from qBittorrent.
    fn backup(&self) -> Arc<dyn BackupApi>;
    fn rss(&self) -> Arc<dyn RssApi>;
    /// The search plugins, the indexers and the searches.
    fn search(&self) -> Arc<dyn SearchApi>;
    /// Extensions: programs in the data folder that react to the torrents' events.
    fn extensions(&self) -> Arc<dyn ExtensionsApi>;
    /// Notifications, sounds and e-mail.
    fn alerts(&self) -> Arc<dyn AlertsApi>;
    fn achievements(&self) -> Arc<dyn AchievementsApi>;
    /// New versions of BoltTorrent itself.
    fn updates(&self) -> Arc<dyn UpdatesApi>;
    /// A qBittorrent on another computer (issue #16, `views::remote`): a list of its own, which
    /// never mixes with this computer's.
    fn remote(&self) -> Arc<dyn RemoteApi>;
}

/// A ready answer, for implementations that know it at once.
pub fn ready<T: Send + 'static>(v: anyhow::Result<T>) -> Call<T> {
    Box::pin(futures::future::ready(v))
}
