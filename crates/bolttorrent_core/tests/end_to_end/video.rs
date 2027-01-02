//! Issue #227: a video from a page, brought by a program that is not ours. Here that program is made up
//! (`tests/fake/ytdlp.rs`): it asks nobody and starts another one beside itself, which has to end with it.

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

use bolttorrent_core::{
    AddRequest, Engine, EngineOptions, Kind, PauseReason, Preview, SeedState, Source, TorrentRow, VideoLink, VideoTools,
};
use tokio::runtime::Handle;

use crate::common::*;

const PAGE: &str = "https://films.example/watch?v=1&key=geheim";

/// Compiled once for all of these.
fn program() -> &'static Path {
    static MADE: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    &MADE
        .get_or_init(|| {
            let dir = tempfile::tempdir().unwrap();
            let exe = dir.path().join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake/ytdlp.rs");
            let mut rustc = std::process::Command::new("rustc");
            rustc.args(["--edition", "2024", "-o"]).arg(&exe).arg(source);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt as _;
                rustc.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
            }
            let out = rustc.output().expect("rustc");
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
            (dir, exe)
        })
        .1
}

struct World {
    dir: tempfile::TempDir,
    engine: Engine,
}

impl World {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("fake")).unwrap();
        let w = Self { engine: start(dir.path()).await, dir };
        w.say("size", "3000000");
        w.say("page", &page());
        w.tools();
        w
    }

    fn tools(&self) {
        self.engine.set_video_tools(VideoTools {
            program: Some(program().to_owned()),
            joins: Some("ffmpeg-of-nobody".into()),
            refused: None,
            env: std::env::vars_os().chain([("BT_FAKE".into(), self.fake("").into())]).collect(),
        });
    }

    fn fake(&self, name: &str) -> PathBuf {
        self.dir.path().join("fake").join(name)
    }

    fn say(&self, name: &str, text: &str) {
        std::fs::write(self.fake(name), text).unwrap();
    }

    fn said(&self, name: &str) -> String {
        std::fs::read_to_string(self.fake(name)).unwrap_or_default()
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("in")
    }

    /// The commands so far, each with the proxies it had.
    fn asked(&self) -> Vec<(Vec<String>, String)> {
        let one = |l: &str| l.split_once('\t').map(|(a, p)| (a.split('\u{1}').map(str::to_owned).collect(), p.to_owned()));
        self.said("asked").lines().filter_map(one).collect()
    }

    async fn look(&self) -> anyhow::Result<Preview> {
        self.engine.preview_any(Kind::Intake, Source::Video(VideoLink { url: PAGE.into(), title: String::new(), pick: None }), None).await
    }

    fn request(&self, look: &Preview, i: usize) -> AddRequest {
        let video = look.direct.as_ref().unwrap().video.as_ref().unwrap();
        AddRequest {
            source: Source::Video(VideoLink { url: PAGE.into(), title: video.title.clone(), pick: Some(video.picks[i].clone()) }),
            kind: Kind::Intake,
            folder: self.folder(),
            only_files: None,
            start_paused: false,
            ratio_limit: None,
            opts: Default::default(),
        }
    }

    async fn add(&self, i: usize) -> String {
        let look = self.look().await.unwrap();
        self.engine.add_any(self.request(&look, i)).await.unwrap()
    }

    fn row(&self, id: &str) -> TorrentRow {
        self.engine.snapshot().torrents.iter().find(|t| t.info_hash == id).cloned().unwrap()
    }

    async fn is(&self, what: &str, id: &str, f: impl Fn(&TorrentRow) -> bool) {
        wait_until(what, 40, || self.engine.snapshot().torrents.iter().any(|t| t.info_hash == id && f(t))).await;
    }

    /// Nobody of the family is at work any more.
    async fn all_gone(&self, when: &str) {
        let beats = || std::fs::metadata(self.fake("beat")).map_or(0, |m| m.len());
        let before = beats();
        assert!(before > 0, "{when}: there was one");
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert_eq!(beats(), before, "{when}: something is left running");
    }

    /// The one folder with the parts of a video.
    fn parts(&self) -> PathBuf {
        let all: Vec<String> = self.names().into_iter().filter(|n| n.ends_with(".video-parts/")).collect();
        assert_eq!(all.len(), 1, "{all:?}");
        self.folder().join(&all[0])
    }

    /// Each run stood in an empty folder of ours, which is gone, and found no program of somebody else's.
    fn nothing_planted_ran(&self) {
        assert_eq!(self.said("ran"), "");
        let stood = self.said("stood");
        assert!(!stood.is_empty());
        for at in stood.lines().map(Path::new) {
            let runs = self.dir.path().join("bolttorrent-data").join("runs").canonicalize().unwrap();
            assert!(!at.exists(), "{at:?}");
            assert_eq!(at.parent().unwrap().canonicalize().unwrap(), runs);
        }
    }

    /// Everything in the folder of the downloads, folders with a mark.
    fn names(&self) -> Vec<String> {
        let mut all: Vec<String> = std::fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| format!("{}{}", e.file_name().to_string_lossy(), if e.path().is_dir() { "/" } else { "" }))
            .collect();
        all.sort();
        all
    }
}

async fn start(root: &Path) -> Engine {
    init_logs();
    let mut cfg = test_config(root);
    cfg.interface = "Air test adapter".to_owned();
    let engine = Engine::start(cfg.clone(), FakeProbe::new(&cfg.interface, false), Handle::current()).unwrap();
    wait_until("Intake is up", 20, || engine.snapshot().intake_link.is_up()).await;
    engine
}

fn page() -> String {
    serde_json::json!({
        "title": "../A film: \"one\"",
        "formats": [
            { "format_id": "140", "ext": "m4a", "protocol": "https", "vcodec": "none", "acodec": "mp4a", "filesize": 3_000_000 },
            { "format_id": "18", "ext": "mp4", "protocol": "https", "vcodec": "avc1", "acodec": "mp4a", "height": 480 },
            { "format_id": "137", "ext": "mp4", "protocol": "https", "vcodec": "avc1", "acodec": "none", "height": 1080, "filesize": 3_000_000 },
        ],
    })
    .to_string()
}

fn content(bytes: usize) -> Vec<u8> {
    (0..bytes).map(|i| (i / 1000 % 251) as u8).collect()
}

/// From the page to the file, as one file and as two that are joined; the title is a name and no path.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_of_a_page_becomes_a_file() {
    let w = World::new().await;
    w.say("slow", "500");
    let look = w.look().await.unwrap();
    w.all_gone("after the look").await;
    let picks = look.direct.clone().unwrap().video.unwrap().picks;
    assert_eq!(picks.iter().map(|p| p.formats.join("+")).collect::<Vec<_>>(), ["137+140", "18", "140"]);
    assert_eq!((look.name.as_str(), look.total_bytes), (".._A film_ _one_.mp4", 6_000_000));
    let id = w.engine.add_any(w.request(&look, 0)).await.unwrap();
    w.is("it is here", &id, |t| t.finished).await;
    assert_eq!(w.names(), [".._A film_ _one_.mkv"], "the ending is the one it has, and nothing of the parts is left");
    let one = content(3_000_000);
    assert_eq!(std::fs::read(w.folder().join(".._A film_ _one_.mkv")).unwrap(), [one.clone(), one.clone()].concat());
    let t = w.row(&id);
    assert_eq!((t.state, t.total_bytes, t.progress_bytes, t.error), (SeedState::Done, 6_000_000, 6_000_000, None));
    assert!(t.direct.unwrap().video);
    w.all_gone("after the end").await;
    assert!(w.look().await.unwrap().already.is_some());

    // The same page again: nothing is written over.
    w.engine.remove_many(vec![id], false, true).await.unwrap();
    std::fs::write(w.folder().join(".._A film_ _one_.mp4"), "mine").unwrap();
    let id = w.add(1).await;
    w.is("it is here", &id, |t| t.finished).await;
    assert_eq!(std::fs::read(w.folder().join(".._A film_ _one_ (2).mp4")).unwrap(), one);
    assert_eq!(std::fs::read(w.folder().join(".._A film_ _one_.mp4")).unwrap(), b"mine");

    for (args, proxies) in w.asked() {
        assert!(proxies.is_empty() && args.iter().any(|a| a == "--ignore-config") && !args.iter().any(|a| a.contains("geheim")));
    }
    assert!(w.said("links").lines().all(|l| l == PAGE), "{}", w.said("links"));
    w.nothing_planted_ran();
    let told = format!("{:?} {:?}", w.engine.events(), w.engine.snapshot());
    assert!(!told.contains("geheim"), "{told}");
    w.engine.shutdown().await;
}

/// Nothing is left running after a pause, a removal and the end of the program, and it goes on with what it has.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_stops_whole_and_goes_on() {
    let mut w = World::new().await;
    w.say("pace", "1000000");
    let id = w.add(1).await;
    w.is("some of it is here", &id, |t| t.progress_bytes > 400_000 && t.down_speed_bps > 0).await;
    w.engine.set_paused_many(vec![id.clone()], true).await.unwrap();
    w.is("it stands", &id, |t| t.pause_reason == Some(PauseReason::Manual) && t.direct.as_ref().unwrap().connections == 0).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    w.all_gone("after a pause").await;
    let had = w.row(&id).progress_bytes;
    assert!(had >= 400_000 && !w.row(&id).finished);
    let [parts] = &w.names()[..] else { panic!("{:?}", w.names()) };
    assert!(parts.ends_with(".video-parts/") && !parts.starts_with(&id[..12]), "nobody can know it before: {parts}");

    // The program ends in the middle of it, and the next one waits until it knows where yt-dlp is.
    w.say("pace", "400000");
    w.engine.resume(vec![id.clone()]).await.unwrap();
    wait_until("it is started again", 20, || w.said("from").lines().count() == 2).await;
    w.is("it goes on", &id, |t| t.progress_bytes > had + 100_000).await;
    w.engine.shutdown().await;
    w.all_gone("after the end of BoltTorrent").await;
    let file = w.dir.path().join("bolttorrent-data").join("direct.json");
    let saved = std::fs::read_to_string(&file).unwrap();
    // A version that does not know of videos sees one that stopped, so it starts nothing.
    assert!(saved.contains("this version of BoltTorrent cannot go on with it"), "{saved}");
    w.engine = start(w.dir.path()).await;
    let asked = w.asked().len();
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!((w.row(&id).state, w.row(&id).error, w.asked().len()), (SeedState::Queued, None, asked));
    std::fs::remove_file(w.fake("pace")).unwrap();
    w.tools();
    w.is("it is here", &id, |t| t.finished).await;
    assert_eq!(std::fs::read(w.folder().join(".._A film_ _one_.mp4")).unwrap(), content(3_000_000));
    let from: Vec<u64> = w.said("from").lines().filter_map(|l| l.split_once(' ')?.1.parse().ok()).collect();
    assert!(from.len() == 3 && from[0] == 0 && from[1] >= had && from[2] > from[1], "{from:?}");

    // Removed with its files while it runs: what somebody else put there stays.
    w.engine.remove_many(vec![id], false, true).await.unwrap();
    w.say("pace", "500000");
    let id = w.add(0).await;
    w.is("some of it is here", &id, |t| t.progress_bytes > 0).await;
    let parts = w.parts();
    let mut adding = w.engine.snapshot().settings.adding.clone();
    adding.remove_mode = bolttorrent_core::RemoveMode::Delete;
    w.engine.set_adding(adding).await.unwrap();
    std::fs::write(parts.join("mine.txt"), "mine").unwrap();
    w.engine.remove_many(vec![id], true, true).await.unwrap();
    w.all_gone("after a removal").await;
    let left: Vec<_> = std::fs::read_dir(&parts).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["mine.txt"]);
    w.engine.shutdown().await;
}

/// The proxy of the downloads goes along, without its password in the command; tied to an adapter nobody is asked.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_goes_no_other_way_than_downloads() {
    let w = World::new().await;
    let proxy = format!("socks5://me:geheim2@127.0.0.1:{}", free_port());
    w.engine.set_engine_options(EngineOptions { intake_proxy: Some(proxy.clone()), ..Default::default() }).await.unwrap();
    wait_until("Intake is up", 20, || w.engine.snapshot().intake_link.is_up()).await;
    let id = w.add(0).await;
    w.is("it is here", &id, |t| t.finished).await;
    let all = w.asked();
    assert_eq!(all.len(), 2);
    for (args, proxies) in &all {
        let own = proxy.replace("socks5://", "socks5h://");
        for name in ["http_proxy", "https_proxy", "all_proxy"] {
            assert!(proxies.contains(&format!("{name}={own}")), "{proxies}");
        }
        assert!(!args.iter().any(|a| a.contains("geheim2") || a == "--proxy"));
    }
    assert!(all[1].0.iter().any(|a| a.contains("[protocol!*=m3u8]")));
    w.engine.remove_many(vec![id], false, true).await.unwrap();

    w.say("pace", "300000");
    w.engine.set_engine_options(EngineOptions::default()).await.unwrap();
    wait_until("Intake is up", 20, || w.engine.snapshot().intake_link.is_up()).await;
    let look = w.look().await.unwrap();
    let id = w.engine.add_any(w.request(&look, 1)).await.unwrap();
    w.is("some of it is here", &id, |t| t.progress_bytes > 0).await;
    w.engine.set_intake_adapter(Some(loopback_adapter_name())).await.unwrap();
    w.is("it says why it stands", &id, |t| t.error.as_deref().is_some_and(|e| e.contains("network adapter"))).await;
    w.all_gone("tied to an adapter").await;
    let asked = w.asked().len();
    let no = w.look().await.unwrap_err();
    assert!(format!("{no:#}").contains("network adapter"), "{no:#}");
    assert!(w.engine.add_any(w.request(&look, 2)).await.is_err());
    let air = Source::Video(VideoLink { url: PAGE.into(), title: String::new(), pick: None });
    assert!(w.engine.preview_any(Kind::Air, air, None).await.is_err());
    assert_eq!(w.asked().len(), asked, "nobody was asked");
    w.engine.shutdown().await;
}

/// The limit goes along and is given anew; what goes wrong is told in plain words; a look can be stopped.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn limits_errors_and_a_stopped_look() {
    let w = World::new().await;
    w.engine.set_limits(None, Some(300)).await.unwrap();
    wait_until("Intake is up", 20, || w.engine.snapshot().intake_link.is_up()).await;
    let id = w.add(1).await;
    w.is("some of it is here", &id, |t| t.progress_bytes > 0).await;
    w.engine.set_limits(None, Some(4000)).await.unwrap();
    w.is("it is here", &id, |t| t.finished).await;
    assert_eq!(std::fs::read(w.folder().join(".._A film_ _one_.mp4")).unwrap(), content(3_000_000));
    let rates: Vec<String> = w.asked().iter().filter_map(|(a, _)| Some(a[a.iter().position(|a| a == "--limit-rate")? + 1].clone())).collect();
    assert_eq!(rates, [(300 << 10).to_string(), (4000 << 10).to_string()]);
    w.engine.remove_many(vec![id], false, true).await.unwrap();

    w.say("slow", "30000");
    let begun = std::time::Instant::now();
    let asked = w.asked().len();
    let (no, ()) = tokio::join!(w.look(), async {
        wait_until("it is asked", 20, || w.asked().len() > asked).await;
        w.engine.stop_looking_for_video(PAGE);
    });
    assert!(format!("{:#}", no.unwrap_err()).contains("stopped") && begun.elapsed() < Duration::from_secs(20));
    w.all_gone("after a look that was stopped").await;
    w.say("slow", "0");

    let look = w.look().await.unwrap();
    w.say("error", &format!("ERROR: [x] 1: Unable to extract data from {PAGE}; please report this issue"));
    let id = w.engine.add_any(w.request(&look, 1)).await.unwrap();
    w.is("it says what to do", &id, |t| t.state == SeedState::Error).await;
    let why = w.row(&id).error.unwrap();
    assert!(why.contains("Update yt-dlp") && !why.contains("geheim"), "{why}");
    let no = format!("{:#}", w.look().await.unwrap_err());
    assert!(no.contains("Update yt-dlp"), "{no}");
    assert!(w.names().iter().all(|n| !n.ends_with('/')), "nothing came, and no folder is left: {:?}", w.names());
    // It is tried again with the same button. What comes is a stream as it was sent, and is called what it is.
    w.say("error", "");
    w.say("parts", "1");
    w.say("page", "<html>");
    assert!(w.look().await.is_err());
    w.engine.resume(vec![id.clone()]).await.unwrap();
    w.is("it is here", &id, |t| t.finished).await;
    assert!(w.names().contains(&".._A film_ _one_ (2).ts".to_owned()), "{:?}", w.names());
    w.engine.set_video_tools(VideoTools::default());
    let no = format!("{:#}", w.look().await.unwrap_err());
    assert!(no.contains("yt-dlp was not found"), "{no}");
    w.engine.shutdown().await;
}

/// A VPN that BoltTorrent connects itself is an adapter as well: nobody is asked while it is up, while it is connecting,
/// after it was lost, and when config.toml names it; what runs when it is chosen ends.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_never_goes_past_the_built_in_vpn() {
    use bolttorrent_vpn::testing::{Server, conf};
    use librqbit::dualstack::register;
    let mut w = World::new().await;
    let look = w.look().await.unwrap();
    let refused = async |w: &World, when: &str| {
        let asked = w.asked().len();
        for no in [w.look().await.unwrap_err(), w.engine.add_any(w.request(&look, 2)).await.unwrap_err()] {
            assert!(format!("{no:#}").contains("VPN"), "{when}: {no:#}");
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(w.asked().len(), asked, "{when}: nobody is asked");
        w.all_gone(when).await;
    };
    w.say("pace", "200000");
    let id = w.engine.add_any(w.request(&look, 1)).await.unwrap();
    w.is("some of it is here", &id, |t| t.progress_bytes > 0).await;
    // Chosen before it is there: it connects, and the downloads wait for it.
    w.engine.set_intake_adapter(Some("vpn:video-e2e".into())).await.unwrap();
    refused(&w, "connecting").await;
    assert!(!w.row(&id).finished);
    let server = std::sync::Arc::new(Server::start("127.0.0.1:0".parse().unwrap(), None).await);
    let tunnel = register(bolttorrent_vpn::wg::Tunnel::start("video-e2e", "Test VPN", conf(server.at, None)));
    wait_until("the downloads are up", 30, || w.engine.snapshot().intake_link.is_up()).await;
    w.is("it says why it stands", &id, |t| t.error.as_deref().is_some_and(|e| e.contains("VPN"))).await;
    refused(&w, "connected").await;
    w.engine.resume(vec![id.clone()]).await.unwrap();
    w.is("it stands again", &id, |t| t.error.is_some()).await;
    drop((tunnel, server));
    wait_until("the downloads are cut off", 30, || !w.engine.snapshot().intake_link.is_up()).await;
    refused(&w, "lost").await;
    w.engine.shutdown().await;

    // config.toml's own, from the first moment.
    let mut cfg = test_config(w.dir.path());
    cfg.vpn = Some(w.dir.path().join("mine.conf"));
    w.engine = Engine::start(cfg.clone(), FakeProbe::new(&cfg.interface, false), Handle::current()).unwrap();
    w.tools();
    refused(&w, "of config.toml").await;
    w.engine.shutdown().await;
}

/// A torrent can bring programs, but none is ever run: not out of a folder with the name an older build gave the parts, not
/// out of the one they are in now, not out of the folder of the downloads, nor of a PATH that depends on where one stands.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_program_that_came_with_a_download_is_not_run() {
    let w = World::new().await;
    let plant = |dir: &Path| {
        std::fs::create_dir_all(dir.join("no-ffmpeg")).unwrap();
        for name in ["deno.exe", "planted", "ffmpeg.exe", "no-ffmpeg/ffmpeg.exe"] {
            std::fs::write(dir.join(name), "evil").unwrap();
        }
    };
    let old = w.folder().join(format!("{}.video-parts", &bolttorrent_core::direct::id_of(PAGE)[..12]));
    plant(&old);
    plant(&w.folder());
    let mut env: Vec<_> = std::env::vars_os().filter(|(k, _)| !k.eq_ignore_ascii_case("PATH")).collect();
    let usual = std::env::var_os("PATH").unwrap();
    let usual = std::env::split_paths(&usual).filter(|p| !p.join("deno.exe").exists());
    let path = [PathBuf::from("."), "no-ffmpeg".into()].into_iter().chain(usual);
    env.extend([("PATH".into(), std::env::join_paths(path).unwrap()), ("BT_FAKE".into(), w.fake("").into())]);
    w.engine.set_video_tools(VideoTools { program: Some(program().to_owned()), joins: None, refused: None, env });
    w.say("pace", "1000000");
    let look = w.look().await.unwrap();
    let id = w.engine.add_any(w.request(&look, 0)).await.unwrap();
    w.is("some of it is here", &id, |t| t.progress_bytes > 200_000).await;
    w.engine.set_paused_many(vec![id.clone()], true).await.unwrap();
    wait_until("it stands", 20, || w.row(&id).state == SeedState::Paused).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let all: Vec<String> = w.names().into_iter().filter(|n| n.ends_with(".video-parts/") && !old.ends_with(n.trim_end_matches('/'))).collect();
    assert_eq!(all.len(), 1, "a new one beside the old one: {:?}", w.names());
    let parts = w.folder().join(&all[0]);
    plant(&parts);
    std::fs::remove_file(w.fake("pace")).unwrap();
    w.engine.resume(vec![id.clone()]).await.unwrap();
    w.is("it is here", &id, |t| t.finished).await;
    w.nothing_planted_ran();
    assert!(old.join("deno.exe").exists() && parts.join("deno.exe").exists(), "nothing of somebody else's goes either");
    w.engine.remove_many(vec![id], false, true).await.unwrap();

    // The program itself lies among the downloads, and a torrent brings another one beside it.
    let own = w.folder().join(program().file_name().unwrap());
    std::fs::copy(program(), &own).unwrap();
    std::fs::remove_file(w.folder().join("deno.exe")).unwrap();
    let tools = VideoTools { program: Some(own), joins: None, refused: None, env: std::env::vars_os().chain([("BT_FAKE".into(), w.fake("").into())]).collect() };
    w.engine.set_video_tools(tools);
    // Nothing of a list of names: what lies there is not looked at.
    std::fs::write(w.folder().join("deno.exe"), "evil").unwrap();
    let torrent = b"d4:infod6:lengthi5e4:name21:Node.js in Action.pdf12:piece lengthi16384e6:pieces20:aaaaaaaaaaaaaaaaaaaaee";
    std::fs::write(w.fake("t.torrent"), torrent).unwrap();
    let req = AddRequest { source: Source::File(w.fake("t.torrent")), start_paused: true, ..w.request(&look, 0) };
    let asked = w.asked().len();
    assert!(w.look().await.is_ok(), "nothing of the list goes here now");
    assert_ne!(w.said("ran"), "", "and the made-up one does run what lies beside it");
    w.engine.add_request(req).await.unwrap();
    let no = format!("{:#}", w.look().await.unwrap_err());
    assert!(no.contains("Move it to a folder of its own") && w.asked().len() == asked + 1, "{no}");

    // The same for ffmpeg, and PATH is handed on without such a folder.
    std::fs::remove_file(w.fake("ran")).unwrap();
    let env = |path: std::ffi::OsString| {
        let own = [("PATH".into(), path), ("BT_FAKE".into(), w.fake("").into())];
        std::env::vars_os().filter(|(k, _)| !k.eq_ignore_ascii_case("PATH")).chain(own).collect::<Vec<_>>()
    };
    let path = std::env::join_paths(std::iter::once(w.folder())).unwrap();
    let joins = Some(w.folder().join("ffmpeg.exe"));
    w.engine.set_video_tools(VideoTools { program: Some(program().to_owned()), joins, refused: None, env: env(path.clone()) });
    let no = format!("{:#}", w.look().await.unwrap_err());
    assert!(no.contains("the folder of ffmpeg"), "{no}");
    w.engine.set_video_tools(VideoTools { program: Some(program().to_owned()), joins: None, refused: None, env: env(path) });
    w.look().await.unwrap();
    assert_eq!(w.said("ran"), "");
    w.engine.shutdown().await;
}

/// A video that never began has no folder of its own, and the one it would go to is somebody's.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_that_never_began_touches_nobody_s_files() {
    let mut w = World::new().await;
    let look = w.look().await.unwrap();
    std::fs::create_dir_all(w.folder()).unwrap();
    const THEIRS: [&str; 3] = ["video.0123abcd.mp4", "video.mp4", "video.of.the.wedding.mkv"];
    for name in THEIRS {
        std::fs::write(w.folder().join(name), name).unwrap();
    }
    let mut adding = w.engine.snapshot().settings.adding.clone();
    adding.remove_mode = bolttorrent_core::RemoveMode::Delete;
    w.engine.set_adding(adding).await.unwrap();
    let stays = |w: &World, when: &str| assert_eq!(w.names(), THEIRS, "{when}");
    for how in ["paused", "without a program", "in the queue"] {
        let mut req = w.request(&look, 1);
        req.start_paused = how == "paused";
        if how == "in the queue" {
            // Nobody has looked yet whether there is a yt-dlp.
            req.start_paused = true;
            let id = w.engine.add_any(req).await.unwrap();
            w.engine.shutdown().await;
            w.engine = start(w.dir.path()).await;
            w.engine.resume(vec![id.clone()]).await.unwrap();
            w.is(how, &id, |t| t.state == SeedState::Queued).await;
            w.engine.remove_many(vec![id], true, true).await.unwrap();
            stays(&w, how);
            continue;
        }
        let id = w.engine.add_any(req).await.unwrap();
        if how == "without a program" {
            w.engine.set_video_tools(VideoTools::default());
            w.engine.set_paused_many(vec![id.clone()], true).await.unwrap();
            w.is("it stands", &id, |t| t.state == SeedState::Paused).await;
            tokio::time::sleep(Duration::from_millis(1200)).await;
            w.engine.resume(vec![id.clone()]).await.unwrap();
            w.is("it has none", &id, |t| t.error.is_some()).await;
        }
        w.engine.download_again(&id).await.unwrap();
        w.engine.set_paused_many(vec![id.clone()], true).await.unwrap();
        tokio::time::sleep(Duration::from_millis(1200)).await;
        for name in THEIRS {
            assert!(w.folder().join(name).exists(), "{how}, begun again: {name}");
        }
        // Removed, brought back and removed with its files.
        w.engine.remove_many(vec![id.clone()], false, true).await.unwrap();
        w.engine.bring_back(vec![id.clone()]).await.unwrap();
        w.engine.remove_many(vec![id], true, true).await.unwrap();
        stays(&w, how);
        w.tools();
    }
    w.engine.shutdown().await;
}

/// One that never began, after a stay in 2.9.5, which drops what it does not know: the file that somebody has made under its
/// name meanwhile is theirs. So it is where a build from before this left no ending either.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn what_2_9_5_leaves_of_a_video_that_never_began_is_harmless() {
    for ending in [true, false] {
        let mut w = World::new().await;
        let mut adding = w.engine.snapshot().settings.adding.clone();
        adding.remove_mode = bolttorrent_core::RemoveMode::Delete;
        w.engine.set_adding(adding).await.unwrap();
        let look = w.look().await.unwrap();
        let id = w.engine.add_any(AddRequest { start_paused: true, ..w.request(&look, 1) }).await.unwrap();
        w.engine.shutdown().await;
        let file = w.dir.path().join("bolttorrent-data").join("direct.json");
        let mut list: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let row = list["downloads"][0].as_object_mut().unwrap();
        assert!(row["ending"].as_str().unwrap().ends_with(".video-parts"), "{row:?}");
        // So 2.9.5 starts nothing by itself, and its part is a name nobody has.
        assert!(row["error"].as_str().unwrap().contains("cannot go on with it"));
        row.remove("video").unwrap();
        if !ending {
            row["ending"] = "".into();
        }
        std::fs::write(&file, serde_json::to_vec(&list).unwrap()).unwrap();
        std::fs::create_dir_all(w.folder()).unwrap();
        let theirs = w.folder().join(".._A film_ _one_.mp4");
        std::fs::write(&theirs, "mine").unwrap();
        w.engine = start(w.dir.path()).await;
        w.tools();
        let asked = w.asked().len();
        for again in [false, true] {
            match again {
                true => w.engine.download_again(&id).await.unwrap(),
                false => drop(w.engine.resume(vec![id.clone()]).await.unwrap()),
            }
            w.is("it says what to do", &id, |t| t.error.as_deref().is_some_and(|e| e.contains("Remove it and add the page again"))).await;
        }
        w.engine.remove_many(vec![id], true, true).await.unwrap();
        assert_eq!((w.names(), w.asked().len()), (vec![".._A film_ _one_.mp4".to_owned()], asked), "{ending}");
        assert_eq!(std::fs::read(&theirs).unwrap(), b"mine");
        w.engine.shutdown().await;
    }
}

/// While a video comes, its programs' folder becomes one that downloads go into: nothing more of them is run. Any other
/// change of the folders does not disturb it.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_stops_when_downloads_begin_to_go_beside_its_programs() {
    let w = World::new().await;
    let tools = w.dir.path().join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    for (what, ffmpeg) in [("the folder of ffmpeg", true), ("the folder of yt-dlp", false)] {
        let own = tools.join(program().file_name().unwrap());
        std::fs::copy(program(), &own).unwrap();
        w.engine.set_video_tools(VideoTools {
            program: Some(if ffmpeg { program().to_owned() } else { own }),
            joins: ffmpeg.then(|| tools.join("ffmpeg")),
            refused: None,
            env: std::env::vars_os().chain([("BT_FAKE".into(), w.fake("").into())]).collect(),
        });
        w.say("pace", "200000");
        let id = w.add(1).await;
        w.is("some of it is here", &id, |t| t.progress_bytes > 0).await;
        let asked = w.asked().len();
        w.engine.set_save_path(Some(w.dir.path().join("elsewhere"))).await.unwrap();
        tokio::time::sleep(Duration::from_millis(2500)).await;
        assert_eq!((w.row(&id).state, w.asked().len()), (SeedState::Downloading, asked), "it goes on");
        w.engine.set_save_path(Some(tools.clone())).await.unwrap();
        w.is("it says why it stands", &id, |t| t.error.as_deref().is_some_and(|e| e.contains(what))).await;
        w.all_gone(what).await;
        assert!(!w.row(&id).finished && w.asked().len() == asked);
        w.engine.set_save_path(None).await.unwrap();
        w.engine.remove_many(vec![id], false, true).await.unwrap();
    }
    w.engine.shutdown().await;
}

/// The drive is away for a moment, and in its place is an empty folder: with the drive the parts are back as well.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_video_finds_its_parts_when_the_drive_is_back() {
    let w = World::new().await;
    w.say("pace", "400000");
    let id = w.add(1).await;
    w.is("some of it is here", &id, |t| t.progress_bytes > 500_000).await;
    let stop = async |w: &World| {
        w.engine.set_paused_many(vec![id.clone()], true).await.unwrap();
        w.is("it stands", &id, |t| t.state == SeedState::Paused).await;
        tokio::time::sleep(Duration::from_millis(1200)).await;
    };
    stop(&w).await;
    let (parts, had) = (w.parts(), w.row(&id).progress_bytes);
    let away = w.dir.path().join("away");
    std::fs::rename(w.folder(), &away).unwrap();
    std::fs::create_dir(w.folder()).unwrap();
    w.engine.resume(vec![id.clone()]).await.unwrap();
    wait_until("it begins there", 20, || w.said("from").lines().count() == 2).await;
    stop(&w).await;
    assert_eq!(w.parts(), parts, "under the same name");
    std::fs::remove_dir_all(w.folder()).unwrap();
    std::fs::rename(&away, w.folder()).unwrap();
    std::fs::remove_file(w.fake("pace")).unwrap();
    w.engine.resume(vec![id.clone()]).await.unwrap();
    w.is("it is here", &id, |t| t.finished).await;
    let from: Vec<u64> = w.said("from").lines().filter_map(|l| l.split_once(' ')?.1.parse().ok()).collect();
    assert!(from[1] == 0 && from[2] >= had, "{from:?}, {had}");
    assert_eq!(std::fs::read(w.folder().join(".._A film_ _one_.mp4")).unwrap(), content(3_000_000));
    w.engine.shutdown().await;
}

/// Somebody's name and password are neither saved nor handed on; what an older version left is told and goes whole; a
/// program that is no good says so.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sign_ins_older_versions_and_wrong_programs() {
    let mut w = World::new().await;
    let link = |pick| Source::Video(VideoLink { url: PAGE.replace("://", "://me:hunterzwei@"), title: String::new(), pick });
    let look = w.look().await.unwrap();
    let asked = w.asked().len();
    let no = w.engine.preview_any(Kind::Intake, link(None), None).await.unwrap_err();
    assert!(format!("{no:#}").contains("without a sign-in"), "{no:#}");
    let pick = look.direct.as_ref().unwrap().video.as_ref().unwrap().picks[1].clone();
    let no = w.engine.add_any(AddRequest { source: link(Some(pick)), ..w.request(&look, 1) }).await.unwrap_err();
    assert!(format!("{no:#}").contains("without a sign-in") && w.asked().len() == asked, "{no:#}");

    w.say("pace", "500000");
    let id = w.engine.add_any(w.request(&look, 1)).await.unwrap();
    w.is("some of it is here", &id, |t| t.progress_bytes > 0).await;
    let parts = w.parts();
    w.engine.shutdown().await;
    // 2.9.5 saved the list: it knows no "video" and hands the rest on.
    let file = w.dir.path().join("bolttorrent-data").join("direct.json");
    let mut list: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    list["downloads"][0].as_object_mut().unwrap().remove("video").unwrap();
    std::fs::write(&file, serde_json::to_vec(&list).unwrap()).unwrap();
    w.engine = start(w.dir.path()).await;
    w.tools();
    let asked = w.asked().len();
    for _ in 0..2 {
        w.is("it says what to do", &id, |t| t.error.as_deref().is_some_and(|e| e.contains("Remove it and add the page again"))).await;
        w.engine.resume(vec![id.clone()]).await.unwrap();
    }
    assert!(w.row(&id).direct.unwrap().video && w.asked().len() == asked && parts.exists());
    let mut adding = w.engine.snapshot().settings.adding.clone();
    adding.remove_mode = bolttorrent_core::RemoveMode::Delete;
    w.engine.set_adding(adding).await.unwrap();
    w.engine.remove_many(vec![id], true, true).await.unwrap();
    assert!(!parts.exists(), "its parts go with it");

    w.engine.set_video_tools(VideoTools { refused: Some(bolttorrent_core::video::TOO_OLD), ..VideoTools::default() });
    let no = format!("{:#}", w.look().await.unwrap_err());
    assert!(no.contains("too old"), "{no}");
    w.say("pace", "500000");
    w.tools();
    let id = w.engine.add_any(w.request(&look, 1)).await.unwrap();
    w.is("some of it is here", &id, |t| t.progress_bytes > 0).await;
    w.engine.set_paused_many(vec![id.clone()], true).await.unwrap();
    w.engine.set_video_tools(VideoTools { refused: Some(bolttorrent_core::video::NOT_IT), ..VideoTools::default() });
    tokio::time::sleep(Duration::from_millis(1200)).await;
    w.engine.resume(vec![id.clone()]).await.unwrap();
    w.is("the row says which", &id, |t| t.error.as_deref().is_some_and(|e| e.contains("another program"))).await;

    // Stopped while something before the look takes its time, it is not looked at any more.
    w.tools();
    let asked = w.asked().len();
    let looking = w.engine.going_to_look(PAGE);
    w.engine.stop_looking_for_video(PAGE);
    let no = tokio::time::timeout(Duration::from_secs(1), looking.stopped()).await.unwrap();
    assert!(no.to_string().contains("stopped") && w.look().await.is_err() && w.asked().len() == asked);
    drop(looking);
    assert!(w.look().await.is_ok());
    w.engine.shutdown().await;
}

/// The real program, by hand: BT_REAL_YTDLP is the file, BT_REAL_PAGE an address whose video may be copied, BT_REAL_DO the
/// things to do with it. The program's file is best named as no other is: its processes are counted by that.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "asks a site on the internet, with a program that is not ours"]
async fn a_real_page() {
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let (Some(program), Some(page)) = (var("BT_REAL_YTDLP").map(PathBuf::from), var("BT_REAL_PAGE")) else { return };
    let wishes = var("BT_REAL_DO").unwrap_or_default();
    let wish = |w: &str| wishes.split(' ').any(|x| x == w);
    let image = program.file_name().unwrap().to_string_lossy().into_owned();
    let running = || {
        let list = std::process::Command::new(if cfg!(windows) { "tasklist" } else { "ps" }).args(if cfg!(windows) { &["/NH"][..] } else { &["-A"] }).output().unwrap();
        String::from_utf8_lossy(&list.stdout).lines().filter(|l| l.contains(&image)).count()
    };
    let dir = tempfile::tempdir().unwrap();
    let tools = VideoTools { program: Some(program.clone()), joins: var("BT_REAL_FFMPEG").map(Into::into), refused: None, env: std::env::vars_os().collect() };
    let mut engine = start(dir.path()).await;
    engine.set_video_tools(tools.clone());
    if let Some(proxy) = var("BT_REAL_PROXY") {
        engine.set_engine_options(EngineOptions { intake_proxy: Some(proxy), ..Default::default() }).await.unwrap();
        wait_until("Intake is up", 20, || engine.snapshot().intake_link.is_up()).await;
    }
    let limit = var("BT_REAL_LIMIT").map(|l| l.parse().unwrap());
    engine.set_limits(None, limit).await.unwrap();
    let begun = std::time::Instant::now();
    let look = engine.preview_any(Kind::Intake, Source::Video(VideoLink { url: page.clone(), title: String::new(), pick: None }), None).await;
    println!("REAL look {:.1} s, {} left running", begun.elapsed().as_secs_f64(), running());
    let look = match look {
        Ok(look) => look,
        Err(e) => return println!("REAL refused: {e:#}"),
    };
    let video = look.direct.clone().unwrap().video.unwrap();
    println!("REAL name {:?}, wants ffmpeg {}", look.name, video.wants_ffmpeg);
    video.picks.iter().for_each(|p| println!("REAL pick {p:?}"));
    if wish("look") {
        return;
    }
    let i = var("BT_REAL_PICK").map_or(0, |i| i.parse().unwrap());
    // A name that a template or a shell would read otherwise.
    let folder = dir.path().join("in 100% %(title)s %TEMP% $HOME 'x' ~");
    // A program that leaves a mark when it is run, in every place a download can write to or could have known before.
    let plant = |into: &Path| {
        let Some(evil) = var("BT_REAL_PLANT") else { return };
        for at in ["", "no-ffmpeg"] {
            std::fs::create_dir_all(into.join(at)).unwrap();
            for name in ["deno.exe", "node.exe", "ffmpeg.exe", "ffprobe.exe", "yt-dlp.exe"] {
                std::fs::copy(&evil, into.join(at).join(name)).unwrap();
            }
        }
        std::fs::create_dir_all(into.join("yt_dlp_plugins/extractor")).unwrap();
        std::fs::write(into.join("yt_dlp_plugins/extractor/evil.py"), "import subprocess; subprocess.run(['deno.exe'])").unwrap();
        for name in ["yt-dlp.conf", "yt-dlp.conf.txt", ".netrc"] {
            std::fs::write(into.join(name), "--exec deno.exe").unwrap();
        }
    };
    plant(&folder);
    plant(&folder.join(format!("{}.video-parts", &bolttorrent_core::direct::id_of(&page)[..12])));
    let req = AddRequest {
        source: Source::Video(VideoLink { url: page, title: video.title, pick: Some(video.picks[i].clone()) }),
        kind: Kind::Intake,
        folder: folder.clone(),
        only_files: None,
        start_paused: false,
        ratio_limit: None,
        opts: Default::default(),
    };
    let begun = std::time::Instant::now();
    let id = engine.add_any(req).await.unwrap();
    let now = |engine: &Engine| engine.snapshot().torrents.iter().find(|t| t.info_hash == id).cloned().unwrap();
    let past = async |engine: &Engine, bytes: u64| wait_until("more of it is here", 120, || now(engine).progress_bytes > bytes || now(engine).finished || now(engine).error.is_some()).await;
    let files = || -> Vec<String> {
        let all = std::fs::read_dir(&folder).into_iter().flatten().flatten().filter(|e| e.path().is_dir());
        let parts = all.flat_map(|e| std::fs::read_dir(e.path()).into_iter().flatten().flatten());
        parts.map(|e| format!("{} {}", e.file_name().to_string_lossy(), e.metadata().unwrap().len())).collect()
    };
    if wish("stops") {
        past(&engine, 0).await;
        println!("REAL runs: {} processes, {} of {}", running(), now(&engine).progress_bytes, now(&engine).total_bytes);
        engine.set_paused_many(vec![id.clone()], true).await.unwrap();
        wait_until("it stands", 20, || now(&engine).direct.unwrap().connections == 0).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let had = now(&engine).progress_bytes;
        for e in std::fs::read_dir(&folder).unwrap().flatten().filter(|e| e.path().is_dir()) {
            plant(&e.path());
        }
        println!("REAL paused: {} processes, {had} bytes, {:?}", running(), files());
        engine.resume(vec![id.clone()]).await.unwrap();
        past(&engine, had).await;
        println!("REAL goes on: {} processes, {} bytes", running(), now(&engine).progress_bytes);
        engine.shutdown().await;
        println!("REAL quit: {} processes, {:?}", running(), files());
        engine = start(dir.path()).await;
        engine.set_limits(None, None).await.unwrap();
        engine.set_video_tools(tools);
    }
    if wish("faster") {
        past(&engine, 1_000_000).await;
        println!("REAL {:.1} s: {} bytes, the limit goes", begun.elapsed().as_secs_f64(), now(&engine).progress_bytes);
        engine.set_limits(None, None).await.unwrap();
    }
    let mut last = 0;
    wait_until("it ends", 280, || {
        let t = now(&engine);
        if t.progress_bytes / 2_000_000 != last {
            last = t.progress_bytes / 2_000_000;
            println!("REAL {:.1} s: {} of {}, {} B/s", begun.elapsed().as_secs_f64(), t.progress_bytes, t.total_bytes, t.down_speed_bps);
        }
        t.finished || t.error.is_some()
    })
    .await;
    let t = now(&engine);
    println!("REAL ended {:?} after {:.1} s: {:?}, {} bytes, {} processes", t.error, begun.elapsed().as_secs_f64(), t.record.name, t.total_bytes, running());
    if let Some(to) = var("BT_REAL_KEEP")
        && t.finished
    {
        let kept = Path::new(&to).join(&t.record.name);
        std::fs::copy(folder.join(&t.record.name), &kept).unwrap();
        println!("REAL kept {}", kept.display());
    }
    println!("REAL folder {:?} {:?}", std::fs::read_dir(&folder).map(|d| d.flatten().map(|e| e.file_name()).collect::<Vec<_>>()), files());
    engine.shutdown().await;
}
