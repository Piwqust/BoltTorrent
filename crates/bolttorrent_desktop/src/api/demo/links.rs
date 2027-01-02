//! `--scenario links`: files from http(s) links (issue #46) in every state they have, beside a few
//! torrents, and what the demo says of a link to a file in the add dialog.

use super::{AddRequest, VideoTool, VideoToolTrouble, VideoToolsView, ContentHint, DirectLook, DirectRetry, DirectRow, Fits, GB, Kind, MB, MockFile, MockTorrent, NewLink, Preview, PreviewFile, Seed, State, StateName};

struct File {
    name: &'static str,
    host: &'static str,
    bytes: f64,
    /// Of it, here.
    share: f64,
    state: StateName,
    content: ContentHint,
    down: f64,
}

const FOLDER: &str = "D:\\Downloads";

fn files() -> Vec<File> {
    use ContentHint::*;
    let of = |name, host, bytes, share, state, content, down| File { name, host, bytes, share, state, content, down };
    vec![
        of("ubuntu-26.04-desktop-amd64.iso", "releases.example.org", 6.2 * GB, 0.41, StateName::Downloading, Disk, 14.2 * MB),
        of("blender-5.1-windows-x64.msi", "download.example.com", 412. * MB, 0.63, StateName::Downloading, App, 0.),
        of("backup-2026-12-20.tar.zst", "files.example.net", 0., 0., StateName::Downloading, Archive, 3.1 * MB),
        of("lecture-07-signals.mp4", "media.example.edu", 1.4 * GB, 0., StateName::Queued, Video, 0.),
        of("field-guide-to-birds.pdf", "library.example.org", 88. * MB, 1., StateName::Done, Book, 0.),
        of("old-drivers.zip", "archive.example.com", 210. * MB, 0.12, StateName::Error, Archive, 0.),
        of("maps-europe.7z", "tiles.example.org", 9.8 * GB, 0.27, StateName::Paused, Archive, 0.),
    ]
}

/// The rows of `files`, before the torrents.
pub(super) fn set(st: &mut State) {
    let mut rows = Vec::new();
    for f in files() {
        let seed = Seed {
            state: Some(f.state),
            down: (f.down > 0.).then_some(f.down),
            folder: FOLDER.to_owned(),
            ..Seed::new(f.name, Kind::Intake, f.bytes.max(1.), f.content, f.share)
        };
        let now = crate::model::unix_now();
        let mut m = super::make_torrent(&mut st.r, &mut st.hash_n, &seed, now);
        become_file(&mut m, f.name, f.host, f.bytes as u64);
        let t = &mut m.t;
        t.progress_bytes = (f.bytes * f.share) as u64;
        if f.bytes == 0. {
            t.progress_bytes = (734. * MB) as u64;
        }
        t.downloaded_bytes = t.progress_bytes;
        t.finished = f.state == StateName::Done;
        t.finished_unix = t.finished.then(|| now - 1500);
        t.error = (f.state == StateName::Error)
            .then(|| "The server has no such file any more (HTTP 404)".to_owned());
        if let Some(d) = &mut t.direct {
            d.resumes = f.name != "maps-europe.7z";
            d.connections = if f.name.starts_with("ubuntu") { 4 } else { 1 };
            if f.name.starts_with("blender") {
                d.retry = Some(DirectRetry { in_secs: 18, tries: 3, why: "The connection ended before the file did".to_owned() });
            }
        }
        rows.push(m);
    }
    st.torrents.splice(0..0, rows);
}

/// Makes a mock torrent a file from a link: one file, no swarm.
fn become_file(m: &mut MockTorrent, name: &str, host: &str, bytes: u64) {
    m.files = vec![MockFile { path: vec![name.to_owned()], length: bytes }];
    let t = &mut m.t;
    t.name = name.to_owned();
    t.original_name = name.to_owned();
    t.ending = name.rsplit_once('.').map_or("", |(_, e)| e).into();
    (t.total_bytes, t.selected_bytes) = (bytes, bytes);
    (t.uploaded_bytes, t.up_bps, t.peers_connected) = (0, 0, 0);
    (t.seeders, t.leechers, t.availability, t.lone_pieces) = (None, None, None, None);
    (t.ratio_limit, t.queue_pos, t.root, t.info_hash_v2) = (None, None, None, None);
    t.peers.clear();
    t.trackers.clear();
    t.copy_marks.clear();
    t.up_hours.clear();
    t.pause_reason = (t.state == StateName::Paused).then_some(super::PauseReason::Manual);
    m.up_base = 0.;
    if t.folder.starts_with(FOLDER) {
        t.folder = FOLDER.to_owned();
    }
    t.direct = Some(DirectRow { host: host.to_owned(), size_known: bytes > 0, resumes: true, retry: None, connections: 0, needs_sign_in: false, video: false });
}

/// A second of one that waits to be asked for again.
pub(super) fn tick(m: &mut MockTorrent) {
    let Some(d) = &mut m.t.direct else { return };
    if m.t.state == StateName::Downloading
        && let Some(r) = &mut d.retry
    {
        r.in_secs = r.in_secs.saturating_sub(1);
        if r.in_secs == 0 {
            d.retry = None;
            m.down_base = 6. * MB;
        }
    }
}

/// Whether the demo has a file behind this link: its path ends like a file's.
pub(super) fn gives_a_file(url: &str) -> bool {
    file_in(url).is_some()
}

fn file_in(url: &str) -> Option<(String, String)> {
    let rest = url.split_once("://").filter(|(s, _)| s.eq_ignore_ascii_case("http") || s.eq_ignore_ascii_case("https"))?.1;
    let rest = rest.split(['?', '#']).next()?;
    let (host, path) = rest.split_once('/')?;
    let name = path.rsplit('/').next()?;
    let ending = name.rsplit_once('.')?.1.to_ascii_lowercase();
    let known = ["zip", "7z", "rar", "iso", "exe", "msi", "dmg", "pdf", "mp4", "mkv", "mp3", "gz", "zst", "m3u8", "mpd"];
    known.contains(&ending.as_str()).then(|| (host.to_owned(), name.to_owned()))
}

/// Such a link in the add dialog; "unknown" in it: a server that does not say the size.
pub(super) fn preview(st: &State, url: &str) -> Option<Preview> {
    let (host, name) = file_in(url)?;
    let here = st.torrents.iter().find(|m| m.t.direct.as_ref().is_some_and(|d| d.host == host) && m.t.original_name == name);
    let length = if url.contains("unknown") { 0 } else { (412. * MB) as u64 };
    Some(Preview {
        info_hash: here.map_or_else(|| format!("{:0>40}", bolttorrent_core::direct::id_of(url)), |m| m.t.info_hash.clone()),
        total_bytes: length,
        private: false,
        tracker_hosts: Vec::new(),
        files: vec![PreviewFile { index: 0, path: vec![name.clone()], length }],
        name,
        multi_file: false,
        already: here.map(|_| Kind::Intake),
        air: None,
        select_only: None,
        info_hash_v2: None,
        direct: Some(DirectLook { host, size_known: length > 0, resumes: true, video: None }),
    })
}

/// yt-dlp and ffmpeg: there with the scenario of links, or once they were chosen; "old" in the path: a version that is.
pub(super) fn tools(st: &State) -> VideoToolsView {
    let there = st.torrents.iter().any(|m| m.t.direct.is_some());
    let tool = |chosen: &Option<String>, name: &str, version: &str| {
        let path = chosen.clone().or_else(|| there.then(|| format!("C:\\Tools\\{name}.exe")));
        // By the file's own name: a Mac's folder for passing things is in /var/folders.
        let file = path.as_ref().map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p));
        let trouble = match file {
            Some(f) if f.contains("old") => Some(VideoToolTrouble::TooOld),
            Some(f) if !f.contains(name) => Some(VideoToolTrouble::NotIt),
            _ => None,
        };
        VideoTool { version: path.as_ref().filter(|_| trouble != Some(VideoToolTrouble::NotIt)).map(|_| version.to_owned()), path, trouble }
    };
    VideoToolsView { ytdlp: tool(&st.app.ytdlp, "yt-dlp", "2026.12.12"), ffmpeg: tool(&st.app.ffmpeg, "ffmpeg", "8.0.1") }
}

const LIGHTHOUSE: &str = "How a lighthouse works";

/// The video of a page: "nothing" in the address has none, "few" one file only, as without ffmpeg.
pub(super) fn look_at_page(st: &State, url: &str) -> anyhow::Result<Preview> {
    anyhow::ensure!(!url.contains("nothing"), "There is no video on this page that can be downloaded");
    let host = bolttorrent_core::SignedLink::from(url).host();
    let id = bolttorrent_core::direct::id_of(url);
    let pick = |formats: &[&str], height: Option<u32>, mb: f64, ending: &str| bolttorrent_core::VideoPick {
        formats: formats.iter().map(|f| (*f).to_owned()).collect(),
        height,
        sound: height.is_none(),
        ending: ending.to_owned(),
        bytes: Some((mb * MB) as u64),
        about: height != Some(1080),
    };
    let few = url.contains("few");
    let picks = match few {
        true => vec![pick(&["18"], Some(480), 96., "mp4"), pick(&["140"], None, 14., "m4a")],
        false => vec![
            pick(&["313", "251"], Some(2160), 1840., "webm"),
            pick(&["137", "140"], Some(1080), 412., "mp4"),
            pick(&["136", "140"], Some(720), 214., "mp4"),
            pick(&["135", "140"], Some(480), 121., "mp4"),
            pick(&["140"], None, 14., "m4a"),
        ],
    };
    let first = &picks[0];
    let (name, length) = (format!("{LIGHTHOUSE}.{}", first.ending), first.bytes.unwrap_or(0));
    Ok(Preview {
        already: st.torrents.iter().any(|m| m.t.info_hash == id).then_some(Kind::Intake),
        info_hash: id,
        total_bytes: length,
        private: false,
        tracker_hosts: Vec::new(),
        files: vec![PreviewFile { index: 0, path: vec![name.clone()], length }],
        name,
        multi_file: false,
        air: None,
        select_only: None,
        info_hash_v2: None,
        direct: Some(DirectLook { host, size_known: true, resumes: true, video: Some(bolttorrent_core::VideoLook { title: LIGHTHOUSE.to_owned(), picks, wants_ffmpeg: few }) }),
    })
}

pub(super) fn add_video(st: &mut State, link: &bolttorrent_core::VideoLink, req: &AddRequest) -> anyhow::Result<String> {
    let pick = link.pick.as_ref().ok_or_else(|| anyhow::anyhow!("Choose a quality first"))?;
    let p = look_at_page(st, &link.url)?;
    anyhow::ensure!(p.already.is_none(), "This download is already in the list");
    let name = req.opts.renames.get(&0).and_then(|n| n.last().cloned()).unwrap_or_else(|| format!("{}.{}", link.title, pick.ending));
    let bytes = pick.bytes.unwrap_or(0);
    let seed = Seed {
        state: Some(if req.start_paused { StateName::Paused } else { StateName::Downloading }),
        down: (!req.start_paused).then_some(7.2 * MB),
        folder: req.folder.clone(),
        ..Seed::new("file", Kind::Intake, (bytes as f64).max(1.), ContentHint::Video, 0.)
    };
    let now = crate::model::unix_now();
    let mut m = super::make_torrent(&mut st.r, &mut st.hash_n, &seed, now);
    become_file(&mut m, &name, &bolttorrent_core::SignedLink::from(link.url.as_str()).host(), bytes);
    (m.t.progress_bytes, m.t.added_unix) = (0, now);
    m.t.category = req.opts.category.clone().filter(|c| !c.is_empty());
    m.t.info_hash.clone_from(&p.info_hash);
    if let Some(d) = &mut m.t.direct {
        d.video = true;
    }
    st.torrents.push(m);
    Ok(p.info_hash)
}

/// "Use a new link": what the demo's servers say goes by a word in the address.
pub(super) fn look_at_new(st: &mut State, id: &str, link: &str) -> anyhow::Result<NewLink> {
    anyhow::ensure!(!link.contains("expired"), "The server refused the file (HTTP 403). The link may have expired or need a sign-in");
    let (host, _) = file_in(link).ok_or_else(|| anyhow::anyhow!("The link opens a web page now, not the file. It may have expired or need a sign-in"))?;
    let t = &st.find(id)?.t;
    let (had, here) = (Some(t.total_bytes).filter(|n| *n > 0), t.progress_bytes);
    let (fits, total) = match () {
        _ if here == 0 => (Fits::Fresh, had),
        _ if link.contains("other") => (Fits::OtherSize, had.map(|n| n * 2 + 7)),
        _ if link.contains("version") => (Fits::OtherVersion, had),
        _ if link.contains("whole") => (Fits::OnlyWhole, had),
        _ if link.contains("unknown") => (Fits::Unknown, None),
        _ if link.contains("date") => (Fits::OtherDate, had),
        _ => (Fits::Same, had),
    };
    Ok(NewLink { host, total, had, here, fits })
}

pub(super) fn use_new(st: &mut State, id: &str, link: &str, seen: Fits, start_over: bool) -> anyhow::Result<()> {
    let look = look_at_new(st, id, link)?;
    anyhow::ensure!(start_over || look.fits.is_as_good_as(seen), "The new link gives another file");
    let m = st.find(id)?;
    if start_over {
        m.t.progress_bytes = 0;
        m.t.total_bytes = look.total.unwrap_or(0);
        m.t.selected_bytes = m.t.total_bytes;
    }
    (m.t.state, m.t.pause_reason, m.t.error) = (StateName::Downloading, None, None);
    m.down_base = 6. * MB;
    if let Some(d) = &mut m.t.direct {
        (d.host, d.retry, d.size_known) = (look.host, None, look.total.is_some());
    }
    st.emit();
    Ok(())
}

/// Adds it: the row starts to download.
pub(super) fn add(st: &mut State, url: &str, folder: &str, name: Option<String>, paused: bool, category: Option<String>) -> Option<String> {
    let p = preview(st, url)?;
    let name = name.unwrap_or(p.name);
    let seed = Seed {
        state: Some(if paused { StateName::Paused } else { StateName::Downloading }),
        down: (!paused).then_some(9.4 * MB),
        folder: folder.to_owned(),
        ..Seed::new("file", Kind::Intake, (p.total_bytes as f64).max(1.), ContentHint::Archive, 0.)
    };
    let now = crate::model::unix_now();
    let mut m = super::make_torrent(&mut st.r, &mut st.hash_n, &seed, now);
    become_file(&mut m, &name, &p.direct?.host, p.total_bytes);
    m.t.info_hash.clone_from(&p.info_hash);
    (m.t.progress_bytes, m.t.added_unix, m.t.category) = (0, now, category);
    st.torrents.push(m);
    Some(p.info_hash)
}
