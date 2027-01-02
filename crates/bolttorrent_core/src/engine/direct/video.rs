//! A video from a page (issue #227): a direct download that a yt-dlp of the person's brings (`crate::video` says what
//! it is asked). It is one program of a family that ends with the task (`crate::child`). What it brings goes into a folder
//! of ours beside where the file goes; what is finished there is moved out under our own name.
//!
//! Nothing that somebody else could have put there is ever run. A program is started in an empty folder made for it
//! (`EmptyFolder`), never where files come to. The folder for the parts is made new under a name nobody knew
//! (`video::new_ending`), and no torrent may use such a name (`disk::is_ours`).
//!
//! The network is not ours then. Behind the proxy of the downloads it gets that proxy; where they are tied to an
//! adapter nothing is asked at all, for a program of somebody else's would go out past it.

use tokio::io::AsyncReadExt as _;

use super::{super::downloads_into::DownloadFolders, *};
use crate::{
    child::{self, EmptyFolder, Tail},
    netx::{HttpUser, http_route},
    video::{self, VideoLink, VideoPick, VideoTools, Way},
};
use librqbit::{EnvProxy, HttpRoute};

/// How long a page may take to be looked at.
const LOOK: Duration = Duration::from_secs(60);
/// The most it may say of a page: lists of formats are long.
const LONGEST_ANSWER: u64 = 32 << 20;
/// A longer line of progress is none of ours.
const LONGEST_LINE: usize = 4096;
/// What is on the disk is counted, and a limit that changed is seen, this often.
const TICK: Duration = Duration::from_secs(1);

impl Engine {
    /// yt-dlp and ffmpeg as they were found. Until this is told the videos of the list wait.
    pub fn set_video_tools(&self, tools: VideoTools) {
        *self.shared.directs.tools.lock() = Some(Arc::new(tools));
        let _in = self.handle.enter();
        self.shared.run_directs();
    }

    /// Ends a look at this page that is on its way (`preview_any` of `Source::Video`).
    pub fn stop_looking_for_video(&self, url: &str) {
        for look in self.shared.directs.looks.lock().iter().filter(|l| l.url == url.trim()) {
            look.stop.cancel();
        }
    }

    /// Something before the look itself takes time: from here on that is stopped as well.
    pub fn going_to_look(&self, url: &str) -> Looking {
        Looking::new(self.shared.clone(), url)
    }
}

/// A page that is looked at now, or is about to be.
pub(super) struct Look {
    id: u64,
    url: String,
    stop: CancellationToken,
}

/// As long as it lives `Engine::stop_looking_for_video` stops it.
pub struct Looking {
    sh: Arc<Shared>,
    id: u64,
    stop: CancellationToken,
}

impl Looking {
    fn new(sh: Arc<Shared>, url: &str) -> Self {
        let (id, url, stop) = (rand::random(), url.trim().to_owned(), CancellationToken::new());
        {
            let mut all = sh.directs.looks.lock();
            // One that was stopped before its look began is not looked at either.
            if all.iter().any(|l| l.url == url && l.stop.is_cancelled()) {
                stop.cancel();
            }
            all.push(Look { id, url, stop: stop.clone() });
        }
        Self { sh, id, stop }
    }

    /// Ends when it is stopped, with what is said then.
    pub async fn stopped(&self) -> anyhow::Error {
        self.stop.cancelled().await;
        anyhow!(STOPPED)
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.sh.directs.looks.lock().retain(|l| l.id != self.id);
    }
}

const STOPPED: &str = "The search for a video was stopped";

/// Every file of yt-dlp's in the folder of a video. Of any other folder nothing, whoever asks: what this names is deleted.
pub(super) fn parts_in(dir: &Path) -> Vec<PathBuf> {
    let is_ours = |e: &std::fs::DirEntry| video::is_part_name(&e.file_name().to_string_lossy()) && e.file_type().is_ok_and(|t| t.is_file());
    if !is_parts_folder(dir) {
        return Vec::new();
    }
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(is_ours).map(|e| e.path()).collect()
}

/// A folder, and no link to one.
fn is_folder(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir())
}

/// It has a name that only we give, and it is no link.
fn is_parts_folder(dir: &Path) -> bool {
    dir.file_name().is_some_and(|n| video::is_parts_ending(&format!(".{}", n.to_string_lossy()))) && is_folder(dir)
}

/// Only an empty one goes.
pub(super) fn remove_folder(dir: &Path) {
    if is_parts_folder(dir) {
        let _ = std::fs::remove_dir(dir);
    }
}

fn clear_now(dir: &Path) {
    for file in parts_in(dir) {
        let _ = std::fs::remove_file(file);
    }
    remove_folder(dir);
}

pub(super) async fn clear(dir: PathBuf) {
    let _ = tokio::task::spawn_blocking(move || clear_now(&dir)).await;
}

/// The bytes there are of it. What ffmpeg writes while it joins is there twice and not counted.
fn here(dir: &Path) -> u64 {
    let counts = |p: &PathBuf| {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        !name.contains(".temp.") && !name.ends_with(".ytdl")
    };
    parts_in(dir).iter().filter(|p| counts(p)).filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum()
}

/// MPEG-TS: a packet of 188 bytes after another, each of which begins with the same byte.
fn is_stream_of_parts(file: &Path) -> bool {
    use std::io::Read as _;
    let mut start = [0; 377];
    let read = std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut start));
    read.is_ok() && [0, 188, 376].iter().all(|&i| start[i] == 0x47)
}

/// The folder for the parts of `d`: the one it has, else a new one that nobody had before. Its ending is for the row.
///
/// The one it has keeps its name when it is not there: the drive may be away for a moment and be a mere empty folder
/// meanwhile, and what was downloaded is found again when it is back.
fn folder_for_parts(d: &Direct) -> std::io::Result<(String, PathBuf)> {
    std::fs::create_dir_all(&d.folder)?;
    if let Some(dir) = d.part() {
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok((d.ending.clone(), dir)),
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e),
            Err(_) if is_parts_folder(&dir) => return Ok((d.ending.clone(), dir)),
            // A file or a link in its place is nothing of ours.
            Err(_) => {}
        }
    }
    loop {
        let ending = video::new_ending();
        let dir = d.folder.join(&ending[1..]);
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok((ending, dir)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
}

/// Moves `from` into `folder` under `wanted`, or the next name that is free. `taken` is only a look: a name that somebody
/// takes after it is never written over, and another one is chosen.
fn give_name(from: &Path, folder: &Path, wanted: &str, taken: impl Fn(&Path) -> bool) -> std::io::Result<String> {
    let mut lost = HashSet::new();
    let mut tries = 0;
    loop {
        let name = direct::free_name(wanted, |n| lost.contains(n) || taken(&folder.join(n)));
        match crate::disk::rename_noreplace(from, &folder.join(&name)) {
            Ok(()) => return Ok(name),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                lost.insert(name);
            }
            // A scanner may still be reading what was written a moment ago.
            Err(_) if tries < 9 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(e) => return Err(e),
        }
    }
}

/// The finished file gets its name in the folder of the download; its name there and its size. Which one it is the
/// name we asked for says (`video::file_stem`), never a path that was printed.
pub(super) fn take_out(d: &Direct, pick: &VideoPick, marked: bool) -> anyhow::Result<(String, Option<u64>)> {
    let dir = d.part().context("yt-dlp ended without a file")?;
    let ending_of = |p: &Path| Some(p.extension()?.to_str()?.to_ascii_lowercase()).filter(|e| video::is_media(e));
    let mut files: Vec<(PathBuf, String)> =
        parts_in(&dir).into_iter().filter_map(|p| ending_of(&p).map(|e| (p, e))).filter(|(p, _)| !p.to_string_lossy().contains(".temp.")).collect();
    let whole = video::file_stem(pick);
    files.retain(|(p, _)| p.file_stem().is_some_and(|s| *s == *whole));
    let [(from, ending)] = &files[..] else { bail!("yt-dlp ended without a file") };
    let size = from.metadata()?.len();
    ensure!(size > 0, "yt-dlp ended without a file");
    // Without ffmpeg a stream stays as it was sent, and that is no MP4, whatever its name says.
    let ending = if is_stream_of_parts(from) { "ts" } else { ending.as_str() };
    let wanted = format!("{}.{ending}", video::stem_of(&d.name));
    let name = give_name(from, &d.folder, &wanted, |p| std::fs::symlink_metadata(p).is_ok())
        .with_context(|| format!("Could not give the file its name in {}", d.folder.display()))?;
    let file = d.folder.join(&name);
    if marked && let Err(e) = crate::behaviour::mark_of_the_web(&file, None) {
        tracing::debug!("No Mark-of-the-Web on {}: {e}", file.display());
    }
    clear_now(&dir);
    Ok((name, Some(size)))
}

/// How one run of the program ended.
enum Ended {
    Well,
    Stopped,
    /// The limit or the way out is another one now: it is started again with that and goes on, or says why not.
    Limit,
    Badly(String),
    /// It may not go on.
    Refused(&'static str),
}

impl Shared {
    /// A VPN that BoltTorrent connects itself, config.toml's too, is such an adapter to the engine (`vpn:<id>`): from the
    /// moment it is chosen until another is, connected or not.
    fn video_way(&self) -> Result<Way, &'static str> {
        let store = self.store.lock();
        let s = &store.settings;
        if s.intake_adapter.is_some() {
            return Err(video::TIED);
        }
        let route = http_route(HttpUser::Intake { adapter: false }, s.net.system_proxy, s.intake_proxy.as_deref(), &EnvProxy::from_process());
        Ok(match route {
            HttpRoute::Direct => Way::Straight,
            HttpRoute::Own(proxy) | HttpRoute::OwnOutside(proxy) => Way::Proxy(proxy),
            HttpRoute::Env(_) => Way::System,
        })
    }

    fn video_tools(&self) -> Arc<VideoTools> {
        self.directs.tools.lock().clone().unwrap_or_default()
    }

    /// Neither program lies where downloads go; else why it may not run.
    fn stand_apart(tools: &VideoTools, into: &DownloadFolders<'_>) -> Result<(), &'static str> {
        if tools.program.as_ref().is_some_and(|p| into.are_beside(p)) {
            return Err(video::YTDLP_AMONG);
        }
        if tools.joins.as_ref().is_some_and(|p| into.are_beside(p)) {
            return Err(video::FFMPEG_AMONG);
        }
        Ok(())
    }

    /// yt-dlp, asked for `url`, with an empty folder of ours as its current one; that goes after the program has ended.
    /// `to`: where what it brings goes.
    async fn start_ytdlp(
        &self,
        tools: &VideoTools,
        way: &Way,
        args: Vec<String>,
        url: &str,
        to: Option<&Path>,
    ) -> anyhow::Result<(tokio::process::Child, child::Family, EmptyFolder)> {
        let program = tools.program.as_ref().context(tools.refused.unwrap_or(video::NO_PROGRAM))?;
        let data = self.data_dir.clone();
        // Each time: another folder may have been chosen since they were looked at.
        let env = off_workers(|| {
            let into = self.downloads_into();
            Self::stand_apart(tools, &into).map_err(anyhow::Error::msg)?;
            anyhow::Ok(video::environment(tools, way, to, |path| into.out_of(path)))
        })?;
        let place = tokio::task::spawn_blocking(move || EmptyFolder::new(&data)).await?;
        let place = place.context("Could not start yt-dlp")?;
        let mut cmd = tokio::process::Command::new(program);
        cmd.args(args).env_clear().envs(env).current_dir(place.path());
        cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        let (mut child, family) = child::start(cmd).context("Could not start yt-dlp")?;
        if let Some(mut input) = child.stdin.take() {
            let link = video::line_of(url);
            tokio::spawn(async move {
                // The end of the input is the end of the list.
                let _ = input.write_all(link.as_bytes()).await;
            });
        }
        Ok((child, family, place))
    }

    /// What the page has.
    pub(super) async fn preview_video(self: &Arc<Self>, kind: Kind, link: &VideoLink) -> anyhow::Result<Preview> {
        ensure!(kind == Kind::Intake, NOT_A_TORRENT);
        let url = link.url.trim();
        let looking = Looking::new(self.clone(), url);
        video::link_ok(url).map_err(anyhow::Error::msg)?;
        // First: with a VPN that is still connecting there is no session either, and this is the reason to tell.
        let way = self.video_way().map_err(anyhow::Error::msg)?;
        let session = self.require_session(Kind::Intake)?;
        let token = session.cancellation_token().clone();
        let tools = self.video_tools();
        ensure!(!looking.stop.is_cancelled(), STOPPED);
        let (mut child, family, _place) = self.start_ytdlp(&tools, &way, video::args_to_look(&way), url, None).await?;
        let (out, err) = (child.stdout.take().context("no output")?, child.stderr.take().context("no output")?);
        let said = Tail::default();
        let reads = tokio::spawn({
            let said = said.clone();
            async move {
                let (mut answer, mut out) = (Vec::new(), out.take(LONGEST_ANSWER));
                let _ = tokio::join!(out.read_to_end(&mut answer), said.read(err));
                answer
            }
        });
        let ended = tokio::select! {
            biased;
            _ = looking.stop.cancelled() => Err(STOPPED.to_owned()),
            _ = token.cancelled() => Err(network_unavailable(Kind::Intake).to_string()),
            ended = tokio::time::timeout(LOOK, child.wait()) => match ended {
                Ok(Ok(status)) => Ok(status.success()),
                Ok(Err(e)) => Err(format!("Could not start yt-dlp: {e}")),
                Err(_) => Err("yt-dlp found nothing on this page within 60 seconds".to_owned()),
            },
        };
        // Before the rest is read: what it has left running holds its output open.
        family.end(&mut child).await;
        let well = ended.map_err(anyhow::Error::msg)?;
        let answer = reads.await.unwrap_or_default();
        ensure!(well, "{}", video::why(&said.text(), url).0);
        let look = video::read_page(&answer, tools.joins.is_some(), way != Way::Straight).map_err(anyhow::Error::msg)?;
        let (here, free) = {
            let list = self.directs.list.lock();
            (list.iter().find(|d| d.is_from(url)).map(|d| d.id.clone()), direct::free_id(&list, url))
        };
        let first = look.picks.first().context("There is no video on this page that can be downloaded")?;
        let (name, total) = (video::name_for(&look.title, &first.ending), first.bytes);
        Ok(Preview {
            already: here.is_some().then_some(Kind::Intake),
            info_hash: here.unwrap_or(free),
            total_bytes: total.unwrap_or(0),
            private: false,
            tracker_hosts: Vec::new(),
            files: vec![PreviewFile { index: 0, path: vec![name.clone()], length: total.unwrap_or(0) }],
            name,
            multi_file: false,
            air: None,
            select_only: None,
            info_hash_v2: None,
            direct: Some(DirectLook { host: direct::host(url), size_known: total.is_some(), resumes: true, video: Some(look) }),
        })
    }

    /// Adds the one that was chosen in the dialog.
    pub(super) async fn add_video(self: &Arc<Self>, kind: Kind, link: VideoLink, req: AddRequest) -> anyhow::Result<String> {
        ensure!(kind == Kind::Intake, NOT_A_TORRENT);
        let url = link.url.trim();
        video::link_ok(url).map_err(anyhow::Error::msg)?;
        self.video_way().map_err(anyhow::Error::msg)?;
        let tools = self.video_tools();
        ensure!(tools.program.is_some(), "{}", tools.refused.unwrap_or(video::NO_PROGRAM));
        let pick = link.pick.filter(|p| (1..=2).contains(&p.formats.len())).context("Choose a quality first")?;
        // They stand between quotes in the command (`args_to_bring`).
        ensure!(pick.formats.iter().all(|f| !f.contains(['\'', '"', '[', ']', '\\']) && !f.contains(char::is_control)), "Choose a quality first");
        let said = Said { name: video::name_for(&link.title, &pick.ending), total: pick.bytes, resumes: true, ..Said::default() };
        let looked = Looked { url: url.to_owned(), signed: self.directs.mark_of(&SignIn::default()), said, at: Instant::now() };
        self.add_direct(req, looked, Some(pick)).await
    }

    /// What one video may take of the download limit, in bytes a second: they share it. The torrents have theirs beside
    /// it, for nobody can count what another program is about to ask for.
    fn video_limit(&self) -> Option<(u64, u64)> {
        let whole = u64::from(crate::speed_rules::download_kib(&self.store.lock().settings)?) << 10;
        let live = self.directs.live.lock();
        let list = self.directs.list.lock();
        let running = list.iter().filter(|d| d.video.is_some() && live.get(&d.id).is_some_and(|l| !l.stop.is_cancelled())).count();
        Some((whole, running.max(1) as u64))
    }

    /// One try: to the whole file, a pause or an error.
    pub(super) async fn try_video(self: &Arc<Self>, id: &str, now: &Now, session: &Arc<Session>, stop: &CancellationToken) -> Result<Got, Failed> {
        let Some(d) = self.directs.get(id) else { return Ok(Got::Stopped) };
        // An older version had the list and dropped what was chosen.
        let Some(pick) = d.video.clone() else { return Err(Failed::for_good(video::OLD_VERSION)) };
        // Before anything is asked with them.
        video::link_ok(&d.url).map_err(Failed::for_good)?;
        let ready = {
            let d = d.clone();
            tokio::task::spawn_blocking(move || folder_for_parts(&d).map(|(ending, dir)| (ending, here(&dir), dir)))
        };
        let (ending, have, dir) = ready.await.map_err(|e| Failed::for_good(e.to_string()))?.map_err(|e| Failed::on_disk(&d.folder, &e))?;
        if ending != d.ending {
            self.directs.edit(id, |d| (d.ending, d.have) = (ending, 0));
            // On the disk before there is anything in it: after a crash nobody else would know whose it is.
            let _ = self.save_directs().await;
        }
        now.start(have, d.total);
        loop {
            match self.run_video(id, &d.url, &pick, &dir, now, session, stop).await? {
                Ended::Well => return Ok(Got::Whole),
                Ended::Stopped => return Ok(Got::Stopped),
                Ended::Limit => {}
                Ended::Refused(why) => return Err(Failed::for_good(why)),
                Ended::Badly(said) => {
                    let (why, again) = video::why(&said, &d.url);
                    // Where nothing came, nothing is left behind either: only an empty one goes.
                    let empty = dir.clone();
                    let _ = tokio::task::spawn_blocking(move || remove_folder(&empty)).await;
                    return Err(Failed { why, again, wait: None });
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_video(
        self: &Arc<Self>,
        id: &str,
        url: &str,
        pick: &VideoPick,
        dir: &Path,
        now: &Now,
        session: &Arc<Session>,
        stop: &CancellationToken,
    ) -> Result<Ended, Failed> {
        // Looked at right before it starts: what changes later ends the session, and this with it.
        let way = self.video_way().map_err(Failed::for_good)?;
        let gone = session.cancellation_token().clone();
        let tools = self.video_tools();
        let limit = self.video_limit();
        let each = limit.map(|(whole, n)| whole / n);
        let args = video::args_to_bring(pick, &way, tools.joins.is_some(), each);
        if stop.is_cancelled() || gone.is_cancelled() {
            return Ok(Ended::Stopped);
        }
        let mut folders = self.folders_said();
        let started = self.start_ytdlp(&tools, &way, args, url, Some(dir)).await;
        let (mut child, family, _place) = started.map_err(|e| Failed::for_good(format!("{e:#}")))?;
        now.connections.store(1, Ordering::Relaxed);
        let (Some(mut out), Some(err)) = (child.stdout.take(), child.stderr.take()) else { return Ok(Ended::Badly(String::new())) };
        let said = Tail::default();
        let errors = tokio::spawn({
            let said = said.clone();
            async move { said.read(err).await }
        });
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let mut totals: HashMap<String, u64> = HashMap::new();
        let (mut line, mut buf, mut open) = (Vec::new(), vec![0; 16 << 10], true);
        let mut saved = Instant::now();
        let mut another = 0;
        let ended = loop {
            tokio::select! {
                biased;
                _ = stop.cancelled() => break Ended::Stopped,
                _ = gone.cancelled() => break Ended::Stopped,
                _ = tick.tick() => {
                    // The session ends with the way it goes, but that can be put off (`held_restarts`).
                    if self.video_way().ok().as_ref() != Some(&way) {
                        break Ended::Limit;
                    }
                    // ffmpeg comes last, perhaps hours from now: downloads may go into its folder by then.
                    let said = self.folders_said();
                    if said != folders {
                        folders = said;
                        let (sh, tools) = (self.clone(), tools.clone());
                        let asked = tokio::task::spawn_blocking(move || Self::stand_apart(&tools, &sh.downloads_into()));
                        // The disk may take its time, and a pause does not wait for it.
                        tokio::select! {
                            biased;
                            _ = stop.cancelled() => break Ended::Stopped,
                            _ = gone.cancelled() => break Ended::Stopped,
                            answer = asked => if let Ok(Err(why)) = answer {
                                break Ended::Refused(why);
                            }
                        }
                    }
                    self.count_video(id, pick, dir, now, &totals).await;
                    if saved.elapsed() >= FLUSH_EVERY {
                        saved = Instant::now();
                        let _ = self.save_directs().await;
                    }
                    // A limit that is being moved is waited for, and one more share to have is no reason to begin anew.
                    let wanted = self.video_limit();
                    let other = match (limit, wanted) {
                        (Some((a, n)), Some((b, m))) => a != b || m > n || m * 2 <= n,
                        (a, b) => a.is_some() != b.is_some(),
                    };
                    another = if other { another + 1 } else { 0 };
                    if another == 3 {
                        break Ended::Limit;
                    }
                }
                read = out.read(&mut buf), if open => match read {
                    Ok(n @ 1..) => for &b in &buf[..n] {
                        if b == b'\n' {
                            if let Some((format, Some(total))) = video::read_progress(&String::from_utf8_lossy(&line))
                                && pick.formats.iter().any(|f| f == format)
                            {
                                totals.insert(format.to_owned(), total);
                            }
                            line.clear();
                        } else if line.len() < LONGEST_LINE {
                            line.push(b);
                        }
                    },
                    _ => open = false,
                },
                status = child.wait() => break match status {
                    Ok(status) if status.success() => Ended::Well,
                    _ => Ended::Badly(String::new()),
                },
            }
        };
        family.end(&mut child).await;
        // A program it left behind is gone as well, so this is at its end.
        let _ = tokio::time::timeout(Duration::from_secs(2), errors).await;
        now.connections.store(0, Ordering::Relaxed);
        self.count_video(id, pick, dir, now, &totals).await;
        let _ = self.save_directs().await;
        Ok(match ended {
            Ended::Badly(_) => Ended::Badly(said.text()),
            other => other,
        })
    }

    /// Counts what is on the disk.
    async fn count_video(&self, id: &str, pick: &VideoPick, dir: &Path, now: &Now, totals: &HashMap<String, u64>) {
        let dir = dir.to_owned();
        let Ok(have) = tokio::task::spawn_blocking(move || here(&dir)).await else { return };
        let before = now.have.swap(have, Ordering::Relaxed);
        now.fresh.fetch_add(have.saturating_sub(before), Ordering::Relaxed);
        let all = (totals.len() == pick.formats.len()).then(|| totals.values().sum::<u64>());
        self.directs.edit(id, |d| {
            // A guess that proves too small grows with the file.
            d.total = all.or(d.total).map(|t| t.max(have));
            d.have = have;
            now.total.store(d.total.unwrap_or(0), Ordering::Relaxed);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody takes the name between the look and the move: theirs stays, and ours is called otherwise.
    #[test]
    fn a_name_that_is_taken_meanwhile_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let from = dir.path().join("video.1.mp4");
        std::fs::write(&from, "film").unwrap();
        for theirs in ["A.mp4", "A (2).mp4"] {
            std::fs::write(dir.path().join(theirs), "theirs").unwrap();
        }
        // The look sees none of them.
        assert_eq!(give_name(&from, dir.path(), "A.mp4", |_| false).unwrap(), "A (3).mp4");
        assert_eq!(std::fs::read_to_string(dir.path().join("A.mp4")).unwrap(), "theirs");
        assert_eq!(std::fs::read_to_string(dir.path().join("A (3).mp4")).unwrap(), "film");
    }

    /// A mistake about which folder it is deletes nothing.
    #[test]
    fn only_our_own_folder_is_ever_cleared() {
        let dir = tempfile::tempdir().unwrap();
        let ours = dir.path().join("0123456789abcdef.video-parts");
        for folder in [dir.path(), &dir.path().join("x.video-parts"), &ours] {
            std::fs::create_dir_all(folder).unwrap();
            for name in ["video.mp4", "video.of.the.wedding.mkv", "video.0123abcd.mp4.part", "mine.txt"] {
                std::fs::write(folder.join(name), "x").unwrap();
            }
            assert_eq!(parts_in(folder).len(), usize::from(folder == ours));
            clear_now(folder);
            assert_eq!(folder.join("video.0123abcd.mp4.part").exists(), folder != ours);
            assert!(folder.join("video.mp4").exists() && folder.join("video.of.the.wedding.mkv").exists());
        }
        let mut d: Direct = serde_json::from_value(serde_json::json!({
            "id": "1", "url": "https://h/a", "name": "A.mp4", "folder": dir.path(), "ending": "", "added_unix": 1
        }))
        .unwrap();
        d.video = Some(VideoPick::default());
        // What an older version leaves of one: no video and, from the first builds, no ending.
        let left = Direct { video: None, ..d.clone() };
        assert_eq!((left.part(), d.part()), (None, None));
        assert!(crate::disk::validate_incomplete_suffix("").is_err(), "an ordinary one always has an ending");
        for none in ["", ".", ".!qB", ".video-parts", "..\\0123456789abcdef.video-parts"] {
            d.ending = none.into();
            assert_eq!(d.part(), None, "{none}");
        }
    }

    /// Only the file that was asked for, also when it is the only one there.
    #[test]
    fn another_file_is_not_taken_for_the_video() {
        let dir = tempfile::tempdir().unwrap();
        let pick = VideoPick { formats: vec!["137".into(), "140".into()], ending: "mp4".into(), ..VideoPick::default() };
        let mut d: Direct = serde_json::from_value(serde_json::json!({
            "id": "1", "url": "https://h/a", "name": "A.mp4", "folder": dir.path(), "ending": "", "added_unix": 1
        }))
        .unwrap();
        d.video = Some(pick.clone());
        let (ending, parts) = folder_for_parts(&d).unwrap();
        d.ending = ending;
        assert!(parts.is_dir() && d.part().as_ref() == Some(&parts) && folder_for_parts(&d).unwrap().1 == parts);
        let stem = video::file_stem(&pick);
        std::fs::write(parts.join(format!("{stem}.f137.mp4")), "only the picture").unwrap();
        assert!(take_out(&d, &pick, false).is_err());
        std::fs::write(parts.join(format!("{stem}.mp4")), "both").unwrap();
        assert_eq!(take_out(&d, &pick, false).unwrap(), ("A.mp4".to_owned(), Some(4)));
        assert!(!parts.exists());
        // It is gone, as with a drive that is away: made again under its name. Something else there is left alone.
        assert_eq!(folder_for_parts(&d).unwrap().1, parts);
        std::fs::remove_dir(&parts).unwrap();
        std::fs::write(&parts, "somebody's").unwrap();
        let (ending, other) = folder_for_parts(&d).unwrap();
        assert!(other != parts && other.is_dir() && ending != d.ending);
        assert_eq!(std::fs::read_to_string(&parts).unwrap(), "somebody's");
    }
}
