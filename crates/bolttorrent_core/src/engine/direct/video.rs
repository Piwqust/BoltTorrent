//! A video from a page (issue #227): a direct download that a yt-dlp of the person's brings (`crate::video` says what
//! it is asked). It is one program of a family that ends with the task (`crate::child`), in a folder of ours beside
//! where the file goes; what is finished there is moved out under our own name.
//!
//! The network is not ours then. Behind the proxy of the downloads it gets that proxy; where they are tied to an
//! adapter nothing is asked at all, for a program of somebody else's would go out past it.

use tokio::io::AsyncReadExt as _;

use super::*;
use crate::{
    child::{self, Tail},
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
        for (_, stop) in self.shared.directs.looks.lock().iter().filter(|(of, _)| of == url) {
            stop.cancel();
        }
    }
}

/// Every file of yt-dlp's in the folder of a video.
pub(super) fn parts_in(dir: &Path) -> Vec<PathBuf> {
    let is_ours = |e: &std::fs::DirEntry| {
        e.file_name().to_string_lossy().starts_with("video.") && e.file_type().is_ok_and(|t| t.is_file())
    };
    if !is_folder(dir) {
        return Vec::new();
    }
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter(is_ours).map(|e| e.path()).collect()
}

/// A folder, and no link to one.
fn is_folder(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir())
}

fn clear_now(dir: &Path) {
    for file in parts_in(dir) {
        let _ = std::fs::remove_file(file);
    }
    let _ = std::fs::remove_dir(dir);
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

/// The finished file gets its name in the folder of the download; its name there and its size. Which one it is the
/// names of the formats say, never a path that was printed.
pub(super) fn take_out(d: &Direct, pick: &VideoPick, marked: bool) -> anyhow::Result<(String, Option<u64>)> {
    let dir = d.part();
    let ending_of = |p: &Path| Some(p.extension()?.to_str()?.to_ascii_lowercase()).filter(|e| video::is_media(e));
    let mut files: Vec<(PathBuf, String)> =
        parts_in(&dir).into_iter().filter_map(|p| ending_of(&p).map(|e| (p, e))).filter(|(p, _)| !p.to_string_lossy().contains(".temp.")).collect();
    let whole = format!("video.{}", pick.formats.join("+"));
    if files.len() > 1 {
        files.retain(|(p, _)| p.file_stem().is_some_and(|s| *s == *whole));
    }
    let [(from, ending)] = &files[..] else { bail!("yt-dlp ended without a file") };
    let size = from.metadata()?.len();
    ensure!(size > 0, "yt-dlp ended without a file");
    // Without ffmpeg a stream stays as it was sent, and that is no MP4, whatever its name says.
    let ending = if is_stream_of_parts(from) { "ts" } else { ending.as_str() };
    let wanted = format!("{}.{ending}", video::stem_of(&d.name));
    // Somebody else's file may have taken the name meanwhile: it is not written over.
    let name = direct::free_name(&wanted, |n| d.folder.join(n).exists());
    let file = d.folder.join(&name);
    let mut tries = 0;
    // A scanner may still be reading what was written a moment ago.
    while let Err(e) = std::fs::rename(from, &file) {
        tries += 1;
        if tries == 10 {
            return Err(e).with_context(|| format!("Could not give the file its name in {}", d.folder.display()));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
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

    fn video_command(tools: &VideoTools, way: &Way, args: Vec<String>, dir: Option<&Path>) -> anyhow::Result<tokio::process::Command> {
        let program = tools.program.as_ref().context(video::NO_PROGRAM)?;
        let mut cmd = tokio::process::Command::new(program);
        cmd.args(args).env_clear().envs(video::environment(&tools.env, way));
        cmd.current_dir(dir.map_or_else(std::env::temp_dir, Path::to_owned));
        cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        Ok(cmd)
    }

    /// What the page has.
    pub(super) async fn preview_video(&self, kind: Kind, link: &VideoLink) -> anyhow::Result<Preview> {
        ensure!(kind == Kind::Intake, NOT_A_TORRENT);
        let url = link.url.trim();
        ensure!(video::link_ok(url), "Paste a link that starts with http:// or https://");
        // First: with a VPN that is still connecting there is no session either, and this is the reason to tell.
        let way = self.video_way().map_err(anyhow::Error::msg)?;
        let session = self.require_session(Kind::Intake)?;
        let token = session.cancellation_token().clone();
        let tools = self.video_tools();
        let cmd = Self::video_command(&tools, &way, video::args_to_look(url, &way), None)?;
        let stop = CancellationToken::new();
        self.directs.looks.lock().push((url.to_owned(), stop.clone()));
        let (mut child, family) = match child::start(cmd) {
            Ok(started) => started,
            Err(e) => {
                self.directs.looks.lock().retain(|(of, _)| of != url);
                return Err(anyhow!("Could not start yt-dlp: {e}"));
            }
        };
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
            _ = stop.cancelled() => Err("The search for a video was stopped".to_owned()),
            _ = token.cancelled() => Err(network_unavailable(Kind::Intake).to_string()),
            ended = tokio::time::timeout(LOOK, child.wait()) => match ended {
                Ok(Ok(status)) => Ok(status.success()),
                Ok(Err(e)) => Err(format!("Could not start yt-dlp: {e}")),
                Err(_) => Err("yt-dlp found nothing on this page within 60 seconds".to_owned()),
            },
        };
        // Before the rest is read: what it has left running holds its output open.
        family.end().await;
        self.directs.looks.lock().retain(|(of, _)| of != url);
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
        ensure!(video::link_ok(url), "Paste a link that starts with http:// or https://");
        self.video_way().map_err(anyhow::Error::msg)?;
        ensure!(self.video_tools().program.is_some(), video::NO_PROGRAM);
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
        let Some(pick) = d.video.clone() else { return Ok(Got::Stopped) };
        let (dir, folder) = (d.part(), d.folder.clone());
        let ready = {
            let dir = dir.clone();
            tokio::task::spawn_blocking(move || {
                std::fs::create_dir_all(&dir)?;
                if is_folder(&dir) { Ok(here(&dir)) } else { Err(std::io::Error::other("there is something else in its place")) }
            })
        };
        let have = ready.await.map_err(|e| Failed::for_good(e.to_string()))?.map_err(|e| Failed::on_disk(&folder, &e))?;
        now.start(have, d.total);
        loop {
            match self.run_video(id, &d.url, &pick, &dir, now, session, stop).await? {
                Ended::Well => return Ok(Got::Whole),
                Ended::Stopped => return Ok(Got::Stopped),
                Ended::Limit => {}
                Ended::Badly(said) => {
                    let (why, again) = video::why(&said, &d.url);
                    // Where nothing came, nothing is left behind either: only an empty one goes.
                    let _ = tokio::fs::remove_dir(&dir).await;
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
        let joins = tools.joins.as_ref().and_then(|p| p.to_str());
        let nowhere = dir.join("no-ffmpeg");
        let each = limit.map(|(whole, n)| whole / n);
        let args = video::args_to_bring(url, pick, &way, joins, &nowhere.to_string_lossy(), each);
        let cmd = Self::video_command(&tools, &way, args, Some(dir)).map_err(|e| Failed::for_good(format!("{e:#}")))?;
        if stop.is_cancelled() || gone.is_cancelled() {
            return Ok(Ended::Stopped);
        }
        let (mut child, family) = child::start(cmd).map_err(|e| Failed::for_good(format!("Could not start yt-dlp: {e}")))?;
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
        family.end().await;
        let _ = child.wait().await;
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
