//! `TorrentsApi` over the services.

use super::*;

impl TorrentsApi for LiveCalls {
    fn preview(&self, source: Source, air_folder: Option<String>, kind: Kind) -> Call<Preview> {
        self.call(async move |s| {
            s.preview_any(source.into(), air_folder.map(PathBuf::from), kind.into())
                .await
                .map(Into::into)
        })
    }

    fn add(&self, req: AddRequest) -> Call<String> {
        self.call(async move |s| {
            s.add_any(core::AddRequest {
                source: req.source.into(),
                kind: req.kind.into(),
                folder: req.folder.into(),
                only_files: req.only_files.map(indices),
                start_paused: req.start_paused,
                ratio_limit: req.ratio_limit,
                opts: req.opts,
            })
            .await
        })
    }

    fn stop_looking_for_video(&self, url: &str) {
        self.services.stop_looking_for_video(url);
    }

    fn look_at_new_link(&self, id: &str, link: core::SignedLink) -> Call<NewLink> {
        let id = id.to_owned();
        self.call(async move |s| s.look_at_new_link(&id, link).await)
    }

    fn use_new_link(&self, id: &str, link: core::SignedLink, seen: Fits, start_over: bool) -> Call<()> {
        let id = id.to_owned();
        self.call(async move |s| s.use_new_link(&id, link, seen, start_over).await)
    }

    fn update_plan(&self, hash: &str, source: Source) -> Call<UpdatePlan> {
        let hash = hash.to_owned();
        self.call(async move |s| s.update_plan(&hash, source.into()).await)
    }

    fn update_torrent(&self, hash: &str, source: Source) -> Call<UpdatePlan> {
        let hash = hash.to_owned();
        self.call(async move |s| s.update_torrent(&hash, source.into()).await)
    }

    fn likely_update_of(&self, offered: &Preview, folder: String) -> Call<Option<String>> {
        let files = offered.files.iter().map(|f| (f.path.clone(), f.length)).collect();
        let (hash, multi_file) = (offered.info_hash.clone(), offered.multi_file);
        let folder = (!folder.is_empty()).then(|| PathBuf::from(folder));
        self.call(async move |s| s.likely_update_of(&hash, multi_file, files, folder).await)
    }

    fn set_paused(&self, hashes: Vec<String>, paused: bool) -> Call<Batch> {
        self.call(async move |s| {
            if paused {
                s.set_paused_many(hashes, true).await
            } else {
                s.resume(hashes).await
            }
        })
    }

    fn seed_past_limits(&self, hashes: Vec<String>) -> Call<Batch> {
        self.call(async move |s| s.seed_past_limits(hashes).await)
    }

    fn pause_all(&self, kind: Option<Kind>, paused: bool) -> Call<Batch> {
        self.call(async move |s| s.pause_all(kind.map(Into::into), paused).await)
    }

    fn pause_session(&self, kind: Option<Kind>, paused: bool) -> Call<usize> {
        let kind = kind.map(core::Kind::from);
        self.call(async move |s| s.pause_session(kind, paused).await)
    }

    fn session_paused(&self, kind: Option<Kind>) -> bool {
        self.services.session_paused(kind.map(core::Kind::from))
    }

    fn recheck(&self, hash: &str) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.recheck(&hash).await)
    }

    fn recheck_many(&self, hashes: Vec<String>) -> Call<Batch> {
        self.call(async move |s| s.recheck_many(hashes).await)
    }

    fn check_first(&self, hashes: Vec<String>) -> Call<()> {
        self.call(async move |s| s.check_first(hashes).await)
    }

    fn completion_report(&self, hashes: Vec<String>) -> Call<Vec<CompleteReport>> {
        self.call(async move |s| s.completion_report(hashes).await)
    }

    fn mark_complete(&self, hashes: Vec<String>) -> Call<Batch> {
        self.call(async move |s| s.mark_complete(hashes).await)
    }

    fn remove_many(&self, hashes: Vec<String>, delete_files: bool) -> Call<Batch> {
        self.call(async move |s| s.remove_many(hashes, delete_files).await)
    }

    fn files_in_use(&self, hashes: Vec<String>) -> Call<Vec<InUse>> {
        self.call(async move |s| s.files_in_use(hashes).await)
    }

    fn bring_back(&self, hashes: Vec<String>) -> Call<Batch> {
        self.call(async move |s| s.bring_back(hashes).await)
    }

    fn move_in_queue(&self, hash: &str, pos: u32) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.move_in_queue(&hash, pos as usize).await)
    }

    fn set_ratio(&self, hash: &str, ratio: Option<f32>) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_ratio(&hash, ratio).await)
    }

    fn set_torrent_limits(
        &self,
        hash: &str,
        up_kib: Option<u32>,
        down_kib: Option<u32>,
        peer_limit: Option<u32>,
    ) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| {
            s.set_torrent_limits(&hash, up_kib, down_kib, peer_limit)
                .await
        })
    }

    fn set_share_limits(&self, hash: &str, limits: SeedLimits) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_share_limits(&hash, limits).await)
    }

    fn would_remove(&self, limits: ShareTry) -> Call<Vec<(String, bool)>> {
        self.call(async move |s| Ok(s.would_remove(&limits)))
    }

    fn would_remove_these(&self, limits: Vec<TorrentTry>) -> Call<Vec<(String, bool)>> {
        self.call(async move |s| Ok(s.would_remove_these(&limits)))
    }

    fn keep_at_limit(&self, hashes: Vec<String>) -> Call<()> {
        self.call(async move |s| s.keep_at_limit(hashes).await)
    }

    fn set_forced(&self, hash: &str, forced: bool) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_forced(&hash, forced).await)
    }

    fn set_super_seeding(&self, hash: &str, on: bool) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_super_seeding(&hash, on).await)
    }

    fn set_sequential(&self, hash: &str, on: bool) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_sequential(&hash, on).await)
    }

    fn set_first_last_pieces(&self, hash: &str, on: bool) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_first_last_pieces(&hash, on).await)
    }

    fn set_auto_tmm(&self, hash: &str, on: bool) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_auto_tmm(&hash, on).await)
    }

    fn set_torrent_meta(
        &self,
        hash: &str,
        name: Option<String>,
        category: Option<String>,
        tags: Vec<String>,
    ) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_torrent_meta(&hash, name, category, tags).await)
    }

    fn set_torrents_meta(&self, edits: Vec<TorrentMeta>) -> Call<Batch> {
        self.call(async move |s| s.set_torrents_meta(edits).await)
    }

    fn torrent_info(&self, hash: &str) -> Call<TorrentInfo> {
        let hash = hash.to_owned();
        self.call(async move |s| s.torrent_info(&hash).map(Into::into))
    }

    fn magnet_link(&self, hash: &str) -> Call<String> {
        let hash = hash.to_owned();
        self.call(async move |s| s.magnet_link(&hash))
    }

    fn friend_link(&self, hash: &str) -> Call<String> {
        let hash = hash.to_owned();
        self.call(async move |s| s.bare_link(&hash))
    }

    fn save_torrent(&self, hash: &str, to: String) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| {
            let export = s.save_torrent(&hash)?;
            tokio::task::spawn_blocking(move || export.write_to(Path::new(&to))).await?
        })
    }

    fn save_cached_torrent(&self, info_hash: &str, to: String) -> Call<()> {
        let hash = info_hash.to_owned();
        self.call(async move |s| {
            let export = s.save_cached_torrent(&hash)?;
            tokio::task::spawn_blocking(move || export.write_to(Path::new(&to))).await?
        })
    }

    fn create_torrent(&self, req: CreateRequest) -> Call<Created> {
        self.call(async move |s| {
            let piece_length = req.piece_length.map(u32::try_from).transpose()?;
            s.create_torrent(core::CreateRequest {
                path: req.path.into(),
                name: req.name,
                trackers: req.trackers,
                private: req.private,
                piece_length,
                comment: req.comment,
                output: req.output.into(),
                seed: req.seed.map(Into::into),
                format: match req.format {
                    TorrentFormat::V1 => core::TorrentFormat::V1,
                    TorrentFormat::V2 => core::TorrentFormat::V2,
                    TorrentFormat::Hybrid => core::TorrentFormat::Hybrid,
                },
                tracker_tiers: req.tracker_tiers,
                web_seeds: req.web_seeds,
                source: req.source,
                ignore_dotfiles: req.ignore_dotfiles,
                align_files_from: req.align_files_from,
            })
            .await
            .map(Into::into)
        })
    }

    fn create_progress(&self) -> Call<Option<(u64, u64)>> {
        self.call(async move |s| Ok(s.create_progress()))
    }

    fn cancel_create(&self) -> Call<()> {
        self.call(async move |s| {
            s.cancel_create();
            Ok(())
        })
    }
}
