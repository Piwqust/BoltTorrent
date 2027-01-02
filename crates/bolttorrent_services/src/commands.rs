//! Domain operations used by desktop windows.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, anyhow};
use bolttorrent_core::{
    AdapterRow, AddRequest, Batch, Category, ChartSpan, CreateRequest, Created, DailyArchive,
    DayTotals, DeletedFiles, EncryptionMode, EngineOptions, Event, FileDeletion, FilePriority,
    FileRow, History, Kind, PeerDetail, Preview, SessionStats, Snapshot, Source, SpeedMode,
    Received, TorrentInfo, TorrentMeta, TrackerListRow, UploadDays, WindowShare,
};

use crate::{AppSettings, LogLine, Services, VpnScope, VpnView, automation, sys};

/// A .torrent export selected before the window asks where to write it.
pub struct TorrentExport(Export);

enum Export {
    File(PathBuf),
    Cached(Vec<u8>),
}

impl TorrentExport {
    pub fn write_to(self, path: &Path) -> Result<()> {
        match self.0 {
            Export::File(from) => std::fs::copy(from, path).map(|_| ()),
            Export::Cached(bytes) => std::fs::write(path, bytes),
        }
        .map_err(|e| anyhow!("Could not write {}: {e}", path.display()))
    }
}

impl Services {
    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.state.engine.snapshot()
    }

    pub fn history(&self, span: ChartSpan) -> History {
        self.state.engine.history(span)
    }

    pub fn upload_days(&self, hash: &str) -> UploadDays {
        self.state.engine.upload_days(hash)
    }

    pub fn last_uploads(&self) -> bolttorrent_core::LastUploads {
        self.state.engine.last_uploads()
    }

    pub fn received(&self, hash: &str) -> Received {
        self.state.engine.received(hash)
    }

    /// What the torrents gave by the calendar month, oldest first.
    pub fn months(&self) -> Vec<bolttorrent_core::MonthGiven> {
        self.state.engine.months()
    }

    /// What each torrent gave in the last `days` days, today among them (30 at most).
    pub fn given(&self, days: u64) -> bolttorrent_core::GivenDays {
        self.state.engine.given(days)
    }

    pub fn minutes(&self, hash: &str) -> Vec<u64> {
        self.state.engine.minutes(hash)
    }

    pub fn window_shares(
        &self,
        span: ChartSpan,
        from_unix: u64,
        to_unix: u64,
    ) -> Vec<WindowShare> {
        self.state.engine.window(span, from_unix, to_unix)
    }

    pub fn events(&self) -> Vec<Event> {
        self.state.engine.events()
    }

    pub fn journal(&self) -> (u64, Vec<(u64, Event)>) {
        self.state.engine.journal()
    }

    pub async fn hide_events(&self, ids: &[u64], hidden: bool) -> Result<u64> {
        self.state.engine.hide_events(ids, hidden).await
    }

    pub fn daily(&self) -> (Vec<(String, DayTotals)>, DailyArchive) {
        self.state.engine.daily()
    }

    pub fn files(&self, hash: &str) -> Result<Vec<FileRow>> {
        self.state.engine.files(hash)
    }

    pub fn haves(&self, hash: &str) -> Result<(Vec<u8>, u32)> {
        self.state.engine.haves(hash)
    }

    pub async fn preview(
        &self,
        source: Source,
        air_folder: Option<PathBuf>,
        kind: Kind,
    ) -> Result<Preview> {
        self.state
            .engine
            .preview_for(kind, source, air_folder)
            .await
    }

    /// `preview` for the window: a link may give a file that is no torrent (issue #46).
    pub async fn preview_any(
        &self,
        source: Source,
        air_folder: Option<PathBuf>,
        kind: Kind,
    ) -> Result<Preview> {
        let engine = &self.state.engine;
        let Source::Video(link) = &source else {
            return engine.preview_any(kind, source, air_folder).await;
        };
        // The questions for the versions take their time, and the dialog may be closed meanwhile.
        let looking = engine.going_to_look(&link.url);
        tokio::select! {
            biased;
            stopped = looking.stopped() => return Err(stopped),
            ready = crate::video::ready(&self.state) => ready?,
        }
        engine.preview_any(kind, source, air_folder).await
    }

    /// yt-dlp and ffmpeg for videos from pages (issue #227), looked for anew.
    pub async fn look_for_video_tools(&self) -> crate::VideoToolsView {
        crate::video::look(&self.state).await
    }

    /// As they were found last.
    pub fn video_tools(&self) -> crate::VideoToolsView {
        self.state.video_tools.lock().clone()
    }

    pub fn stop_looking_for_video(&self, url: &str) {
        self.state.engine.stop_looking_for_video(url);
    }

    /// What another link would give for a direct download (issue #226).
    pub async fn look_at_new_link(&self, id: &str, link: impl Into<bolttorrent_core::SignedLink>) -> Result<bolttorrent_core::NewLink> {
        self.state.engine.look_at_new_link(id, link).await
    }

    pub async fn use_new_link(
        &self,
        id: &str,
        link: impl Into<bolttorrent_core::SignedLink>,
        seen: bolttorrent_core::Fits,
        start_over: bool,
    ) -> Result<()> {
        self.state.engine.use_new_link(id, link, seen, start_over).await
    }

    /// `add` for the window: what the link gives is downloaded, a torrent or a file.
    pub async fn add_any(&self, req: AddRequest) -> Result<String> {
        let engine = &self.state.engine;
        if req.kind == Kind::Intake
            && let Source::File(path) = &req.source
            && path.is_absolute()
            && engine.snapshot().settings.adding.delete_manual_torrent
            && let Some(file) = crate::watch::ManualFile::prepare(path, engine.data_dir())
            // One that came with a torrent of the list is a file of that one.
            && engine.brought_by(path).is_ok_and(|by| by.is_none())
        {
            let (hash, added) = engine.add_request_with_status(req).await?;
            if added {
                file.delete();
            }
            return Ok(hash);
        }
        self.told_rss(&req.source.clone(), engine.add_any(req)).await
    }

    pub async fn add(&self, req: AddRequest) -> Result<String> {
        self.told_rss(&req.source.clone(), self.state.engine.add_request(req)).await
    }

    async fn told_rss(
        &self,
        source: &Source,
        add: impl Future<Output = Result<String>>,
    ) -> Result<String> {
        let link = match source {
            Source::Magnet(l) | Source::Url(l) => Some(l.clone()),
            _ => None,
        };
        let added = add.await;
        // As a rule does it: an article whose torrent was in the list already is done too.
        let done = match &added {
            Ok(_) => true,
            Err(e) => format!("{e:#}").contains("already in the list"),
        };
        if let Some(link) = link.filter(|_| done) {
            let hash = added.as_ref().ok().map(String::as_str);
            self.state.rss.mark_link_downloaded(&link, hash);
        }
        added
    }

    pub async fn set_paused(&self, hash: &str, paused: bool) -> Result<()> {
        self.state.engine.set_paused(hash, paused).await
    }

    /// Pauses or resumes the torrents named (`Engine::set_paused_many`).
    pub async fn set_paused_many(&self, hashes: Vec<String>, paused: bool) -> Result<Batch> {
        self.state.engine.set_paused_many(hashes, paused).await
    }

    /// Resumes the torrents named for the window, telling those past their share limits
    /// (`Engine::resume`).
    pub async fn resume(&self, hashes: Vec<String>) -> Result<Batch> {
        self.state.engine.resume(hashes).await
    }

    /// Seeds them on without any share limit (`Engine::seed_past_limits`).
    pub async fn seed_past_limits(&self, hashes: Vec<String>) -> Result<Batch> {
        self.state.engine.seed_past_limits(hashes).await
    }

    /// "Pause all" and "Resume all" of one network, or of both (`Engine::pause_all`).
    pub async fn pause_all(&self, kind: Option<Kind>, paused: bool) -> Result<Batch> {
        let batch = self.state.engine.pause_all(kind, paused).await?;
        tracing::info!(
            "{} {} torrents",
            if paused { "Paused" } else { "Resumed" },
            batch.done.len()
        );
        Ok(batch)
    }

    /// A notification in the window's own words (nothing in background checks). False: Settings
    /// want none at all.
    pub fn tell(&self, title: &'static str, text: String) -> bool {
        let wanted = self.state.alerts.get().show;
        if wanted {
            crate::notify::show(&self.state, title, text);
        }
        wanted
    }

    pub async fn recheck_many(&self, hashes: Vec<String>) -> Result<Batch> {
        self.state.engine.recheck_many(hashes).await
    }

    pub async fn check_first(&self, hashes: Vec<String>) -> Result<()> {
        self.state.engine.check_first(hashes).await
    }

    /// Issue #29: what "Mark as complete" would claim, from the names and sizes of the files.
    pub async fn completion_report(
        &self,
        hashes: Vec<String>,
    ) -> Result<Vec<bolttorrent_core::CompleteReport>> {
        self.state.engine.completion_report(hashes).await
    }

    /// Issue #29: marks the downloads complete without a check, once the user confirmed it.
    pub async fn mark_complete(&self, hashes: Vec<String>) -> Result<Batch> {
        self.state.engine.mark_complete(hashes, true).await
    }

    /// Issue #42: checks these files of a torrent and no others. Ready when they are read, or the
    /// check was stopped.
    pub async fn check_files(
        &self,
        hash: &str,
        files: Vec<usize>,
    ) -> Result<bolttorrent_core::FilesChecked> {
        self.state.engine.check_files(hash, files).await
    }

    pub fn stop_file_check(&self, hash: &str) {
        self.state.engine.stop_file_check(hash);
    }

    /// Cuts off the bytes after the end of these files, once the user confirmed it.
    pub async fn cut_extra(
        &self,
        hash: &str,
        files: Vec<usize>,
    ) -> Result<bolttorrent_core::CutFiles> {
        self.state.engine.cut_extra(hash, files).await
    }

    pub async fn remove_many(&self, hashes: Vec<String>, delete_files: bool) -> Result<Batch> {
        self.state.engine.remove_many(hashes, delete_files, true).await
    }

    /// Torrents this window removed a moment ago, back in the list as they were.
    pub async fn bring_back(&self, hashes: Vec<String>) -> Result<Batch> {
        self.state.engine.bring_back(hashes).await
    }

    pub async fn set_torrents_meta(&self, edits: Vec<TorrentMeta>) -> Result<Batch> {
        self.state.engine.set_torrents_meta(edits).await
    }

    pub async fn recheck(&self, hash: &str) -> Result<()> {
        self.state.engine.recheck(hash).await
    }

    pub async fn remove(&self, hash: &str, delete_files: bool) -> Result<()> {
        self.state.engine.remove(hash, delete_files).await
    }

    pub async fn set_files(&self, hash: &str, files: Vec<usize>) -> Result<()> {
        self.state.engine.set_only_files(hash, files).await
    }

    pub async fn move_in_queue(&self, hash: &str, pos: usize) -> Result<()> {
        self.state.engine.move_in_queue(hash, pos).await
    }

    pub async fn set_ratio(&self, hash: &str, ratio: Option<f32>) -> Result<()> {
        self.state.engine.set_ratio_limit(hash, ratio).await
    }

    pub async fn set_speed_mode(&self, mode: SpeedMode) -> Result<()> {
        self.state.engine.set_speed_mode(mode).await
    }

    pub async fn set_max_active(&self, n: u32) -> Result<()> {
        self.state.engine.set_max_active(n.clamp(1, 10)).await
    }

    pub async fn set_default_ratio(&self, ratio: Option<f32>) -> Result<()> {
        self.state.engine.set_default_ratio(ratio).await
    }

    pub fn peers(&self, hash: &str) -> Result<Vec<PeerDetail>> {
        let mut rows = self.state.engine.peers(hash)?;
        crate::peerinfo::enrich(&self.state, hash, &mut rows);
        Ok(rows)
    }

    /// How many connected peers have each piece; empty while the torrent is not running.
    pub fn piece_availability(&self, hash: &str) -> Result<Vec<u32>> {
        self.state.engine.piece_availability(hash)
    }

    /// The torrent's HTTP sources (web seeds).
    pub fn web_seeds(&self, hash: &str) -> Result<Vec<bolttorrent_core::web_seeds::HttpSource>> {
        self.state.engine.web_seeds(hash)
    }

    pub async fn set_web_seeds(
        &self,
        hash: &str,
        urls: Vec<bolttorrent_core::web_seeds::HttpSource>,
    ) -> Result<()> {
        self.state.engine.set_web_seeds(hash, urls).await
    }

    pub fn session_stats(&self) -> SessionStats {
        self.state.engine.session_stats()
    }

    /// The limits the schedule replaced, while its hours are on.
    pub fn schedule_now(&self) -> Option<crate::schedule::ScheduleNow> {
        let sched = self.state.settings.lock().schedule.clone();
        self.state.schedule.now(&sched)
    }

    /// The limits outside the schedule's hours. While those are on, they wait for their end;
    /// else they act at once.
    pub async fn set_normal_limits(&self, up_kib: Option<u32>, down_kib: Option<u32>) -> Result<()> {
        let set = |k: Option<u32>| k.filter(|&k| k > 0);
        if self.state.schedule.set_normal((set(up_kib), set(down_kib)))? {
            return Ok(());
        }
        self.set_limits(up_kib, down_kib).await
    }

    pub async fn set_limits(
        &self,
        upload_kib: Option<u32>,
        download_kib: Option<u32>,
    ) -> Result<()> {
        self.state.engine.set_limits(upload_kib, download_kib).await
    }

    pub async fn set_ports(&self, air: Option<i64>, intake: Option<i64>) -> Result<()> {
        self.state.engine.set_ports(air, intake).await
    }

    pub fn adapters(&self) -> Result<Vec<AdapterRow>> {
        self.state.engine.adapters()
    }

    pub async fn set_air_adapter(&self, name: Option<String>) -> Result<()> {
        self.state.engine.set_air_adapter(name).await
    }

    pub async fn allow_air_vpn(&self, vpn: bolttorrent_core::KnownVpn) -> Result<()> {
        self.state.engine.allow_air_vpn(vpn).await
    }

    pub async fn set_intake_adapter(&self, name: Option<String>) -> Result<()> {
        self.state.engine.set_intake_adapter(name).await
    }

    /// The VPNs of this computer and those that are kept here, from what is known already.
    pub fn vpns(&self) -> VpnView {
        self.state.vpns.view(&self.state.engine)
    }

    /// What people call a VPN that the engine knows as `vpn:<id>`.
    pub fn vpn_name(&self, adapter: &str) -> Option<String> {
        self.state.vpns.name_of(adapter)
    }

    /// The VPN the downloads go through when they are bound to `adapter`. None: that is no VPN.
    pub fn vpn_through(&self, adapter: &str) -> Option<String> {
        self.state.vpns.through(adapter)
    }

    /// Looks for the VPN programs of this computer and asks what address others see.
    pub async fn look_for_vpns(&self) {
        self.state.vpns.look(&self.state.engine).await;
    }

    pub fn add_vpn_file(&self, path: &Path) -> Result<String> {
        self.state.vpns.add_file(path)
    }

    /// `typed`: `127.0.0.1:1080`, `name:password@host:1080`, `socks5://…`.
    pub async fn add_vpn_proxy(&self, typed: &str) -> Result<String> {
        self.state.vpns.add_proxy(typed).await
    }

    /// Lets the torrents through a VPN, once it answers.
    pub async fn use_vpn(&self, way: &str, scope: VpnScope) -> Result<()> {
        self.state.vpns.take(&self.state.engine, way, scope).await
    }

    pub async fn leave_vpn(&self) -> Result<()> {
        self.state.vpns.leave(&self.state.engine).await
    }

    /// Takes back the last of `use_vpn`, `leave_vpn` and `remove_vpn`, for a minute after it.
    pub async fn undo_vpn(&self) -> Result<()> {
        self.state.vpns.undo(&self.state.engine).await
    }

    /// A `use_vpn` that waits for an answer waits no longer.
    pub fn give_up_vpn(&self) {
        self.state.vpns.give_up();
    }

    /// The downloads go through a VPN, and peers see this computer's usual address all the same.
    pub fn vpn_lets_past(&self) -> bool {
        self.state.vpns.lets_past()
    }

    pub fn rename_vpn(&self, way: &str, name: &str) -> Result<()> {
        self.state.vpns.rename(way, name)
    }

    pub fn remove_vpn(&self, way: &str) -> Result<()> {
        self.state.vpns.remove(&self.state.engine, way)
    }

    pub async fn set_network(
        &self,
        kind: Kind,
        dht: bool,
        utp: bool,
        lsd: bool,
        upnp: bool,
    ) -> Result<()> {
        self.state
            .engine
            .set_network(kind, dht, utp, lsd, upnp)
            .await
    }

    pub async fn set_pex(&self, on: bool) -> Result<()> {
        self.state.engine.set_pex(on).await
    }

    pub async fn set_encryption(&self, kind: Kind, mode: EncryptionMode) -> Result<()> {
        self.state.engine.set_encryption(kind, mode).await
    }

    pub async fn set_super_seeding(&self, hash: &str, on: bool) -> Result<()> {
        self.state.engine.set_super_seeding(hash, on).await
    }

    pub async fn create_torrent(&self, req: CreateRequest) -> Result<Created> {
        let created = self.state.engine.create_torrent(req).await?;
        crate::achievements::note_created(&self.state);
        Ok(created)
    }

    /// What is done with the disk now, and what waits (issue #181).
    pub fn disk_jobs(&self) -> Vec<bolttorrent_core::DiskJob> {
        self.state.engine.disk_jobs()
    }

    pub fn disk_job_counts(&self) -> bolttorrent_core::JobCounts {
        self.state.engine.disk_job_counts()
    }

    pub fn create_progress(&self) -> Option<(u64, u64)> {
        self.state.engine.create_progress()
    }

    /// Stops the torrent being created.
    pub fn cancel_create(&self) {
        self.state.engine.cancel_create()
    }

    pub async fn set_torrent_limits(
        &self,
        hash: &str,
        up_kib: Option<u32>,
        down_kib: Option<u32>,
        peer_limit: Option<u32>,
    ) -> Result<()> {
        self.state
            .engine
            .set_torrent_limits(hash, up_kib, down_kib, peer_limit)
            .await
    }

    pub async fn set_file_priority(
        &self,
        hash: &str,
        indices: Vec<usize>,
        priority: FilePriority,
    ) -> Result<()> {
        self.state
            .engine
            .set_file_priority(hash, indices, priority)
            .await
    }

    /// "Delete from disk" of files of a download as it would be done now (issue #34): nothing
    /// is changed.
    pub async fn file_deletion(&self, hash: &str, indices: Vec<usize>) -> Result<FileDeletion> {
        self.state.engine.file_deletion(hash, indices).await
    }

    /// Deletes the files the user was asked about (`file_deletion`) from the disk and downloads them no more; the rest
    /// is seeded.
    pub async fn delete_files(&self, hash: &str, asked: FileDeletion) -> Result<DeletedFiles> {
        self.state.engine.delete_files_told(hash, asked).await
    }

    /// What lies in the folder of a torrent and is not part of it (discussion #222).
    pub async fn extra_files(&self, hash: &str) -> Result<bolttorrent_core::ExtraFiles> {
        self.state.engine.extra_files(hash).await
    }

    pub fn stop_looking(&self, hash: &str) {
        self.state.engine.stop_looking(hash);
    }

    /// `recheck` that answers when the check is over, with what lies beside the files.
    pub async fn check_and_look(&self, hash: &str) -> Result<Option<bolttorrent_core::ExtraFiles>> {
        self.state.engine.check_and_look(hash).await
    }

    /// Moves or deletes what the user ticked of `extra_files`. `mode`: where deleted ones go, as the user was told.
    pub async fn clear_extras(
        &self,
        hash: &str,
        asked: Vec<bolttorrent_core::ExtraLine>,
        way: bolttorrent_core::ExtrasWay,
        mode: bolttorrent_core::adding::RemoveMode,
    ) -> Result<bolttorrent_core::ExtrasDone> {
        self.state.engine.clear_extras(hash, asked, way, mode, true).await
    }

    pub fn trackers(&self, hash: &str) -> Result<Vec<TrackerListRow>> {
        self.state.engine.trackers(hash)
    }

    pub async fn add_trackers(&self, hash: &str, urls: Vec<String>) -> Result<()> {
        self.state.engine.add_trackers(hash, urls).await
    }

    pub async fn remove_tracker(
        &self,
        hash: &str,
        id: u64,
    ) -> Result<bolttorrent_core::RemovedTracker> {
        self.state.engine.remove_tracker(hash, id).await
    }

    pub async fn restore_tracker(
        &self,
        hash: &str,
        tracker: bolttorrent_core::RemovedTracker,
    ) -> Result<()> {
        self.state.engine.restore_tracker(hash, tracker).await
    }

    /// Issue #28: `from` at the start of the tracker addresses of `hashes` becomes `to`.
    pub async fn replace_tracker_prefix(
        &self,
        hashes: Option<Vec<String>>,
        from: &str,
        to: &str,
    ) -> Result<bolttorrent_core::TrackerReplace> {
        self.state.engine.replace_tracker_prefix(hashes, from, to).await
    }

    pub fn reannounce(&self, hash: &str) -> Result<()> {
        self.state.engine.reannounce(hash)
    }

    /// Asks the DHT for this torrent's peers now, where it may ask (not for a private torrent).
    pub fn search_dht(&self, hash: &str) -> Result<bolttorrent_core::DhtSearch> {
        self.state.engine.search_dht(hash)
    }

    /// The engine's journal for one torrent (and one peer of it, when given).
    pub fn torrent_log(
        &self,
        filter: &bolttorrent_core::JournalFilter,
    ) -> Result<Vec<bolttorrent_core::JournalLine>> {
        self.state.engine.torrent_log(filter)
    }

    pub async fn move_storage(&self, hash: &str, folder: PathBuf) -> Result<()> {
        self.state.engine.move_storage(hash, folder).await
    }

    /// "Use existing folder…": which of the torrent's files are in `folder`, by paths and sizes.
    pub async fn look_at_folder(
        &self,
        hash: &str,
        folder: PathBuf,
    ) -> Result<bolttorrent_core::FolderLook> {
        self.state.engine.look_at_folder(hash, folder).await
    }

    /// "Use existing folder…": the torrent goes on from `folder`, where its files are, once
    /// they are checked there by reading only (`Engine::use_folder`).
    pub async fn use_folder(
        &self,
        hash: &str,
        folder: PathBuf,
    ) -> Result<bolttorrent_core::FoundFiles> {
        self.state.engine.use_folder(hash, folder).await
    }

    /// "Download the rest here".
    pub async fn download_rest(&self, hash: &str) -> Result<()> {
        self.state.engine.download_rest(hash).await
    }

    /// "Update the torrent…" (issue #196): what the torrent of `source` would change (`Engine::update_plan`).
    pub async fn update_plan(&self, hash: &str, source: Source) -> Result<bolttorrent_core::UpdatePlan> {
        self.state.engine.update_plan(hash, source).await
    }

    /// Which download one on its way into the list is probably a new version of (`Engine::likely_update_of`).
    pub async fn likely_update_of(
        &self,
        info_hash: &str,
        multi_file: bool,
        files: Vec<(Vec<String>, u64)>,
        folder: Option<PathBuf>,
    ) -> Result<Option<String>> {
        self.state.engine.likely_update_of(info_hash, multi_file, files, folder).await
    }

    pub async fn update_torrent(&self, hash: &str, source: Source) -> Result<bolttorrent_core::UpdatePlan> {
        self.state.engine.update_torrent(hash, source).await
    }

    /// "Download again": the files of a complete download that are not found any more.
    pub async fn download_again(&self, hash: &str) -> Result<()> {
        self.state.engine.download_again(hash).await
    }

    pub async fn set_seed_limits(
        &self,
        hash: &str,
        ratio: Option<f32>,
        seed_time_mins: Option<u32>,
    ) -> Result<()> {
        self.state
            .engine
            .set_seed_limits(hash, ratio, seed_time_mins)
            .await
    }

    pub async fn set_forced(&self, hash: &str, forced: bool) -> Result<()> {
        self.state.engine.set_forced(hash, forced).await
    }

    pub async fn set_torrent_meta(
        &self,
        hash: &str,
        name: Option<String>,
        category: Option<String>,
        tags: Vec<String>,
    ) -> Result<()> {
        self.state
            .engine
            .set_torrent_meta(hash, name, category, tags)
            .await
    }

    pub fn torrent_info(&self, hash: &str) -> Result<TorrentInfo> {
        self.state.engine.torrent_info(hash)
    }

    /// The same without a tracker, for another person.
    pub fn bare_link(&self, hash: &str) -> Result<String> {
        self.state.engine.bare_link(hash)
    }

    pub fn magnet_link(&self, hash: &str) -> Result<String> {
        self.state.engine.magnet_link(hash)
    }

    pub async fn set_engine_options(&self, opts: EngineOptions) -> Result<()> {
        self.state.engine.set_engine_options(opts).await
    }

    /// How many IP ranges the blocklist has, loaded again.
    pub async fn reload_blocklist(&self) -> Result<usize> {
        self.state.engine.reload_blocklist().await
    }

    pub async fn set_categories(&self, categories: Vec<Category>) -> Result<()> {
        self.state.engine.set_categories(categories).await
    }

    /// Renames a category for its torrents, the watched folders and the RSS rules.
    pub async fn rename_category(&self, from: &str, to: &str) -> Result<()> {
        self.state.engine.rename_category(from, to).await?;
        self.state.rss.rename_category(from, to.trim())?;
        Ok(())
    }

    pub async fn restore_categories(
        &self,
        categories: Vec<Category>,
        filed: Vec<bolttorrent_core::adding::Filed>,
    ) -> Result<()> {
        self.state.engine.restore_categories(categories, filed).await
    }

    pub async fn set_bans(&self, add: Vec<String>, remove: Vec<String>) -> Result<()> {
        self.state.engine.set_bans(add, remove).await
    }

    /// qBittorrent's adding options (Settings → Downloads).
    pub async fn set_adding(&self, adding: bolttorrent_core::AddingSettings) -> Result<()> {
        self.state.engine.set_adding(adding).await
    }

    /// Automatic torrent management of one download.
    pub async fn set_auto_tmm(&self, hash: &str, on: bool) -> Result<()> {
        self.state.engine.set_auto_tmm(hash, on).await
    }

    pub fn app_settings(&self) -> AppSettings {
        self.state.settings.lock().clone()
    }

    pub async fn set_app_settings(&self, settings: AppSettings) -> Result<()> {
        self.edit_app_settings(|_| Ok(settings)).await
    }

    /// Puts what differs between `base` and `next` into the settings as they are now: a window
    /// that read them earlier changes only what it meant to.
    pub async fn change_app_settings(&self, base: AppSettings, next: AppSettings) -> Result<()> {
        self.edit_app_settings(move |now| Ok(crate::state::merged(now, &base, &next)))
            .await
    }

    /// Updates the latest settings in place, including edits from older clients.
    pub async fn edit_app_settings(
        &self,
        edit: impl FnOnce(&AppSettings) -> Result<AppSettings>,
    ) -> Result<()> {
        let _turn = self.state.settings_lock.lock().await;
        let before = self.app_settings();
        let mut next = edit(&before)?;
        if next.api_port < 1024 {
            next.api_port = before.api_port;
        }
        let retry = next.api_enabled && self.state.api_task.lock().is_none();
        let change_api = before.api_enabled != next.api_enabled
            || (next.api_enabled && before.api_port != next.api_port)
            || retry;
        let listener = if change_api && next.api_enabled {
            match self
                .state
                .rt
                .spawn(crate::server::bind_api(next.api_port))
                .await?
            {
                Ok(listener) => Some(listener),
                // A port already occupied at startup should not block unrelated edits.
                Err(_) if before.api_enabled && before.api_port == next.api_port => None,
                Err(e) => return Err(e),
            }
        } else {
            None
        };
        // Windows integration can fail after the settings themselves have been saved.
        let result = automation::apply_settings(&self.state, |_| Ok(next));
        let saved = self.app_settings();
        if saved.api_enabled != before.api_enabled
            || (saved.api_enabled && saved.api_port != before.api_port)
            || (saved.api_enabled && retry && listener.is_some() && result.is_ok())
        {
            crate::replace_api(&self.state, listener).await;
        }
        if saved.download_dir != before.download_dir {
            crate::sync_save_path(&self.state).await;
        }
        result
    }

    /// Whether the program of a command line is where it says (`notify::program_there`).
    pub async fn program_there(&self, command: String) -> bool {
        self.state
            .rt
            .spawn_blocking(move || crate::notify::program_there(&command))
            .await
            .unwrap_or(true)
    }

    pub async fn free_space(&self, path: PathBuf) -> Option<u64> {
        self.state
            .rt
            .spawn_blocking(move || sys::free_space(&path))
            .await
            .ok()
            .flatten()
    }

    /// Which of these downloads share a file with another torrent (`Engine::files_in_use`).
    pub async fn files_in_use(&self, hashes: Vec<String>) -> Result<Vec<bolttorrent_core::InUse>> {
        self.state.engine.files_in_use(hashes).await
    }

    /// The drive `path` is on; None when it does not answer.
    pub async fn disk_room(&self, path: PathBuf) -> Option<bolttorrent_core::disk::DiskRoom> {
        let rt = &self.state.rt;
        rt.spawn_blocking(move || sys::disk_room(&path)).await.ok().flatten()
    }

    pub async fn open_bin(&self) -> Result<()> {
        self.state.rt.spawn_blocking(sys::open_bin).await??;
        Ok(())
    }

    pub async fn reveal(&self, path: PathBuf) -> Result<sys::Shown> {
        Ok(self.state.rt.spawn_blocking(move || sys::reveal(&path)).await??)
    }

    /// "Open folder" of a torrent: its file selected when it is one file and there, else `folder`.
    pub async fn reveal_torrent(&self, hash: String, folder: PathBuf) -> Result<sys::Shown> {
        let state = self.state.clone();
        Ok(self.state.rt.spawn_blocking(move || state.reveal_torrent(&hash, &folder)).await??)
    }

    /// "Show in folder" of a file of a torrent: selected where it is now, under the name it has there (issue #189).
    pub async fn reveal_file(&self, hash: String, index: usize) -> Result<sys::Shown> {
        let state = self.state.clone();
        let show = move || Ok(sys::reveal(&state.engine.file_place(&hash, index)?)?);
        self.state.rt.spawn_blocking(show).await?
    }

    pub fn cancel_after_done(&self) {
        self.state.cancel_after_done(None);
    }

    pub async fn add_peers(&self, hash: &str, peers: Vec<String>) -> Result<usize> {
        let mut addrs = Vec::new();
        for p in &peers {
            addrs.push(
                p.trim().parse::<std::net::SocketAddr>().map_err(|_| {
                    anyhow!("Invalid address: {p}. Use an address like 1.2.3.4:51413")
                })?,
            );
        }
        self.state.engine.add_peers(hash, addrs).await
    }

    pub fn save_torrent(&self, hash: &str) -> Result<TorrentExport> {
        Ok(TorrentExport(Export::File(
            self.state.engine.torrent_file(hash)?,
        )))
    }

    pub fn save_cached_torrent(&self, info_hash: &str) -> Result<TorrentExport> {
        let bytes =
            self.state.engine.cached_torrent(info_hash).context(
                "The file list for this link is no longer available. Open the link again",
            )?;
        Ok(TorrentExport(Export::Cached(bytes)))
    }

    pub fn stream_url(&self, hash: &str, file_index: usize) -> Result<String> {
        let streams = self.state.streams.lock();
        let s = streams
            .as_ref()
            .context("Player is still starting. Try again in a second")?;
        Ok(s.stream_url(hash, file_index))
    }

    /// Opens a file of a torrent, or all its films and music, in the player that was chosen or the system's
    /// (`player.rs`).
    pub async fn open_in_player(&self, hash: &str, file_index: Option<usize>) -> Result<()> {
        crate::player::play(&self.state, hash, file_index).await
    }

    pub fn logs(&self) -> Vec<LogLine> {
        self.state.logging.buffer.all()
    }
}
