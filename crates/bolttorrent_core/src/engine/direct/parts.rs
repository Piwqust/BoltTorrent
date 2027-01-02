//! A direct download over one connection or several (issue #226).
//!
//! The first answer begins the file. More connections are asked for while it runs, each for a part
//! of its own, and one that is done takes the further half of what would take longest (`share_out`).
//! The one that brings a part now gives its half away only when the answer for it is here and is of
//! the same file: a server that refuses costs nothing.
//!
//! No file is made of two versions of itself. Several connections run only where the server names the
//! version (a strong ETag, or the time of its last change), and every answer has to name the same one
//! and the same size. One connection that goes on alone asks as a resumed download does.
//!
//! All of it is one task: the connections are futures of it and never run at the same moment, so what
//! one reads of another's place is true. Each writes through a file handle of its own. `Seg::out` is
//! what the system was given; it is saved as received once the file was flushed after that.
//!
//! A write or a flush that failed is never tried again on the same bytes: the system says it once and may
//! have dropped them, and the next flush says that all is well. What was known before it stands.

use futures::{FutureExt as _, StreamExt as _, future::BoxFuture, stream::FuturesUnordered};

use super::*;
use crate::direct::{Runs, Spans, share_out};

/// What was received goes from a connection's buffer to the system this often.
const PASS_ON: Duration = Duration::from_secs(4);
/// The buffers of all connections together, and the least one has.
const BUFFERS: usize = 1 << 20;
const LEAST_BUFFER: usize = 128 << 10;
/// After a refusal one more connection is not asked for so long, twice as long each time.
const AFTER_A_REFUSAL: Duration = Duration::from_secs(60);

/// The download all its connections work at.
pub(super) struct Job<'a> {
    pub id: &'a str,
    pub d: Direct,
    /// Its link as it is asked for.
    pub own: String,
    pub sign_in: SignIn,
    /// Where the redirects of the last good answer led. The parts are asked for there: the link itself may
    /// lead to another server each time.
    pub at: Mutex<String>,
    pub now: &'a Now,
    pub session: &'a Arc<Session>,
    /// The file while it downloads.
    pub part: PathBuf,
}

/// The part of one connection, from `start` to `end`.
struct Seg {
    start: u64,
    /// What is before it is received or about to be written: nobody else may take it.
    at: AtomicU64,
    /// Lowered when another connection takes the rest. `u64::MAX`: to wherever the file ends.
    end: AtomicU64,
    /// `end` as it was at first.
    to: u64,
    /// What is before it was given to the system.
    out: AtomicU64,
    since: Instant,
}

impl Seg {
    fn new(start: u64, end: u64) -> Arc<Self> {
        let (at, out) = (AtomicU64::new(start), AtomicU64::new(start));
        Arc::new(Self { start, at, end: AtomicU64::new(end), to: end, out, since: Instant::now() })
    }

    fn at(&self) -> u64 {
        self.at.load(Ordering::Relaxed)
    }

    fn end(&self) -> u64 {
        self.end.load(Ordering::Relaxed)
    }

    fn out(&self) -> u64 {
        self.out.load(Ordering::Relaxed)
    }

    fn runs(&self) -> Runs {
        let secs = self.since.elapsed().as_secs_f64();
        let speed = (secs >= 1.).then(|| (self.at() - self.start) as f64 / secs);
        Runs { at: self.at(), end: self.end(), speed }
    }
}

/// The server answered, and not with what it was asked for.
fn not_sent() -> Failed {
    Failed::of(&anyhow!("The server did not send the part of the file that was asked for"))
}

/// Why there is no connection for a part.
enum No {
    Stopped,
    Refused(Failed),
    /// It has another file by now.
    Changed,
}

enum Event {
    /// To what was asked for; true: nobody else was bringing anything then.
    Answer((u64, u64), bool, Result<(Box<HttpAnswer>, u64), No>),
    /// A connection is at its end; true: it came to the end of its part, or of the file.
    Ended(Arc<Seg>, Result<bool, Failed>),
    Kept(std::io::Result<()>),
}

/// How the work ended, before it is known whether what came could be kept.
type End = Result<Got, Failed>;

impl Shared {
    /// How many connections a direct download may have now.
    fn direct_connections(&self) -> usize {
        let n = self.store.lock().settings.behaviour.direct_connections;
        n.clamp(1, crate::behaviour::MAX_DIRECT_CONNECTIONS) as usize
    }

    /// Brings what is missing, beginning with the answer that is here. `done`: what the disk has;
    /// `splits`: more connections may be asked for.
    pub(super) async fn bring_direct(
        self: &Arc<Self>,
        job: &Job<'_>,
        first: HttpAnswer,
        mut done: Spans,
        mut splits: bool,
        stop: &CancellationToken,
    ) -> End {
        let on_disk = |e: std::io::Error| Failed::on_disk(&job.d.folder, &e);
        let gone = job.session.cancellation_token().clone();
        // What was not flushed is not believed, and what is behind it goes.
        let mut open = tokio::fs::OpenOptions::new();
        let file = open.create(true).write(true).truncate(false).open(&job.part).await.map_err(on_disk)?;
        file.set_len(done.end()).await.map_err(on_disk)?;

        let halt = CancellationToken::new();
        let mut total = job.d.total;
        let from = done.have();
        // All of the file although some of it is here: one connection reads it to its end.
        let is_again = first.status == 200 && done.bytes() > 0;
        let to = match total {
            Some(t) if !is_again => done.gaps(t).first().map_or(t, |g| g.1),
            t => t.unwrap_or(u64::MAX),
        };
        // It may give less than it was asked for.
        let last = direct::range_end(&first.headers).filter(|_| first.status == 206);
        let to = last.map_or(to, |last| to.min(last.saturating_add(1)));
        splits &= !is_again;
        let here = if is_again { done.clone() } else { Spans::default() };
        let mut segs = vec![Seg::new(from, to)];
        let mut asked: Vec<(u64, u64)> = Vec::new();
        // As many as the server took, until it may be asked for more again.
        let mut most: Option<(usize, Instant)> = None;
        let mut patience = AFTER_A_REFUSAL;
        let mut is_hollow = false;
        let mut end: Option<End> = None;
        let (mut is_keeping, mut kept) = (false, Instant::now());
        // A flush failed: what was written since the one before it is not known to be there.
        let mut is_lost = false;
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        let mut work: FuturesUnordered<BoxFuture<'_, Event>> = FuturesUnordered::new();
        work.push(self.bring_part(job, segs[0].clone(), first, here, self.buffer(), &halt).boxed());
        loop {
            job.now.connections.store(segs.len() as u32, Ordering::Relaxed);
            if end.is_none() {
                let want = self.direct_connections();
                // Fewer are wanted now: the last ones stop where they are, and others take their rest.
                for seg in segs.iter().skip(want) {
                    seg.end.store(seg.at().min(seg.end()), Ordering::Relaxed);
                }
                let most = most.filter(|(_, until)| Instant::now() < *until).map_or(want, |(n, _)| n.min(want));
                let is_alone = segs.is_empty() && asked.is_empty();
                let idle = if is_alone { most.max(1) } else { most.saturating_sub(segs.len() + asked.len()) };
                if let Some(total) = total.filter(|_| idle > 0 && (splits || is_alone)) {
                    let mut taken = done.clone();
                    for (a, b) in segs.iter().map(|s| (s.start, s.end())).chain(asked.iter().copied()) {
                        taken.add(a, b);
                    }
                    let runs: Vec<Runs> = segs.iter().map(|s| s.runs()).collect();
                    let idle = if splits { idle } else { 1 };
                    let mut parts = share_out(&taken.gaps(total), &runs, &asked, idle);
                    if !parts.is_empty() && !is_hollow && parts.iter().any(|p| p.0 > done.end()) {
                        is_hollow = off_workers(|| make_hollow(&job.part));
                        if !is_hollow {
                            // This drive would write zeros up to each part first.
                            splits = false;
                            if !is_alone {
                                parts.clear();
                            }
                        }
                    }
                    for (a, b) in parts {
                        asked.push((a, b));
                        let asking = self.ask_for_part(job, a, b, is_alone, &halt);
                        let told = move |got: Result<(HttpAnswer, u64), No>| {
                            Event::Answer((a, b), is_alone, got.map(|(answer, to)| (Box::new(answer), to)))
                        };
                        work.push(asking.map(told).boxed());
                    }
                }
                if segs.is_empty() && asked.is_empty() {
                    end = Some(Ok(Got::Whole));
                }
            }
            if work.is_empty() {
                break;
            }
            let event = tokio::select! {
                biased;
                _ = async { tokio::select! { _ = stop.cancelled() => {}, _ = gone.cancelled() => {} } }, if end.is_none() => {
                    end = Some(Ok(Got::Stopped));
                    halt.cancel();
                    continue;
                }
                Some(event) = work.next() => event,
                _ = tick.tick() => {
                    if end.is_none() && !is_keeping && !is_lost && kept.elapsed() >= FLUSH_EVERY {
                        is_keeping = true;
                        let mut here = done.clone();
                        for s in &segs {
                            here.add(s.start, s.out());
                        }
                        work.push(self.keep_direct(job.id, &file, here).map(Event::Kept).boxed());
                    }
                    continue;
                }
            };
            // One connection less does not stop the others, but the last one's trouble is the download's.
            let mut trouble = None;
            // The others were done before this answer came: what is left is asked for as by one alone, who
            // is not refused at the first word.
            let mut asks_alone = false;
            match event {
                Event::Kept(result) => {
                    (is_keeping, kept) = (false, Instant::now());
                    if let Err(e) = result {
                        is_lost = true;
                        trouble = Some(on_disk(e));
                    }
                }
                Event::Answer(part, was_alone, got) => {
                    asked.retain(|a| *a != part);
                    match got {
                        Err(No::Stopped) => {}
                        Err(No::Refused(why)) => {
                            asks_alone = !was_alone;
                            trouble = Some(Failed { again: true, ..why });
                        }
                        Err(No::Changed) if was_alone => {
                            end.get_or_insert(Ok(Got::Changed));
                        }
                        // What runs is still the old file to its end, and nobody may join it. After that
                        // the rest is asked for more than once before it is believed (`ask_for_part`).
                        Err(No::Changed) => splits = false,
                        Ok(_) if end.is_some() => {}
                        Ok((answer, to)) => {
                            let from = part.0;
                            let runs = segs.iter().find(|s| s.start <= from && from < s.end());
                            // The other one may have come this far before the answer.
                            if !done.holds(from) && runs.is_none_or(|s| s.at() <= from) {
                                if let Some(s) = runs {
                                    s.end.store(from, Ordering::Relaxed);
                                }
                                let seg = Seg::new(from, to);
                                segs.push(seg.clone());
                                if let Some((n, _)) = &mut most {
                                    *n = segs.len().max(*n);
                                }
                                work.push(self.bring_part(job, seg, *answer, Spans::default(), self.buffer(), &halt).boxed());
                            }
                        }
                    }
                }
                Event::Ended(seg, result) => {
                    segs.retain(|s| !Arc::ptr_eq(s, &seg));
                    done.add(seg.start, seg.out());
                    match result {
                        // The server did not say where the file ends: here. Or only where its piece does.
                        Ok(true) if total.is_none() && seg.to == u64::MAX => total = Some(seg.out()),
                        Ok(true) if total.is_none() => {
                            end.get_or_insert(Ok(Got::Piece));
                        }
                        // It brought nothing, and nobody had taken its part: it would be asked for again at once.
                        Ok(true) if seg.out() == seg.start && seg.end() == seg.to && total.is_some_and(|t| seg.start < t) => {
                            trouble = Some(not_sent());
                        }
                        Ok(_) => {}
                        Err(why) => trouble = Some(why),
                    }
                }
            }
            match trouble {
                None => {}
                // The disk's: it stops them all, and counts more than what a connection had.
                Some(why) if !why.again => {
                    if !matches!(&end, Some(Err(before)) if !before.again) {
                        end = Some(Err(why));
                    }
                    halt.cancel();
                }
                Some(_) if end.is_some() => {}
                Some(why) if segs.is_empty() && asked.is_empty() && !asks_alone => end = Some(Err(why)),
                Some(why) => {
                    tracing::debug!("Direct download from {}: goes on with {} connections: {}", job.d.host(), segs.len(), why.why);
                    let now = Instant::now();
                    // Several asked for at once and refused are one refusal.
                    let until = most.map(|(_, until)| until).filter(|until| now < *until).unwrap_or_else(|| {
                        let wait = patience.max(why.wait.unwrap_or_default());
                        patience = patience.saturating_mul(2).min(Duration::from_secs(3600));
                        now + wait
                    });
                    most = Some((segs.len().max(1), until));
                }
            }
        }
        drop(work);
        job.now.connections.store(0, Ordering::Relaxed);
        let end = end.expect("it ends with a reason");
        if is_lost {
            // A flush of the same file would say now that all is well.
            return end;
        }
        // Whatever ended it: what came is kept.
        match self.keep_direct(job.id, &file, done).await {
            Err(e) if end.is_ok() => Err(on_disk(e)),
            _ => end,
        }
    }

    fn buffer(&self) -> usize {
        (BUFFERS / self.direct_connections()).max(LEAST_BUFFER)
    }

    async fn ask_for_part(
        &self,
        job: &Job<'_>,
        from: u64,
        to: u64,
        is_alone: bool,
        halt: &CancellationToken,
    ) -> Result<(HttpAnswer, u64), No> {
        let mut asked = 0;
        loop {
            // In turn where the last answer came from, and the link itself.
            let at = if asked % 2 == 0 { job.at.lock().clone() } else { job.own.clone() };
            let no = match self.ask_once(job, &at, from, to, is_alone, halt).await {
                Err(no) => no,
                good => return good,
            };
            asked += 1;
            let again = match &no {
                No::Stopped => false,
                // An address the link leads to may be good for once, or for a while.
                No::Refused(why) if !is_alone => asked == 1 && !why.again && at != job.own,
                // A server still counts the connections that have just closed: the last one is not refused for
                // good before it has asked again.
                No::Refused(_) => asked < 2,
                No::Changed => is_alone && asked < ASKED_BEFORE_STARTING_OVER,
            };
            if !again {
                return Err(no);
            }
            if is_alone {
                tokio::select! {
                    biased;
                    _ = halt.cancelled() => return Err(No::Stopped),
                    _ = tokio::time::sleep(BEFORE_ASKING_AGAIN) => {}
                }
            }
        }
    }

    /// Asks `at` for `from` up to `to`; the answer, and where what it holds ends.
    async fn ask_once(
        &self,
        job: &Job<'_>,
        at: &str,
        from: u64,
        to: u64,
        is_alone: bool,
        halt: &CancellationToken,
    ) -> Result<(HttpAnswer, u64), No> {
        let d = &job.d;
        let mut headers = plain_headers();
        let range = format!("bytes={from}-{}", to - 1);
        headers.insert(header::RANGE, HeaderValue::from_str(&range).expect("digits"));
        if let Some(v) = d.version().and_then(|s| HeaderValue::from_str(s).ok()) {
            headers.insert(header::IF_RANGE, v);
        }
        let asking = tokio::time::timeout(SILENCE, self.open_link(job.session, at, headers, &job.sign_in));
        let answer = tokio::select! {
            biased;
            _ = halt.cancelled() => return Err(No::Stopped),
            a = asking => a
                .map_err(|_| No::Refused(Failed::of(&anyhow!("The server did not answer within 60 seconds"))))?
                .map_err(|e| No::Refused(Failed::of(&e)))?,
        };
        tracing::debug!("Direct download from {}: asked for {range}, HTTP {}", d.host(), answer.status);
        if !matches!(answer.status, 200 | 206) {
            return Err(No::Refused(Failed::refused(&answer)));
        }
        let said = Said::of(answer.status, &answer.headers, &answer.url);
        // Beside others it has to prove that it is the same file. Alone it is believed like the answer to a
        // resumed download: a server need not name the version again to one who named it (`If-Range`).
        if d.is_another(&said) || !is_alone && (said.total != d.total || !d.is_version_of(&said)) {
            return Err(No::Changed);
        }
        match direct::range_of(&answer.headers) {
            Some((start, _)) if answer.status == 206 && start == from => {
                // It may give less than it was asked for.
                let last = direct::range_end(&answer.headers).map_or(to, |last| to.min(last.saturating_add(1)));
                if last <= from {
                    return Err(No::Refused(not_sent()));
                }
                *job.at.lock() = answer.url.to_string();
                Ok((answer, last))
            }
            _ => Err(No::Refused(not_sent())),
        }
    }

    /// Writes what one connection brings to its place in the file. `here`: see `write_part`.
    async fn bring_part(&self, job: &Job<'_>, seg: Arc<Seg>, answer: HttpAnswer, here: Spans, buffer: usize, halt: &CancellationToken) -> Event {
        let result = self.write_part(job, &seg, answer, &here, buffer, halt).await;
        Event::Ended(seg, result)
    }

    /// `here`: the answer begins with the first byte of the file although this is on the disk, and it is the
    /// same file. That is read past, and the file keeps what it has. Empty: the answer begins with the part.
    async fn write_part(
        &self,
        job: &Job<'_>,
        seg: &Seg,
        mut answer: HttpAnswer,
        here: &Spans,
        buffer: usize,
        halt: &CancellationToken,
    ) -> Result<bool, Failed> {
        let on_disk = |e: std::io::Error| Failed::on_disk(&job.d.folder, &e);
        let mut file = tokio::fs::OpenOptions::new().write(true).open(&job.part).await.map_err(on_disk)?;
        file.seek(std::io::SeekFrom::Start(seg.start)).await.map_err(on_disk)?;
        let mut file = tokio::io::BufWriter::with_capacity(buffer, file);
        // `written`: to there the file is given to the buffer, or had it before.
        let (mut written, mut passed) = (seg.start, Instant::now());
        // Where the next byte of the answer belongs, and where the next byte written goes.
        let mut next = if here.bytes() > 0 { 0 } else { seg.start };
        let mut place = seg.start;
        // What came and is not dealt with yet.
        let mut rest = None;
        let end = loop {
            if seg.at() >= seg.end() {
                break Ok(true);
            }
            let mut chunk = match rest.take() {
                Some(chunk) => chunk,
                None => {
                    let chunk = tokio::select! {
                        biased;
                        _ = halt.cancelled() => break Ok(false),
                        c = tokio::time::timeout(SILENCE, answer.chunk()) => match c {
                            Ok(Ok(chunk)) => chunk,
                            Ok(Err(e)) => break Err(Failed::of(&e.context("The connection broke"))),
                            Err(_) => break Err(Failed::of(&anyhow!("The server sent nothing for 60 seconds"))),
                        },
                    };
                    let Some(chunk) = chunk else {
                        break match seg.end() {
                            u64::MAX => Ok(true),
                            _ => Err(Failed::of(&anyhow!("The connection ended before the file did"))),
                        };
                    };
                    chunk
                }
            };
            // Another connection may have taken the rest while this one waited.
            let (is_here, until) = here.run_from(next);
            let room = usize::try_from(until.min(seg.end()).saturating_sub(next)).unwrap_or(usize::MAX);
            if room < chunk.len() {
                rest = Some(chunk.split_off(room));
            }
            let Some(size) = u32::try_from(chunk.len()).ok().and_then(NonZeroU32::new) else { continue };
            next += u64::from(size.get());
            seg.at.fetch_max(next, Ordering::Relaxed);
            // The limit is one for all that Intake downloads; a slow reader slows the server.
            tokio::select! {
                biased;
                _ = halt.cancelled() => break Ok(false),
                _ = job.session.ratelimits.prepare_for_download(size) => {}
            }
            job.now.fresh.fetch_add(u64::from(size.get()), Ordering::Relaxed);
            if is_here {
                written = written.max(next);
                continue;
            }
            let from = next - u64::from(size.get());
            if place != from {
                file.flush().await.map_err(on_disk)?;
                file.seek(std::io::SeekFrom::Start(from)).await.map_err(on_disk)?;
            }
            // An error of the disk ends it here: nothing is flushed after it, and `out` stays where it was.
            file.write_all(&chunk).await.map_err(on_disk)?;
            (written, place) = (next, next);
            job.now.have.fetch_add(u64::from(size.get()), Ordering::Relaxed);
            if passed.elapsed() >= PASS_ON {
                file.flush().await.map_err(on_disk)?;
                seg.out.store(written, Ordering::Relaxed);
                passed = Instant::now();
            }
        };
        // The server hears that no more is wanted before the disk is waited for.
        drop(answer);
        file.flush().await.map_err(on_disk)?;
        seg.out.store(written, Ordering::Relaxed);
        end
    }

    /// Flushes the file, then saves which parts of it are there. `here` was given to the system before.
    async fn keep_direct(self: &Arc<Self>, id: &str, file: &tokio::fs::File, here: Spans) -> std::io::Result<()> {
        librqbit::sync::sync_data_async(file).await?;
        self.directs.edit(id, |d| (d.have, d.parts) = (here.have(), here.parts()));
        let _ = self.save_directs().await;
        Ok(())
    }
}

/// Lets the file have parts nobody wrote yet, without room taken for them. False: this drive knows no
/// such files, or nobody can tell.
fn make_hollow(file: &Path) -> bool {
    #[cfg(windows)]
    {
        let file = std::fs::OpenOptions::new().write(true).open(file);
        file.is_ok_and(|f| librqbit::storage::filesystem::mark_file_sparse(&f))
    }
    #[cfg(not(windows))]
    {
        std::fs::File::open(file).is_ok_and(|f| crate::disk::takes_hollow(&f))
    }
}
