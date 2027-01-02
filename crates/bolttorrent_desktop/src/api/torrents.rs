//! The list of torrents and what is done with its rows: adding, pausing, checking, removing, limits of
//! their own, names and labels, links, and the making of a new .torrent.

use super::{
    AddRequest, Batch, Call, CompleteReport, Created, CreateRequest, Fits, InUse, Kind, NewLink, Preview,
    SeedLimits, ShareTry, Source, TorrentInfo, TorrentMeta, TorrentTry, UpdatePlan,
};

pub trait TorrentsApi: Send + Sync + 'static {
    /// A link for Air is resolved through the adapter, one for Intake on the regular network.
    fn preview(&self, source: Source, air_folder: Option<String>, kind: Kind) -> Call<Preview>;
    /// Ends the look at a page for its video (`Source::Video`) that is on its way.
    fn stop_looking_for_video(&self, _url: &str) {}
    /// Returns the info hash of the added torrent.
    fn add(&self, req: AddRequest) -> Call<String>;
    /// Issue #226: what another link would give for a direct download. Changes nothing.
    fn look_at_new_link(&self, id: &str, link: bolttorrent_core::SignedLink) -> Call<NewLink>;
    /// The direct download goes on from that link; `start_over`: with nothing of what it has.
    fn use_new_link(&self, id: &str, link: bolttorrent_core::SignedLink, seen: Fits, start_over: bool) -> Call<()>;
    /// Issue #196: what a new .torrent would change for a download. Changes nothing.
    fn update_plan(&self, hash: &str, source: Source) -> Call<UpdatePlan>;
    /// The torrent of `source` takes the place of the download, which keeps its files and all that was set for it.
    fn update_torrent(&self, hash: &str, source: Source) -> Call<UpdatePlan>;
    /// Which download in the list this one is probably a new version of. `folder`: where its files would lie.
    fn likely_update_of(&self, offered: &Preview, folder: String) -> Call<Option<String>>;
    /// Pauses or resumes one torrent, or several at once. Those past their share limits are not
    /// resumed but told (`Batch::past_limit`, `Engine::resume`): the window asks about them.
    fn set_paused(&self, hashes: Vec<String>, paused: bool) -> Call<Batch>;
    /// The answer to that question: they seed on without any share limit.
    fn seed_past_limits(&self, hashes: Vec<String>) -> Call<Batch>;
    /// "Pause all" and "Resume all" of one network, or of both.
    fn pause_all(&self, kind: Option<Kind>, paused: bool) -> Call<Batch>;
    /// Pauses or resumes the session of `kind` (None: both): resuming starts exactly the
    /// torrents the pause stopped. Returns how many changed.
    fn pause_session(&self, kind: Option<Kind>, paused: bool) -> Call<usize>;
    /// Whether the session of `kind` (None: either) is paused: the engine's own state, which
    /// holds also when no torrent waits for the pause.
    fn session_paused(&self, kind: Option<Kind>) -> bool;
    fn recheck(&self, hash: &str) -> Call<()>;
    fn recheck_many(&self, hashes: Vec<String>) -> Call<Batch>;
    /// "Check first": downloads waiting for their check get the next free ones.
    fn check_first(&self, hashes: Vec<String>) -> Call<()>;
    /// Issue #29: what "Mark as complete" would claim for these downloads, from the names and
    /// sizes of their files only.
    fn completion_report(&self, hashes: Vec<String>) -> Call<Vec<CompleteReport>>;
    /// Issue #29: takes them as complete without a check, once the user has confirmed it.
    fn mark_complete(&self, hashes: Vec<String>) -> Call<Batch>;
    fn remove_many(&self, hashes: Vec<String>, delete_files: bool) -> Call<Batch>;
    /// Which of these downloads would be refused, removed with their files: another torrent has
    /// some of them.
    fn files_in_use(&self, hashes: Vec<String>) -> Call<Vec<InUse>>;
    /// Brings back what `remove_many` took off the list without its files a moment ago, whole and
    /// in its place (`bolttorrent_core::KEPT_FOR`).
    fn bring_back(&self, hashes: Vec<String>) -> Call<Batch>;
    fn move_in_queue(&self, hash: &str, pos: u32) -> Call<()>;
    fn set_ratio(&self, hash: &str, ratio: Option<f32>) -> Call<()>;
    /// KiB/s and peers; None = no cap of its own.
    fn set_torrent_limits(
        &self,
        hash: &str,
        up_kib: Option<u32>,
        down_kib: Option<u32>,
        peer_limit: Option<u32>,
    ) -> Call<()>;
    /// A torrent's share limits: each global, none or its own, and its action (None = global).
    fn set_share_limits(&self, hash: &str, limits: SeedLimits) -> Call<()>;
    /// The downloads these global limits would remove at once, though nothing removes them now
    /// (true: with their files).
    fn would_remove(&self, limits: ShareTry) -> Call<Vec<(String, bool)>>;
    /// The same for limits given to the torrents themselves.
    fn would_remove_these(&self, limits: Vec<TorrentTry>) -> Call<Vec<(String, bool)>>;
    /// Keeps these downloads whatever the global action becomes.
    fn keep_at_limit(&self, hashes: Vec<String>) -> Call<()>;
    fn set_forced(&self, hash: &str, forced: bool) -> Call<()>;
    fn set_super_seeding(&self, hash: &str, on: bool) -> Call<()>;
    /// Pieces in the torrent's order (qBittorrent's "Download in sequential order").
    fn set_sequential(&self, hash: &str, on: bool) -> Call<()>;
    /// The first and last pieces of each file before the others.
    fn set_first_last_pieces(&self, hash: &str, on: bool) -> Call<()>;
    /// Automatic torrent management of one download (Intake).
    fn set_auto_tmm(&self, hash: &str, on: bool) -> Call<()>;
    fn set_torrent_meta(
        &self,
        hash: &str,
        name: Option<String>,
        category: Option<String>,
        tags: Vec<String>,
    ) -> Call<()>;
    fn set_torrents_meta(&self, edits: Vec<TorrentMeta>) -> Call<Batch>;
    fn torrent_info(&self, hash: &str) -> Call<TorrentInfo>;
    fn magnet_link(&self, hash: &str) -> Call<String>;
    /// The same for another person: without a tracker, whose address may hold the owner's key.
    fn friend_link(&self, hash: &str) -> Call<String>;
    /// Copies the torrent's .torrent file to `to` (the window asked where with
    /// `cx.prompt_for_new_path`).
    fn save_torrent(&self, hash: &str, to: String) -> Call<()>;
    /// The same for a torrent seen only in a preview (magnet or link).
    fn save_cached_torrent(&self, info_hash: &str, to: String) -> Call<()>;
    fn create_torrent(&self, req: CreateRequest) -> Call<Created>;
    /// (done, total) bytes while a .torrent is being created.
    fn create_progress(&self) -> Call<Option<(u64, u64)>>;
    /// Stops the torrent being created (it then fails with "cancelled").
    fn cancel_create(&self) -> Call<()>;
}
