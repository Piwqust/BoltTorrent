//! One line of checks for the whole program (issues #6, #10, #17). The files of at most
//! `Behaviour::max_checking` torrents are read at once, downloads and Air together: a hard disk
//! read by several checks at once seeks between them, and a check of a big torrent takes hours.
//! The free places go first to what the user asked for, then to Air (seeding through the VPN
//! starts first, as at a start, #11), then to the downloads with a saved bitfield (a short
//! sample: they seed again within minutes), then to the full checks in the order of the list.
//! Each network's turn comes: Air's list is the user's own releases, and asked checks are the
//! ones the user just asked for. A check under way is never paused for another: it would start
//! again from the first piece.
//!
//! Only the count and the order are shared: each session starts its own torrents, in its own
//! network, when the queue decides for that session (`Shared::reconcile`).

use super::*;

/// A torrent waiting for its check, as `checks_to_start` sees it.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct CheckWait {
    /// The user asked for it: added, rechecked, started or "Check first".
    pub(super) asked: bool,
    /// Air's: its check comes before the downloads' own.
    pub(super) air: bool,
    /// It has a saved bitfield: its check reads a sample, not every piece.
    pub(super) sample: bool,
    /// Its bitfield was confirmed in this run: it reads nothing and takes no check.
    pub(super) trusted: bool,
}

/// Which of the waiting torrents (indices, in the order of the line) start their check now, with
/// `running` checks under way and at most `max` at once: every trusted one, then the free places to
/// the ones the user asked for, then to Air's, then to the short checks, then to the full ones.
pub(super) fn checks_to_start(waiting: &[CheckWait], running: usize, max: usize) -> Vec<usize> {
    let mut start: Vec<usize> = (0..waiting.len()).filter(|&i| waiting[i].trusted).collect();
    let mut rest: Vec<usize> = (0..waiting.len()).filter(|&i| !waiting[i].trusted).collect();
    // Stable: within a class the order of the line stays.
    rest.sort_by_key(|&i| (!waiting[i].asked, !waiting[i].air, !waiting[i].sample));
    start.extend(rest.into_iter().take(max.saturating_sub(running)));
    start
}

/// Whether a torrent waits for its check to be started: added with the check deferred, or paused
/// before its check began (a check paused midway has ended and waits again).
fn waits_for_check(handle: &ManagedTorrent) -> bool {
    !handle.is_checking()
        && handle.with_state(|s| matches!(s, ManagedTorrentState::Initializing(_)))
}

/// A torrent in the line of checks.
struct Waiting {
    kind: Kind,
    hash: String,
    handle: Arc<ManagedTorrent>,
    /// Paused by someone, its files to be checked all the same (`Shared::paused_checks`): it
    /// stays paused after its check. Otherwise the queue lets it run and the check comes first.
    paused: bool,
    wait: CheckWait,
}

impl Shared {
    /// Of the torrents of `kind` the queue lets run (`resume`), the ones that still have to check
    /// their files start as checks become free; the others go as they are. Paused ones whose
    /// check is wanted all the same start theirs here too. A place the line gives to the other
    /// session is left free for it: its own `reconcile` takes it, in the same tick.
    pub(super) fn queue_checks(
        &self,
        kind: Kind,
        session: &Arc<Session>,
        resume: Vec<(Seed, Arc<ManagedTorrent>)>,
        max: usize,
    ) -> Vec<(Seed, Arc<ManagedTorrent>)> {
        let (checks, mut go): (Vec<_>, Vec<_>) =
            resume.into_iter().partition(|(_, h)| waits_for_check(h));
        let (line, running) = self.check_line(kind, session);
        if line.is_empty() {
            return go;
        }
        let waits: Vec<CheckWait> = line.iter().map(|w| w.wait).collect();
        let chosen: Vec<&Waiting> = checks_to_start(&waits, running, max)
            .into_iter()
            .map(|i| &line[i])
            .filter(|w| w.kind == kind)
            .collect();
        if chosen.is_empty() {
            return go;
        }
        {
            // Their checks begin now: wanted while paused no more.
            let mut paused_checks = self.paused_checks.lock();
            for w in &chosen {
                paused_checks.remove(&w.hash);
            }
        }
        for w in chosen.iter().filter(|w| w.paused) {
            match session.check_paused(&w.handle) {
                Ok(()) => {
                    let mut telemetry = self.telemetry.lock();
                    telemetry.observed.entry(w.hash.clone()).or_default().checking = true;
                }
                Err(e) => tracing::warn!("Could not start the check of {}: {e:#}", w.hash),
            }
        }
        let start: HashSet<&str> = chosen
            .iter()
            .filter(|w| !w.paused)
            .map(|w| w.hash.as_str())
            .collect();
        go.extend(
            checks
                .into_iter()
                .filter(|(seed, _)| start.contains(seed.info_hash.as_str())),
        );
        go
    }

    /// Every torrent of both sessions that waits for its check, in the order of the line, and
    /// how many checks are under way in both (the trusted ones read nothing and are not counted).
    /// `kind`'s session is `session`: a starting one is not published yet.
    fn check_line(&self, kind: Kind, session: &Arc<Session>) -> (Vec<Waiting>, usize) {
        let sessions = self.view.lock().sessions.clone();
        let session_of = |k: Kind| {
            if k == kind {
                Some(session)
            } else {
                sessions.get(k)
            }
        };
        let verified = self.verified.lock().clone();
        let trusted_ids: HashSet<Id20> = verified
            .keys()
            .filter_map(|h| Id20::from_str(h).ok())
            .collect();
        let mut running = 0;
        let mut waiting: [HashMap<Id20, Arc<ManagedTorrent>>; 2] = Default::default();
        for (at, k) in [Kind::Air, Kind::Intake].into_iter().enumerate() {
            let Some(s) = session_of(k) else { continue };
            let (under_way, waits) = s.with_torrents(|all| {
                let mut under_way = 0;
                let mut waits = HashMap::new();
                for (_, t) in all {
                    if t.is_checking() {
                        under_way += usize::from(!trusted_ids.contains(&t.info_hash()));
                    } else if waits_for_check(t) {
                        waits.insert(t.info_hash(), t.clone());
                    }
                }
                (under_way, waits)
            });
            running += under_way;
            waiting[at] = waits;
        }
        // A folder pointed at by hand is read outside the sessions (`relocate.rs`): it starts at
        // once, as the user asked, and takes a place in the line while it reads.
        running += self.verifying.lock().len();
        if waiting.iter().all(HashMap::is_empty) {
            return (Vec::new(), running);
        }
        let unloaded = self.unloaded();
        let first = self.check_first.lock().clone();
        let fastresume = self.has_fastresume.lock().clone();
        let paused_checks = self.paused_checks.lock().clone();
        let mut line = Vec::new();
        let store = self.store.lock();
        let errors = self.seed_errors.lock();
        let telemetry = self.telemetry.lock();
        for (at, k) in [Kind::Air, Kind::Intake].into_iter().enumerate() {
            if waiting[at].is_empty() {
                continue;
            }
            let mut seeds: Vec<&Seed> = store
                .seeds
                .iter()
                .filter(|s| s.kind == k && !unloaded.contains(&s.info_hash))
                .collect();
            match k {
                // As the queue of downloads has them (`reconcile`).
                Kind::Intake => seeds.sort_by_key(|s| (s.finished_unix.is_some(), s.queue_pos)),
                // The ones that seed once checked before the paused ones.
                Kind::Air => seeds.sort_by_key(|s| s.paused),
            }
            for seed in seeds {
                let hash = &seed.info_hash;
                let Some(handle) = Id20::from_str(hash).ok().and_then(|id| waiting[at].get(&id))
                else {
                    continue;
                };
                let errored = errors.contains_key(hash)
                    || telemetry.observed.get(hash).is_some_and(|o| o.errored);
                // As `reconcile` decides: let run, or paused with its check wanted.
                let paused = match (seed.paused, handle.is_paused()) {
                    _ if errored => continue,
                    (false, true) => false,
                    (true, true) if paused_checks.contains(hash) => true,
                    _ => continue,
                };
                line.push(Waiting {
                    kind: k,
                    hash: hash.clone(),
                    handle: handle.clone(),
                    paused,
                    wait: CheckWait {
                        asked: first.contains(hash),
                        air: k == Kind::Air,
                        sample: fastresume.contains(hash),
                        trusted: verified.get(hash).is_some_and(|f| *f == seed.folder),
                    },
                });
            }
        }
        (line, running)
    }
}

#[cfg(test)]
mod tests {
    use librqbit::SessionPersistenceConfig;

    use super::*;

    /// The free checks go to what the user asked for, then to Air, then to the short checks of
    /// downloads with a saved bitfield, then to the full ones in the list's order; trusted ones
    /// take none, and a running check is never made room for (issues #6, #10, #17).
    #[test]
    fn checks_start_in_the_users_order_and_never_more_than_the_limit() {
        let w = |asked, sample, trusted| CheckWait {
            asked,
            air: false,
            sample,
            trusted,
        };
        let full = w(false, false, false);
        let short = w(false, true, false);
        let asked = w(true, false, false);
        let trusted = w(false, false, true);
        let waiting = [full, short, full, asked, trusted, short];
        assert_eq!(checks_to_start(&waiting, 0, 3), [4, 3, 1, 5]);
        assert_eq!(checks_to_start(&waiting, 1, 3), [4, 3, 1]);
        // Every place taken: only the trusted one goes; more running than the limit (the
        // setting was lowered) is no reason to stop any.
        assert_eq!(checks_to_start(&waiting, 3, 3), [4]);
        assert_eq!(checks_to_start(&waiting, 5, 3), [4]);
        assert_eq!(checks_to_start(&[full, full, full], 0, 2), [0, 1]);
        assert!(checks_to_start(&[], 0, 3).is_empty());
        // Air's go after the asked ones and before every download's own check.
        let air = CheckWait {
            air: true,
            ..full
        };
        let waiting = [short, full, air, asked, air];
        assert_eq!(checks_to_start(&waiting, 0, 1), [3]);
        assert_eq!(checks_to_start(&waiting, 0, 3), [3, 2, 4]);
        assert_eq!(checks_to_start(&waiting, 0, 5), [3, 2, 4, 0, 1]);
    }

    fn offline(root: &Path) -> Engine {
        let config = Config {
            data_dir: Some(root.join("state")),
            ..Config::default()
        };
        let probe = Arc::new(crate::SystemProbe::new(config.interface.clone()));
        Engine::start_offline(config, probe, tokio::runtime::Handle::current()).unwrap()
    }

    /// A session whose checks never get a slot of its own: a check once started stays under way
    /// (`is_checking`) until its torrent is taken out, so a test sees which ones the engine
    /// started and how many. No ports, no DHT.
    async fn stuck_session(root: &Path, name: &str) -> Arc<Session> {
        Session::new_with_opts(
            root.join(name),
            SessionOptions {
                fastresume: true,
                disable_persistence_restore: true,
                persistence: Some(SessionPersistenceConfig::Json {
                    folder: Some(root.join("state").join(name)),
                }),
                listen: None,
                concurrent_init_limit: Some(0),
                ..Default::default()
            },
        )
        .await
        .unwrap()
    }

    /// A torrent of one 4-byte file `<name>` in `root/<folder>`, put into the list as `kind`.
    fn listed(engine: &Engine, root: &Path, kind: Kind, name: &str, id: u8) -> Seed {
        let mut bytes = format!(
            "d4:infod6:lengthi4e4:name{}:{name}12:piece lengthi16384e6:pieces20:",
            name.len()
        )
        .into_bytes();
        bytes.extend([id; 20]);
        bytes.extend(b"ee");
        let torrent = root.join(format!("{id}.torrent"));
        std::fs::write(&torrent, &bytes).unwrap();
        let meta = Metainfo::parse(&bytes).unwrap();
        let folder = root.join(match kind {
            Kind::Air => "air",
            Kind::Intake => "in",
        });
        std::fs::create_dir_all(&folder).unwrap();
        let seed = Seed {
            info_hash: meta.info_hash.clone(),
            name: name.to_owned(),
            folder,
            torrent_file: torrent,
            kind,
            queue_pos: u32::from(id),
            ..Default::default()
        };
        let sh = &engine.shared;
        sh.metadata.lock().insert(seed.info_hash.clone(), Arc::new(meta));
        sh.store.lock().seeds.push(seed.clone());
        seed
    }

    /// Two stuck sessions, published as Intake's and Air's, and `max` checks at once.
    async fn two_sessions(engine: &Engine, root: &Path, max: u32) -> Sessions {
        let sh = &engine.shared;
        let sessions = Sessions {
            air: Some(stuck_session(root, "session").await),
            intake: Some(stuck_session(root, "session-intake").await),
        };
        sh.view.lock().sessions = sessions.clone();
        let mut store = sh.store.lock();
        store.settings.behaviour.max_checking = max;
        store.settings.max_active_downloads = 10;
        sessions
    }

    /// The names of the torrents whose check is under way, in both sessions.
    fn checking(engine: &Engine, sessions: &Sessions) -> Vec<String> {
        let sh = &engine.shared;
        let mut names: Vec<String> = sh
            .store
            .lock()
            .seeds
            .iter()
            .filter(|s| {
                torrent_handle(sessions.get(s.kind), &s.info_hash).is_some_and(|h| h.is_checking())
            })
            .map(|s| s.name.clone())
            .collect();
        names.sort();
        names
    }

    /// The queue decides for both sessions, Air first, as a tick does.
    async fn tick(engine: &Engine, sessions: &Sessions) {
        let sh = &engine.shared;
        for kind in [Kind::Air, Kind::Intake] {
            let session = sessions.get(kind);
            if let Some(s) = session {
                sh.collect(kind, s);
            }
            sh.reconcile(kind, session).await;
        }
    }

    /// Its check is over: the torrent leaves its session, its place in the line is free.
    async fn check_done(sessions: &Sessions, seed: &Seed) {
        let id = Id20::from_str(&seed.info_hash).unwrap();
        let session = sessions.get(seed.kind).unwrap();
        session.delete(TorrentIdOrHash::Hash(id), false).await.unwrap();
    }

    fn state(engine: &Engine, seed: &Seed) -> SeedState {
        engine.shared.publish();
        let snap = engine.snapshot();
        let row = snap.torrents.iter().find(|r| r.info_hash == seed.info_hash);
        row.unwrap().state.clone()
    }

    /// Issue #17: with one check at a time, one is under way in both sessions together, never
    /// more; the next goes to what the user asked for, then to Air (a paused one, checked as
    /// before, after the ones that seed), then to the downloads in their order. Air's torrents
    /// wait for their turn as downloads do, and say so.
    #[tokio::test]
    async fn one_check_at_a_time_in_both_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        let sh = engine.shared.clone();
        let sessions = two_sessions(&engine, root, 1).await;
        let d1 = listed(&engine, root, Kind::Intake, "d1", 1);
        let d2 = listed(&engine, root, Kind::Intake, "d2", 2);
        let a0 = listed(&engine, root, Kind::Air, "a0", 3);
        let a1 = listed(&engine, root, Kind::Air, "a1", 4);
        let a2 = listed(&engine, root, Kind::Air, "a2", 5);
        let paused = Some(PauseReason::Manual);
        sh.store.lock().find_mut(&a0.info_hash).unwrap().set_pause_reason(paused);
        let a0 = sh.seed(&a0.info_hash).unwrap();
        {
            let _guard = sh.op_lock.lock().await;
            for seed in [&d1, &d2, &a0, &a1, &a2] {
                sh.attach(sessions.get(seed.kind).unwrap(), seed, Vec::new(), false)
                    .await;
            }
            assert_eq!(checking(&engine, &sessions), [] as [&str; 0], "none before the queue");
            tick(&engine, &sessions).await;
        }
        assert_eq!(checking(&engine, &sessions), ["a1"], "Air first");
        assert_eq!(state(&engine, &a2), SeedState::CheckWaiting);
        assert_eq!(state(&engine, &d1), SeedState::CheckWaiting);

        check_done(&sessions, &a1).await;
        engine.check_first(vec![d2.info_hash.clone()]).await.unwrap();
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["d2"], "asked for, before Air");
        check_done(&sessions, &d2).await;
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["a2"]);
        check_done(&sessions, &a2).await;
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["a0"]);
        let handle = torrent_handle(sessions.get(Kind::Air), &a0.info_hash).unwrap();
        assert!(handle.is_paused(), "checked, it stays paused");
        assert_eq!(state(&engine, &a0), SeedState::Paused);
        // A download's turn comes; nothing waits for good.
        check_done(&sessions, &a0).await;
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["d1"]);
        // "Check first" takes Air's torrents too.
        engine.check_first(vec![a2.info_hash.clone()]).await.unwrap();
        for s in [&sessions.air, &sessions.intake].into_iter().flatten() {
            s.stop().await;
        }
    }

    /// Issue #17: the setting takes effect at the next look, without a restart; lowered, it stops
    /// no check under way (it would start again from the first piece).
    #[tokio::test]
    async fn the_limit_changes_without_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        let sh = engine.shared.clone();
        let sessions = two_sessions(&engine, root, 1).await;
        let seeds = [
            listed(&engine, root, Kind::Intake, "d1", 1),
            listed(&engine, root, Kind::Intake, "d2", 2),
            listed(&engine, root, Kind::Air, "a1", 3),
            listed(&engine, root, Kind::Air, "a2", 4),
        ];
        {
            let _guard = sh.op_lock.lock().await;
            for seed in &seeds {
                sh.attach(sessions.get(seed.kind).unwrap(), seed, Vec::new(), false)
                    .await;
            }
        }
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["a1"]);
        sh.store.lock().settings.behaviour.max_checking = 3;
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["a1", "a2", "d1"]);
        sh.store.lock().settings.behaviour.max_checking = 1;
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["a1", "a2", "d1"], "none stopped");
        check_done(&sessions, &seeds[2]).await;
        check_done(&sessions, &seeds[3]).await;
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["d1"], "one at a time again");
        check_done(&sessions, &seeds[0]).await;
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["d2"]);
        for s in [&sessions.air, &sessions.intake].into_iter().flatten() {
            s.stop().await;
        }
    }

    /// Issues #14 and #17: a folder pointed at by hand is read at once, outside the sessions, and
    /// takes a place in the line meanwhile: with one check at a time, the others wait for it.
    #[tokio::test]
    async fn a_folder_check_takes_a_place_in_the_line() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        let sh = engine.shared.clone();
        let sessions = two_sessions(&engine, root, 1).await;
        let d1 = listed(&engine, root, Kind::Intake, "d1", 1);
        let pointed = listed(&engine, root, Kind::Intake, "pointed", 2);
        let bytes = Bytes::from(std::fs::read(&pointed.torrent_file).unwrap());
        let job = Arc::new(relocate::Verifying {
            check: librqbit::ReadOnlyCheck::new(bytes, librqbit::NameRules::Utf8, |_, _| None)
                .unwrap(),
            files: Vec::new(),
        });
        // As `use_folder` holds it: out of its session, its folder being read.
        sh.moving.lock().insert(pointed.info_hash.clone(), root.join("found"));
        sh.verifying.lock().insert(pointed.info_hash.clone(), job);
        {
            let _guard = sh.op_lock.lock().await;
            sh.attach(sessions.get(Kind::Intake).unwrap(), &d1, Vec::new(), false)
                .await;
        }
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), [] as [&str; 0], "the folder's check first");
        assert_eq!(state(&engine, &d1), SeedState::CheckWaiting);
        sh.verifying.lock().remove(&pointed.info_hash);
        sh.moving.lock().remove(&pointed.info_hash);
        tick(&engine, &sessions).await;
        assert_eq!(checking(&engine, &sessions), ["d1"]);
        for s in [&sessions.air, &sessions.intake].into_iter().flatten() {
            s.stop().await;
        }
    }

    /// Issue #17: several torrents rechecked at once are checked one after another, the
    /// paused ones too: they stay paused, as before. Asked for all, Air's goes first, then the
    /// downloads in their order.
    #[tokio::test]
    async fn a_recheck_of_several_goes_one_at_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let engine = offline(root);
        let sh = engine.shared.clone();
        let sessions = two_sessions(&engine, root, 1).await;
        let d1 = listed(&engine, root, Kind::Intake, "d1", 1);
        let d2 = listed(&engine, root, Kind::Intake, "d2", 2);
        let d3 = listed(&engine, root, Kind::Intake, "d3", 3);
        let a1 = listed(&engine, root, Kind::Air, "a1", 4);
        for seed in [&d1, &d2, &a1] {
            sh.store
                .lock()
                .find_mut(&seed.info_hash)
                .unwrap()
                .set_pause_reason(Some(PauseReason::Manual));
        }
        let all = [&a1, &d1, &d2, &d3];
        let hashes = all.iter().map(|s| s.info_hash.clone()).collect();
        let batch = engine.recheck_many(hashes).await.unwrap();
        assert_eq!(batch.done.len(), 4, "{batch:?}");
        let handle = |s: &Seed| torrent_handle(sessions.get(s.kind), &s.info_hash).unwrap();
        for (i, seed) in all.iter().enumerate() {
            assert_eq!(checking(&engine, &sessions), [seed.name.as_str()]);
            // A paused one is checked and stays paused; the one the queue lets run, runs.
            let paused = seed.name != "d3";
            assert_eq!(handle(seed).is_paused(), paused, "{}", seed.name);
            assert_eq!(sh.seed(&seed.info_hash).unwrap().paused, paused);
            for later in &all[i + 1..] {
                assert!(!handle(later).is_checking(), "{}", later.name);
            }
            check_done(&sessions, seed).await;
            tick(&engine, &sessions).await;
        }
        assert_eq!(checking(&engine, &sessions), [] as [&str; 0]);
        for s in [&sessions.air, &sessions.intake].into_iter().flatten() {
            s.stop().await;
        }
    }
}
