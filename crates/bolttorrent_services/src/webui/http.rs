//! The Web UI's listener: HTTP/1.1 over plain TCP or TLS, the checks every request goes
//! through, the security headers, and the static files of the built-in or an alternative UI.

use std::{
    collections::HashMap,
    convert::Infallible,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use anyhow::Context as _;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::{
    Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header::{self, HeaderMap, HeaderValue},
    server::conn::http1,
    service::service_fn,
};
use hyper_util::rt::TokioIo;
use tokio::{net::TcpListener, task::JoinHandle};

use super::{api, auth, settings::WebUiSettings};
use crate::state::AppState;

/// Largest request body (a batch of .torrent files).
const MAX_BODY: usize = 64 * 1024 * 1024;
/// The body of `auth/login` (a name and a password), read before the client is known.
const MAX_LOGIN_BODY: usize = 64 * 1024;
/// How long a body may take to arrive.
const BODY_TIMEOUT: Duration = Duration::from_secs(300);
const LOGIN_BODY_TIMEOUT: Duration = Duration::from_secs(10);
/// Most connections at once, and from one address, of the clients that are counted (not
/// this computer, the whitelisted subnets or the trusted proxies). When full, the oldest
/// idle connection that was never let in makes room for the new one.
const MAX_CONNECTIONS: usize = 256;
const MAX_CONNECTIONS_PER_IP: usize = 32;

const INDEX_HTML: &str = include_str!("assets/index.html");
const APP_JS: &str = include_str!("assets/app.js");
const APP_CSS: &str = include_str!("assets/app.css");
const ICON_SVG: &str = include_str!("assets/icon.svg");

/// The listener while it runs. Stopping it ends every connection too.
pub struct Running {
    tasks: Vec<JoinHandle<()>>,
    addrs: Vec<SocketAddr>,
}

impl Running {
    pub fn addresses(&self) -> Vec<SocketAddr> {
        self.addrs.clone()
    }

    pub async fn stop(self) {
        for t in &self.tasks {
            t.abort();
        }
        for t in self.tasks {
            let _ = t.await;
        }
        // let Windows release the port before it is taken again
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn tls_acceptor(settings: &WebUiSettings) -> anyhow::Result<tokio_rustls::TlsAcceptor> {
    use rustls_pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject as _};
    use tokio_rustls::rustls;
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(&settings.cert_path)
        .with_context(|| format!("Could not read the certificate {}", settings.cert_path))?
        .collect::<Result<_, _>>()
        .with_context(|| format!("{} is not a PEM certificate", settings.cert_path))?;
    anyhow::ensure!(
        !certs.is_empty(),
        "{} has no certificate in it",
        settings.cert_path
    );
    let key = PrivateKeyDer::from_pem_file(&settings.key_path)
        .with_context(|| format!("Could not read the key {}", settings.key_path))?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .context("The certificate and the key do not fit together")?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(tokio_rustls::TlsAcceptor::from(Arc::new(config)))
}

/// Binds the configured address (both IPv4 and IPv6 for "*") and starts serving.
pub async fn start(state: Arc<AppState>, settings: &WebUiSettings) -> anyhow::Result<Running> {
    let tls = if settings.https {
        Some(tls_acceptor(settings)?)
    } else {
        None
    };
    let any = settings.address == "*";
    let binds: Vec<SocketAddr> = if any {
        vec![
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, settings.port)),
            SocketAddr::from((Ipv6Addr::UNSPECIFIED, settings.port)),
        ]
    } else {
        let ip: IpAddr = settings
            .address
            .parse()
            .with_context(|| format!("\"{}\" is not an IP address", settings.address))?;
        vec![SocketAddr::from((ip, settings.port))]
    };
    let mut running = Running {
        tasks: Vec::new(),
        addrs: Vec::new(),
    };
    let limits = Arc::new(ConnLimits::default());
    for (i, addr) in binds.into_iter().enumerate() {
        let listener = match TcpListener::bind(addr).await {
            Ok(l) => l,
            // IPv6 may be switched off: IPv4 is enough then
            Err(_) if any && i > 0 => continue,
            Err(e) => {
                running.stop().await;
                return Err(anyhow::anyhow!(
                    "Port {} is not available: {e}",
                    settings.port
                ));
            }
        };
        running.addrs.push(listener.local_addr()?);
        running.tasks.push(tokio::spawn(accept_loop(
            listener,
            state.clone(),
            tls.clone(),
            any,
            limits.clone(),
        )));
    }
    Ok(running)
}

/// One connection counted against the caps: what pushing out an idle one needs to know.
pub struct ConnInfo {
    id: u64,
    /// The client's address as counted (`auth::ban_key`).
    ip: IpAddr,
    opened: std::time::Instant,
    /// A request on it was let in (signed in, bypassed or Basic auth): it is never pushed out.
    authed: AtomicBool,
    /// Requests being answered on it now.
    busy: AtomicUsize,
    /// Told to close: a new connection took its place.
    close: tokio::sync::Notify,
}

impl ConnInfo {
    /// Marks a request as being answered until the guard is dropped.
    fn busy(self: &Arc<Self>) -> BusyGuard {
        self.busy.fetch_add(1, Ordering::AcqRel);
        BusyGuard(self.clone())
    }
}

struct BusyGuard(Arc<ConnInfo>);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        self.0.busy.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Connections open now that count against the caps, in all and by the client's address
/// (the socket's, not a header's). Loopback clients, whitelisted subnets and trusted proxies
/// are never counted.
#[derive(Default)]
struct ConnLimits {
    inner: parking_lot::Mutex<LimitsInner>,
}

#[derive(Default)]
struct LimitsInner {
    next_id: u64,
    open: HashMap<u64, Arc<ConnInfo>>,
    by_ip: HashMap<IpAddr, usize>,
}

impl LimitsInner {
    /// Pushes out the oldest connection that never got a request let in and is not answering
    /// one now, among those `which` picks. False when there is none.
    fn push_out(&mut self, which: impl Fn(&ConnInfo) -> bool) -> bool {
        let Some(victim) = self
            .open
            .values()
            .filter(|c| {
                !c.authed.load(Ordering::Acquire) && c.busy.load(Ordering::Acquire) == 0 && which(c)
            })
            .min_by_key(|c| (c.opened, c.id))
            .cloned()
        else {
            return false;
        };
        self.forget(victim.id);
        victim.close.notify_one();
        tracing::debug!("Web UI: closed an idle connection from {} for a new one", victim.ip);
        true
    }

    fn forget(&mut self, id: u64) {
        if let Some(c) = self.open.remove(&id)
            && let Some(n) = self.by_ip.get_mut(&c.ip)
        {
            *n -= 1;
            if *n == 0 {
                self.by_ip.remove(&c.ip);
            }
        }
    }
}

/// One counted connection's place; it is given back when the connection ends.
struct ConnSlot {
    limits: Arc<ConnLimits>,
    info: Arc<ConnInfo>,
}

impl ConnLimits {
    /// A place for a new connection from `ip`. When the caps are reached the oldest idle
    /// connection that was never let in makes room (of the same address for its own cap);
    /// None when there is none.
    fn take(self: &Arc<Self>, ip: IpAddr) -> Option<ConnSlot> {
        let ip = auth::ban_key(ip);
        let mut g = self.inner.lock();
        if g.by_ip.get(&ip).copied().unwrap_or(0) >= MAX_CONNECTIONS_PER_IP
            && !g.push_out(|c| c.ip == ip)
        {
            return None;
        }
        if g.open.len() >= MAX_CONNECTIONS && !g.push_out(|_| true) {
            return None;
        }
        g.next_id += 1;
        let info = Arc::new(ConnInfo {
            id: g.next_id,
            ip,
            opened: std::time::Instant::now(),
            authed: AtomicBool::new(false),
            busy: AtomicUsize::new(0),
            close: tokio::sync::Notify::new(),
        });
        g.open.insert(info.id, info.clone());
        *g.by_ip.entry(ip).or_default() += 1;
        Some(ConnSlot {
            limits: self.clone(),
            info,
        })
    }
}

impl Drop for ConnSlot {
    fn drop(&mut self) {
        self.limits.inner.lock().forget(self.info.id);
    }
}

/// Clients that never count against the connection caps: this computer, the whitelisted
/// subnets (when the whitelist is on) and the trusted reverse proxies (when that is on).
fn uncounted(peer: IpAddr, settings: &WebUiSettings) -> bool {
    let peer = auth::canonical(peer);
    peer.is_loopback()
        || (settings.bypass_whitelist_enabled && auth::in_list(&settings.bypass_whitelist, peer))
        || is_trusted_proxy(peer, settings)
}

fn is_trusted_proxy(peer: IpAddr, settings: &WebUiSettings) -> bool {
    settings.reverse_proxy && auth::in_list(&settings.trusted_proxies, auth::canonical(peer))
}

async fn accept_loop(
    listener: TcpListener,
    state: Arc<AppState>,
    tls: Option<tokio_rustls::TlsAcceptor>,
    any: bool,
    limits: Arc<ConnLimits>,
) {
    let mut conns = tokio::task::JoinSet::new();
    loop {
        while conns.try_join_next().is_some() {}
        let Ok((stream, peer)) = listener.accept().await else {
            tokio::time::sleep(Duration::from_millis(50)).await;
            continue;
        };
        let Ok(local) = stream.local_addr() else {
            continue;
        };
        let (exempt, proxy) = {
            let settings = state.webui.settings.lock();
            (uncounted(peer.ip(), &settings), is_trusted_proxy(peer.ip(), &settings))
        };
        // a banned address takes no place (behind a proxy the ban is checked per request)
        if !proxy && state.webui.auth.is_banned(peer.ip()) {
            tracing::debug!("Web UI: refused {peer}: banned");
            continue;
        }
        let slot = if exempt {
            None
        } else {
            let Some(slot) = limits.take(peer.ip()) else {
                tracing::debug!("Web UI: too many connections, refused {peer}");
                continue;
            };
            Some(slot)
        };
        let info = slot.as_ref().map(|s| s.info.clone());
        let ctx = Arc::new(Conn {
            state: state.clone(),
            peer,
            local,
            https: tls.is_some(),
            info: info.clone(),
        });
        let tls = tls.clone();
        let state = state.clone();
        conns.spawn(async move {
            let _slot = slot;
            // "All addresses" never includes Air's adapter: its traffic is for Air alone. The
            // adapter lookup may block, so it runs off the accept loop and the async threads.
            if any {
                let on_air = tokio::task::spawn_blocking(move || {
                    state.webui.arrived_on_air(&state, local)
                })
                .await
                .unwrap_or(true);
                if on_air {
                    tracing::debug!("Web UI: refused {peer} on Air's adapter address {local}");
                    return;
                }
            }
            let _ = stream.set_nodelay(true);
            let work = async move {
                match tls {
                    Some(acceptor) => {
                        let Ok(Ok(stream)) = tokio::time::timeout(
                            Duration::from_secs(10),
                            acceptor.accept(stream),
                        )
                        .await
                        else {
                            return;
                        };
                        serve(TokioIo::new(stream), ctx).await;
                    }
                    None => serve(TokioIo::new(stream), ctx).await,
                }
            };
            match info {
                // pushed out for a new connection: it closes
                Some(info) => {
                    tokio::select! {
                        () = work => {}
                        () = info.close.notified() => {}
                    }
                }
                None => work.await,
            }
        });
    }
}

async fn serve<I>(io: I, ctx: Arc<Conn>)
where
    I: hyper::rt::Read + hyper::rt::Write + Unpin + Send + 'static,
{
    let service = service_fn(move |req: Request<Incoming>| {
        let ctx = ctx.clone();
        async move { Ok::<_, Infallible>(handle(&ctx, req).await) }
    });
    let _ = http1::Builder::new()
        .timer(hyper_util::rt::TokioTimer::new())
        .keep_alive(true)
        .header_read_timeout(Duration::from_secs(30))
        .serve_connection(io, service)
        .await;
}

/// One connection's addresses.
pub struct Conn {
    pub state: Arc<AppState>,
    pub peer: SocketAddr,
    pub local: SocketAddr,
    pub https: bool,
    /// Its place under the connection caps (None: a client that is never counted).
    info: Option<Arc<ConnInfo>>,
}

/// A reply before the common headers are added.
pub struct Reply {
    pub status: StatusCode,
    pub ctype: &'static str,
    pub body: Bytes,
    pub headers: Vec<(header::HeaderName, String)>,
}

impl Reply {
    pub fn new(status: StatusCode, ctype: &'static str, body: impl Into<Bytes>) -> Self {
        Self {
            status,
            ctype,
            body: body.into(),
            headers: Vec::new(),
        }
    }

    pub fn text(status: StatusCode, text: impl Into<String>) -> Self {
        Self::new(status, "text/plain; charset=UTF-8", text.into())
    }

    pub fn ok() -> Self {
        Self::text(StatusCode::OK, "")
    }

    pub fn json(v: &impl serde::Serialize) -> Self {
        Self::new(
            StatusCode::OK,
            "application/json",
            serde_json::to_vec(v).unwrap_or_default(),
        )
    }
}

fn header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|v| v.to_str().ok())
}

fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.trim().to_owned())
}

fn basic_auth(headers: &HeaderMap) -> Option<(String, String)> {
    use base64::Engine as _;
    let value = header(headers, "authorization")?;
    let (scheme, data) = value.trim().split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (u, p) = text.split_once(':')?;
    Some((u.to_owned(), p.to_owned()))
}

/// Who is asking, after the checks.
pub struct Caller {
    pub ip: IpAddr,
    /// Who it is when signed in (or bypassed, or Basic auth); None otherwise.
    pub session: Option<auth::SessionKey>,
}

async fn handle(conn: &Conn, req: Request<Incoming>) -> Response<Full<Bytes>> {
    // a connection answering a request is never pushed out for a new one
    let _busy = conn.info.as_ref().map(ConnInfo::busy);
    let settings = conn.state.webui.settings.lock().clone();
    let (parts, body) = req.into_parts();
    let headers = &parts.headers;
    // every X-Forwarded-For line, in order: a proxy may add its hop as a line of its own
    let forwarded: Vec<&str> = headers
        .get_all("x-forwarded-for")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .collect();
    let forwarded = (!forwarded.is_empty()).then(|| forwarded.join(","));
    let ip = auth::client_ip(conn.peer.ip(), forwarded.as_deref(), &settings);
    let path = parts.uri.path().to_owned();
    let is_api = path.starts_with("/api/");
    let builtin = !settings.alt_webui_enabled;

    let reply = 'reply: {
        let host = header(headers, "host");
        if settings.host_validation && !auth::host_valid(host, conn.local.ip(), &settings.domains) {
            tracing::warn!(
                "Web UI: refused a request from {ip} with Host \"{}\"",
                host.unwrap_or("")
            );
            break 'reply Reply::text(StatusCode::UNAUTHORIZED, "Unauthorized");
        }
        if conn.state.webui.auth.is_banned(ip) {
            break 'reply Reply::text(
                StatusCode::FORBIDDEN,
                "Your IP address has been banned after too many failed authentication attempts.",
            );
        }
        if settings.csrf
            && is_api
            && !auth::same_origin(
                host,
                header(headers, "origin"),
                header(headers, "referer"),
                header(headers, "sec-fetch-site"),
                conn.https,
            )
        {
            tracing::warn!("Web UI: refused a cross-site request from {ip} to {path}");
            break 'reply Reply::text(StatusCode::UNAUTHORIZED, "Unauthorized");
        }
        let web = &conn.state.webui;
        let bypass = auth::bypassed(ip, &settings) && auth::bypass_allows(ip, host, &settings);
        if auth::bypassed(ip, &settings) && !bypass {
            // a page on another site whose name now points here (DNS rebinding) gets no
            // free pass: the bypass needs a Host that names this computer or the local network
            tracing::warn!(
                "Web UI: no bypass for {ip} with Host \"{}\" (not an address, this computer's name, a local network name or a listed domain)",
                host.unwrap_or("")
            );
        }
        let session = if let Some(sid) = cookie(headers, auth::COOKIE)
            .filter(|sid| web.auth.touch(sid, settings.session_timeout_secs))
        {
            Some(auth::SessionKey::Sid(sid))
        } else if bypass {
            Some(web.auth.touch_bypass(ip, settings.session_timeout_secs))
        } else if let Some((u, p)) = basic_auth(headers) {
            match web.auth.basic(ip, &settings, &u, &p).await {
                Ok(key) => Some(key),
                Err(auth::LoginError::Banned) => {
                    break 'reply Reply::text(
                        StatusCode::FORBIDDEN,
                        "Your IP address has been banned after too many failed authentication attempts.",
                    );
                }
                Err(auth::LoginError::Wrong) => {
                    let mut r = Reply::text(StatusCode::UNAUTHORIZED, "Unauthorized");
                    r.headers.push((
                        header::WWW_AUTHENTICATE,
                        "Basic realm=\"BoltTorrent\"".to_owned(),
                    ));
                    break 'reply r;
                }
            }
        } else {
            None
        };
        if session.is_some()
            && let Some(info) = &conn.info
        {
            info.authed.store(true, Ordering::Release);
        }
        let caller = Caller { ip, session };
        if let Some(rest) = path.strip_prefix("/api/v2/") {
            let ctype = header(headers, "content-type").map(str::to_owned);
            // nobody may make the server read a body before signing in: only the sign-in
            // itself gets a small one; the rest wait until the client is known
            let (limit, wait) = if caller.session.is_some() {
                (MAX_BODY, BODY_TIMEOUT)
            } else if rest.trim_end_matches('/') == "auth/login" {
                (MAX_LOGIN_BODY, LOGIN_BODY_TIMEOUT)
            } else {
                (0, Duration::ZERO)
            };
            let body = if limit == 0 {
                drop(body);
                Bytes::new()
            } else {
                match tokio::time::timeout(wait, Limited::new(body, limit).collect()).await {
                    Ok(Ok(b)) => b.to_bytes(),
                    Ok(Err(_)) => {
                        break 'reply Reply::text(
                            StatusCode::PAYLOAD_TOO_LARGE,
                            "Request too large",
                        );
                    }
                    Err(_) => {
                        break 'reply Reply::text(StatusCode::REQUEST_TIMEOUT, "Request Timeout");
                    }
                }
            };
            let params = super::form::Params::parse(parts.uri.query(), ctype.as_deref(), &body);
            break 'reply api::dispatch(conn, &settings, &caller, &parts.method, rest, params)
                .await;
        }
        if is_api {
            break 'reply Reply::text(StatusCode::NOT_FOUND, "Endpoint does not exist");
        }
        if parts.method != hyper::Method::GET && parts.method != hyper::Method::HEAD {
            break 'reply Reply::text(StatusCode::METHOD_NOT_ALLOWED, "Method Not Allowed");
        }
        if builtin {
            builtin_file(&path)
        } else {
            alt_file(&settings.alt_webui_path, &path, caller.session.is_some()).await
        }
    };
    finish(reply, &settings, is_api, builtin)
}

/// Adds the headers qBittorrent sends with every reply.
fn finish(
    reply: Reply,
    settings: &WebUiSettings,
    is_api: bool,
    builtin: bool,
) -> Response<Full<Bytes>> {
    let mut resp = Response::new(Full::new(reply.body));
    *resp.status_mut() = reply.status;
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(reply.ctype));
    h.insert(
        "X-Content-Type-Options",
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        "X-XSS-Protection",
        HeaderValue::from_static("1; mode=block"),
    );
    h.insert("Referrer-Policy", HeaderValue::from_static("same-origin"));
    h.insert(
        "Cross-Origin-Opener-Policy",
        HeaderValue::from_static("same-origin"),
    );
    if settings.clickjacking {
        h.insert("X-Frame-Options", HeaderValue::from_static("SAMEORIGIN"));
    }
    if builtin && !is_api {
        let mut csp = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; script-src 'self'; object-src 'none'; form-action 'self'; base-uri 'self'".to_owned();
        if settings.clickjacking {
            csp.push_str("; frame-ancestors 'self'");
        }
        if let Ok(v) = HeaderValue::from_str(&csp) {
            h.insert("Content-Security-Policy", v);
        }
    }
    if is_api {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    for (name, value) in reply.headers {
        if let Ok(v) = HeaderValue::from_str(&value) {
            h.append(name, v);
        }
    }
    for (name, value) in settings.custom_header_pairs() {
        if let (Ok(n), Ok(v)) = (
            header::HeaderName::from_bytes(name.as_bytes()),
            HeaderValue::from_str(&value),
        ) {
            h.insert(n, v);
        }
    }
    resp
}

fn mime(path: &str) -> &'static str {
    let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("html" | "htm") => "text/html; charset=UTF-8",
        Some("js" | "mjs") => "text/javascript; charset=UTF-8",
        Some("css") => "text/css; charset=UTF-8",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("avif") => "image/avif",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("txt") => "text/plain; charset=UTF-8",
        Some("webmanifest") => "application/manifest+json",
        _ => "application/octet-stream",
    }
}

fn builtin_file(path: &str) -> Reply {
    let (ctype, body) = match path {
        "/" | "/index.html" | "/login.html" => (mime(".html"), INDEX_HTML),
        "/app.js" => (mime(".js"), APP_JS),
        "/app.css" => (mime(".css"), APP_CSS),
        "/favicon.ico" | "/icon.svg" | "/favicon.svg" => (mime(".svg"), ICON_SVG),
        _ => return Reply::text(StatusCode::NOT_FOUND, "Not Found"),
    };
    Reply::new(StatusCode::OK, ctype, body)
}

/// A path under `root`, or None when it would leave it.
fn safe_join(root: &Path, url_path: &str) -> Option<PathBuf> {
    let decoded = percent_decode(url_path.trim_start_matches('/'))?;
    let mut out = root.to_path_buf();
    for c in Path::new(&decoded).components() {
        match c {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

/// Decodes `%xx`; a path with a backslash or a drive colon in it is refused.
fn percent_decode(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let h = std::str::from_utf8(&b[i + 1..i + 3]).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    let s = String::from_utf8(out).ok()?;
    (!s.contains('\\') && !s.contains(':')).then_some(s)
}

/// A file of an alternative Web UI (qBittorrent's layout: `public/` for everyone, `private/`
/// after sign-in; VueTorrent ships only `public/`).
async fn alt_file(root: &str, path: &str, signed_in: bool) -> Reply {
    let root = Path::new(root);
    let mut wanted: Vec<String> = Vec::new();
    if path == "/" || path.is_empty() {
        if signed_in {
            wanted.push("private/index.html".into());
        } else {
            wanted.push("public/login.html".into());
        }
        wanted.push("public/index.html".into());
        wanted.push("index.html".into());
    } else {
        if signed_in {
            wanted.push(format!("private{path}"));
        }
        wanted.push(format!("public{path}"));
    }
    for w in wanted {
        let Some(file) = safe_join(root, &w) else {
            return Reply::text(StatusCode::NOT_FOUND, "Not Found");
        };
        // never follow a link out of the folder
        let (Ok(canon_root), Ok(canon)) = (
            tokio::fs::canonicalize(root).await,
            tokio::fs::canonicalize(&file).await,
        ) else {
            continue;
        };
        if !canon.starts_with(&canon_root) || !canon.is_file() {
            continue;
        }
        if let Ok(bytes) = tokio::fs::read(&canon).await {
            return Reply::new(StatusCode::OK, mime(&w), bytes);
        }
    }
    Reply::text(StatusCode::NOT_FOUND, "Not Found")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_in_the_folder() {
        let root = Path::new("C:\\ui");
        assert_eq!(
            safe_join(root, "/public/js/app.js").unwrap(),
            root.join("public").join("js").join("app.js")
        );
        assert!(safe_join(root, "/public/../../secret").is_none());
        assert!(safe_join(root, "/public/%2e%2e/%2e%2e/secret").is_none());
        assert!(safe_join(root, "/public/..%5c..%5csecret").is_none());
        assert!(safe_join(root, "/C:/Windows").is_none());
    }

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[tokio::test]
    async fn a_full_address_pushes_out_its_own_oldest_idle_connection() {
        let limits = Arc::new(ConnLimits::default());
        let a = ip("203.0.113.1");
        let mut slots: Vec<ConnSlot> = (0..MAX_CONNECTIONS_PER_IP)
            .map(|_| limits.take(a).unwrap())
            .collect();
        // the oldest is signed in, the next is answering a request: the third goes
        slots[0].info.authed.store(true, Ordering::Release);
        let _busy = slots[1].info.busy();
        let third = slots[2].info.clone();
        let newer = limits.take(a).unwrap();
        assert_eq!(limits.inner.lock().by_ip[&a], MAX_CONNECTIONS_PER_IP);
        assert!(!limits.inner.lock().open.contains_key(&third.id));
        // it was told to close (the permit waits for its task)
        assert!(
            tokio::time::timeout(Duration::from_secs(1), third.close.notified())
                .await
                .is_ok(),
            "the pushed-out connection was not told to close"
        );
        // its end gives back nothing twice
        slots.remove(2);
        assert_eq!(limits.inner.lock().by_ip[&a], MAX_CONNECTIONS_PER_IP);
        drop(newer);
        assert_eq!(limits.inner.lock().by_ip[&a], MAX_CONNECTIONS_PER_IP - 1);
        // every connection of the address let in or busy: a new one is refused
        for s in &slots {
            s.info.authed.store(true, Ordering::Release);
        }
        let last = limits.take(a).unwrap();
        last.info.authed.store(true, Ordering::Release);
        assert!(limits.take(a).is_none());
        // another address is not affected
        assert!(limits.take(ip("203.0.113.2")).is_some());
        drop(slots);
    }

    #[test]
    fn when_full_the_oldest_idle_stranger_makes_room() {
        let limits = Arc::new(ConnLimits::default());
        let mut slots: Vec<ConnSlot> = (0..MAX_CONNECTIONS)
            .map(|i| {
                let addr = IpAddr::V4(Ipv4Addr::from(0xC633_6400 + u32::try_from(i).unwrap()));
                limits.take(addr).unwrap()
            })
            .collect();
        for s in &slots {
            s.info.authed.store(true, Ordering::Release);
        }
        // nothing idle and never let in: refused
        assert!(limits.take(ip("192.0.2.1")).is_none());
        // one stranger idles: it makes room
        slots[10].info.authed.store(false, Ordering::Release);
        let id = slots[10].info.id;
        let newcomer = limits.take(ip("192.0.2.1")).unwrap();
        assert!(!limits.inner.lock().open.contains_key(&id));
        assert_eq!(limits.inner.lock().open.len(), MAX_CONNECTIONS);
        drop(newcomer);
        slots.clear();
        assert!(limits.inner.lock().open.is_empty());
        assert!(limits.inner.lock().by_ip.is_empty());
    }

    #[test]
    fn this_computer_the_whitelist_and_proxies_are_never_counted() {
        let mut s = WebUiSettings::default();
        assert!(uncounted(ip("127.0.0.1"), &s));
        assert!(uncounted(ip("::1"), &s));
        assert!(uncounted(ip("::ffff:127.0.0.1"), &s));
        assert!(!uncounted(ip("192.168.1.5"), &s));
        s.bypass_whitelist = "192.168.1.0/24".into();
        assert!(!uncounted(ip("192.168.1.5"), &s));
        s.bypass_whitelist_enabled = true;
        assert!(uncounted(ip("192.168.1.5"), &s));
        s.trusted_proxies = "10.0.0.5".into();
        assert!(!uncounted(ip("10.0.0.5"), &s) && !is_trusted_proxy(ip("10.0.0.5"), &s));
        s.reverse_proxy = true;
        assert!(uncounted(ip("10.0.0.5"), &s) && is_trusted_proxy(ip("10.0.0.5"), &s));
        assert!(!uncounted(ip("203.0.113.9"), &s));
    }
}
