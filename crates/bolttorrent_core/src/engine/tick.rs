//! The look at the sessions once a second and after each command: what they did goes into the
//! list (`collect`), and the list, the events and the chart go to the disk. Which torrents run is
//! decided next, in `queue.rs`.

use librqbit::TorrentStats;

use super::*;
use crate::telemetry::Fetching;

/// How long the once-a-second look waits for a command or a starting session to let go of
/// `op_lock` before it gives up this second and only publishes.
const TICK_LOCK_WAIT: Duration = Duration::from_millis(400);

impl Shared {
    pub(super) async fn tick(self: &Arc<Self>) {
        if let Some(intake) = self.session(Kind::Intake) {
            // Issue #62: what nobody waits for is read once the whole list is in.
            intake.hold_quiet_reads(!self.intake_load.lock().pending.is_empty());
        }
        // A long command, or a session that starts, may hold the lock for a while. Waiting for
        // it here stopped the loop that publishes, and the window and the Web API showed an old
        // second all that time. A short one is waited for; a long one costs this second's look,
        // and the window still gets the snapshot.
        let Ok(guard) = tokio::time::timeout(TICK_LOCK_WAIT, self.op_lock.lock()).await else {
            self.publish();
            return;
        };
        let sessions = self.view.lock().sessions.clone();
        let mut changed = false;
        for kind in [Kind::Air, Kind::Intake] {
            let session = sessions.get(kind);
            changed |= session.is_some_and(|s| self.collect(kind, s));
            changed |= self.reconcile(kind, session).await;
        }
        changed |= self.sync_disk_names(sessions.get(Kind::Intake)).await;
        changed |= self.run_upload_rechecks().await;
        changed |= self.run_placing().await;
        self.run_motw();
        self.run_directs();
        self.flush_sample();
        self.look_for_more_peers(sessions.get(Kind::Intake));
        if changed {
            self.save_logged().await;
        } else if self.telemetry.lock().waits_for_a_save() {
            // Not waited for: a slow disk would hold up whoever wants `op_lock`. What comes meanwhile is
            // written by the next look.
            self.write_events();
        }
        self.try_stopped();
        self.start_recoveries();
        self.start_pending_moves();
        self.start_follows();
        self.look_after_parts();
        self.let_go_of_old();
        self.start_share_removals();
        self.start_scrapes();
        // Issue #63: a command that waits goes on while the rows of a long list are made. They show what
        // is so now, as the ones of the half second do.
        drop(guard);
        self.publish();
    }

    /// The session of `kind`, if it runs; what it did up to now is in the list.
    pub(super) fn collected(&self, kind: Kind) -> Option<Arc<Session>> {
        let session = self.session(kind)?;
        self.collect(kind, &session);
        Some(session)
    }

    pub(super) fn collect(&self, kind: Kind, session: &Arc<Session>) -> bool {
        let mut store = self.store.lock();
        let move_done_to = store.settings.move_completed_to.is_some();
        let adding = store.settings.adding.clone();
        let motw = store.settings.behaviour.mark_of_the_web;
        let metadata = self.metadata.lock();
        let mut telemetry = self.telemetry.lock();
        let mut changed = false;
        let now = Instant::now();
        let at_unix = unix_now();
        for seed in store.seeds.iter_mut().filter(|seed| seed.kind == kind) {
            let Some(handle) = torrent_handle(Some(session), &seed.info_hash) else {
                continue;
            };
            let stats = handle.stats();
            let peers = stats
                .live
                .as_ref()
                .map_or(0, |live| live.snapshot.peer_stats.live);
            let (up_before, seeding_before) = (seed.uploaded_total, seed.seeding_secs);
            let down_before = seed.downloaded_total;
            telemetry.add_traffic(seed, handle.traffic_totals(), peers, at_unix);

            if seed.downloaded_total > down_before && !seed.came_since_check && kind == Kind::Intake {
                seed.came_since_check = true;
                changed = true;
            }
            if seed.downloaded_total > down_before
                && let Some(updated) = seed.updated.as_mut().filter(|u| !u.came)
            {
                updated.came = true;
                changed = true;
            }

            let obs = telemetry
                .observed
                .get_mut(&seed.info_hash)
                .expect("traffic registers the observation");
            let checking = matches!(stats.state, TorrentStatsState::Initializing { .. });
            let has_pieces = matches!(
                stats.state,
                TorrentStatsState::Live | TorrentStatsState::Paused
            );
            // Issue #32: it downloads, and some of its files still wait for their check.
            let unread = stats.rest.is_some();
            let checked = has_pieces && !unread;
            let check_done = obs.checking && checked;
            obs.checking = (obs.checking && (checking || unread))
                || matches!(
                    stats.state,
                    TorrentStatsState::Initializing { paused: false }
                );
            let previous_finished = obs.finished;
            if has_pieces {
                obs.finished = Some(stats.finished);
            }
            let errored = matches!(stats.state, TorrentStatsState::Error);
            let new_error = errored && !obs.errored;
            obs.errored = errored;
            // Issue #21: pieces taken on trust and not hashed yet are no confirmation: a session
            // restarted for a setting would take them plainly.
            let unverified = handle.unverified_pieces();
            // Confirmed in this run before it went into this session (a restart for a setting, a
            // torrent brought back): nothing was read again, so there is no check to tell of.
            let read = !self.verified.lock().contains_key(&seed.info_hash);
            if checked && unverified == 0 {
                self.verified
                    .lock()
                    .insert(seed.info_hash.clone(), seed.folder.clone());
                if seed.marked_complete {
                    // Every piece it has was hashed in this run: its bitfield is a checked one now.
                    seed.marked_complete = false;
                    changed = true;
                }
            } else if errored || unverified > 0 || unread {
                self.verified.lock().remove(&seed.info_hash);
            }
            if checked || errored {
                // Its check is over: no longer first in line for one.
                self.check_first.lock().remove(&seed.info_hash);
            }
            if has_pieces || errored {
                // What was found of its files is used up: a later check (after an error) reads
                // as ever.
                self.paused_checks.lock().remove(&seed.info_hash);
                self.absent_files.lock().remove(&seed.info_hash);
            }
            let seeding = matches!(stats.state, TorrentStatsState::Live)
                && stats.finished
                && !handle.is_paused();
            obs.count_seeding(seed, seeding, now);
            crate::share::count_idle(
                seed,
                seed.seeding_secs.saturating_sub(seeding_before),
                seed.uploaded_total > up_before,
            );
            let live = matches!(stats.state, TorrentStatsState::Live) && !handle.is_paused();
            obs.note_running(live, now);
            let nothing_to_fetch = stats.rest.is_some_and(|rest| rest.missing_bytes == 0)
                || handle.waits_for_its_own_reads();
            let fetching = if seed.paused || errored || (has_pieces && stats.finished) {
                Fetching::Over
            } else if live && !nothing_to_fetch {
                Fetching::Going
            } else {
                Fetching::Held
            };
            obs.count_stall(seed, fetching, seed.downloaded_total > down_before, now);
            if check_done {
                // What was found of chosen files before (issue #42) is not newer than this.
                self.file_checks.forget(&seed.info_hash);
            }
            if check_done && read {
                let text = check_text(handle.unproven_pieces());
                telemetry.record_event(EventKind::CheckDone, Some(seed), &text);
                self.journal_checked(&seed.info_hash, &stats);
            }
            if checked && read {
                self.beside.check_is_over(&seed.info_hash);
            } else if errored {
                self.beside.check_broke_off(&seed.info_hash);
            }
            // Pieces that are on the disk, since it came into its session anew. What was only fetched says nothing: it
            // may be what could not be written.
            if live && handle.traffic_totals().2 > 0 {
                self.passing.over(&seed.info_hash);
            }
            let tell = new_error
                && handle.with_state(|s| match s {
                    ManagedTorrentState::Error(e) => {
                        self.passing.stopped(seed, e, stats.error.as_deref().unwrap_or_default())
                    }
                    _ => true,
                });
            if tell {
                telemetry.record_event(
                    EventKind::TorrentError,
                    Some(seed),
                    stats.error.as_deref().unwrap_or("Torrent error"),
                );
            }
            for (tracker, error) in handle.take_tracker_failures() {
                let text = format!("{} · {}", tracker.host(), sanitize(&error));
                telemetry.record_event(EventKind::TrackerError, Some(seed), &text);
            }
            // Issue #21: a piece taken on trust failed before upload. Nothing of it was sent; the
            // download is checked again in full, once, at the end of this tick.
            let failures = handle.take_upload_check_failures();
            if !failures.is_empty() {
                for failure in failures.iter().take(3) {
                    let text = upload_failure_text(failure);
                    telemetry.record_event(EventKind::TorrentError, Some(seed), &text);
                }
                if seed.kind == Kind::Intake {
                    self.rechecks_due.lock().insert(seed.info_hash.clone());
                }
            }
            // Completed now: the first time this download has every chosen piece (a fast
            // download can finish between two looks, so not only after a look that saw it
            // unfinished).
            let completed = has_pieces
                && stats.finished
                && seed.kind == Kind::Intake
                && seed.finished_unix.is_none();
            changed |= self.placing_collected(
                seed,
                matches!(stats.state, TorrentStatsState::Live) && !unread,
                completed,
                &adding,
            );
            if completed && motw {
                self.motw_due(seed);
            }
            if has_pieces && stats.finished {
                let first_look = previous_finished.is_none();
                let whole = Whole {
                    first_look,
                    checked,
                    check_again: adding.recheck_on_completion,
                    move_done_to,
                    motw,
                };
                changed |= self.whole_now(seed, &mut telemetry, whole, at_unix);
            } else if has_pieces {
                changed |= not_whole_now(seed, &handle, &mut telemetry, &metadata, &stats);
            }
            let selected_bytes = selected_seed_bytes(seed, &metadata);
            changed |= telemetry.update_copy_marks(seed, selected_bytes, at_unix);
        }
        if kind == Kind::Air {
            let incoming = session.stats_snapshot().counters.incoming;
            telemetry.count_air(&mut store.air_hours, incoming, at_unix);
        }
        changed
    }

    /// Every chosen file of it is there: queued for its check on completion and for its move to its own
    /// folder when they are due, and said once both are over. Whether its record changed.
    fn whole_now(&self, seed: &mut Seed, telemetry: &mut Telemetry, whole: Whole, at_unix: u64) -> bool {
        let Whole { first_look, checked, check_again, move_done_to, motw } = whole;
        // Every file is there, whatever was missing before.
        let mut changed = std::mem::take(&mut seed.fetch_again);
        changed |= seed.found_part.take().is_some();
        changed |= std::mem::take(&mut seed.only_ours);
        // Finished now, and by downloading: files that were there already (a torrent
        // added over them, a check of all of them, one marked complete by hand) are no
        // "Download complete".
        let updated = seed.updated.take();
        changed |= updated.is_some();
        // Of one that was updated (issue #196) only what came since then counts.
        let came = updated.map_or(!seed.marked_complete && seed.downloaded_total > 0, |u| u.came);
        let just_done = seed.kind == Kind::Intake && seed.finished_unix.is_none() && came;
        let mut queued = false;
        if seed.finished_unix.is_none() {
            seed.finished_unix = Some(at_unix);
            changed = true;
            // Issue #137: only what was downloaded is worth a second look.
            seed.check_due = check_again && seed.kind == Kind::Intake && seed.came_since_check;
            seed.done_due = just_done && seed.check_due;
            // Files kept apart (`Seed::split`) come into its folder then too. A folder
            // pointed at by hand stays where it is, and so does what was complete before an update.
            let stays = seed.folder_by_hand || updated.is_some_and(|u| u.was_complete);
            let moves = (move_done_to && !stays)
                || seed.final_folder.is_some()
                || seed.split.is_some();
            if seed.kind == Kind::Intake && moves {
                seed.move_due = true;
                seed.done_due = just_done;
                // Reported done after the move (`report_done`), so what runs on
                // completion finds the files where they stay.
                self.waits_to_move(&seed.info_hash);
                self.pending_moves.lock().push_back(PendingMove {
                    hash: seed.info_hash.clone(),
                    from: seed.folder.clone(),
                    finished_unix: at_unix,
                    done_event: just_done,
                });
                queued = true;
            }
        } else if let Some(finished_unix) = seed.finished_unix
            && (seed.final_folder.is_some() || seed.move_due || seed.split.is_some())
            && !self.move_waits(&seed.info_hash, finished_unix)
            && self.final_move_due(&seed.info_hash, first_look)
        {
            // Finished before the program stopped, and not moved yet; or its move
            // failed and is tried again.
            if seed.done_due {
                self.waits_to_move(&seed.info_hash);
            }
            if motw && seed.move_due && first_look {
                // It waited for the move too.
                self.motw_due(seed);
            }
            self.pending_moves.lock().push_back(PendingMove {
                hash: seed.info_hash.clone(),
                from: seed.folder.clone(),
                finished_unix,
                done_event: seed.done_due,
            });
            queued = true;
        }
        let say = if !seed.check_due {
            just_done && !queued
        } else if seed.came_since_check {
            // Its check has not begun: just completed, or the program stopped before it could.
            self.check_completed(&seed.info_hash);
            false
        } else if !checked {
            false
        } else {
            // Every piece was read since it completed, and is good.
            seed.check_due = false;
            changed = true;
            // A move that still waits says it at its end, when the files are where they stay.
            let moves = queued || seed.finished_unix.is_some_and(|at| self.move_waits(&seed.info_hash, at));
            !moves && std::mem::take(&mut seed.done_due)
        };
        if say {
            telemetry.record_event(
                EventKind::DownloadDone,
                Some(seed),
                "Download complete",
            );
        }
        changed
    }

    pub(super) fn flush_sample(&self) {
        let local = chrono::Local::now();
        let (sample, detail) = self.telemetry.lock().tick_at(local.timestamp_millis().max(0) as u64);
        let mut store = self.store.lock();
        let day = store
            .daily
            .entry(local.format("%Y-%m-%d").to_string())
            .or_default();
        day.add_traffic(
            sample.up,
            sample.down,
            detail.air,
            chrono::Timelike::hour(&local),
            detail.peers,
        );
        store.trim_daily();
    }

    pub(super) async fn save(&self) -> anyhow::Result<()> {
        self.save_list().await?;
        self.save_events().await;
        Ok(())
    }

    /// The journal is on the disk after this, or written again with the next change or second: that it
    /// could not be written now (an antivirus holds the file) fails no command that worked.
    pub(super) async fn save_events(&self) {
        if self.telemetry.lock().is_unsaved() {
            let _ = self.write_events().await;
        }
    }

    /// On a thread that may wait for the disk.
    fn write_events(&self) -> JoinHandle<()> {
        let telemetry = self.telemetry.clone();
        tokio::task::spawn_blocking(move || {
            if let Err(e) = crate::telemetry::save_events(&telemetry) {
                tracing::warn!("Could not save events.json: {e:#}");
            }
        })
    }

    /// Writes the chart's long history; blocks, so never on the tick.
    pub(super) fn save_trend(&self) {
        let _file = self.trend_file.lock();
        let trend = self.telemetry.lock().trend();
        if let Err(e) = trend.save(&self.data_dir) {
            tracing::warn!("Could not save speeds.json: {e:#}");
        }
    }

    pub(super) async fn save_logged(&self) {
        if let Err(e) = self.save().await {
            tracing::warn!("{e:#}");
        }
    }
}

/// What `Shared::whole_now` goes by, besides the record.
struct Whole {
    first_look: bool,
    /// None of its files waits for its check.
    checked: bool,
    /// "Check every download again when it completes" is on.
    check_again: bool,
    move_done_to: bool,
    motw: bool,
}

/// What a check that is over is told as. `unproven`: how many pieces are all that is missing and
/// could not be hashed, for want of the bytes of files left out (issue #54).
fn check_text(unproven: u32) -> String {
    let done = "File check complete";
    if unproven == 0 {
        return done.to_owned();
    }
    // No ": " in it: the window translates it link by link.
    format!(
        "{done}. Everything that could be checked is fine. Pieces that could not be checked {unproven}, \
         because they also hold bytes of files that are not downloaded and not on the disk. They will \
         be downloaded again. If you know that your files are whole, choose \"Mark as complete\""
    )
}

/// Something of its chosen files is missing: a finished one is so no more, and one whose files are
/// not there at all waits for the user (`again.rs`). Whether its record changed.
fn not_whole_now(
    seed: &mut Seed,
    handle: &ManagedTorrent,
    telemetry: &mut Telemetry,
    metadata: &HashMap<String, Arc<Metainfo>>,
    stats: &TorrentStats,
) -> bool {
    let others = handle.other_files().filter(|_| seed.found_part.is_none());
    if (seed.finished_unix.is_some() || others.is_some())
        && seed.kind == Kind::Intake
        && let Some(meta) = metadata.get(&seed.info_hash)
        && let Some(found) = (match &others {
            Some(others) => Some(again::beside_others(seed, meta, &stats.file_progress, others)),
            None => again::not_its_files(seed, meta, &stats.file_progress),
        })
    {
        if let Some(others) = &others {
            telemetry.record_event(EventKind::TorrentError, Some(seed), &again::others_text(meta, others));
        }
        let text = format!("Files in {}: {}", found.folder.display(), found.summary());
        telemetry.record_event(EventKind::CheckDone, Some(seed), &text);
        seed.found_part = Some(found);
        seed.forced = false;
        seed.set_pause_reason(Some(PauseReason::Manual));
    }
    if others.is_some() {
        // Put there since it was added: not to be offered for the bin with it.
        seed.only_ours = false;
    }
    let mut changed = seed.finished_unix.take().is_some() || others.is_some();
    (seed.move_due, seed.done_due, seed.check_due) = (false, false, false);
    if seed.pause_reason == Some(PauseReason::Ratio) {
        seed.set_pause_reason(None);
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A starting session holds `op_lock` while it attaches its list, minutes on thousands of
    /// torrents. The once-a-second look must not wait for it: it stood in the loop that
    /// publishes, and the window and the Web API saw nothing new all that time (issue #11).
    #[tokio::test]
    async fn the_look_does_not_wait_for_a_long_start() {
        let dir = tempfile::tempdir().unwrap();
        let engine = offline_in(dir.path());
        let sh = engine.shared.clone();
        let _start = sh.op_lock.lock().await;
        sh.wait_for_load((0..3163).map(|i| i.to_string()).collect());
        for i in 0..7 {
            sh.loaded(&i.to_string());
        }
        tokio::time::timeout(Duration::from_secs(5), sh.tick())
            .await
            .expect("the look waited for the start");
        let startup = engine.snapshot().startup.clone().unwrap();
        assert_eq!((startup.step, startup.done, startup.total), (StartupStep::Loading, 7, 3163));
    }

    /// Issue #63: with thousands of torrents their rows take a while, and a command does not wait for them.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_command_does_not_wait_for_the_rows_of_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let engine = offline_in(dir.path());
        let sh = engine.shared.clone();
        // Whoever makes the rows needs these, and gets them when this test lets go.
        let held = sh.peer_upload_samples.lock();
        let tick = tokio::spawn({
            let sh = sh.clone();
            async move { sh.tick().await }
        });
        // Its look is over once the chart has its second.
        let looked = || sh.telemetry.lock().sample().is_some();
        for _ in 0..500 {
            if looked() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let free = (0..500).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            sh.op_lock.try_lock().is_ok()
        });
        assert!(free && !tick.is_finished(), "the lock of the commands is held for the rows");
        drop(held);
        tick.await.unwrap();
    }

    /// Issue #87: the disk does not answer while events.json is written. The look of each second goes on and lets go of
    /// `op_lock`; who has to know that the journal is saved, as the end of the process does, waits for the last of it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_journal_on_its_way_to_the_disk_holds_nobody_up() {
        let dir = tempfile::tempdir().unwrap();
        let engine = offline_in(dir.path());
        let sh = engine.shared.clone();
        let disk = crate::store::stalled::Stalled::writes_of(&dir.path().join("events.json"));
        let look = async || {
            let look = tokio::time::timeout(Duration::from_secs(10), sh.tick()).await;
            look.expect("the look waited for the disk");
            assert!(sh.op_lock.try_lock().is_ok());
        };
        sh.link_event(EventKind::AdapterLost, Kind::Air, "gone");
        look().await;
        disk.wait_for_a_write();
        sh.link_event(EventKind::AdapterBack, Kind::Air, "back");
        look().await;
        assert_eq!(engine.events().len(), 2);
        let last = tokio::spawn({
            let sh = sh.clone();
            async move { sh.save().await }
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!last.is_finished(), "the journal is not on the disk yet");
        drop(disk);
        last.await.unwrap().unwrap();
        let saved = Telemetry::load(dir.path()).unwrap().events();
        let texts: Vec<_> = saved.iter().map(|e| e.text.as_str()).collect();
        assert_eq!(texts, ["back", "gone"]);
    }
}
