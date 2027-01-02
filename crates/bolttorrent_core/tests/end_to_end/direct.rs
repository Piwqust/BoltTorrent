//! Issue #46: files from http(s) links, against a server that can cut a connection, forget how to
//! send a part of a file, change the file or refuse it.

use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use bolttorrent_core::{
    AddRequest, Engine, EventKind, Fits, Kind, PauseReason, SeedState, SignedLink, Source, TorrentRow, copied_request,
    engine::NOT_A_TORRENT,
};
use crate::common::*;
use parking_lot::Mutex;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    runtime::Handle,
};

/// How the server behaves now.
#[derive(Clone)]
struct Way {
    data: Arc<Vec<u8>>,
    /// Knows `Range`.
    ranges: bool,
    etag: &'static str,
    /// Drops the connection after so many bytes of an answer.
    cut: Option<usize>,
    /// Another status and nothing else.
    status: Option<&'static str>,
    /// Bytes a second, about.
    pace: Option<usize>,
    head: &'static str,
    /// Connections it takes at once; the ones over that get this status, or nothing at all ("").
    most: (usize, &'static str),
    /// Sends a part of the file that is there now, whatever `If-Range` says.
    blind: bool,
    /// Raised by one: what is being sent breaks off.
    breaks: usize,
    /// It only sends on, to each of these in turn, under a path of its own each time.
    leads: Vec<String>,
    /// Each address gives the file once and is refused then.
    once: bool,
    /// So many of the next answers come from another server behind this address, which has this ETag.
    other: (usize, &'static str),
    /// What it says instead of the part it sends, for one that does not begin the file.
    says: Option<fn(usize, usize) -> String>,
    /// Sends no more than this at once, and not how large the file is.
    cap: Option<usize>,
    /// Refuses whoever does not send this cookie.
    wants: Option<&'static str>,
}

/// Connections it has now, and the most there were.
type Open = Arc<Mutex<(usize, usize)>>;

struct Server {
    base: String,
    way: Arc<Mutex<Way>>,
    /// The heads of the requests, small letters.
    asked: Arc<Mutex<Vec<String>>>,
    open: Open,
}

impl Server {
    async fn start(data: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let way = Arc::new(Mutex::new(Way {
            data: Arc::new(data),
            ranges: true,
            etag: "\"one\"",
            cut: None,
            status: None,
            pace: None,
            head: "Content-Type: application/octet-stream\r\n",
            most: (usize::MAX, ""),
            blind: false,
            breaks: 0,
            leads: Vec::new(),
            once: false,
            other: (0, ""),
            says: None,
            cap: None,
            wants: None,
        }));
        let open = Open::default();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (w, a, o) = (way.clone(), asked.clone(), open.clone());
        tokio::spawn(async move {
            while let Ok((conn, _)) = listener.accept().await {
                let (w, a, o) = (w.clone(), a.clone(), o.clone());
                tokio::spawn(async move {
                    answer(conn, w, a, &o).await;
                    o.lock().0 -= 1;
                });
            }
        });
        Self { base, way, asked, open }
    }

    /// The most connections there were at once since the last call.
    fn most_at_once(&self) -> usize {
        let mut open = self.open.lock();
        std::mem::replace(&mut open.1, 0)
    }

    fn set(&self, f: impl FnOnce(&mut Way)) {
        f(&mut self.way.lock());
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{path}", self.base)
    }

    /// The value of a header in the last request.
    fn last(&self, header: &str) -> Option<String> {
        let asked = self.asked.lock();
        let line = asked.last()?.lines().find(|l| l.starts_with(&format!("{header}: ")))?.to_owned();
        Some(line.split_once(": ")?.1.to_owned())
    }
}

async fn answer(mut conn: TcpStream, way: Arc<Mutex<Way>>, asked: Arc<Mutex<Vec<String>>>, open: &Open) {
    let at_once = {
        let mut open = open.lock();
        open.0 += 1;
        open.1 = open.1.max(open.0);
        open.0
    };
    let (mut buf, mut chunk) = (Vec::new(), [0u8; 2048]);
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        match conn.read(&mut chunk).await {
            Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
            _ => return,
        }
    }
    let head = String::from_utf8_lossy(&buf).to_lowercase();
    let path = head.split(' ').nth(1).unwrap_or_default().to_owned();
    let (turn, used) = {
        let mut asked = asked.lock();
        let used = asked.iter().any(|h| h.split(' ').nth(1) == Some(&path));
        asked.push(head.clone());
        (asked.len(), used)
    };
    let w = {
        let mut way = way.lock();
        let mut w = way.clone();
        if way.other.0 > 0 {
            way.other.0 -= 1;
            w.etag = w.other.1;
        }
        w
    };
    if !w.leads.is_empty() {
        let to = &w.leads[turn % w.leads.len()];
        let _ = conn.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {to}{path}-{turn}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await;
        return;
    }
    if w.wants.is_some_and(|c| !head.contains(&format!("\r\ncookie: {c}\r\n"))) {
        let _ = conn.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        return;
    }
    if w.once && used {
        let _ = conn.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
        return;
    }
    let over = (at_once > w.most.0).then_some(w.most.1);
    if over == Some("") {
        return;
    }
    if let Some(status) = w.status.or(over) {
        let _ = conn.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await;
        return;
    }
    let value = |name: &str| {
        let line = head.lines().find(|l| l.starts_with(&format!("{name}: ")))?;
        Some(line.split_once(": ")?.1.trim().to_owned())
    };
    let range = value("range").and_then(|r| {
        let (from, to) = r.strip_prefix("bytes=")?.split_once('-')?;
        Some((from.parse::<usize>().ok()?, to.parse::<usize>().map_or(w.data.len(), |to| w.data.len().min(to + 1))))
    });
    let same = w.blind || value("if-range").is_none_or(|v| v == w.etag);
    let all = w.data.len();
    let (status, from, to, range) = match range {
        Some((from, _)) if w.cap.is_some() && from >= all => {
            ("416 Range Not Satisfiable", 0, 0, format!("Content-Range: bytes */{all}\r\n"))
        }
        Some((from, to)) if w.ranges && same && from < all => {
            let to = w.cap.map_or(to, |cap| to.min(from + cap));
            let said = match (w.says.filter(|_| from > 0), w.cap) {
                (Some(says), _) => says(from, all),
                (None, Some(_)) => format!("bytes {from}-{}/*", to - 1),
                (None, None) => format!("bytes {from}-{}/{all}", to - 1),
            };
            ("206 Partial Content", from, to, format!("Content-Range: {said}\r\n"))
        }
        _ => ("200 OK", 0, w.data.len(), String::new()),
    };
    let body = &w.data[from..to];
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nETag: {}\r\n{}{range}Connection: close\r\n\r\n",
        body.len(),
        w.etag,
        w.head
    );
    if conn.write_all(head.as_bytes()).await.is_err() {
        return;
    }
    let body = &body[..w.cut.unwrap_or(body.len()).min(body.len())];
    match w.pace {
        None => {
            let _ = conn.write_all(body).await;
        }
        Some(pace) => {
            for part in body.chunks((pace / 20).max(1)) {
                if way.lock().breaks != w.breaks || conn.write_all(part).await.is_err() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }
    let _ = conn.shutdown().await;
}

async fn start(root: &Path) -> Engine {
    init_logs();
    let mut cfg = test_config(root);
    // Air stays away: the loopback adapter is free for downloads.
    cfg.interface = "Air test adapter".to_owned();
    let engine = Engine::start(cfg.clone(), FakeProbe::new(&cfg.interface, false), Handle::current()).unwrap();
    wait_until("Intake is up", 20, || engine.snapshot().intake_link.is_up()).await;
    engine
}

fn link(url: String, folder: &Path) -> AddRequest {
    AddRequest {
        source: Source::Url(url),
        kind: Kind::Intake,
        folder: folder.to_owned(),
        only_files: None,
        start_paused: false,
        ratio_limit: Some(2.0),
        opts: Default::default(),
    }
}

fn is(engine: &Engine, id: &str, f: impl Fn(&TorrentRow) -> bool) -> bool {
    engine.snapshot().torrents.iter().find(|t| t.info_hash == id).is_some_and(f)
}

/// The last bytes are counted a moment after the row says that it is here.
async fn counted(engine: &Engine, id: &str, bytes: usize) {
    wait_until("all of it is counted", 5, || row(engine, id).downloaded_bytes >= bytes as u64).await;
}

async fn done(engine: &Engine, id: &str) {
    wait_until("it is here", 40, || is(engine, id, |t| t.finished)).await;
}

fn names(folder: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

/// From a link to the file: what the dialog is told, the row, the name, the journal; a .torrent
/// under a link stays a torrent, a page is neither, and rules and scripts get no files.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_link_to_a_file_brings_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(1, 700_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    let url = server.url("get/7?key=secret");
    server.set(|w| w.head = "Content-Type: application/zip\r\nContent-Disposition: attachment; filename=\"My file.zip\"\r\n");

    let look = engine.preview_any(Kind::Intake, Source::Url(url.clone()), None).await.unwrap();
    let direct = look.direct.expect("a file");
    assert_eq!((look.name.as_str(), look.total_bytes, look.already), ("My file.zip", 700_000, None));
    assert!(direct.size_known && direct.host == "127.0.0.1", "{direct:?}");
    let other = engine.preview_for(Kind::Intake, Source::Url(url.clone()), None).await.unwrap_err();
    assert!(format!("{other:#}").contains(NOT_A_TORRENT), "{other:#}");

    // A file of that name is there already: it stays as it is.
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("My file.zip"), b"mine").unwrap();
    let id = engine.add_any(link(url.clone(), &folder)).await.unwrap();
    done(&engine, &id).await;
    assert_eq!(std::fs::read(folder.join("My file (2).zip")).unwrap(), data);
    assert_eq!(std::fs::read(folder.join("My file.zip")).unwrap(), b"mine");
    assert_eq!(names(&folder).len(), 2, "nothing unfinished is left: {:?}", names(&folder));
    let row = row(&engine, &id);
    assert_eq!((row.state, row.kind, row.progress_bytes), (SeedState::Done, Kind::Intake, 700_000));
    assert!(row.direct.is_some_and(|d| d.resumes && d.retry.is_none()));
    assert_eq!(engine.magnet_link(&id).unwrap(), url, "the link it came from");
    let told = || -> Vec<EventKind> { engine.events().iter().filter(|e| e.info_hash.as_ref() == Some(&id)).map(|e| e.kind).collect() };
    // The file is there a moment before the journal says so.
    wait_until("the journal tells it", 20, || told().len() > 1).await;
    assert_eq!(told(), [EventKind::DownloadDone, EventKind::Added]);
    let said = engine.add_any(link(url.clone(), &folder)).await.unwrap_err();
    assert!(format!("{said:#}").contains("already in the list"), "{said:#}");
    wait_until("the day counts it", 5, || engine.daily().0.last().is_some_and(|(_, d)| d.down >= 700_000)).await;

    // A page is no file, and a .torrent is a torrent.
    server.set(|w| w.head = "Content-Type: text/html\r\n");
    let page = engine.preview_any(Kind::Intake, Source::Url(server.url("page")), None).await.unwrap_err();
    assert!(format!("{page:#}").contains(NOT_A_TORRENT), "{page:#}");
    let tracker = FakeTracker::start().await;
    let torrent = make_single(dir.path(), 1, &tracker).await;
    let bytes = std::fs::read(&torrent.torrent_file).unwrap();
    server.set(|w| w.data = Arc::new(bytes));
    let look = engine.preview_any(Kind::Intake, Source::Url(server.url("one")), None).await.unwrap();
    assert!(look.direct.is_none());
    let asked = server.asked.lock().len();
    engine.add_any(link(server.url("one"), &folder)).await.unwrap();
    assert_eq!(server.asked.lock().len(), asked, "a link that works once is asked once");
    engine.shutdown().await;
}

/// A connection that breaks is taken up where it was, and a server that cannot send the rest sends
/// all of it again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_broken_connection_goes_on_from_where_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(2, 900_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    server.set(|w| w.cut = Some(400_000));
    let id = engine.add_any(link(server.url("a.bin"), &folder)).await.unwrap();
    wait_until("it waits to ask again", 20, || {
        is(&engine, &id, |t| t.state == SeedState::Downloading && t.direct.as_ref().is_some_and(|d| d.retry.is_some()))
    })
    .await;
    assert_eq!(row(&engine, &id).progress_bytes, 400_000);
    assert_eq!(names(&folder), ["a.bin.!qB"]);
    server.set(|w| w.cut = None);
    done(&engine, &id).await;
    assert_eq!(server.last("range").as_deref(), Some("bytes=400000-"));
    assert_eq!(server.last("if-range").as_deref(), Some("\"one\""));
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), data);

    server.set(|w| (w.cut, w.ranges) = (Some(400_000), false));
    let id = engine.add_any(link(server.url("b.bin"), &folder)).await.unwrap();
    wait_until("it broke", 20, || is(&engine, &id, |t| t.direct.as_ref().is_some_and(|d| d.retry.is_some()))).await;
    assert!(!row(&engine, &id).direct.unwrap().resumes);
    server.set(|w| w.cut = None);
    done(&engine, &id).await;
    assert_eq!(std::fs::read(folder.join("b.bin")).unwrap(), data);
    engine.shutdown().await;
}

/// Taken off the list while it comes, and put back or removed for good: nothing starts it a second
/// time beside its own end. Two of them on one file cut a finished one short, and left a piece of a
/// deleted one behind.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn one_taken_off_the_list_is_not_started_beside_its_own_end() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(7, 1_500_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    engine.set_max_active(30).await.unwrap();
    let mut adding = engine.torrents_snapshot().settings.adding.clone();
    adding.remove_mode = bolttorrent_core::RemoveMode::Delete;
    engine.set_adding(adding).await.unwrap();
    let folder = dir.path().join("in");
    server.set(|w| w.pace = Some(500_000));
    let mut ids = Vec::new();
    for n in 0..16 {
        ids.push(engine.add_any(link(server.url(&format!("{n}.bin")), &folder)).await.unwrap());
    }
    wait_until("all come", 20, || ids.iter().all(|id| is(&engine, id, |t| t.progress_bytes > 50_000))).await;
    // Over more than a second, so that the engine's tick falls into some of them.
    let (back, gone) = ids.split_at(10);
    for id in back {
        assert_eq!(engine.remove_many(vec![id.clone()], false, true).await.unwrap().done.len(), 1);
        engine.bring_back(vec![id.clone()]).await.unwrap();
        tokio::time::sleep(Duration::from_millis(90)).await;
    }
    for id in gone {
        assert_eq!(engine.remove_many(vec![id.clone()], true, false).await.unwrap().done.len(), 1);
        tokio::time::sleep(Duration::from_millis(90)).await;
    }
    server.set(|w| w.pace = None);
    for id in back {
        done(&engine, id).await;
    }
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let mut want: Vec<String> = (0..10).map(|n| format!("{n}.bin")).collect();
    want.sort();
    assert_eq!(names(&folder), want);
    for name in want {
        let got = std::fs::read(folder.join(&name)).unwrap();
        assert!(got == data, "{name}: {} bytes of {}", got.len(), data.len());
    }
    engine.shutdown().await;
}

/// Paused, closed, started again: it goes on with what it has. When the file changed on the server
/// meanwhile, the new one comes whole and no half of the old is in it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn it_goes_on_after_a_restart_and_never_mixes_two_files() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(3, 1_000_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    server.set(|w| w.pace = Some(400_000));
    let a = engine.add_any(link(server.url("a.bin"), &folder)).await.unwrap();
    let b = engine.add_any(link(server.url("b.bin"), &folder)).await.unwrap();
    wait_until("both came a way", 20, || [&a, &b].iter().all(|id| is(&engine, id, |t| t.progress_bytes > 100_000))).await;
    engine.pause_all(None, true).await.unwrap();
    wait_until("both stand", 5, || {
        [&a, &b].iter().all(|id| is(&engine, id, |t| t.state == SeedState::Paused && t.pause_reason == Some(PauseReason::Manual)))
    })
    .await;
    engine.shutdown().await;

    let engine = start(dir.path()).await;
    let had = row(&engine, &a).progress_bytes;
    assert!(had > 100_000 && had < 1_000_000, "{had}");
    // What a power cut leaves after the saved bytes is not taken for the file.
    let part = folder.join("a.bin.!qB");
    let mut bytes = std::fs::read(&part).unwrap();
    bytes.extend([0; 5000]);
    std::fs::write(&part, bytes).unwrap();
    server.set(|w| w.pace = None);
    engine.set_paused(&a, false).await.unwrap();
    done(&engine, &a).await;
    assert_eq!(server.last("range"), Some(format!("bytes={had}-")));
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), data);

    let new = noise(4, 800_000);
    server.set(|w| (w.data, w.etag) = (Arc::new(new.clone()), "\"two\""));
    engine.pause_all(None, false).await.unwrap();
    done(&engine, &b).await;
    assert_eq!(std::fs::read(folder.join("b.bin")).unwrap(), new);
    engine.shutdown().await;
}

/// A refusal is said once and not asked again by itself; one place at a time is kept; what leaves
/// the list can come back, and with its files it leaves nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn refusals_places_and_removal() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(5, 500_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    let look = engine.preview_any(Kind::Intake, Source::Url(server.url("a.bin")), None).await;
    assert!(look.is_ok());
    server.set(|w| w.status = Some("404 Not Found"));
    let a = engine.add_any(link(server.url("a.bin"), &folder)).await.unwrap();
    wait_until("it is refused", 20, || is(&engine, &a, |t| t.state == SeedState::Error)).await;
    let asked = server.asked.lock().len();
    assert!(row(&engine, &a).error.unwrap().contains("404"));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(server.asked.lock().len(), asked, "nobody asks again by itself");

    engine.set_max_active(1).await.unwrap();
    server.set(|w| (w.status, w.pace) = (None, Some(250_000)));
    engine.resume(vec![a.clone()]).await.unwrap();
    let b = engine.add_any(link(server.url("b.bin"), &folder)).await.unwrap();
    let c = engine.add_any(link(server.url("c.bin"), &folder)).await.unwrap();
    wait_until("one downloads, two wait", 10, || {
        is(&engine, &a, |t| t.state == SeedState::Downloading)
            && [&b, &c].iter().all(|id| is(&engine, id, |t| t.state == SeedState::Queued))
    })
    .await;
    engine.set_forced(&c, true).await.unwrap();
    wait_until("the forced one takes no place", 10, || is(&engine, &c, |t| t.state == SeedState::Downloading)).await;
    assert!(is(&engine, &b, |t| t.state == SeedState::Queued));
    // Out of the list and back, with what it has.
    wait_until("it has something", 10, || is(&engine, &c, |t| t.progress_bytes > 50_000)).await;
    let gone = engine.remove_many(vec![c.clone()], false, true).await.unwrap();
    assert_eq!(gone.done, std::slice::from_ref(&c));
    assert!(!engine.snapshot().torrents.iter().any(|t| t.info_hash == c));
    assert_eq!(engine.bring_back(vec![c.clone()]).await.unwrap().done, std::slice::from_ref(&c));
    assert!(row(&engine, &c).progress_bytes > 50_000);
    server.set(|w| w.pace = None);
    for id in [&a, &b, &c] {
        done(&engine, id).await;
    }
    assert_eq!(std::fs::read(folder.join("c.bin")).unwrap(), data);
    let mut adding = engine.snapshot().settings.adding.clone();
    adding.remove_mode = bolttorrent_core::RemoveMode::Delete;
    engine.set_adding(adding).await.unwrap();
    let gone = engine.remove_many(vec![a, b, c], true, true).await.unwrap();
    assert_eq!((gone.done.len(), gone.left.len(), names(&folder).len()), (3, 0, 0));
    engine.shutdown().await;
}

/// With an adapter chosen for downloads the file comes through it, and the download limit is
/// kept.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn it_goes_through_the_adapter_and_keeps_the_limit() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(6, 600_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    engine.set_intake_adapter(Some(loopback_adapter_name())).await.unwrap();
    wait_until("Intake is bound", 20, || engine.snapshot().intake_link.is_up()).await;
    engine.set_limits(None, Some(200)).await.unwrap();
    let from = Instant::now();
    server.set(|w| w.cut = Some(300_000));
    let id = engine.add_any(link(server.url("a.bin"), &folder)).await.unwrap();
    wait_until("the first part came", 20, || is(&engine, &id, |t| t.direct.as_ref().is_some_and(|d| d.retry.is_some()))).await;
    server.set(|w| w.cut = None);
    done(&engine, &id).await;
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), data);
    assert_eq!(server.last("range").as_deref(), Some("bytes=300000-"));
    // 600 kB at 200 KiB/s, less the second the bucket holds, twice.
    assert!(from.elapsed() > Duration::from_secs(1), "{:?}", from.elapsed());

    // The adapter goes: nothing downloads around it.
    engine.set_paused(&id, true).await.unwrap();
    server.set(|w| w.pace = Some(100_000));
    let b = engine.add_any(link(server.url("b.bin"), &folder)).await.unwrap();
    wait_until("it downloads", 20, || is(&engine, &b, |t| t.progress_bytes > 0)).await;
    engine.set_intake_adapter(Some("Missing test adapter".to_owned())).await.ok();
    wait_until("it waits for the network", 20, || is(&engine, &b, |t| t.state == SeedState::WaitingNetwork)).await;
    let asked = server.asked.lock().len();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(server.asked.lock().len(), asked);
    engine.shutdown().await;
}

/// Issue #83: a name the adapter's own DNS does not answer for is asked of the system, when that is
/// chosen, and the file still comes through the adapter.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_system_is_asked_for_names_when_that_is_chosen() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(7, 60_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    engine.set_intake_adapter(Some(loopback_adapter_name())).await.unwrap();
    let mut net = engine.net_extras().settings;
    net.system_dns = true;
    engine.set_net_extras(net).await.unwrap();
    wait_until("Intake is bound", 20, || engine.snapshot().intake_link.is_up()).await;
    let url = server.url("a.bin").replace("127.0.0.1", "localhost");
    assert!(url.contains("localhost"));
    let id = engine.add_any(link(url, &folder)).await.unwrap();
    done(&engine, &id).await;
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), data);
    engine.shutdown().await;
}

/// Issue #226: a link that expired half way is changed for a fresh one, and the download goes on from
/// there. A link to another file says so and throws nothing away before a yes.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_link_goes_on_with_what_is_here() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(8, 900_000);
    let old = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    let half_way = async |name: &str| {
        old.set(|w| (w.status, w.cut, w.head) = (None, Some(400_000), "Last-Modified: Mon, 04 Jan 2027 10:00:00 GMT\r\n"));
        let id = engine.add_any(link(old.url(name), &folder)).await.unwrap();
        wait_until("it came half way", 30, || is(&engine, &id, |t| t.progress_bytes == 400_000)).await;
        old.set(|w| w.status = Some("403 Forbidden"));
        wait_until("the link expired", 30, || is(&engine, &id, |t| t.state == SeedState::Error)).await;
        assert_eq!(row(&engine, &id).progress_bytes, 400_000);
        id
    };
    let id = half_way("a.bin").await;

    let fresh = Server::start(data.clone()).await;
    // Another size, another version, only the whole file: each says so, and nothing is lost.
    let looks = async |url: &str| engine.look_at_new_link(&id, url).await.unwrap().fits;
    fresh.set(|w| w.data = Arc::new(noise(9, 800_000)));
    let look = engine.look_at_new_link(&id, &fresh.url("b")).await.unwrap();
    assert_eq!((look.fits, look.had, look.total, look.here), (Fits::OtherSize, Some(900_000), Some(800_000), 400_000));
    assert!(engine.use_new_link(&id, &fresh.url("b"), look.fits, false).await.is_err());
    fresh.set(|w| (w.data, w.etag) = (Arc::new(data.clone()), "\"two\""));
    assert_eq!(looks(&fresh.url("c")).await, Fits::OtherVersion);
    fresh.set(|w| (w.etag, w.ranges) = ("W/\"two\"", false));
    assert_eq!(looks(&fresh.url("d")).await, Fits::OnlyWhole);
    fresh.set(|w| w.head = "Content-Type: text/html\r\n");
    assert!(engine.look_at_new_link(&id, &fresh.url("page")).await.is_err(), "a page is no file");
    assert!(engine.look_at_new_link(&id, "ftp://h/a.bin").await.is_err());
    fresh.set(|w| (w.ranges, w.head) = (true, ""));
    let now = row(&engine, &id);
    assert_eq!((now.progress_bytes, now.state), (400_000, SeedState::Error), "a look changes nothing");
    assert_eq!(engine.magnet_link(&id).unwrap(), old.url("a.bin"));

    // Another date is no certain sign of another file. Somebody who agreed to a link without that sign, and whose
    // link is looked at again, is asked anew.
    assert_eq!(looks(&fresh.url("h")).await, Fits::Same);
    fresh.set(|w| w.head = "Last-Modified: Tue, 05 Jan 2027 10:00:00 GMT\r\n");
    assert_eq!(looks(&fresh.url("i")).await, Fits::OtherDate);
    let worse = engine.use_new_link(&id, &fresh.url("h"), Fits::Same, false).await.unwrap_err();
    assert!(format!("{worse:#}").contains("something else"), "{worse:#}");
    assert_eq!(engine.magnet_link(&id).unwrap(), old.url("a.bin"));
    wait_until("it stands as before", 20, || is(&engine, &id, |t| t.state == SeedState::Error && t.progress_bytes == 400_000)).await;
    fresh.set(|w| w.head = "");

    // The same size and no ETag to compare: the same file. It is asked for its rest only.
    let url = fresh.url("e?token=new");
    assert_eq!(looks(&url).await, Fits::Same);
    engine.use_new_link(&id, &url, Fits::Same, false).await.unwrap();
    done(&engine, &id).await;
    assert_eq!(fresh.last("range").as_deref(), Some("bytes=400000-"));
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), data);
    assert_eq!(engine.magnet_link(&id).unwrap(), url);
    assert!(engine.use_new_link(&id, &url, Fits::Same, false).await.is_err(), "it is whole");

    // With a yes another file comes from its first byte, and nothing of the old one is in it.
    let id = half_way("f.bin").await;
    let other = noise(10, 500_000);
    fresh.set(|w| w.data = Arc::new(other.clone()));
    assert!(engine.look_at_new_link(&id, &url).await.is_err(), "another download has this link");
    engine.use_new_link(&id, &fresh.url("g"), Fits::OtherSize, true).await.unwrap();
    done(&engine, &id).await;
    assert_eq!(std::fs::read(folder.join("f.bin")).unwrap(), other);
    engine.shutdown().await;
}

// ---- a link that needs a sign-in (issue #226) -------------------------------------------------------------------

const COOKIE: &str = "sid=geheim; t=1";

/// What "Copy as cURL" gives for `url`.
fn copied(url: &str) -> SignedLink {
    let text = format!(
        "curl '{url}' \\\n -H 'accept: */*' \\\n -b '{COOKIE}' \\\n -H 'referer: {url}/geheim-page' \\\n -H 'user-agent: tester/9' \\\n -H 'authorization: Basic geheim'"
    );
    copied_request(&text).unwrap().unwrap()
}

fn signed(url: String, folder: &Path) -> AddRequest {
    AddRequest { source: Source::Signed(copied(&url)), ..link(url, folder) }
}

/// The server the command was copied for gets all of it with every request, over one connection and over several;
/// whoever it leads to gets the browser's name and nothing else, by another name, by another port, and through an
/// adapter as well.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_sign_in_goes_to_its_own_server_only() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(31, 24 * MB);
    let (site, other) = (Server::start(data.clone()).await, Server::start(data.clone()).await);
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 3).await;
    site.set(|w| (w.wants, w.pace) = (Some(COOKIE), Some(2 * MB)));
    let refused = engine.add_any(link(site.url("plain.bin"), &folder)).await.unwrap_err();
    assert!(format!("{refused:#}").contains("403"), "{refused:#}");
    for bound in [false, true] {
        if bound {
            engine.set_intake_adapter(Some(loopback_adapter_name())).await.unwrap();
            let mut net = engine.net_extras().settings;
            net.system_dns = true;
            engine.set_net_extras(net).await.unwrap();
            wait_until("Intake is bound", 20, || engine.snapshot().intake_link.is_up()).await;
        }
        site.asked.lock().clear();
        site.most_at_once();
        site.set(|w| w.leads.clear());
        let name = format!("own-{bound}.bin");
        let id = engine.add_any(signed(site.url(&name), &folder)).await.unwrap();
        done(&engine, &id).await;
        assert_eq!(std::fs::read(folder.join(&name)).unwrap(), data);
        assert!(site.most_at_once() > 1, "over several connections");
        let agents = |h: &str| h.matches("\r\nuser-agent: tester/9\r\n").count();
        for head in site.asked.lock().iter() {
            assert!(head.contains(&format!("\r\ncookie: {COOKIE}\r\n")) && head.contains("\r\nauthorization: basic geheim\r\n"), "{head}");
            assert!(head.contains("geheim-page\r\n") && agents(head) == 1, "{head}");
            assert!(head.matches("\r\nhost: ").count() == 1, "{head}");
        }

        for to in [other.base.clone(), other.base.replace("127.0.0.1", "localhost")] {
            other.asked.lock().clear();
            site.set(|w| w.leads = vec![format!("{to}/")]);
            let name = format!("led-{bound}-{}.bin", to.contains("localhost"));
            let id = engine.add_any(signed(site.url(&name), &folder)).await.unwrap();
            done(&engine, &id).await;
            let asked = other.asked.lock();
            assert!(asked.len() > 1);
            for head in asked.iter() {
                assert!(!head.contains("geheim") && !head.contains("\r\ncookie:") && !head.contains("\r\nreferer:"), "{head}");
                assert!(!head.contains("\r\nauthorization:") && agents(head) == 1, "{head}");
            }
        }
    }
    engine.shutdown().await;
}

/// Everything under `dir` that holds `text`.
fn files_with(dir: &Path, text: &str) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let path = e.path();
        if path.is_dir() {
            out.extend(files_with(&path, text));
        } else if std::fs::read(&path).unwrap_or_default().windows(text.len()).any(|w| w.eq_ignore_ascii_case(text.as_bytes())) {
            out.push(path);
        }
    }
    out
}

/// The sign-in is in no file, no event and no row. After a restart nothing is asked without it: the download says
/// what is missing, and goes on with what it has once the request is copied again.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_sign_in_is_never_written_down() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(32, 900_000);
    let site = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    site.set(|w| (w.wants, w.cut) = (Some(COOKIE), Some(400_000)));
    let id = engine.add_any(signed(site.url("a.bin"), &folder)).await.unwrap();
    wait_until("it came half way", 30, || is(&engine, &id, |t| t.progress_bytes == 400_000)).await;
    assert!(!row(&engine, &id).direct.unwrap().needs_sign_in);
    site.set(|w| w.status = Some("404 geheim"));
    wait_until("it is refused", 30, || is(&engine, &id, |t| t.state == SeedState::Error)).await;
    let told = format!("{:?} {:?} {:?}", engine.events(), engine.snapshot(), engine.magnet_link(&id));
    assert!(!told.contains("geheim") && !told.contains("sid="), "{told}");
    // With another sign-in for the same address the server is asked again: what one got says nothing of the other.
    site.set(|w| (w.status, w.cut) = (None, None));
    let asked = site.asked.lock().len();
    assert!(engine.look_at_new_link(&id, &site.url("a.bin")).await.is_err(), "without one it is refused");
    assert_eq!(engine.look_at_new_link(&id, copied(&site.url("a.bin"))).await.unwrap().fits, Fits::Same);
    assert!(site.asked.lock().len() >= asked + 2);
    engine.shutdown().await;
    assert_eq!(files_with(dir.path(), "geheim"), Vec::<std::path::PathBuf>::new());

    let engine = start(dir.path()).await;
    let asked = site.asked.lock().len();
    engine.resume(vec![id.clone()]).await.unwrap();
    wait_until("it says what is missing", 20, || {
        is(&engine, &id, |t| t.error.as_deref().is_some_and(|e| e.contains("sign-in") && e.contains("cURL")) && t.direct.as_ref().unwrap().needs_sign_in)
    })
    .await;
    assert_eq!(site.asked.lock().len(), asked, "nobody is asked without it");
    engine.use_new_link(&id, copied(&site.url("a.bin")), Fits::Same, false).await.unwrap();
    done(&engine, &id).await;
    assert_eq!(site.last("range").as_deref(), Some("bytes=400000-"));
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), data);

    // It went with the end of the download, and it goes with one that leaves the list.
    std::fs::remove_file(folder.join("a.bin")).unwrap();
    engine.download_again(&id).await.unwrap();
    wait_until("it is gone", 20, || is(&engine, &id, |t| t.direct.as_ref().unwrap().needs_sign_in && t.state == SeedState::Error)).await;
    let mut paused = signed(site.url("b.bin"), &folder);
    paused.start_paused = true;
    let b = engine.add_any(paused).await.unwrap();
    assert!(!row(&engine, &b).direct.unwrap().needs_sign_in);
    engine.remove_many(vec![b.clone()], false, true).await.unwrap();
    engine.bring_back(vec![b.clone()]).await.unwrap();
    assert!(row(&engine, &b).direct.unwrap().needs_sign_in);

    // A plain link that needs none takes its place.
    site.set(|w| w.wants = None);
    engine.use_new_link(&b, &site.url("free.bin"), Fits::Fresh, false).await.unwrap();
    done(&engine, &b).await;
    assert_eq!(site.last("cookie"), None);
    engine.shutdown().await;
}

/// A name and a password in the address, in a copied request and in an ordinary link, are a sign-in as well: sent to
/// that server, through an adapter too, and in no file. What a version before saved with them goes on as it did.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_password_in_an_address_is_never_written_down() {
    const SENT: &str = "basic bwu6ahvudgvyendlaq=="; // "me:hunterzwei", in small letters as the server keeps them
    let hides = |dir: &Path| {
        for word in ["hunterzwei", "bwu6ahvudgvyendlaq"] {
            assert_eq!(files_with(dir, word), Vec::<std::path::PathBuf>::new());
        }
    };
    let dir = tempfile::tempdir().unwrap();
    let data = noise(33, 900_000);
    let site = Server::start(data.clone()).await;
    let with = |name: &str| site.url(name).replace("://", "://me:hunterzwei@");
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    site.set(|w| w.cut = Some(400_000));
    let request = copied_request(&format!("curl '{}' -b 'sid=x'", with("copied.bin"))).unwrap().unwrap();
    let copied = AddRequest { source: Source::Signed(request), ..link(String::new(), &folder) };
    let mut ids = Vec::new();
    for req in [copied, link(with("plain.bin"), &folder), AddRequest { source: Source::File(with("file.bin").into()), ..link(String::new(), &folder) }] {
        let look = engine.preview_any(Kind::Intake, req.source.clone(), None).await.unwrap();
        assert!(look.direct.is_some() && look.already.is_none());
        assert_eq!(site.last("authorization").as_deref(), Some(SENT));
        let id = engine.add_any(req).await.unwrap();
        wait_until("it came half way", 30, || is(&engine, &id, |t| t.progress_bytes == 400_000)).await;
        ids.push(id);
    }
    site.set(|w| w.status = Some("404 Not Found"));
    for id in &ids {
        wait_until("it is refused", 30, || is(&engine, id, |t| t.state == SeedState::Error)).await;
        let told = format!("{:?} {:?} {:?}", engine.events(), engine.snapshot(), engine.magnet_link(id));
        assert!(!told.to_lowercase().contains("hunterzwei") && !told.to_lowercase().contains("bwu6"), "{told}");
    }
    assert!(engine.add_any(link(with("plain.bin"), &folder)).await.is_err(), "it is in the list");
    hides(dir.path());
    engine.shutdown().await;
    hides(dir.path());

    // It is asked for again after a restart, and the same link brings it.
    site.set(|w| (w.status, w.cut) = (None, None));
    let engine = start(dir.path()).await;
    let asked = site.asked.lock().len();
    engine.resume(ids.clone()).await.unwrap();
    for id in &ids {
        wait_until("it says what is missing", 20, || is(&engine, id, |t| t.error.is_some() && t.direct.as_ref().unwrap().needs_sign_in)).await;
    }
    assert_eq!(site.asked.lock().len(), asked, "nobody is asked without it");
    engine.use_new_link(&ids[1], &with("plain.bin"), Fits::Same, false).await.unwrap();
    done(&engine, &ids[1]).await;
    assert_eq!((site.last("authorization").as_deref(), site.last("range").as_deref()), (Some(SENT), Some("bytes=400000-")));
    assert_eq!(std::fs::read(folder.join("plain.bin")).unwrap(), data);

    engine.set_intake_adapter(Some(loopback_adapter_name())).await.unwrap();
    wait_until("Intake is bound", 20, || engine.snapshot().intake_link.is_up()).await;
    site.asked.lock().clear();
    let id = engine.add_any(link(with("bound.bin"), &folder)).await.unwrap();
    done(&engine, &id).await;
    assert_eq!(site.last("authorization").as_deref(), Some(SENT));
    engine.set_intake_adapter(None).await.unwrap();
    engine.shutdown().await;
    hides(dir.path());

    let file = files_with(dir.path(), "\"downloads\"").into_iter().find(|p| p.ends_with("direct.json")).unwrap();
    let mut list: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let old = list["downloads"].as_array_mut().unwrap().iter_mut().find(|d| d["id"] == ids[2].as_str()).unwrap();
    old["url"] = with("file.bin").into();
    (old["error"], old["paused"]) = (serde_json::Value::Null, "manual".into());
    old.as_object_mut().unwrap().remove("signed").unwrap();
    std::fs::write(&file, serde_json::to_vec(&list).unwrap()).unwrap();
    let engine = start(dir.path()).await;
    assert!(!row(&engine, &ids[2]).direct.unwrap().needs_sign_in);
    let twice = engine.add_any(link(with("file.bin"), &folder)).await.unwrap_err();
    assert!(format!("{twice:#}").contains("already in the list"), "{twice:#}");
    site.asked.lock().clear();
    engine.resume(vec![ids[2].clone()]).await.unwrap();
    done(&engine, &ids[2]).await;
    assert_eq!(site.last("authorization").as_deref(), Some(SENT));
    assert_eq!(std::fs::read(folder.join("file.bin")).unwrap(), data);
    engine.shutdown().await;
}

/// A .torrent that only members get is added as a torrent, to downloads only.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_torrent_behind_a_sign_in_is_a_torrent() {
    let dir = tempfile::tempdir().unwrap();
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    let torrent = TORRENT_OF_ONE_FILE.to_vec();
    let site = Server::start(torrent).await;
    site.set(|w| w.wants = Some(COOKIE));
    let source = Source::Signed(copied(&site.url("get.php")));
    let air = engine.preview_any(Kind::Air, source.clone(), Some(folder.clone())).await.unwrap_err();
    assert!(format!("{air:#}").contains(NOT_A_TORRENT) && site.asked.lock().is_empty(), "{air:#}");
    let look = engine.preview_any(Kind::Intake, source, None).await.unwrap();
    assert!(look.direct.is_none() && look.name == "one.bin");
    let mut req = signed(site.url("get.php"), &folder);
    req.start_paused = true;
    let id = engine.add_any(req).await.unwrap();
    assert!(row(&engine, &id).direct.is_none());
    engine.shutdown().await;
}

/// "one.bin", one piece, no trackers.
const TORRENT_OF_ONE_FILE: &[u8] =
    b"d4:infod6:lengthi5e4:name7:one.bin12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee";

// ---- several connections (issue #226) -------------------------------------------------------------

const MB: usize = 1 << 20;

async fn connections(engine: &Engine, n: u32) {
    let behaviour = bolttorrent_core::behaviour::Behaviour { direct_connections: n, ..Default::default() };
    engine.set_behaviour(behaviour).await.unwrap();
}

/// Looked at and added. The connection of the look has gone before the download begins.
async fn add(engine: &Engine, server: &Server, name: &str, folder: &Path) -> String {
    let url = server.url(name);
    wait_until("the one before is over", 20, || server.open.lock().0 == 0).await;
    engine.preview_any(Kind::Intake, Source::Url(url.clone()), None).await.unwrap();
    wait_until("the look is over", 20, || server.open.lock().0 == 0).await;
    server.asked.lock().clear();
    server.most_at_once();
    engine.add_any(link(url, folder)).await.unwrap()
}

/// One, four and sixteen bring the same file, and each byte once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn several_connections_bring_the_same_file() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(11, 40 * MB + 12_345);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    for (n, pace) in [(1, 30), (4, 8), (16, 2)] {
        connections(&engine, n).await;
        server.set(|w| w.pace = Some(pace * MB));
        let name = format!("{n}.bin");
        let id = add(&engine, &server, &name, &folder).await;
        let seen = |t: &TorrentRow| t.direct.as_ref().is_some_and(|d| d.connections == n);
        wait_until("they all run, and the row says so", 20, || is(&engine, &id, seen)).await;
        done(&engine, &id).await;
        assert!(std::fs::read(folder.join(&name)).unwrap() == data, "{n}: another file");
        assert_eq!(server.most_at_once(), n as usize);
        let t = row(&engine, &id);
        assert_eq!((t.downloaded_bytes, t.direct.unwrap().connections), (data.len() as u64, 0), "{n}");
        // Every part was asked for by the version of the file.
        let asked = server.asked.lock();
        let parts: Vec<&String> = asked.iter().filter(|h| !h.contains("range: bytes=0-")).collect();
        assert!(parts.len() + 1 >= n as usize && parts.iter().all(|h| h.contains("if-range: \"one\"")), "{asked:?}");
    }
    engine.shutdown().await;
}

/// One connection where a server knows no parts or does not name the version of its file, and where it
/// refuses more, in whatever way: the download goes on and never fails.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_server_that_refuses_more_gets_fewer() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(12, 12 * MB);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    server.set(|w| w.pace = Some(12 * MB));
    let brings = async |name: &str| {
        let id = add(&engine, &server, name, &folder).await;
        let trouble = std::cell::Cell::new(false);
        wait_until("it is here", 40, || {
            is(&engine, &id, |t| {
                let now = t.error.is_some() || t.direct.as_ref().is_some_and(|d| d.retry.is_some());
                trouble.set(trouble.get() || now);
                t.finished
            })
        })
        .await;
        assert!(!trouble.get(), "{name}: it stopped on the way");
        assert!(std::fs::read(folder.join(name)).unwrap() == data, "{name}: another file");
        server.asked.lock().len()
    };
    server.set(|w| w.ranges = false);
    assert_eq!(brings("whole").await, 1);
    server.set(|w| (w.ranges, w.etag) = (true, "W/\"one\""));
    assert_eq!(brings("nameless").await, 1);
    server.set(|w| w.etag = "\"one\"");
    for (name, over) in [("403", "403 Forbidden"), ("429", "429 Too Many Requests"), ("503", "503 Busy"), ("reset", "")] {
        server.set(|w| w.most = (1, over));
        let asked = brings(name).await;
        assert!((2..=4).contains(&asked), "{name}: asked {asked} times");
    }
    // Two are allowed: two run.
    server.set(|w| w.most = (2, "429 Too Many Requests"));
    assert!(brings("two").await >= 2);
    engine.shutdown().await;
}

/// The file changes on the server while four connections bring it. What comes is the old one whole or
/// the new one whole, also from a server that does not look at `If-Range`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_that_changes_half_way_is_never_glued() {
    let dir = tempfile::tempdir().unwrap();
    let (old, new) = (noise(13, 24 * MB), noise(14, 24 * MB));
    let server = Server::start(old.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    for (name, blind, breaks) in [("a", false, true), ("b", true, true), ("c", true, false)] {
        server.set(|w| (w.data, w.etag, w.blind, w.pace) = (Arc::new(old.clone()), "\"one\"", blind, Some(3 * MB)));
        let id = engine.add_any(link(server.url(name), &folder)).await.unwrap();
        let four = |t: &TorrentRow| t.progress_bytes > 4 << 20 && t.direct.as_ref().is_some_and(|d| d.connections == 4);
        wait_until("four bring it", 20, || is(&engine, &id, four)).await;
        server.set(|w| {
            (w.data, w.etag, w.pace) = (Arc::new(new.clone()), "\"two\"", Some(40 * MB));
            w.breaks += usize::from(breaks);
        });
        done(&engine, &id).await;
        let got = std::fs::read(folder.join(name)).unwrap();
        // The connections that were not broken bring the old one to its end.
        assert!(got == if breaks { &new[..] } else { &old[..] }, "{name}: neither the one nor the other");
    }
    engine.shutdown().await;
}

/// A pause keeps what every connection brought, and going on asks for nothing twice, also with fewer of
/// them. The limit holds for all of them together.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pause_keeps_every_part_and_the_limit_is_one() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(15, 24 * MB);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    server.set(|w| w.pace = Some(2 * MB));
    let id = engine.add_any(link(server.url("a"), &folder)).await.unwrap();
    wait_until("it came a way", 20, || is(&engine, &id, |t| t.progress_bytes > 6 << 20)).await;
    engine.set_paused(&id, true).await.unwrap();
    let saved = || std::fs::read_to_string(dir.path().join("bolttorrent-data").join("direct.json")).unwrap_or_default();
    wait_until("the parts are saved", 10, || saved().contains("\"parts\"")).await;
    wait_until("nothing comes any more", 10, || server.open.lock().0 == 0).await;
    let had = row(&engine, &id).progress_bytes;
    assert!(had > 6 << 20, "{had}");
    engine.shutdown().await;

    let engine = start(dir.path()).await;
    assert_eq!(row(&engine, &id).progress_bytes, had, "a restart loses none of it");
    connections(&engine, 1).await;
    engine.set_limits(None, Some(6 * 1024)).await.unwrap();
    server.set(|w| w.pace = None);
    server.most_at_once();
    let from = Instant::now();
    engine.set_paused(&id, false).await.unwrap();
    wait_until("some more came", 20, || is(&engine, &id, |t| t.progress_bytes > had + (1 << 20))).await;
    connections(&engine, 4).await;
    done(&engine, &id).await;
    let least = (data.len() as u64 - had) as f64 / (6 << 20) as f64 - 0.5;
    assert!(from.elapsed().as_secs_f64() > least, "{:?} for what takes {least:.1} s", from.elapsed());
    assert!(std::fs::read(folder.join("a")).unwrap() == data, "another file");
    assert_eq!(row(&engine, &id).downloaded_bytes, data.len() as u64, "each byte came once");
    engine.shutdown().await;
}

/// What several connections brought is kept with a new link too, also when its server names no version
/// and the rest comes over one connection.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_link_fills_the_gaps_between_the_parts() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(18, 16 * MB);
    let old = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    old.set(|w| w.pace = Some(2 * MB));
    let id = engine.add_any(link(old.url("a"), &folder)).await.unwrap();
    wait_until("it came a way", 20, || is(&engine, &id, |t| t.progress_bytes > 4 << 20)).await;
    engine.set_paused(&id, true).await.unwrap();
    wait_until("nothing comes any more", 10, || old.open.lock().0 == 0).await;
    let list = dir.path().join("bolttorrent-data").join("direct.json");
    wait_until("the parts are saved", 10, || std::fs::read_to_string(&list).is_ok_and(|s| s.contains("\"parts\""))).await;
    let fresh = Server::start(data.clone()).await;
    fresh.set(|w| w.etag = "W/\"x\"");
    let look = engine.look_at_new_link(&id, &fresh.url("a")).await.unwrap();
    assert_eq!(look.fits, Fits::Same);
    // The list is told a moment after the download stands.
    wait_until("the row says what the look does", 10, || row(&engine, &id).progress_bytes == look.here).await;
    engine.use_new_link(&id, &fresh.url("a"), look.fits, false).await.unwrap();
    done(&engine, &id).await;
    assert!(std::fs::read(folder.join("a")).unwrap() == data, "another file");
    counted(&engine, &id, data.len()).await;
    assert_eq!(row(&engine, &id).downloaded_bytes, data.len() as u64, "nothing came twice");
    engine.shutdown().await;
}

/// The program is gone without a word, as in a power cut: what the list says is on the disk is there,
/// and nothing else is believed. The version before goes on from the beginning it knows.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn after_a_crash_only_what_was_flushed_is_believed() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(16, 48 * MB);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    server.set(|w| w.pace = Some(MB / 2));
    let id = engine.add_any(link(server.url("a"), &folder)).await.unwrap();
    let list = dir.path().join("bolttorrent-data").join("direct.json");
    let saved = || std::fs::read_to_string(&list).unwrap_or_default();
    wait_until("the parts are saved on the way", 30, || saved().contains("\"parts\"")).await;
    // First the list, then the file: what is in the file later may be there or not.
    let text = saved();
    let mut file = std::fs::read(folder.join("a.!qB")).unwrap();
    engine.shutdown().await;

    let mut doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    let d = &mut doc["downloads"][0];
    let mut known = vec![(0, d["have"].as_u64().unwrap() as usize)];
    known.extend(d["parts"].as_array().unwrap().iter().map(|p| (p[0].as_u64().unwrap() as usize, p[1].as_u64().unwrap() as usize)));
    assert!(known.len() > 2, "{known:?}");
    for (i, b) in file.iter_mut().enumerate() {
        if !known.iter().any(|(from, to)| (*from..*to).contains(&i)) {
            *b = 0xAA;
        }
    }
    let known: usize = known.iter().map(|(from, to)| to - from).sum();
    server.set(|w| w.pace = None);
    for knows_parts in [true, false] {
        let other = tempfile::tempdir().unwrap();
        let folder = other.path().join("in");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.!qB"), &file).unwrap();
        let d = &mut doc["downloads"][0];
        d["folder"] = folder.to_str().unwrap().into();
        if !knows_parts {
            d.as_object_mut().unwrap().remove("parts");
        }
        let have = d["have"].as_u64().unwrap();
        let settings = other.path().join("bolttorrent-data");
        std::fs::create_dir_all(&settings).unwrap();
        std::fs::write(settings.join("direct.json"), doc.to_string()).unwrap();
        let engine = start(other.path()).await;
        let here = if knows_parts { known as u64 } else { have };
        assert!(row(&engine, &id).progress_bytes >= here);
        done(&engine, &id).await;
        assert!(std::fs::read(folder.join("a")).unwrap() == data, "what was not flushed was believed");
        engine.shutdown().await;
    }
}

/// The disk refuses a piece on the way, and takes everything again later. What it did not take is not
/// believed, and what it took is kept: the file is whole and right.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_the_disk_did_not_take_is_asked_for_again() {
    use std::os::windows::io::AsRawHandle as _;
    use windows_sys::Win32::Storage::FileSystem::{LockFile, UnlockFile};
    let dir = tempfile::tempdir().unwrap();
    let data = noise(19, 24 * MB);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    for (n, pace) in [(1, 200 << 10), (2, 100 << 10)] {
        connections(&engine, n).await;
        server.set(|w| w.pace = Some(pace));
        let name = format!("{n}.bin");
        let id = add(&engine, &server, &name, &folder).await;
        let part = folder.join(format!("{name}.!qB"));
        wait_until("the file is there", 20, || part.exists()).await;
        let file = std::fs::OpenOptions::new().read(true).write(true).open(&part).unwrap();
        // So slow that only the second time the buffers are passed on, eight seconds from the start, comes here:
        // then it is the flush that fails, and the next one would say that all is well.
        let at = (pace * 6) as u32;
        // SAFETY: the handle lives to the end of the turn.
        assert_ne!(unsafe { LockFile(file.as_raw_handle(), at, 0, 64 << 10, 0) }, 0);
        wait_until("the disk refuses", 30, || is(&engine, &id, |t| t.state == SeedState::Error)).await;
        assert!(row(&engine, &id).error.unwrap().contains("Could not write"));
        // SAFETY: as above.
        assert_ne!(unsafe { UnlockFile(file.as_raw_handle(), at, 0, 64 << 10, 0) }, 0);
        drop(file);
        server.set(|w| w.pace = None);
        server.asked.lock().clear();
        engine.set_paused(&id, false).await.unwrap();
        done(&engine, &id).await;
        let first = server.asked.lock()[0].clone();
        assert!(!first.contains("range: bytes=0-"), "{n}: all of it was thrown away: {first}");
        assert!(std::fs::read(folder.join(&name)).unwrap() == data, "{n}: wrong bytes in a finished file");
    }
    engine.shutdown().await;
}

/// Behind one address there are servers that name the same file differently, and addresses that work
/// once. Every part is asked for where the first answer came from, and nothing comes twice.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mirrors_behind_one_address_cost_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(20, 16 * MB);
    let (front, a, b) = (Server::start(Vec::new()).await, Server::start(data.clone()).await, Server::start(data.clone()).await);
    b.set(|w| w.etag = "\"two\"");
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    for s in [&a, &b] {
        s.set(|w| w.pace = Some(4 * MB));
    }
    front.set(|w| w.leads = vec![a.base.clone(), b.base.clone()]);
    for once in [false, true] {
        let name = format!("{once}.bin");
        if once {
            front.set(|w| w.leads = vec![a.base.clone()]);
            a.set(|w| w.once = true);
        }
        let id = engine.add_any(link(front.url(&name), &folder)).await.unwrap();
        let four = |t: &TorrentRow| t.direct.as_ref().is_some_and(|d| d.connections == 4);
        wait_until("four bring it", 20, || is(&engine, &id, four)).await;
        done(&engine, &id).await;
        assert!(std::fs::read(engine.direct_file(&id).unwrap()).unwrap() == data, "{name}: another file");
        counted(&engine, &id, data.len()).await;
        assert_eq!(row(&engine, &id).downloaded_bytes, data.len() as u64, "{name}: some came twice");
        assert_eq!(engine.magnet_link(&id).unwrap(), front.url(&name), "the link stays the person's own");
    }
    engine.shutdown().await;
}

/// One answer that names another version is not enough to throw away what is here: another server behind
/// the same address may have given it. Nor is it on the way, for the last part.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn another_version_is_asked_about_again() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(21, 900_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    server.set(|w| w.cut = Some(400_000));
    let id = engine.add_any(link(server.url("a.bin"), &folder)).await.unwrap();
    wait_until("it broke", 20, || is(&engine, &id, |t| t.direct.as_ref().is_some_and(|d| d.retry.is_some()))).await;
    server.set(|w| (w.cut, w.other) = (None, (2, "\"two\"")));
    done(&engine, &id).await;
    assert!(std::fs::read(folder.join("a.bin")).unwrap() == data);
    assert_eq!(row(&engine, &id).downloaded_bytes, 900_000, "what was here was thrown away");

    // Four connections; all are refused but the first, and the rest is asked for when that one is done.
    let data = noise(22, 12 * MB);
    server.set(|w| (w.data, w.pace, w.most) = (Arc::new(data.clone()), Some(4 * MB), (2, "429 Too Many Requests")));
    connections(&engine, 2).await;
    let id = add(&engine, &server, "b.bin", &folder).await;
    wait_until("two bring it", 20, || is(&engine, &id, |t| t.direct.as_ref().is_some_and(|d| d.connections == 2))).await;
    server.set(|w| (w.breaks, w.other) = (w.breaks + 1, (2, "\"two\"")));
    done(&engine, &id).await;
    assert!(std::fs::read(folder.join("b.bin")).unwrap() == data);
    // What had come and was not written when the connections broke is not counted here.
    assert_eq!(row(&engine, &id).downloaded_bytes, data.len() as u64, "what was here was thrown away");
    engine.shutdown().await;
}

/// An answer that gives nothing, whatever it says, is a refusal: it is not asked for again without a wait.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_empty_part_is_not_asked_for_in_a_loop() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(23, 12 * MB);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    let empty: fn(usize, usize) -> String = |from, all| format!("bytes {from}-{}/{all}", from - 1);
    let backward: fn(usize, usize) -> String = |from, all| format!("bytes {from}-0/{all}");
    for (name, says) in [("empty", empty), ("backward", backward)] {
        server.set(|w| (w.says, w.pace) = (Some(says), Some(4 * MB)));
        let id = add(&engine, &server, name, &folder).await;
        wait_until("it came a way", 20, || is(&engine, &id, |t| t.progress_bytes > 8 << 20)).await;
        let asked = server.asked.lock().len();
        assert!(asked <= 4, "{name}: asked {asked} times beside the one that brings it");
        // The one that brought it breaks: the rest is asked for again and again, with waits.
        server.set(|w| w.breaks += 1);
        tokio::time::sleep(Duration::from_secs(3)).await;
        let asked = server.asked.lock().len() - asked;
        assert!(asked <= 8, "{name}: asked {asked} times in three seconds");
        server.set(|w| (w.says, w.pace) = (None, None));
        done(&engine, &id).await;
        assert!(std::fs::read(folder.join(name)).unwrap() == data, "{name}: another file");
    }
    engine.shutdown().await;
}

/// A server that gives a megabyte at a time and never the size: the end of one is not the end of the file.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_piece_of_unknown_size_is_not_the_whole_file() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(24, 3 * MB + 77);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    server.set(|w| w.cap = Some(MB));
    let id = engine.add_any(link(server.url("a.bin"), &folder)).await.unwrap();
    done(&engine, &id).await;
    let got = std::fs::read(folder.join("a.bin")).unwrap();
    assert!(got == data, "{} bytes of {}", got.len(), data.len());
    counted(&engine, &id, data.len()).await;
    assert_eq!(row(&engine, &id).downloaded_bytes, data.len() as u64, "nothing came twice");
    engine.shutdown().await;
}

/// The server sends only the whole file by now, and it is the same one: the parts that are here stay, and
/// only what lies between them is written.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_whole_answer_fills_the_gaps() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(25, 16 * MB);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    connections(&engine, 4).await;
    server.set(|w| w.pace = Some(MB));
    let id = add(&engine, &server, "a", &folder).await;
    wait_until("it came a way", 20, || is(&engine, &id, |t| t.progress_bytes > 6 << 20)).await;
    engine.set_paused(&id, true).await.unwrap();
    wait_until("nothing comes any more", 10, || server.open.lock().0 == 0).await;
    let list = dir.path().join("bolttorrent-data").join("direct.json");
    wait_until("the parts are saved", 10, || std::fs::read_to_string(&list).is_ok_and(|s| s.contains("\"parts\""))).await;
    let had = row(&engine, &id).progress_bytes;
    // It breaks in the first gap, and nothing is lost by that.
    server.set(|w| (w.ranges, w.pace, w.cut) = (false, None, Some(3 * MB)));
    engine.set_paused(&id, false).await.unwrap();
    wait_until("it broke", 30, || is(&engine, &id, |t| t.direct.as_ref().is_some_and(|d| d.retry.is_some()))).await;
    let now = row(&engine, &id).progress_bytes;
    assert!(now >= had, "{now} of {had}");
    server.set(|w| w.cut = None);
    done(&engine, &id).await;
    assert!(std::fs::read(folder.join("a")).unwrap() == data, "another file");
    engine.shutdown().await;
}

/// Whole on the disk, and the program was gone before it gave the file its name: no server is needed any
/// more, a new link loses nothing, and what lies behind the end of the file is no part of it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_that_is_whole_needs_no_server() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(26, 300_000);
    let server = Server::start(data.clone()).await;
    let folder = dir.path().join("in");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.!qB"), [&data[..], &[0; 5000]].concat()).unwrap();
    let id = "a".repeat(40);
    let doc = serde_json::json!({ "downloads": [{
        "id": id, "url": server.url("a"), "name": "a", "folder": folder, "ending": ".!qB", "added_unix": 1,
        "total": data.len(), "have": data.len(), "etag": "\"one\"", "resumes": true, "paused": "manual",
    }] });
    let settings = dir.path().join("bolttorrent-data");
    std::fs::create_dir_all(&settings).unwrap();
    std::fs::write(settings.join("direct.json"), doc.to_string()).unwrap();
    let engine = start(dir.path()).await;
    wait_until("it is in the list", 10, || is(&engine, &id, |t| t.state == SeedState::Paused)).await;
    for ranges in [true, false] {
        server.set(|w| w.ranges = ranges);
        assert_eq!(engine.look_at_new_link(&id, &server.url("b")).await.unwrap().fits, Fits::Same, "{ranges}");
    }
    server.set(|w| w.status = Some("403 Forbidden"));
    engine.set_paused(&id, false).await.unwrap();
    done(&engine, &id).await;
    assert!(std::fs::read(folder.join("a")).unwrap() == data);
    engine.shutdown().await;
}

/// By hand: what several connections bring, and what they cost.
/// `mbx test -p bolttorrent-core --test end_to_end -- --ignored --nocapture what_connections_bring`
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "measures"]
async fn what_connections_bring() {
    let dir = tempfile::tempdir().unwrap();
    let data = noise(17, 100_000_000);
    let server = Server::start(data.clone()).await;
    let engine = start(dir.path()).await;
    let folder = dir.path().join("in");
    for (pace, n) in [(Some(2_000_000), 1), (Some(2_000_000), 4), (None, 1), (None, 4), (None, 16), (None, 1), (None, 4), (None, 16)] {
        connections(&engine, n).await;
        server.set(|w| w.pace = pace);
        let url = server.url(&format!("{n}-{}", server.asked.lock().len()));
        let (from, cpu) = (Instant::now(), processor_time());
        let id = engine.add_any(link(url, &folder)).await.unwrap();
        while !is(&engine, &id, |t| t.finished) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        println!("pace {pace:?}, {n} connections: {:.2?}, processor {:.2?}", from.elapsed(), processor_time() - cpu);
    }
    engine.shutdown().await;
}

/// Of this whole process, the server in it too.
#[cfg(windows)]
fn processor_time() -> Duration {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentProcess, GetProcessTimes},
    };
    let mut times = [FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 }; 4];
    let [made, gone, kernel, user] = &mut times;
    // SAFETY: the handle is this process, and the four are writable.
    unsafe { GetProcessTimes(GetCurrentProcess(), made, gone, kernel, user) };
    let of = |t: &FILETIME| (u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime)) * 100;
    Duration::from_nanos(of(&times[2]) + of(&times[3]))
}

#[cfg(not(windows))]
fn processor_time() -> Duration {
    Duration::ZERO
}

/// By hand, over the internet: `BT_LINK` downloads into `BT_FOLDER`, with a pause half way.
/// `cargo test -p bolttorrent-core --test direct -- --ignored a_real_link`
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "asks a server on the internet"]
async fn a_real_link() {
    let (url, folder) = (std::env::var("BT_LINK").unwrap(), std::env::var("BT_FOLDER").unwrap());
    let dir = tempfile::tempdir().unwrap();
    let engine = start(dir.path()).await;
    let look = engine.preview_any(Kind::Intake, Source::Url(url.clone()), None).await.unwrap();
    println!("{} {} {:?}", look.name, look.total_bytes, look.direct);
    let from = Instant::now();
    let id = engine.add_any(link(url, Path::new(&folder))).await.unwrap();
    let half = look.total_bytes / 2;
    wait_until("half of it", 120, || is(&engine, &id, |t| t.finished || t.progress_bytes > half)).await;
    if !row(&engine, &id).finished {
        engine.set_paused(&id, true).await.unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
        println!("paused at {}, {:?}", row(&engine, &id).progress_bytes, row(&engine, &id).direct);
        engine.set_paused(&id, false).await.unwrap();
    }
    wait_until("the whole of it", 300, || is(&engine, &id, |t| t.finished || t.state == SeedState::Error)).await;
    println!("{:?} in {:?}: {:?}", row(&engine, &id).state, from.elapsed(), row(&engine, &id).error);
    engine.shutdown().await;
}
