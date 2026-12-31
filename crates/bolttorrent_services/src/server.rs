//! A small HTTP server on 127.0.0.1 only: streams for the in-window player and outside players
//! (with seeking), playlists, and — when the user turns it on — a local API like rqbit's.
//! Nothing here listens on the adapter or the LAN.

use std::{
    convert::Infallible,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{
        Arc,
        atomic::Ordering,
    },
    time::Duration,
};

use anyhow::Context;
use bolttorrent_core::{AddRequest, Kind, Source};
use futures::TryStreamExt as _;
use http_body_util::{BodyExt as _, Full, StreamBody, combinators::UnsyncBoxBody};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Body as _, Bytes, Frame, Incoming},
    header::{self, HeaderMap},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};
use tokio_util::io::ReaderStream;

use crate::{state::AppState, wire};

/// The longest body: a magnet, a link or a path.
const MAX_BODY: usize = 1 << 20;
/// The longest head of a request: every program and browser stays far below.
const MAX_HEAD: usize = 64 * 1024;
/// How long the head of a request may take to arrive, and its body after it.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 30 });
/// How long the rest of a body that is refused is still read: a program that sends it hears why.
const LINGER: Duration = Duration::from_secs(1);
/// How much of a file is read at once for a player.
const READ_AT_ONCE: usize = 64 * 1024;

/// Who may use a listener: the player listener needs the random token in the path; the API
/// listener serves rqbit's paths too.
#[derive(Clone, Copy, PartialEq)]
enum Door {
    Player,
    Api,
}

#[derive(Clone)]
pub struct Streams {
    pub port: u16,
    pub token: String,
}

impl Streams {
    pub fn stream_url(&self, hash: &str, index: usize) -> String {
        format!(
            "http://127.0.0.1:{}/t/{}/stream/{hash}/{index}",
            self.port, self.token
        )
    }
}

/// The secret in the player's paths: 128 bits nobody can guess.
pub fn token() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

/// Starts the player listener on a random loopback port, until the services stop.
pub async fn start_player(state: Arc<AppState>, token: String) -> anyhow::Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    let jobs = state.clone();
    jobs.tasks.spawn(serve(listener, state, Door::Player, token));
    Ok(port)
}

/// Reserve a new port before committing the settings or stopping the old listener.
pub async fn bind_api(port: u16) -> anyhow::Result<TcpListener> {
    TcpListener::bind(SocketAddr::from((Ipv4Addr::LOCALHOST, port)))
        .await
        .with_context(|| format!("Port 127.0.0.1:{port} is in use"))
}

pub fn start_api(state: Arc<AppState>, listener: TcpListener, token: String) -> JoinHandle<()> {
    let jobs = state.clone();
    jobs.tasks.spawn(serve(listener, state, Door::Api, token))
}

async fn serve(listener: TcpListener, state: Arc<AppState>, door: Door, token: String) {
    let token: Arc<str> = token.into();
    loop {
        let Ok((stream, peer)) = listener.accept().await else {
            // A persistent resource error must not spin on the runtime thread.
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let (for_it, token) = (state.clone(), token.clone());
        state.tasks.spawn(connection(stream, move |req| {
            let (state, token) = (for_it.clone(), token.clone());
            async move { answer(req, &state, door, &token).await }
        }));
    }
}

/// One request and its answer. A connection ends with it, also when the client goes away while a
/// player's file waits for a piece that is not there yet: hyper reads on while it sends.
async fn connection<F>(stream: TcpStream, answer: impl Fn(Request<Incoming>) -> F)
where
    F: Future<Output = Response<Body>>,
{
    let _ = stream.set_nodelay(true);
    let service = service_fn(move |req| {
        let done = answer(req);
        async move { Ok::<_, Infallible>(done.await) }
    });
    let done = http1::Builder::new()
        .timer(TokioTimer::new())
        .keep_alive(false)
        .header_read_timeout(REQUEST_TIMEOUT)
        .max_buf_size(MAX_HEAD)
        .serve_connection(TokioIo::new(stream), service)
        .await;
    if let Err(e) = done {
        tracing::debug!("local http: {e}");
    }
}

/// What an answer carries: a text, or a file on its way to a player.
type Body = UnsyncBoxBody<Bytes, std::io::Error>;

fn body(bytes: impl Into<Bytes>) -> Body {
    Full::new(bytes.into()).map_err(|never| match never {}).boxed_unsync()
}

/// Only our own names, with an optional port: never a lookalike such as localhost.example.com.
fn local_host(value: &str) -> bool {
    let (host, port) = if let Some(rest) = value.strip_prefix('[') {
        let Some((host, tail)) = rest.split_once(']') else {
            return false;
        };
        match tail {
            "" => (host, None),
            t => match t.strip_prefix(':') {
                Some(p) => (host, Some(p)),
                None => return false,
            },
        }
    } else {
        match value.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (value, None),
        }
    };
    port.is_none_or(|p| p.parse::<u16>().is_ok())
        && matches!(
            host.to_ascii_lowercase().as_str(),
            "127.0.0.1" | "localhost" | "::1"
        )
}

/// A page on another site cannot reach us through DNS rebinding.
fn host_ok(req: &Request<Incoming>) -> bool {
    let mut hosts = req.headers().get_all(header::HOST).iter().peekable();
    hosts.peek().is_some()
        && hosts.all(|h| h.to_str().is_ok_and(|h| local_host(h.trim())))
        && req.uri().authority().is_none_or(|a| local_host(a.as_str()))
}

/// Set when a browser sent the request on behalf of a web page.
fn from_page(headers: &HeaderMap) -> bool {
    let site = headers.get("sec-fetch-site");
    headers.contains_key(header::ORIGIN) || site.is_some_and(|v| v != "none" && v != "same-origin")
}

/// The part of a file a player asks for: from where, and to where if it says so.
fn range(headers: &HeaderMap) -> Option<(u64, Option<u64>)> {
    let bytes = headers.get(header::RANGE)?.to_str().ok()?.trim().strip_prefix("bytes=")?;
    let (from, to) = bytes.split_once('-').unwrap_or((bytes, ""));
    Some((from.parse().ok()?, to.parse().ok()))
}

/// The whole body of a request, unless it is too long or too slow.
async fn read_body(req: Request<Incoming>) -> anyhow::Result<Bytes> {
    let waits_for_leave = req.headers().contains_key(header::EXPECT);
    let mut coming = req.into_body();
    let mut kept = Vec::new();
    let mut fits = coming.size_hint().lower() <= MAX_BODY as u64;
    let whole = async {
        while fits && let Some(frame) = coming.frame().await {
            if let Ok(data) = frame?.into_data() {
                fits = kept.len() + data.len() <= MAX_BODY;
                kept.extend_from_slice(if fits { &data } else { &[] });
            }
        }
        anyhow::Ok(())
    };
    let Ok(read) = tokio::time::timeout(REQUEST_TIMEOUT, whole).await else {
        return Err(refused(StatusCode::REQUEST_TIMEOUT, "the request takes too long"));
    };
    read?;
    if !fits {
        if !waits_for_leave {
            let rest = async { while let Some(Ok(_)) = coming.frame().await {} };
            let _ = tokio::time::timeout(LINGER, rest).await;
        }
        return Err(refused(StatusCode::PAYLOAD_TOO_LARGE, "the request is too long"));
    }
    Ok(kept.into())
}

fn reply(status: StatusCode, ctype: &str, text: impl Into<Bytes>) -> Response<Body> {
    let mut answer = Response::new(body(text));
    *answer.status_mut() = status;
    if let Ok(ctype) = ctype.parse() {
        answer.headers_mut().insert(header::CONTENT_TYPE, ctype);
    }
    answer
}

/// A request that gets no more than a reason: the status and the words.
#[derive(Debug)]
struct Refused(StatusCode, String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.0, self.1)
    }
}

impl std::error::Error for Refused {}

fn refused(status: StatusCode, why: &str) -> anyhow::Error {
    anyhow::Error::new(Refused(status, why.to_owned()))
}

/// Makes an error the answer to the request.
fn or_refuse<T>(status: StatusCode, r: anyhow::Result<T>) -> anyhow::Result<T> {
    r.map_err(|e| refused(status, &bolttorrent_core::status::sanitize(&format!("{e:#}"))))
}

fn json(v: &impl serde::Serialize) -> anyhow::Result<Response<Body>> {
    Ok(reply(StatusCode::OK, "application/json", serde_json::to_vec(v)?))
}

fn mime(name: &str) -> &'static str {
    let Some((_, ext)) = name.rsplit_once('.') else {
        return "application/octet-stream";
    };
    let ext = ext.to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "mov" => "video/quicktime",
        "ts" | "m2ts" => "video/mp2t",
        "wmv" => "video/x-ms-wmv",
        "mpg" | "mpeg" => "video/mpeg",
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "ape" => "audio/x-ape",
        "wv" => "audio/x-wavpack",
        "dsf" => "audio/x-dsf",
        _ => "application/octet-stream",
    }
}

pub fn is_media(name: &str) -> bool {
    mime(name) != "application/octet-stream"
}

/// A playlist of a torrent's playable files by their addresses, for a player on this or another device.
pub fn playlist(
    state: &AppState,
    hash: &str,
    url: impl Fn(usize) -> String,
) -> anyhow::Result<String> {
    let mut out = String::from("#EXTM3U\n");
    for (index, name) in media_files(state, hash)? {
        out.push_str(&format!("#EXTINF:-1,{name}\n{}\n", url(index)));
    }
    Ok(out)
}

/// The files of a torrent that are video or audio and chosen for download, with their names.
pub fn media_files(state: &AppState, hash: &str) -> anyhow::Result<Vec<(usize, String)>> {
    let files = state.engine.files(hash)?.into_iter().filter(|f| f.included && !f.deleted);
    let named = files.filter_map(|mut f| Some((f.index, f.path.pop()?)));
    Ok(named.filter(|(_, name)| is_media(name)).collect())
}

/// Counts a file being sent to a player, until it is dropped.
struct Playing(Arc<AppState>);

impl Playing {
    fn start(state: &Arc<AppState>) -> Self {
        state.playing.fetch_add(1, Ordering::SeqCst);
        Playing(state.clone())
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.playing.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn stream_file(
    state: &Arc<AppState>,
    hash: &str,
    index: usize,
    range: Option<(u64, Option<u64>)>,
    head_only: bool,
) -> anyhow::Result<Response<Body>> {
    let name = or_refuse(StatusCode::NOT_FOUND, state.engine.files(hash))?
        .into_iter()
        .find(|f| f.index == index)
        .and_then(|f| f.path.last().cloned());
    let name = name.context("The torrent has no file with this number");
    let name = or_refuse(StatusCode::NOT_FOUND, name)?;
    // it is there but cannot be read now: still being checked, no session
    let (file, len) = or_refuse(StatusCode::CONFLICT, state.engine.stream(hash, index))?;
    send(file, len, mime(&name), range, head_only, || Playing::start(state)).await
}

/// A file of `len` bytes, or the part of it that was asked for. `playing` is kept until the last
/// byte is on its way or the client is gone.
async fn send<G: Send + 'static>(
    mut file: impl AsyncRead + AsyncSeek + Unpin + Send + 'static,
    len: u64,
    ctype: &str,
    range: Option<(u64, Option<u64>)>,
    head_only: bool,
    playing: impl FnOnce() -> G,
) -> anyhow::Result<Response<Body>> {
    let (start, end) = match range {
        Some((a, b)) if a < len && b.is_none_or(|b| b >= a) => {
            (a, b.unwrap_or(len - 1).min(len - 1))
        }
        Some(_) => {
            return Ok(Response::builder()
                .status(StatusCode::RANGE_NOT_SATISFIABLE)
                .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                .body(body(""))?);
        }
        None => (0, len.saturating_sub(1)),
    };
    let count = if len == 0 { 0 } else { end - start + 1 };
    let mut head = Response::builder()
        .header(header::CONTENT_TYPE, ctype)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, count);
    if range.is_some() {
        head = head
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{len}"));
    }
    if head_only || count == 0 {
        return Ok(head.body(body(""))?);
    }
    let playing = playing();
    file.seek(std::io::SeekFrom::Start(start)).await?;
    let read = ReaderStream::with_capacity(file.take(count), READ_AT_ONCE);
    let frames = read.map_ok(move |bytes| {
        let _held = &playing;
        Frame::data(bytes)
    });
    Ok(head.body(StreamBody::new(frames).boxed_unsync())?)
}

async fn answer(
    req: Request<Incoming>,
    state: &Arc<AppState>,
    door: Door,
    token: &str,
) -> Response<Body> {
    let head_only = req.method() == Method::HEAD;
    let (status, why) = match route(req, state, door, token).await {
        Ok(answer) => return answer,
        Err(e) => match e.downcast::<Refused>() {
            Ok(Refused(status, why)) => (status, why),
            Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")),
        },
    };
    tracing::debug!("local http: {status}: {why}");
    reply(status, "text/plain; charset=utf-8", if head_only { String::new() } else { why })
}

async fn route(
    req: Request<Incoming>,
    state: &Arc<AppState>,
    door: Door,
    token: &str,
) -> anyhow::Result<Response<Body>> {
    if !host_ok(&req) {
        return Ok(reply(StatusCode::FORBIDDEN, "text/plain", "forbidden"));
    }
    let not_found = || Ok(reply(StatusCode::NOT_FOUND, "text/plain", "not found"));
    let path = req.uri().path().to_owned();
    let seg: Vec<&str> = path.trim_matches('/').split('/').collect();
    let method = req.method().clone();
    let head_only = method == Method::HEAD;
    let get = method == Method::GET || head_only;
    let range = range(req.headers());

    // the player's paths: /t/<token>/stream/<hash>/<idx>, /t/<token>/playlist/<hash>.m3u8
    if seg.first() == Some(&"t") && seg.get(1) == Some(&token) && get {
        match &seg[2..] {
            ["stream", hash, idx] => {
                let idx = idx.parse().context("Invalid file index");
                let idx: usize = or_refuse(StatusCode::BAD_REQUEST, idx)?;
                return stream_file(state, hash, idx, range, head_only).await;
            }
            ["playlist", name] => {
                let hash = name.trim_end_matches(".m3u8");
                let streams = state.streams.lock().clone();
                let streams = streams.context("Player is not ready yet");
                let streams = or_refuse(StatusCode::CONFLICT, streams)?;
                let list = playlist(state, hash, |i| streams.stream_url(hash, i));
                let list = or_refuse(StatusCode::NOT_FOUND, list)?;
                return Ok(reply(StatusCode::OK, "audio/x-mpegurl", list));
            }
            _ => {}
        }
    }
    if door != Door::Api {
        return not_found();
    }
    if from_page(req.headers()) {
        let why = "requests from web pages are not accepted";
        return Ok(reply(StatusCode::FORBIDDEN, "text/plain", why));
    }
    let sent = if method == Method::POST { read_body(req).await? } else { Bytes::new() };

    // rqbit-style API on 127.0.0.1
    match (method.as_str(), seg.as_slice()) {
        ("GET", [""]) => {
            json(
                &serde_json::json!({
                    "server": "bolttorrent",
                    "apis": {
                        "GET /torrents": "list torrents",
                        "GET /torrents/{hash}": "torrent details",
                        "GET /torrents/{hash}/stream/{file_idx}": "stream a file, Range supported",
                        "GET /torrents/{hash}/playlist": "playlist for players",
                        "GET /torrents/playlist": "playlist of everything playable",
                        "GET /stats": "session stats",
                        "GET /metrics": "Prometheus metrics",
                        "POST /torrents": "add: body is a magnet, an http(s) link or a local .torrent path (to Intake)",
                        "POST /torrents/{hash}/pause": "pause",
                        "POST /torrents/{hash}/start": "resume",
                        "POST /torrents/{hash}/forget": "remove from the list, keep files",
                        "POST /torrents/{hash}/delete": "remove with files (downloads only)",
                    }
                }),
            )
        }
        ("GET", ["torrents"]) => {
            let snapshot = wire::snapshot(
                &state.engine.torrents_snapshot(),
                state.quiet_upload_bps,
                state.engine.network(),
                |t| state.content_hint(t),
            );
            json(&snapshot)
        }
        ("GET", ["torrents", "playlist"]) => {
            let snap = state.engine.torrents_snapshot();
            let mut out = String::from("#EXTM3U\n");
            let port = state.settings.lock().api_port;
            for t in &snap.torrents {
                if let Ok(p) = playlist(state, &t.info_hash, |i| format!("http://127.0.0.1:{port}/torrents/{}/stream/{i}", t.info_hash)) {
                    out.push_str(p.trim_start_matches("#EXTM3U\n"));
                }
            }
            Ok(reply(StatusCode::OK, "audio/x-mpegurl", out))
        }
        ("GET", ["torrents", hash]) => {
            let snap = state.engine.torrents_snapshot();
            let t = snap.torrents.iter().find(|t| t.info_hash == *hash);
            let t = or_refuse(StatusCode::NOT_FOUND, t.context("Torrent not found"))?;
            json(&wire::torrent(t, state.content_hint(t)))
        }
        ("GET" | "HEAD", ["torrents", hash, "stream", idx]) => {
            let idx: usize = or_refuse(StatusCode::BAD_REQUEST, idx.parse().context("Invalid file index"))?;
            stream_file(state, hash, idx, range, head_only).await
        }
        ("GET", ["torrents", hash, "playlist"]) => {
            let port = state.settings.lock().api_port;
            let body = playlist(state, hash, |i| format!("http://127.0.0.1:{port}/torrents/{hash}/stream/{i}"));
            let body = or_refuse(StatusCode::NOT_FOUND, body)?;
            Ok(reply(StatusCode::OK, "audio/x-mpegurl", body))
        }
        ("GET", ["stats"]) => json(&wire::stats(&state.engine.session_stats())),
        ("GET", ["metrics"]) => {
            let s = state.engine.session_stats();
            let snap = state.engine.torrents_snapshot();
            let mut m = String::new();
            m.push_str(&format!("bolttorrent_uploaded_bytes {}\nbolttorrent_downloaded_bytes {}\n", s.uploaded_bytes, s.downloaded_bytes));
            m.push_str(&format!("bolttorrent_upload_speed_bps {}\nbolttorrent_download_speed_bps {}\n", snap.total_up_speed_bps, snap.total_down_speed_bps));
            m.push_str(&format!("bolttorrent_peers_live {}\nbolttorrent_uptime_seconds {}\n", s.peers_live, s.uptime_secs));
            m.push_str(&format!("bolttorrent_adapter_up {}\n", u8::from(snap.link.is_up())));
            for t in &snap.torrents {
                m.push_str(&format!(
                    "bolttorrent_torrent_uploaded_bytes{{hash=\"{}\"}} {}\nbolttorrent_torrent_up_bps{{hash=\"{}\"}} {}\nbolttorrent_torrent_down_bps{{hash=\"{}\"}} {}\n",
                    t.info_hash, t.uploaded_bytes, t.info_hash, t.up_speed_bps, t.info_hash, t.down_speed_bps
                ));
            }
            Ok(reply(StatusCode::OK, "text/plain; version=0.0.4", m))
        }
        ("POST", ["torrents"]) => {
            let text = String::from_utf8_lossy(&sent).trim().to_owned();
            let source = if text.starts_with("magnet:") {
                Source::Magnet(text)
            } else if text.starts_with("http://") || text.starts_with("https://") {
                Source::Url(text)
            } else {
                Source::File(PathBuf::from(text))
            };
            let folder = PathBuf::from(state.settings.lock().download_dir.clone());
            let settings = state.engine.torrents_snapshot().settings.clone();
            // an empty body, a file that is not there, a torrent that is in the list already
            let status = match &source {
                Source::File(path) if !path.is_file() => StatusCode::BAD_REQUEST,
                _ => StatusCode::CONFLICT,
            };
            let hash = state
                .engine
                .add_request(AddRequest {
                    source,
                    kind: Kind::Intake,
                    folder,
                    only_files: None,
                    // "Do not start the download automatically" applies here too.
                    start_paused: settings.adding.start_paused,
                    ratio_limit: settings.default_ratio_limit,
                    opts: Default::default(),
                })
                .await;
            let hash = or_refuse(status, hash)?;
            json(&serde_json::json!({ "info_hash": hash }))
        }
        ("POST", ["torrents", hash, action]) => {
            let r = match *action {
                "pause" => state.engine.set_paused(hash, true).await,
                "start" => state.engine.set_paused(hash, false).await,
                "forget" => state.engine.remove(hash, false).await,
                "delete" => state.engine.remove_unattended(hash, true).await,
                _ => return not_found(),
            };
            match r {
                Ok(()) => json(&serde_json::json!({ "ok": true })),
                Err(e) => Ok(reply(StatusCode::BAD_REQUEST, "text/plain; charset=utf-8", format!("{e:#}"))),
            }
        }
        _ => not_found(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Cursor,
        pin::Pin,
        task::{Context as Cx, Poll},
    };
    use tokio::io::{AsyncWriteExt as _, ReadBuf};

    /// Every connection gets the answer of `answer`; the address to ask.
    async fn listen<F>(answer: impl Fn(Request<Incoming>) -> F + Clone + Send + 'static) -> SocketAddr
    where
        F: Future<Output = Response<Body>> + Send + 'static,
    {
        let listener = bind_api(0).await.unwrap();
        let at = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(connection(stream, answer.clone()));
            }
        });
        at
    }

    /// What comes back to `bytes` until the connection ends.
    async fn raw(at: SocketAddr, bytes: &[u8]) -> String {
        let mut to = TcpStream::connect(at).await.unwrap();
        to.write_all(bytes).await.unwrap();
        let mut answer = Vec::new();
        let read = to.read_to_end(&mut answer);
        tokio::time::timeout(Duration::from_secs(20), read).await.expect("no end").unwrap();
        String::from_utf8_lossy(&answer).to_ascii_lowercase()
    }

    /// The local API over an engine without a network, on a port of its own.
    async fn api(dir: &std::path::Path) -> SocketAddr {
        let state = crate::testserver::offline_state(dir);
        let listener = bind_api(0).await.unwrap();
        let at = listener.local_addr().unwrap();
        start_api(state, listener, "secret".into());
        at
    }

    #[tokio::test]
    async fn a_player_gets_the_part_it_asks_for() {
        let at = listen(async |req: Request<Incoming>| {
            let head_only = req.method() == Method::HEAD;
            let file = Cursor::new((0..200_000u32).map(|i| b'a' + (i % 26) as u8).collect::<Vec<_>>());
            send(file, 200_000, "video/mp4", range(req.headers()), head_only, || ()).await.unwrap()
        })
        .await;
        let ask = async |method: &str, range: &str| {
            let line = if range.is_empty() { String::new() } else { format!("Range: {range}\r\n") };
            let answer = raw(at, format!("{method} / HTTP/1.1\r\nHost: x\r\n{line}\r\n").as_bytes()).await;
            let (head, body) = answer.split_once("\r\n\r\n").unwrap();
            (head.to_owned(), body.to_owned())
        };
        let (head, body) = ask("GET", "").await;
        assert!(head.starts_with("http/1.1 200 ok"), "{head}");
        for line in ["content-type: video/mp4", "accept-ranges: bytes", "content-length: 200000", "connection: close"] {
            assert!(head.contains(line), "{line} in {head}");
        }
        assert_eq!((body.len(), &body[..3]), (200_000, "abc"));
        let (head, body) = ask("GET", "bytes=27-29").await;
        assert!(head.starts_with("http/1.1 206") && head.contains("content-range: bytes 27-29/200000"), "{head}");
        assert_eq!(body, "bcd");
        let (head, body) = ask("GET", "bytes=199998-").await;
        assert!(head.contains("content-range: bytes 199998-199999/200000"), "{head}");
        assert_eq!(body.len(), 2);
        // past the end it is cut, and one that begins there is refused
        assert_eq!(ask("GET", "bytes=199999-300000").await.1.len(), 1);
        for none in ["bytes=200000-", "bytes=5-4"] {
            let (head, body) = ask("GET", none).await;
            assert!(head.starts_with("http/1.1 416") && head.contains("content-range: bytes */200000"), "{head}");
            assert_eq!(body, "");
        }
        let (head, body) = ask("HEAD", "bytes=10-19").await;
        assert!(head.starts_with("http/1.1 206") && head.contains("content-length: 10"), "{head}");
        assert_eq!(body, "");
    }

    /// A file whose first piece never comes.
    struct Missing;

    impl AsyncRead for Missing {
        fn poll_read(self: Pin<&mut Self>, _: &mut Cx<'_>, _: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
            Poll::Pending
        }
    }

    impl AsyncSeek for Missing {
        fn start_seek(self: Pin<&mut Self>, _: std::io::SeekFrom) -> std::io::Result<()> {
            Ok(())
        }
        fn poll_complete(self: Pin<&mut Self>, _: &mut Cx<'_>) -> Poll<std::io::Result<u64>> {
            Poll::Ready(Ok(0))
        }
    }

    /// The stream would wait for its piece for ever, and count as a film being watched.
    #[tokio::test]
    async fn a_player_that_hangs_up_ends_a_stream_that_waits() {
        let playing = Arc::new(());
        let at = {
            let playing = playing.clone();
            listen(move |_| {
                let playing = playing.clone();
                async move { send(Missing, 10, "video/mp4", None, false, || playing).await.unwrap() }
            })
            .await
        };
        let idle = Arc::strong_count(&playing);
        let mut player = TcpStream::connect(at).await.unwrap();
        player.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").await.unwrap();
        let mut head = [0; 12];
        player.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        assert!(Arc::strong_count(&playing) > idle);
        drop(player);
        for _ in 0..200 {
            if Arc::strong_count(&playing) == idle {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("the stream goes on without its player");
    }

    #[tokio::test]
    async fn a_long_body_is_refused_and_one_in_chunks_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let at = api(dir.path()).await;
        let post = |more: &str| format!("POST /torrents HTTP/1.1\r\nHost: 127.0.0.1\r\n{more}\r\n");
        // said beforehand, and nothing of it sent
        let said = format!("Content-Length: {}\r\nExpect: 100-continue\r\n", MAX_BODY + 1);
        let answer = raw(at, post(&said).as_bytes()).await;
        assert!(answer.starts_with("http/1.1 413"), "{answer}");
        // not said, and all of it sent
        let mut long = post("Transfer-Encoding: chunked\r\n").into_bytes();
        for _ in 0..=16 {
            long.extend_from_slice(b"10000\r\n");
            long.resize(long.len() + 0x10000, b'a');
            long.extend_from_slice(b"\r\n");
        }
        long.extend_from_slice(b"0\r\n\r\n");
        let answer = raw(at, &long).await;
        assert!(answer.starts_with("http/1.1 413"), "{answer}");
        let chunks = post("Transfer-Encoding: chunked\r\n") + "7\r\nZ:\\none\r\n8\r\n.torrent\r\n0\r\n\r\n";
        let answer = raw(at, chunks.as_bytes()).await;
        assert!(answer.starts_with("http/1.1 400") && answer.contains("none.torrent"), "{answer}");
    }

    /// Whoever begins a request and never ends it holds nothing for long.
    #[tokio::test]
    async fn a_slow_client_is_let_go() {
        let dir = tempfile::tempdir().unwrap();
        let at = api(dir.path()).await;
        assert_eq!(raw(at, b"GET /torrents HTTP/1.1\r\nHost: 127").await, "");
        let half = b"POST /torrents HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: 10\r\n\r\nmag";
        assert!(raw(at, half).await.starts_with("http/1.1 408"));
        let endless = format!("GET / HTTP/1.1\r\nHost: 127.0.0.1\r\nX: {}", "x".repeat(MAX_HEAD));
        assert!(raw(at, endless.as_bytes()).await.starts_with("http/1.1 431"));
    }

    #[tokio::test]
    async fn pages_and_strange_hosts_are_kept_out() {
        let dir = tempfile::tempdir().unwrap();
        let at = api(dir.path()).await;
        let get = async |more: &str| {
            let answer = raw(at, format!("GET /stats HTTP/1.1\r\n{more}\r\n").as_bytes()).await;
            answer["http/1.1 ".len()..][..3].parse::<u16>().unwrap()
        };
        assert_eq!(get("Host: localhost:3030\r\n").await, 200);
        assert_eq!(get("Host: localhost\r\nSec-Fetch-Site: none\r\n").await, 200);
        assert_eq!(get("Host: evil.example\r\n").await, 403);
        assert_eq!(get("Host: localhost\r\nHost: evil.example\r\n").await, 403);
        assert_eq!(get("Host: localhost\r\nOrigin: https://evil.example\r\n").await, 403);
        assert_eq!(get("Host: localhost\r\nSec-Fetch-Site: cross-site\r\n").await, 403);
        assert_eq!(raw(at, b"GET /stats HTTP/1.0\r\n\r\n").await[9..12], *"403");
    }

    #[test]
    fn a_token_is_long_and_new_each_time() {
        let (a, b) = (token(), token());
        assert!(a.len() == 32 && a.bytes().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn only_our_own_host_names() {
        for ok in [
            "127.0.0.1",
            "127.0.0.1:3030",
            "localhost:3030",
            "LOCALHOST",
            "[::1]:3030",
            "[::1]",
        ] {
            assert!(local_host(ok), "{ok}");
        }
        for bad in [
            "localhost.attacker.example:3030",
            "127.0.0.1.attacker.example",
            "evil.com",
            "[::1]x",
            "127.0.0.1:notaport",
            "",
        ] {
            assert!(!local_host(bad), "{bad}");
        }
    }
}
