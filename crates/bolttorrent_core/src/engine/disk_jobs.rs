//! Issue #181: what the program does with the disk now, and what waits for it. The list is made when
//! somebody asks, out of the state the engine works by (`moving`, `deleting`, the line of checks, …), so it
//! cannot say anything else than that does. Each lock is taken alone and for a copy, but in `look_up`, which
//! takes the list and the metadata as the snapshot does, and in `check_line`. The disk is not asked, nor `op_lock`.

use super::*;
use crate::disk_jobs::{DiskJob, JobCounts, JobKind, JobState, JobUnit, WaitsFor};

/// A job as the engine's state has it, before the list is asked for names and folders.
struct Draft {
    job: DiskJob,
    /// The file under way, by index.
    index: Option<usize>,
    /// `to` is where the download goes; its own folder comes into that.
    to_base: bool,
}

/// Its place in the list: what runs, then what has its turn, then what waits for something else.
fn rank(state: JobState) -> (u8, u32) {
    match state {
        JobState::Running => (0, 0),
        JobState::Queued { place } => (1, place),
        JobState::Waiting(_) => (2, 0),
    }
}

impl Draft {
    fn new(kind: JobKind, hash: &str, state: JobState) -> Self {
        let word = match kind {
            JobKind::Reserving => "reserve",
            // One torrent has one of these at a time, and it is one job from the line to its end.
            JobKind::Moving | JobKind::MovingBack => "move",
            JobKind::Deleting => "delete",
            JobKind::DeletingFiles => "delete-files",
            JobKind::DeletingOriginals => "delete-originals",
            JobKind::Checking => "check",
            JobKind::CheckingFiles => "check-files",
            JobKind::CheckingFolder => "check-folder",
            JobKind::Renaming => "rename",
            JobKind::MovingParts => "move-parts",
            JobKind::Creating => "create",
        };
        Self {
            job: DiskJob {
                id: format!("{word}-{hash}"),
                kind,
                state,
                info_hash: Some(hash.to_owned()),
                name: None,
                listed: false,
                folder: None,
                to: None,
                file: None,
                files: None,
                unit: match kind {
                    JobKind::Deleting | JobKind::DeletingFiles | JobKind::DeletingOriginals | JobKind::Renaming => {
                        JobUnit::Files
                    }
                    _ => JobUnit::Bytes,
                },
                done: 0,
                total: 0,
                since: None,
                moved: None,
                at_once: false,
                note: None,
            },
            index: None,
            to_base: false,
        }
    }

    fn running(kind: JobKind, hash: &str) -> Self {
        Self::new(kind, hash, JobState::Running)
    }

    fn waiting(kind: JobKind, hash: &str, what: WaitsFor) -> Self {
        Self::new(kind, hash, JobState::Waiting(what))
    }

    fn paced(mut self, pace: &Pace) -> Self {
        let at = pace.at();
        let job = &mut self.job;
        (job.done, job.total) = (at.done.min(at.total), at.total);
        (job.moved, job.file, job.at_once) = (at.moved, at.file, at.at_once);
        job.since = Some(at.began.unwrap_or(at.made));
        if let Some((from, to)) = at.way {
            (job.folder, job.to) = (Some(from), Some(to));
        }
        self
    }

    fn at_work(mut self, work: librqbit::DiskWork) -> Self {
        let job = &mut self.job;
        (job.done, job.total) = (work.done.min(work.total), work.total);
        (job.since, job.moved, job.at_once) = (Some(work.since), work.moved, work.at_once);
        self.index = work.file;
        self
    }
}

fn place(at: usize) -> JobState {
    JobState::Queued { place: u32::try_from(at + 1).unwrap_or(u32::MAX) }
}

impl Engine {
    /// What is done with the disk now, and what waits for it: what runs, the longest first, then what has
    /// its turn, each line in its order, then what waits for something else.
    pub fn disk_jobs(&self) -> Vec<DiskJob> {
        self.shared.disk_jobs()
    }

    /// How many `disk_jobs` has, without names and folders.
    pub fn disk_job_counts(&self) -> JobCounts {
        JobCounts::of(self.shared.disk_work().iter().map(|d| d.job.state))
    }
}

impl Shared {
    pub(super) fn disk_jobs(&self) -> Vec<DiskJob> {
        let mut drafts = self.disk_work();
        if drafts.is_empty() {
            return Vec::new();
        }
        self.look_up(&mut drafts);
        let mut jobs: Vec<DiskJob> = drafts.into_iter().map(|d| d.job).collect();
        for job in &mut jobs {
            if let (Some(file), Some(folder)) = (&job.file, &job.folder)
                && let Ok(inside) = file.strip_prefix(folder)
            {
                job.file = Some(inside.to_owned());
            }
        }
        jobs.sort_by(|a, b| {
            // One that nobody noted the time of goes last of its kind.
            let key = |j: &DiskJob| (rank(j.state).0, j.kind_line(), rank(j.state).1, j.since.is_none(), j.since);
            key(a).cmp(&key(b)).then_with(|| a.id.cmp(&b.id))
        });
        jobs
    }

    /// Every job, each once, in no order.
    fn disk_work(&self) -> Vec<Draft> {
        let mut jobs = Vec::new();
        self.sessions_at_work(&mut jobs);
        self.files_on_their_way(&mut jobs);
        for work in self.works.now() {
            let kind = match work.what {
                What::MoveFiles | What::MoveExtras => JobKind::Moving,
                What::DeleteFiles => JobKind::DeletingFiles,
                What::DeleteLink => JobKind::Deleting,
                What::Rename => JobKind::Renaming,
                What::MoveParts => JobKind::MovingParts,
            };
            let mut draft = Draft::running(kind, &work.hash).paced(&work.pace);
            draft.job.name.clone_from(&work.name);
            draft.job.files = work.files.and_then(|n| u32::try_from(n).ok());
            match work.what {
                What::DeleteLink => draft.job.to = None,
                What::MoveExtras => draft.job.unit = JobUnit::Files,
                // Too short to be counted, and nothing says how far it is.
                What::Rename | What::MoveParts => draft.job.at_once = true,
                _ => {}
            }
            jobs.push(draft);
        }
        if let Some(c) = &*self.creating.lock() {
            let mut draft = Draft::running(JobKind::Creating, "");
            (draft.job.done, draft.job.total) = c.progress.get();
            (draft.job.since, draft.job.moved) = (Some(c.since), c.progress.moved());
            draft.job.id = "create".into();
            draft.job.info_hash = None;
            draft.job.name = c.path.file_name().map(|n| n.to_string_lossy().into_owned());
            draft.job.folder = Some(c.path.clone());
            draft.job.to = Some(c.output.clone());
            jobs.push(draft);
        }
        if self.shutdown.is_cancelled() {
            // The program ends when these do. Whatever waited is taken up at the next start.
            jobs.retain(|d| d.job.state == JobState::Running);
        } else {
            self.what_waits(&mut jobs);
        }
        // Two looks a moment apart may both have seen one: what runs was looked at first.
        let mut seen = HashSet::new();
        jobs.retain(|d| seen.insert(d.job.id.clone()));
        jobs
    }

    /// What the torrents in the sessions do, and the line of checks.
    fn sessions_at_work(&self, jobs: &mut Vec<Draft>) {
        let sessions = self.view.lock().sessions.clone();
        // Started, and in need of a place of the session after all: the next ones to read.
        let mut inside = Vec::new();
        for session in [sessions.air, sessions.intake].into_iter().flatten() {
            // Nothing but the busy ones is copied while the session is held.
            let (busy, wait) = session.with_torrents(|all| {
                let (mut busy, mut inside) = (Vec::new(), Vec::new());
                for (_, torrent) in all {
                    let (room, check) = torrent.disk_work();
                    if room.is_none() && check.is_none() {
                        if torrent.is_checking() && !torrent.looks_for_missing() {
                            inside.push(torrent.info_hash().as_string());
                        }
                        continue;
                    }
                    for (kind, work) in [(JobKind::Reserving, room), (JobKind::Checking, check)] {
                        if let Some(work) = work {
                            let hash = torrent.info_hash().as_string();
                            busy.push(Draft::running(kind, &hash).at_work(work));
                        }
                    }
                }
                (busy, inside)
            });
            jobs.extend(busy);
            inside.extend(wait);
        }
        // Chosen files go before everything else that waits (`checks_now`).
        let mut line = inside.len();
        for (at, hash) in inside.iter().enumerate() {
            jobs.push(Draft::new(JobKind::Checking, hash, place(at)));
        }
        for job in self.file_checks.all() {
            let (files, draft) = match job.disk_work() {
                Ok((files, work)) => (files, Draft::running(JobKind::CheckingFiles, &job.hash).at_work(work)),
                Err((files, asked_at)) => {
                    let mut draft = Draft::new(JobKind::CheckingFiles, &job.hash, place(line));
                    draft.job.since = Some(asked_at);
                    line += 1;
                    (files, draft)
                }
            };
            jobs.push(draft);
            if let Some(draft) = jobs.last_mut() {
                draft.job.files = Some(files);
            }
        }
        let (in_line, make_way) = self.waiting_checks();
        for (at, hash) in in_line.iter().enumerate() {
            jobs.push(Draft::new(JobKind::Checking, hash, place(line + at)));
        }
        for hash in &make_way {
            jobs.push(Draft::waiting(JobKind::Checking, hash, WaitsFor::ListOpening));
        }
    }

    /// Files that go to another folder or off the disk, and folders pointed at by hand.
    fn files_on_their_way(&self, jobs: &mut Vec<Draft>) {
        // `moving` after what says why a torrent is in it: that is there for a shorter time.
        let shares = self.move_shares.lock().clone();
        let verifying = self.verifying.lock().clone();
        let to_recover: HashMap<String, Arc<Pace>> =
            self.recoveries.lock().iter().map(|r| (r.hash().to_owned(), r.share())).collect();
        let held = self.held_moves.lock().clone();
        let moving = self.moving.lock().clone();
        let mut recoveries = Vec::new();
        for (hash, folder) in &moving {
            if let Some(held) = held.get(hash) {
                let waits = if held.away { WaitsFor::Drive } else { WaitsFor::User };
                let mut draft = Draft::waiting(JobKind::Moving, hash, waits);
                draft.job.note = Some(held.text.clone());
                draft.job.since = Some(held.since);
                if let Some((from, to)) = &held.way {
                    (draft.job.folder, draft.job.to) = (Some(from.clone()), Some(to.clone()));
                }
                jobs.push(draft);
            } else if let Some(check) = verifying.get(hash) {
                let mut draft = Draft::running(JobKind::CheckingFolder, hash);
                if let Some(work) = check.check.disk_work() {
                    draft = draft.at_work(work);
                }
                draft.job.folder = Some(folder.clone());
                jobs.push(draft);
            } else if let Some(share) = to_recover.get(hash).or_else(|| shares.get(hash)) {
                let is_back = share.is_recovery();
                if is_back && !share.has_begun() {
                    recoveries.push((hash.clone(), share.clone()));
                    continue;
                }
                let kind = if is_back { JobKind::MovingBack } else { JobKind::Moving };
                jobs.push(Draft::running(kind, hash).paced(share));
            }
        }
        recoveries.sort_by_key(|(_, share)| share.number);
        for (at, (hash, share)) in recoveries.into_iter().enumerate() {
            jobs.push(Draft::new(JobKind::MovingBack, &hash, place(at)).paced(&share));
        }

        let mut deleting: Vec<(String, placing::Going)> = {
            let all = self.deleting.lock();
            // What a download kept apart is a part of the same job.
            all.iter().filter(|(k, _)| !k.contains('/')).map(|(k, g)| (k.clone(), g.clone())).collect()
        };
        deleting.sort_by_key(|(_, going)| going.pace.number);
        let mut waits = 0;
        for (hash, going) in deleting {
            let state = if going.pace.has_begun() {
                JobState::Running
            } else {
                waits += 1;
                place(waits - 1)
            };
            let mut draft = Draft::new(JobKind::Deleting, &hash, state).paced(&going.pace);
            draft.job.name = Some(going.name);
            draft.job.folder = Some(going.folder);
            jobs.push(draft);
        }
    }

    /// Finished downloads that wait for their move, and what did not work or was cut off.
    fn what_waits(&self, jobs: &mut Vec<Draft>) {
        let now = Instant::now();
        let shares = self.move_shares.lock().clone();
        let moving = self.moving.lock().clone();
        // `run_pending_moves` takes them out of the first into the second, and may do so in between: then
        // one is in both.
        let pending: Vec<String> = self.pending_moves.lock().iter().map(|p| p.hash.clone()).collect();
        let mut line = self.moving_soon.lock().clone();
        line.extend(pending);
        let mut queued = HashSet::new();
        line.retain(|hash| !moving.contains_key(hash) && queued.insert(hash.clone()));
        for (at, hash) in line.iter().enumerate() {
            let mut draft = Draft::new(JobKind::Moving, hash, place(at));
            draft.job.since = shares.get(hash).map(|s| s.at().made);
            draft.to_base = true;
            jobs.push(draft);
        }
        let busy = |hash: &str| queued.contains(hash) || moving.contains_key(hash);

        let failed: Vec<(String, Instant)> = {
            let failures = self.move_failures.lock();
            failures.iter().filter(|(_, (at, _))| *at > now).map(|(h, (at, _))| (h.clone(), *at)).collect()
        };
        for (hash, at) in failed.into_iter().filter(|(hash, _)| !busy(hash)) {
            let still_due = self.seed(&hash).is_ok_and(|s| {
                s.finished_unix.is_some() && (s.final_folder.is_some() || s.move_due || s.split.is_some())
            });
            if still_due {
                let mut draft = Draft::waiting(JobKind::Moving, &hash, WaitsFor::NextTry(Some(at)));
                draft.to_base = true;
                jobs.push(draft);
            }
        }
        for (hash, file, at) in self.placing.files.failed(now) {
            let seed = self.seed(&hash);
            let still_due =
                seed.is_ok_and(|s| s.finished_unix.is_none() && (s.split.is_some() || s.final_folder.is_some()));
            if still_due && !busy(&hash) {
                let mut draft = Draft::waiting(JobKind::Moving, &hash, WaitsFor::NextTry(Some(at)));
                if let Some(file) = file {
                    draft.job.id = format!("move-{file}-{hash}");
                    draft.job.files = Some(1);
                }
                (draft.index, draft.to_base) = (file, true);
                jobs.push(draft);
            }
        }
        for (hash, at, note) in self.placing.files.originals_left() {
            let mut draft = Draft::waiting(JobKind::DeletingOriginals, &hash, WaitsFor::NextTry(Some(at)));
            draft.job.note = note;
            jobs.push(draft);
        }

        let to_follow: Vec<String> = {
            let store = self.store.lock();
            store.seeds.iter().filter(|s| s.follow_due).map(|s| s.info_hash.clone()).collect()
        };
        for hash in to_follow {
            // The job it waits for has the plain name.
            let mut draft = Draft::waiting(JobKind::Moving, &hash, WaitsFor::OtherJob);
            draft.job.id = format!("move-next-{hash}");
            jobs.push(draft);
        }
        for hash in self.placing.checks_after_moves() {
            if moving.contains_key(&hash) {
                jobs.push(Draft::waiting(JobKind::Checking, &hash, WaitsFor::OtherJob));
            }
        }

        let cut_off: Vec<String> = {
            let drops = self.drops.lock();
            let left = |state: &drop_files::DropState| *state == drop_files::DropState::Left;
            drops.iter().filter(|(_, s)| left(s)).map(|(hash, _)| hash.clone()).collect()
        };
        for hash in cut_off {
            let mut draft = Draft::waiting(JobKind::DeletingFiles, &hash, WaitsFor::Drive);
            draft.job.note = self.seed_errors.lock().get(&hash).cloned();
            jobs.push(draft);
        }
        // One under way is there already, by the same id.
        let left_names: Vec<String> = self.left_names.lock().iter().cloned().collect();
        for hash in left_names {
            let mut draft = Draft::waiting(JobKind::Renaming, &hash, WaitsFor::NextTry(None));
            draft.job.note = self.seed_errors.lock().get(&hash).cloned();
            jobs.push(draft);
        }
    }

    /// What the list knows of the torrents: their names, their folders and the names of their files.
    fn look_up(&self, drafts: &mut [Draft]) {
        let mut of: HashMap<String, Vec<&mut Draft>> = HashMap::new();
        for draft in drafts {
            if let Some(hash) = &draft.job.info_hash {
                of.entry(hash.clone()).or_default().push(draft);
            }
        }
        if of.is_empty() {
            return;
        }
        let store = self.store.lock();
        let metadata = self.metadata.lock();
        let settings = &store.settings;
        for seed in &store.seeds {
            let Some(drafts) = of.remove(&seed.info_hash) else { continue };
            let meta = metadata.get(&seed.info_hash);
            for Draft { job, index, to_base } in drafts {
                if job.kind == JobKind::Deleting {
                    // The torrent was added again, and these are the files of the one before.
                    continue;
                }
                job.name = Some(seed.shown_name().to_owned());
                job.listed = true;
                if let Some(index) = *index {
                    let file = meta.and_then(|m| m.files.iter().find(|f| f.index == index).map(|f| m.own_path(f)));
                    job.file = file.map(|path| path.iter().collect());
                    job.folder.get_or_insert_with(|| seed.file_folder(index).to_owned());
                }
                job.folder.get_or_insert_with(|| seed.folder.clone());
                match job.kind {
                    JobKind::Moving if job.state == JobState::Waiting(WaitsFor::OtherJob) => {
                        job.to = placing::auto_folder(settings, seed.category.as_deref())
                            .map(|base| seed.content_in(meta.is_some_and(|m| m.multi_file), &base));
                    }
                    _ => {}
                }
                if *to_base {
                    let base = seed.done_folder(settings);
                    job.to = Some(match base {
                        Some(base) => seed.content_in(meta.is_some_and(|m| m.multi_file), &base),
                        None => seed.folder.clone(),
                    });
                }
            }
        }
    }
}

impl DiskJob {
    /// Those that wait for one another stand together.
    fn kind_line(&self) -> u8 {
        match (self.state, self.kind) {
            (JobState::Running, _) => 0,
            (_, JobKind::MovingBack) => 1,
            (_, JobKind::Moving) => 2,
            (_, JobKind::Checking | JobKind::CheckingFiles | JobKind::CheckingFolder) => 3,
            (_, JobKind::Deleting) => 4,
            _ => 5,
        }
    }
}

#[cfg(test)]
#[path = "disk_jobs_tests.rs"]
mod tests;
