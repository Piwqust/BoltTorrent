//! `TorrentsApi` of the demo.

use super::*;

impl TorrentsApi for DemoCalls {
    fn preview(&self, source: Source, air_folder: Option<String>, _kind: Kind) -> Call<Preview> {
        // Links are always resolved for Intake, which lives on the regular network.
        let ms = if matches!(source, Source::File(_)) {
            250
        } else {
            1400
        };
        #[cfg(test)]
        {
            self.state.lock().looked_for += 1;
        }
        self.later(ms, move |s| {
            if let Source::Video(link) = &source {
                return links::look_at_page(s, &link.url);
            }
            // A link nobody has the files of.
            anyhow::ensure!(
                !source.key().contains("dn=nobody"),
                "Could not fetch magnet metadata within 60 seconds"
            );
            // Any address that is not one of a .torrent is a page here, unless a feed gave it:
            // some give the .torrent without saying so.
            if let Some(p) = links::preview(s, source.key()) {
                return Ok(p);
            }
            let fed = s.rss_list.iter().any(|x| x.link == source.key());
            anyhow::ensure!(
                fed || crate::views::dialogs::links::surely_torrent(&source),
                bolttorrent_core::engine::NOT_A_TORRENT
            );
            // A file that is there and is no torrent is told as the engine tells it.
            if let Source::File(path) = &source
                && let Ok(bytes) = std::fs::read(path)
            {
                bolttorrent_core::preflight::listing(&bytes)?;
            }
            Ok(s.preview(&source, air_folder))
        })
    }

    fn add(&self, req: AddRequest) -> Call<String> {
        #[cfg(test)]
        if let Some(why) = self.state.lock().refuse.take() {
            return ready(Err(anyhow!(why)));
        }
        self.later(200, move |s| {
            let link = req.source.key().to_owned();
            #[cfg(test)]
            if let Some(why) = s.refuse_late.pop_front() {
                bail!(why);
            }
            let hash = s.add(req)?;
            // As the services do: an article taken by hand is downloaded too.
            if let Some(x) = s.rss_list.iter_mut().find(|x| x.link == link) {
                (x.downloaded, x.read, x.info_hash) = (true, true, Some(hash.clone()));
                s.rss_changed();
            }
            Ok(hash)
        })
    }

    fn look_at_new_link(&self, id: &str, link: bolttorrent_core::SignedLink) -> Call<NewLink> {
        let id = id.to_owned();
        self.later(900, move |s| links::look_at_new(s, &id, &link.url))
    }

    fn use_new_link(&self, id: &str, link: bolttorrent_core::SignedLink, seen: Fits, start_over: bool) -> Call<()> {
        let id = id.to_owned();
        self.later(200, move |s| links::use_new(s, &id, &link.url, seen, start_over))
    }

    fn update_plan(&self, hash: &str, source: Source) -> Call<UpdatePlan> {
        let hash = hash.to_owned();
        let ms = if matches!(source, Source::File(_)) { 250 } else { 1400 };
        self.later(ms, move |s| s.update_plan(&hash, &source))
    }

    fn update_torrent(&self, hash: &str, source: Source) -> Call<UpdatePlan> {
        let hash = hash.to_owned();
        self.later(200, move |s| s.update_torrent(&hash, &source))
    }

    fn likely_update_of(&self, offered: &Preview, _folder: String) -> Call<Option<String>> {
        let offered = offered.clone();
        self.now(move |s| Ok(s.likely_update_of(&offered)))
    }

    fn set_paused(&self, hashes: Vec<String>, paused: bool) -> Call<Batch> {
        self.now(|s| Ok(s.set_paused_many(&hashes, paused)))
    }

    fn seed_past_limits(&self, hashes: Vec<String>) -> Call<Batch> {
        self.now(|s| Ok(s.seed_past_limits(&hashes)))
    }

    fn pause_all(&self, kind: Option<Kind>, paused: bool) -> Call<Batch> {
        self.now(|s| Ok(s.pause_all(kind, paused)))
    }

    fn pause_session(&self, kind: Option<Kind>, paused: bool) -> Call<usize> {
        self.demo_pause_session(kind, paused)
    }

    fn session_paused(&self, kind: Option<Kind>) -> bool {
        self.demo_session_paused(kind)
    }

    fn recheck(&self, hash: &str) -> Call<()> {
        self.now(|s| s.recheck(hash))
    }

    fn recheck_many(&self, hashes: Vec<String>) -> Call<Batch> {
        self.now(|s| Ok(s.each(hashes, |s, h| s.recheck(h))))
    }

    fn check_first(&self, hashes: Vec<String>) -> Call<()> {
        // The demo has no line of checks: one waiting starts its check at once.
        self.now(|s| {
            for h in &hashes {
                let t = s.find(h)?;
                if t.t.check_waits() {
                    t.t.check_fraction = Some(0.0);
                    t.sync_check();
                } else if t.t.in_check_line() {
                    checks::start_rest(t);
                }
            }
            s.emit();
            Ok(())
        })
    }

    fn completion_report(&self, hashes: Vec<String>) -> Call<Vec<CompleteReport>> {
        self.now(|s| s.completion_report(&hashes))
    }

    fn mark_complete(&self, hashes: Vec<String>) -> Call<Batch> {
        self.now(|s| Ok(s.mark_complete(hashes)))
    }

    fn remove_many(&self, hashes: Vec<String>, delete_files: bool) -> Call<Batch> {
        self.now(|s| Ok(s.each(hashes, |s, h| s.remove(h, delete_files))))
    }

    fn files_in_use(&self, hashes: Vec<String>) -> Call<Vec<InUse>> {
        self.now(|s| Ok(hashes.iter().filter_map(|h| s.in_use(h)).collect()))
    }

    fn bring_back(&self, hashes: Vec<String>) -> Call<Batch> {
        // The last one gone first: each finds the place it left.
        let last_first = hashes.into_iter().rev().collect();
        self.now(|s| {
            Ok(s.each(last_first, |s, h| {
                let i = s.kept.iter().position(|(_, k)| k.t.info_hash == h);
                let (at, t) = s.kept.remove(i.context("It is not kept any more. Add it again")?);
                if s.torrents.iter().any(|x| x.t.info_hash == h) {
                    bail!("\"{}\" is already in the list", t.t.name);
                }
                s.torrents.insert(at.min(s.torrents.len()), t);
                let left = s.log.iter_mut().find(|e| {
                    e.kind == EventKind::Removed && e.info_hash.as_deref() == Some(h)
                });
                if let Some(e) = left {
                    e.hidden = true;
                    s.events_rev += 1;
                }
                s.emit();
                Ok(())
            }))
        })
    }

    fn move_in_queue(&self, hash: &str, pos: u32) -> Call<()> {
        self.now(|s| s.move_in_queue(hash, pos))
    }

    fn set_ratio(&self, hash: &str, ratio: Option<f32>) -> Call<()> {
        self.now(|s| {
            let t = &mut s.find(hash)?.t;
            t.ratio_limit = ratio;
            t.share.ratio = limits::own_or_none(ratio);
            s.emit();
            Ok(())
        })
    }

    fn set_torrent_limits(
        &self,
        hash: &str,
        up_kib: Option<u32>,
        down_kib: Option<u32>,
        peer_limit: Option<u32>,
    ) -> Call<()> {
        self.now(|s| {
            let t = s.find(hash)?;
            t.t.up_limit_kib = up_kib;
            t.t.down_limit_kib = down_kib;
            t.t.peer_limit = peer_limit;
            s.emit();
            Ok(())
        })
    }

    fn set_share_limits(&self, hash: &str, limits: SeedLimits) -> Call<()> {
        self.demo_share_limits(hash, limits)
    }

    fn would_remove(&self, limits: ShareTry) -> Call<Vec<(String, bool)>> {
        self.demo_would_remove(limits)
    }

    fn would_remove_these(&self, limits: Vec<TorrentTry>) -> Call<Vec<(String, bool)>> {
        self.demo_would_remove_these(limits)
    }

    fn keep_at_limit(&self, hashes: Vec<String>) -> Call<()> {
        self.now(|s| {
            for t in s.torrents.iter_mut().filter(|t| hashes.contains(&t.t.info_hash)) {
                t.t.share.action = Some(ShareAction::Stop);
            }
            s.resolve_shares();
            s.emit();
            Ok(())
        })
    }

    fn set_forced(&self, hash: &str, forced: bool) -> Call<()> {
        self.now(|s| {
            let match_all = s.settings.share.match_all;
            if forced && limits::past(&s.find(hash)?.t, match_all) {
                s.seed_past_limits(&[hash.to_owned()]);
            }
            let t = s.find(hash)?;
            t.t.forced = forced;
            if forced && matches!(t.t.state, StateName::Queued | StateName::Paused) {
                t.t.state = if t.t.finished {
                    StateName::Seeding
                } else {
                    StateName::Downloading
                };
                t.t.pause_reason = None;
            }
            s.emit();
            Ok(())
        })
    }

    fn set_super_seeding(&self, hash: &str, on: bool) -> Call<()> {
        self.now(|s| {
            let t = s.find(hash)?;
            if !(t.t.kind == Kind::Air || t.t.finished) {
                bail!("Super seeding is for torrents you have complete");
            }
            t.t.super_seeding = on;
            s.emit();
            Ok(())
        })
    }

    fn set_sequential(&self, hash: &str, on: bool) -> Call<()> {
        self.now(|s| {
            let t = s.find(hash)?;
            if t.t.kind == Kind::Air {
                bail!("Air only seeds, it has no pieces to download");
            }
            t.t.sequential = on;
            s.emit();
            Ok(())
        })
    }

    fn set_first_last_pieces(&self, hash: &str, on: bool) -> Call<()> {
        self.now(|s| {
            let t = s.find(hash)?;
            if t.t.kind == Kind::Air {
                bail!("Air only seeds, it has no pieces to download");
            }
            t.t.first_last_pieces = on;
            s.emit();
            Ok(())
        })
    }

    fn set_auto_tmm(&self, hash: &str, on: bool) -> Call<()> {
        self.now(|s| {
            let cats = s.settings.categories.clone();
            let t = s.find(hash)?;
            if t.t.kind == Kind::Air {
                bail!("Automatic management is for downloads. Air seeds your files where they are");
            }
            t.t.auto_tmm = on;
            if on
                && let Some(folder) =
                    t.t.category
                        .as_ref()
                        .and_then(|c| cats.iter().find(|x| &x.name == c))
                        .and_then(|c| c.folder.clone())
            {
                let own = t.t.root.clone().unwrap_or_else(|| t.t.original_name.clone());
                t.t.folder = format!("{folder}\\{own}");
            }
            s.emit();
            Ok(())
        })
    }

    fn set_torrent_meta(
        &self,
        hash: &str,
        name: Option<String>,
        category: Option<String>,
        tags: Vec<String>,
    ) -> Call<()> {
        let edit = TorrentMeta {
            hash: hash.to_owned(),
            name,
            category,
            tags,
        };
        self.now(|s| s.set_torrent_meta(edit))
    }

    fn set_torrents_meta(&self, edits: Vec<TorrentMeta>) -> Call<Batch> {
        self.now(|s| {
            let mut batch = Batch::default();
            for edit in edits {
                let hash = edit.hash.clone();
                match s.set_torrent_meta(edit) {
                    Ok(()) => batch.done.push(hash),
                    Err(e) => batch.failed.push((hash, format!("{e:#}"))),
                }
            }
            Ok(batch)
        })
    }

    fn torrent_info(&self, hash: &str) -> Call<TorrentInfo> {
        self.now(|s| {
            let t = s.find(hash)?;
            let private = t.t.trackers.iter().any(|x| x.host.ends_with("example.org"));
            Ok(TorrentInfo {
                // A private tracker's comment: the page of the release in its forum.
                comment: private.then(|| {
                    "https://bt.example.org/forum/viewtopic.php?t=6512340\n\
                     The description, screenshots and talk are there."
                        .to_owned()
                }),
                created_by: Some(
                    if private {
                        "uTorrent/3.6"
                    } else {
                        "mktorrent 1.1"
                    }
                    .into(),
                ),
                info_hash_v2: t.t.info_hash_v2.clone(),
                creation_unix: Some(t.t.added_unix.saturating_sub(86400 * 3)),
                piece_length: if t.t.total_bytes as f64 > 8.0 * GB {
                    (16.0 * MB) as u64
                } else {
                    (4.0 * MB) as u64
                },
                pieces: t.pieces,
                private,
            })
        })
    }

    fn magnet_link(&self, hash: &str) -> Call<String> {
        self.now(|s| s.magnet_link(hash))
    }

    fn friend_link(&self, hash: &str) -> Call<String> {
        self.now(|s| Ok(s.magnet_link(hash)?.split("&tr=").next().unwrap_or_default().to_owned()))
    }

    fn save_torrent(&self, _hash: &str, _to: String) -> Call<()> {
        ready(Ok(()))
    }

    fn save_cached_torrent(&self, _info_hash: &str, _to: String) -> Call<()> {
        ready(Ok(()))
    }

    fn create_torrent(&self, req: CreateRequest) -> Call<Created> {
        let state = self.state.clone();
        Box::pin(async move {
            let total = (23.4 * GB) as u64;
            state.lock().creating = Some((0, total));
            for i in 1..=25u64 {
                Delay::new(Duration::from_millis(100)).await;
                let mut s = state.lock();
                if std::mem::take(&mut s.create_cancelled) {
                    s.creating = None;
                    anyhow::bail!("Torrent creation cancelled");
                }
                s.creating = Some((total * i / 25, total));
            }
            Ok(state.lock().create_finish(&req, total))
        })
    }

    fn create_progress(&self) -> Call<Option<(u64, u64)>> {
        self.now(|s| Ok(s.creating))
    }

    fn cancel_create(&self) -> Call<()> {
        self.now(|s| {
            s.create_cancelled = s.creating.is_some();
            Ok(())
        })
    }
}
