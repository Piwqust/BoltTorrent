//! Tracker network access that goes through one network adapter only.
//!
//! The system resolver cannot be pinned to an adapter, nor `reqwest` on Windows, so for
//! "bind to adapter" mode trackers get their own small HTTP client and DNS client built
//! on sockets that are bound to the adapter (see `BindDevice`). Nothing here ever falls
//! back to the default route: when the adapter is gone, connecting fails. The one thing that
//! may go another way, and only when asked for, is the question what a name's address is
//! (`Names::System`); the connection to that address still goes through the adapter.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::{Arc, Weak},
    time::Duration,
};

use anyhow::{Context, bail};
use bytes::Bytes;
use futures::future::BoxFuture;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::{body::Incoming, client::conn::http1::SendRequest};
use hyper_util::rt::TokioIo;
use librqbit_dualstack_sockets::{BindDevice, BindOpts, ConnectOpts, TcpStream, UdpSocket, tcp_connect};
use parking_lot::Mutex;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    time::{Instant, timeout},
};
use tracing::debug;
use tracker_comms::{BadAnswer, HttpResponse, TrackerNet};
use url::{Host, Url};

use crate::stream_connect::SocksProxyConfig;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const DNS_TIMEOUT: Duration = Duration::from_secs(3);
const SYSTEM_DNS_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_REDIRECTS: usize = 3;
/// How long a connection to a tracker is kept for the next announce there. A long list that starts
/// has hundreds for one tracker, and a TLS handshake costs more than all the rest of an announce;
/// those that come one by one afterwards have a connection each.
const KEEP: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// Who is asked for the address of a name.
#[derive(Debug, Clone)]
pub(crate) enum Names {
    /// These servers, through the adapter.
    Servers(Vec<SocketAddr>),
    /// The system, which asks whom and by which way it likes (issue #83): a TUN proxy with strict
    /// routing lets no question out through the card.
    System,
}

#[derive(Debug, Clone)]
pub(crate) struct BoundTrackerNet {
    device: BindDevice,
    names: Names,
    user_agent: String,
    /// What announces and scrapes say instead.
    tracker_user_agent: String,
    proxy: Option<SocksProxyConfig>,
    /// Announces (`TrackerNet::http_get`) accept an HTTPS certificate that does not check out.
    /// Other requests (a .torrent link, UPnP) always check it.
    insecure_tracker_tls: bool,
    kept: Arc<Kept>,
}

impl BoundTrackerNet {
    #[allow(dead_code)]
    pub fn new(
        device: BindDevice,
        names: Names,
        user_agent: String,
        proxy: Option<SocksProxyConfig>,
    ) -> Arc<Self> {
        Self::new_with_tracker_tls(device, names, user_agent.clone(), user_agent, proxy, false)
    }

    pub fn new_with_tracker_tls(
        device: BindDevice,
        names: Names,
        user_agent: String,
        tracker_user_agent: String,
        proxy: Option<SocksProxyConfig>,
        insecure_tracker_tls: bool,
    ) -> Arc<Self> {
        Arc::new(Self {
            device,
            names,
            user_agent,
            tracker_user_agent,
            proxy,
            insecure_tracker_tls,
            kept: Default::default(),
        })
    }
}

impl BoundTrackerNet {
    /// GET with explicit limits on the body size and the number of redirects followed.
    pub async fn get_limited(
        &self,
        mut url: Url,
        max_body: usize,
        max_redirects: usize,
    ) -> anyhow::Result<HttpResponse> {
        for _ in 0..=max_redirects {
            let (get, none) = (http::Method::GET, http::HeaderMap::new());
            let answer = self.request_once(&url, get, none, Bytes::new(), max_body).await?;
            match answer.leads_to(&url)? {
                Some(next) => url = next,
                None => return Ok(HttpResponse { status: answer.status, body: answer.body }),
            }
        }
        Err(too_many_redirects())
    }

    pub(crate) async fn connect_proxy<'a>(
        &self,
        target: impl tokio_socks::IntoTargetAddr<'a>,
    ) -> anyhow::Result<TcpStream> {
        let proxy = self
            .proxy
            .as_ref()
            .context("missing SOCKS proxy configuration")?;
        let ask = || resolve_host(&self.device, &self.names, &proxy.host);
        let to = |ip| async move { connect_any(&self.device, &[ip], proxy.port).await };
        let stream = proxy.names.connect(&proxy.host, ask, to).await?;
        Ok(timeout(CONNECT_TIMEOUT, proxy.negotiate(stream, target))
            .await
            .context("SOCKS handshake timed out")??)
    }

    async fn request_once(
        &self,
        url: &Url,
        method: http::Method,
        headers: http::HeaderMap,
        body: Bytes,
        max_body: usize,
    ) -> anyhow::Result<Answer> {
        let (resp, _conn) = self.send(url, method, headers, body).await?;
        Answer::read(resp, max_body).await
    }

    /// One request to a tracker. An earlier one may have left a connection for it.
    async fn ask_tracker(&self, url: &Url) -> anyhow::Result<Answer> {
        let server = &url[..url::Position::BeforePath];
        let mut kept = self.kept.take(server);
        loop {
            let is_kept = kept.is_some();
            let mut conn = match kept.take() {
                Some(conn) => conn,
                None => self.connect(url, self.insecure_tracker_tls).await?,
            };
            let request = self.request(url, http::Method::GET, Bytes::new(), &self.tracker_user_agent)?;
            let answer = async { Answer::read(conn.ask(request).await?, MAX_BODY).await };
            match answer.await {
                Ok(answer) => {
                    self.kept.put(server, conn);
                    return Ok(answer);
                }
                // The tracker may have closed it this very moment: a new one tells.
                Err(e) if is_kept => debug!("a kept connection to a tracker is of no use: {e:#}"),
                Err(e) => return Err(e),
            }
        }
    }

    /// GET with its body left to be read (`Session::http_get`): the last status, where the
    /// redirects led, the headers and the body.
    pub(crate) async fn get_streamed(
        &self,
        mut url: Url,
        headers: http::HeaderMap,
        max_redirects: usize,
    ) -> anyhow::Result<(u16, Url, http::HeaderMap, BoundBody)> {
        for _ in 0..=max_redirects {
            let (resp, conn) =
                self.send(&url, http::Method::GET, headers.clone(), Bytes::new()).await?;
            let status = resp.status().as_u16();
            if let Some(next) = redirect(&url, status, resp.headers())? {
                url = next;
                continue;
            }
            let (head, body) = resp.into_parts();
            return Ok((status, url, head.headers, BoundBody { body, _conn: conn }));
        }
        Err(too_many_redirects())
    }

    /// `get_streamed` that asks once: a redirect is an answer.
    pub(crate) async fn get_once(
        &self,
        url: &Url,
        headers: http::HeaderMap,
    ) -> anyhow::Result<(u16, http::HeaderMap, BoundBody)> {
        let (resp, conn) = self.send(url, http::Method::GET, headers, Bytes::new()).await?;
        let (head, body) = resp.into_parts();
        Ok((head.status.as_u16(), head.headers, BoundBody { body, _conn: conn }))
    }

    /// Sends one request through the adapter; its answer's body is still to come, over the
    /// connection that goes with the answer.
    async fn send(
        &self,
        url: &Url,
        method: http::Method,
        headers: http::HeaderMap,
        body: Bytes,
    ) -> anyhow::Result<(http::Response<Incoming>, ConnTask)> {
        let mut conn = self.connect(url, false).await?;
        let mut request = self.request(url, method, body, &self.user_agent)?;
        let close = http::HeaderValue::from_static("close");
        request.headers_mut().insert(http::header::CONNECTION, close);
        request.headers_mut().extend(headers);
        let resp = conn.ask(request).await?;
        Ok((resp, conn.task))
    }

    fn request(
        &self,
        url: &Url,
        method: http::Method,
        body: Bytes,
        user_agent: &str,
    ) -> anyhow::Result<Request> {
        let host = url.host_str().context("tracker URL has no host")?;
        let host_header = match url.port() {
            Some(p) => format!("{host}:{p}"),
            None => host.to_owned(),
        };
        let mut req = http::Request::builder()
            .method(method)
            .uri(&url[url::Position::BeforePath..url::Position::AfterQuery])
            .header(http::header::HOST, host_header);
        // An empty name (anonymous mode) sends no User-Agent at all.
        if !user_agent.is_empty() {
            req = req.header(http::header::USER_AGENT, user_agent);
        }
        Ok(req.header(http::header::ACCEPT, "*/*").body(Full::new(body))?)
    }

    /// A new connection through the adapter to the server of `url`.
    async fn connect(&self, url: &Url, insecure_tls: bool) -> anyhow::Result<Connection> {
        let https = match url.scheme() {
            "http" => false,
            "https" => true,
            s => bail!(BadAnswer(format!("unsupported tracker scheme {s}"))),
        };
        let host = url.host().context("tracker URL has no host")?;
        let port = url
            .port_or_known_default()
            .context("tracker URL has no port")?;
        let tls_host = url
            .host_str()
            .context("tracker URL has no host")?
            .trim_matches(['[', ']']);
        let stream = if let (Some(proxy), Host::Domain(name)) = (&self.proxy, &host)
            && proxy.remote_dns
        {
            self.connect_proxy((*name, port)).await?
        } else {
            let ips = match &host {
                Host::Domain(name) => resolve_host(&self.device, &self.names, name).await?,
                Host::Ipv4(ip) => vec![IpAddr::V4(*ip)],
                Host::Ipv6(ip) => vec![IpAddr::V6(*ip)],
            };
            if self.proxy.is_some() {
                let mut last_err = anyhow::anyhow!("no addresses to connect to");
                let mut connected = None;
                for ip in ips {
                    match self.connect_proxy(SocketAddr::new(ip, port)).await {
                        Ok(stream) => {
                            connected = Some(stream);
                            break;
                        }
                        Err(e) => last_err = e,
                    }
                }
                connected.ok_or(last_err)?
            } else {
                connect_any(&self.device, &ips, port).await?
            }
        };

        if https {
            #[cfg(windows)]
            let connecting = {
                let connector = tokio_native_tls::TlsConnector::from(
                    native_tls::TlsConnector::builder()
                        .danger_accept_invalid_certs(insecure_tls)
                        .build()
                        .context("error creating TLS connector")?,
                );
                async move { connector.connect(tls_host, stream).await }
            };
            // The system's own check would ask for missing certificates past the adapter.
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            let connecting = crate::tls_roots::connect(tls_host, stream, insecure_tls)?;
            let tls = timeout(CONNECT_TIMEOUT, connecting)
                .await
                .context("TLS handshake timed out")?
                .context("TLS handshake failed")?;
            Connection::over(tls).await
        } else {
            Connection::over(stream).await
        }
    }
}

type Request = http::Request<Full<Bytes>>;

/// A connection to one server, one request at a time.
struct Connection {
    sender: SendRequest<Full<Bytes>>,
    task: ConnTask,
}

impl Connection {
    async fn over<S>(io: S) -> anyhow::Result<Self>
    where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
    {
        let (sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(io)).await?;
        let task = ConnTask(tokio::spawn(async move {
            let _ = conn.await;
        }));
        Ok(Self { sender, task })
    }

    async fn ask(&mut self, request: Request) -> anyhow::Result<http::Response<Incoming>> {
        let answer = async {
            // It has to see that the last answer is over.
            self.sender.ready().await?;
            self.sender.send_request(request).await
        };
        Ok(timeout(REQUEST_TIMEOUT, answer).await.context("tracker request timed out")??)
    }
}

/// Connections to trackers that had an answer and may be asked again, for a while.
#[derive(Default)]
struct Kept(Mutex<KeptNow>);

#[derive(Default)]
struct KeptNow {
    /// The oldest first.
    all: Vec<Idle>,
    is_watched: bool,
}

struct Idle {
    until: Instant,
    server: Box<str>,
    conn: Connection,
}

impl Kept {
    fn take(&self, server: &str) -> Option<Connection> {
        let all = &mut self.0.lock().all;
        let at = all.iter().rposition(|i| *i.server == *server && !i.conn.sender.is_closed())?;
        Some(all.remove(at).conn)
    }

    fn put(self: &Arc<Self>, server: &str, conn: Connection) {
        if conn.sender.is_closed() {
            return;
        }
        let mut now = self.0.lock();
        now.all.push(Idle { until: Instant::now() + KEEP, server: server.into(), conn });
        if !std::mem::replace(&mut now.is_watched, true) {
            tokio::spawn(Self::close_idle(Arc::downgrade(self)));
        }
    }

    /// Closes each when its time is up. There only while there are any.
    async fn close_idle(kept: Weak<Self>) {
        loop {
            let next = {
                let Some(kept) = kept.upgrade() else { return };
                let mut now = kept.0.lock();
                now.all.retain(|i| i.until > Instant::now() && !i.conn.sender.is_closed());
                match now.all.first() {
                    Some(oldest) => oldest.until,
                    None => {
                        *now = Default::default();
                        return;
                    }
                }
            };
            tokio::time::sleep_until(next).await;
        }
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} connections", self.0.lock().all.len())
    }
}

/// A whole answer.
struct Answer {
    status: u16,
    headers: http::HeaderMap,
    body: Vec<u8>,
}

impl Answer {
    async fn read(resp: http::Response<Incoming>, max_body: usize) -> anyhow::Result<Self> {
        let (head, body) = resp.into_parts();
        let body = timeout(REQUEST_TIMEOUT, Limited::new(body, max_body).collect())
            .await
            .context("tracker response timed out")?
            .map_err(|e| {
                if e.is::<LengthLimitError>() {
                    return BadAnswer(format!("the answer is longer than {max_body} bytes")).into();
                }
                anyhow::anyhow!("error reading tracker response: {e}")
            })?;
        let body = body.to_bytes().to_vec();
        Ok(Self { status: head.status.as_u16(), headers: head.headers, body })
    }

    fn leads_to(&self, url: &Url) -> anyhow::Result<Option<Url>> {
        redirect(url, self.status, &self.headers)
    }
}

/// Where an answer to a request for `url` sends us, if it does.
fn redirect(url: &Url, status: u16, headers: &http::HeaderMap) -> anyhow::Result<Option<Url>> {
    if !matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Ok(None);
    }
    let Some(to) = headers.get(http::header::LOCATION).and_then(|v| v.to_str().ok()) else {
        return Ok(None);
    };
    let next = url.join(to).map_err(|e| BadAnswer(format!("bad redirect location: {e}")))?;
    // Nothing to ask there: whoever wants the link finds it in the answer (`HttpAnswer::magnet`).
    if next.scheme() == "magnet" {
        return Ok(None);
    }
    Ok(Some(next))
}

fn too_many_redirects() -> anyhow::Error {
    BadAnswer("too many redirects".to_owned()).into()
}

/// The task that carries one connection; it ends with its answer.
struct ConnTask(tokio::task::JoinHandle<()>);

impl Drop for ConnTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The body of an answer that came through the adapter.
pub(crate) struct BoundBody {
    body: hyper::body::Incoming,
    _conn: ConnTask,
}

impl BoundBody {
    pub(crate) async fn chunk(&mut self) -> anyhow::Result<Option<Bytes>> {
        while let Some(frame) = self.body.frame().await {
            // Trailers say nothing about the file.
            if let Ok(data) = frame?.into_data() {
                return Ok(Some(data));
            }
        }
        Ok(None)
    }
}

impl librqbit_upnp::UpnpHttp for BoundTrackerNet {
    fn request(
        &self,
        request: reqwest::Request,
    ) -> BoxFuture<'static, anyhow::Result<(u16, String)>> {
        let net = self.clone();
        Box::pin(async move {
            let body = request
                .body()
                .and_then(reqwest::Body::as_bytes)
                .unwrap_or_default();
            let answer = net
                .request_once(
                    request.url(),
                    request.method().clone(),
                    request.headers().clone(),
                    Bytes::copy_from_slice(body),
                    MAX_BODY,
                )
                .await?;
            Ok((answer.status, String::from_utf8_lossy(&answer.body).into_owned()))
        })
    }
}

impl TrackerNet for BoundTrackerNet {
    fn http_get(&self, mut url: Url) -> BoxFuture<'static, anyhow::Result<HttpResponse>> {
        let net = self.clone();
        Box::pin(async move {
            for _ in 0..=MAX_REDIRECTS {
                let answer = net.ask_tracker(&url).await?;
                match answer.leads_to(&url)? {
                    Some(next) => url = next,
                    None => return Ok(HttpResponse { status: answer.status, body: answer.body }),
                }
            }
            Err(too_many_redirects())
        })
    }

    fn resolve(&self, host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>> {
        let device = self.device.clone();
        let names = self.names.clone();
        Box::pin(async move { resolve_host(&device, &names, &host).await })
    }
}

/// DHT bootstrap names are resolved the same way as tracker names.
impl dht::BootstrapResolver for BoundTrackerNet {
    fn resolve(&self, host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>> {
        TrackerNet::resolve(self, host)
    }
}

/// Connects to the first reachable address, bound to the adapter.
async fn connect_any(
    device: &BindDevice,
    ips: &[IpAddr],
    port: u16,
) -> anyhow::Result<TcpStream> {
    let mut last_err = None;
    for ip in ips {
        let addr = SocketAddr::new(*ip, port);
        match timeout(
            CONNECT_TIMEOUT,
            tcp_connect(
                addr,
                ConnectOpts {
                    bind_device: Some(device),
                    ..Default::default()
                },
            ),
        )
        .await
        {
            Ok(Ok(s)) => return Ok(s),
            Ok(Err(e)) => last_err = Some(anyhow::Error::new(e)),
            Err(_) => last_err = Some(anyhow::anyhow!("connect to {addr} timed out")),
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no addresses to connect to")))
}

// ---- DNS over the adapter -------------------------------------------------------------

const QTYPE_A: u16 = 1;
const QTYPE_AAAA: u16 = 28;

async fn resolve_host(
    device: &BindDevice,
    names: &Names,
    host: &str,
) -> anyhow::Result<Vec<IpAddr>> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(vec![ip]);
    }
    let host = host.trim_end_matches('.');
    let dns = match names {
        Names::Servers(servers) => servers,
        Names::System => {
            return ask_system(device, host)
                .await
                .with_context(|| format!("could not resolve {host} with the system's DNS"));
        }
    };
    let mut ips = Vec::new();
    let mut last_err = None;
    let mut qtypes = Vec::new();
    if device.ipv4().is_some() {
        qtypes.push(QTYPE_A);
    }
    if device.ipv6().is_some() {
        qtypes.push(QTYPE_AAAA);
    }
    for server in dns {
        for qtype in &qtypes {
            match query(device, *server, host, *qtype).await {
                Ok(mut found) => ips.append(&mut found),
                Err(e) => last_err = Some(e),
            }
        }
        if !ips.is_empty() {
            return Ok(ips);
        }
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("no DNS server configured")))
        .with_context(|| format!("could not resolve {host} through the adapter"))
}

async fn ask_system(device: &BindDevice, host: &str) -> anyhow::Result<Vec<IpAddr>> {
    let found = timeout(SYSTEM_DNS_TIMEOUT, tokio::net::lookup_host((host, 0)))
        .await
        .context("the system did not answer in time")??;
    reachable(
        found.map(|a| a.ip()).collect(),
        device.ipv4().is_some(),
        device.ipv6().is_some(),
    )
}

/// The addresses the adapter can connect to, IPv4 first as `resolve_host` gives them.
fn reachable(mut found: Vec<IpAddr>, ipv4: bool, ipv6: bool) -> anyhow::Result<Vec<IpAddr>> {
    found.retain(|ip| if ip.is_ipv4() { ipv4 } else { ipv6 });
    let any = !found.is_empty();
    // Proxies in "fake-ip" mode answer with an address of their own, which leads somewhere only
    // through their tunnel: from the adapter it would be a connection that times out.
    found.retain(|ip| !matches!(ip, IpAddr::V4(v4) if made_up(*v4)));
    if found.is_empty() {
        if any {
            bail!("the system gave a made-up address of a proxy (fake-ip mode), not the real one");
        }
        bail!("no address the adapter can connect to");
    }
    found.sort_by_key(IpAddr::is_ipv6);
    Ok(found)
}

/// 198.18.0.0/15: set aside for measuring networks, nobody on the Internet has one.
fn made_up(ip: Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 198 && b & 0xFE == 18
}

fn build_query(id: u16, host: &str, qtype: u16) -> anyhow::Result<Vec<u8>> {
    let mut q = Vec::with_capacity(32 + host.len());
    q.extend_from_slice(&id.to_be_bytes());
    q.extend_from_slice(&0x0100u16.to_be_bytes()); // recursion desired
    q.extend_from_slice(&1u16.to_be_bytes()); // one question
    q.extend_from_slice(&[0; 6]); // no answer, authority or additional records
    for label in host.split('.') {
        if label.is_empty() || label.len() > 63 {
            bail!("invalid hostname {host:?}");
        }
        q.push(u8::try_from(label.len()).context("DNS label too large")?);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&qtype.to_be_bytes());
    q.extend_from_slice(&1u16.to_be_bytes()); // class IN
    Ok(q)
}

/// Returns the offset just after a (possibly compressed) name.
fn skip_name(msg: &[u8], mut pos: usize) -> anyhow::Result<usize> {
    loop {
        let len = *msg.get(pos).context("truncated DNS name")?;
        if len & 0xC0 == 0xC0 {
            return Ok(pos + 2);
        }
        if len == 0 {
            return Ok(pos + 1);
        }
        pos += 1 + len as usize;
    }
}

fn parse_response(msg: &[u8], id: u16) -> anyhow::Result<(bool, Vec<IpAddr>)> {
    if msg.len() < 12 {
        bail!("short DNS response");
    }
    if u16::from_be_bytes([msg[0], msg[1]]) != id {
        bail!("DNS response id mismatch");
    }
    let flags = u16::from_be_bytes([msg[2], msg[3]]);
    let truncated = flags & 0x0200 != 0;
    let rcode = flags & 0x000F;
    if rcode != 0 {
        bail!("DNS server answered with error code {rcode}");
    }
    let qd = u16::from_be_bytes([msg[4], msg[5]]) as usize;
    let an = u16::from_be_bytes([msg[6], msg[7]]) as usize;
    let mut pos = 12;
    for _ in 0..qd {
        pos = skip_name(msg, pos)? + 4;
    }
    let mut out = Vec::new();
    for _ in 0..an {
        pos = skip_name(msg, pos)?;
        let hdr = msg.get(pos..pos + 10).context("truncated DNS record")?;
        let rtype = u16::from_be_bytes([hdr[0], hdr[1]]);
        let rdlen = u16::from_be_bytes([hdr[8], hdr[9]]) as usize;
        pos += 10;
        let rdata = msg.get(pos..pos + rdlen).context("truncated DNS rdata")?;
        match (rtype, rdlen) {
            (QTYPE_A, 4) => out.push(IpAddr::V4(Ipv4Addr::new(
                rdata[0], rdata[1], rdata[2], rdata[3],
            ))),
            (QTYPE_AAAA, 16) => {
                let mut b = [0u8; 16];
                b.copy_from_slice(rdata);
                out.push(IpAddr::V6(Ipv6Addr::from(b)));
            }
            _ => {}
        }
        pos += rdlen;
    }
    Ok((truncated, out))
}

async fn query(
    device: &BindDevice,
    target: SocketAddr,
    host: &str,
    qtype: u16,
) -> anyhow::Result<Vec<IpAddr>> {
    let id: u16 = rand::random();
    let q = build_query(id, host, qtype)?;
    let server = target.ip();
    // A proxy for connections only: names are asked over one of those.
    if device.virtual_net().is_some_and(|net| !net.state().udp) {
        return query_tcp(device, target, &q, id).await;
    }

    let local: SocketAddr = if target.is_ipv4() {
        (Ipv4Addr::UNSPECIFIED, 0).into()
    } else {
        (Ipv6Addr::UNSPECIFIED, 0).into()
    };
    let sock = UdpSocket::bind_udp(
        local,
        BindOpts {
            request_dualstack: false,
            device: Some(device),
            ..Default::default()
        },
    )?;
    let mut last_err = anyhow::anyhow!("no DNS reply");
    let mut buf = vec![0u8; 1500];
    for _ in 0..3 {
        sock.send_to(&q, target).await?;
        match timeout(DNS_TIMEOUT, async {
            loop {
                let (n, from) = sock.recv_from(&mut buf).await?;
                if from.ip() == server {
                    return Ok::<_, std::io::Error>(n);
                }
            }
        })
        .await
        {
            Ok(Ok(n)) => {
                let (truncated, ips) = parse_response(&buf[..n], id)?;
                if truncated {
                    return query_tcp(device, target, &q, id).await;
                }
                return Ok(ips);
            }
            Ok(Err(e)) => last_err = e.into(),
            Err(_) => last_err = anyhow::anyhow!("DNS query to {server} timed out"),
        }
    }
    Err(last_err)
}

async fn query_tcp(
    device: &BindDevice,
    target: SocketAddr,
    q: &[u8],
    id: u16,
) -> anyhow::Result<Vec<IpAddr>> {
    let mut s = timeout(
        CONNECT_TIMEOUT,
        tcp_connect(
            target,
            ConnectOpts {
                bind_device: Some(device),
                ..Default::default()
            },
        ),
    )
    .await
    .context("DNS TCP connect timed out")??;
    let mut framed = u16::try_from(q.len())
        .context("DNS query too large")?
        .to_be_bytes()
        .to_vec();
    framed.extend_from_slice(q);
    s.write_all(&framed).await?;
    let mut len = [0u8; 2];
    timeout(DNS_TIMEOUT, s.read_exact(&mut len)).await??;
    let mut msg = vec![0u8; u16::from_be_bytes(len) as usize];
    timeout(DNS_TIMEOUT, s.read_exact(&mut msg)).await??;
    Ok(parse_response(&msg, id)?.1)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::net::TcpListener;

    pub(crate) fn loopback() -> BindDevice {
        let device = librqbit_dualstack_sockets::list_adapters()
            .unwrap()
            .into_iter()
            .find(|a| a.ipv4.iter().any(|ip| ip.is_loopback()))
            .unwrap();
        BindDevice::new_from_name(&device.name).unwrap()
    }

    /// The announces of a long list go over the connections the first of them made. One the tracker
    /// closed meanwhile costs no announce, and none is left open.
    #[tokio::test]
    async fn a_connection_to_a_tracker_is_used_again_for_a_while() {
        let tracker = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/announce?key=1", tracker.local_addr().unwrap());
        let url = Url::parse(&url).unwrap();
        let counts: Arc<[AtomicUsize; 2]> = Default::default();
        let (opened, closed) = (counts.clone(), counts.clone());
        let (opened, closed) = (
            move || opened[0].load(Ordering::SeqCst),
            move || closed[1].load(Ordering::SeqCst),
        );
        tokio::spawn(async move {
            // How many answers each connection gives before the tracker closes it.
            for gives in [3, 1, usize::MAX] {
                let (mut s, _) = tracker.accept().await.unwrap();
                counts[0].fetch_add(1, Ordering::SeqCst);
                let counts = counts.clone();
                tokio::spawn(async move {
                    for _ in 0..gives {
                        if s.read(&mut [0u8; 2048]).await.unwrap_or(0) == 0 {
                            counts[1].fetch_add(1, Ordering::SeqCst);
                            return;
                        }
                        let answer = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nde";
                        s.write_all(answer).await.unwrap();
                    }
                });
            }
        });
        let net = BoundTrackerNet::new(loopback(), Names::Servers(vec![]), "test".to_owned(), None);
        let ask = async || TrackerNet::http_get(&*net, url.clone()).await.unwrap().body;
        for connections in [1, 1, 1, 2, 3, 3, 3] {
            assert_eq!(ask().await, b"de");
            assert_eq!(opened(), connections);
        }
        let all_closed = async {
            while closed() == 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        timeout(KEEP * 5, all_closed).await.expect("a connection was left open");
        assert!(net.kept.0.lock().all.is_empty());
    }

    /// Issue #131: trackers can be told another name than everybody else, who can be told none.
    #[tokio::test]
    async fn trackers_have_a_user_agent_of_their_own() {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url: Url = format!("http://{}/a", server.local_addr().unwrap()).parse().unwrap();
        let heads = tokio::spawn(async move {
            let mut heads = Vec::new();
            for _ in 0..2 {
                let (mut s, _) = server.accept().await.unwrap();
                let mut head = [0u8; 2048];
                let n = s.read(&mut head).await.unwrap();
                heads.push(String::from_utf8_lossy(&head[..n]).to_ascii_lowercase());
                let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nde";
                s.write_all(ok).await.unwrap();
            }
            heads
        });
        let (none, name) = (String::new(), "Somebody/1".to_owned());
        let net = BoundTrackerNet::new_with_tracker_tls(loopback(), Names::Servers(vec![]), none, name, None, false);
        TrackerNet::http_get(&*net, url.clone()).await.unwrap();
        net.get_limited(url, 1024, 0).await.unwrap();
        let heads = heads.await.unwrap();
        assert!(heads[0].contains("user-agent: somebody/1\r\n"), "{heads:?}");
        assert!(!heads[1].contains("user-agent"), "{heads:?}");
    }

    /// A certificate names addresses where more about it can be had: its issuer's certificate,
    /// its revocation. Windows fetched the first by itself over the regular network, so a tracker
    /// could see the address Air hides. macOS does the same. Nobody may be asked.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn checking_a_certificate_asks_nobody_outside_the_adapter() {
        use tokio_rustls::rustls::{self, pki_types::PrivateKeyDer};

        fn der(tag: u8, content: &[u8]) -> Vec<u8> {
            let mut out = vec![tag, u8::try_from(content.len()).unwrap()];
            out.extend_from_slice(content);
            out
        }
        let outside = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/ca.crt", outside.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = outside.accept().await {
                count.fetch_add(1, Ordering::SeqCst);
                let no = b"HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = s.read(&mut [0u8; 2048]).await;
                let _ = s.write_all(no).await;
            }
        });

        // A server that does not send its issuer's certificate.
        let ca_key = rcgen::KeyPair::generate().unwrap();
        let mut ca = rcgen::CertificateParams::new(vec![]).unwrap();
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        ca.distinguished_name
            .push(rcgen::DnType::CommonName, format!("Test issuer of {url}"));
        let ca = ca.self_signed(&ca_key).unwrap();
        let key = rcgen::KeyPair::generate().unwrap();
        let mut leaf = rcgen::CertificateParams::new(vec!["127.0.0.1".to_owned()]).unwrap();
        let access: Vec<u8> = [1u8, 2]
            .into_iter()
            .flat_map(|method| {
                let oid = [0x2b, 6, 1, 5, 5, 7, 0x30, method];
                der(0x30, &[der(6, &oid), der(0x86, url.as_bytes())].concat())
            })
            .collect();
        leaf.custom_extensions
            .push(rcgen::CustomExtension::from_oid_content(
                &[1, 3, 6, 1, 5, 5, 7, 1, 1],
                der(0x30, &access),
            ));
        leaf.crl_distribution_points
            .push(rcgen::CrlDistributionPoint {
                uris: vec![url.clone()],
            });
        let leaf = leaf.signed_by(&key, &ca, &ca_key).unwrap();
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::aws_lc_rs::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![leaf.der().clone()],
            PrivateKeyDer::Pkcs8(key.serialize_der().into()),
        )
        .unwrap();
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
        let tracker = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let tracker_url = format!("https://{}/announce", tracker.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((s, _)) = tracker.accept().await {
                let Ok(mut s) = acceptor.accept(s).await else {
                    continue;
                };
                let _ = s.read(&mut [0u8; 2048]).await;
                let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nde";
                let _ = s.write_all(ok).await;
                let _ = s.shutdown().await;
            }
        });

        let device = loopback();
        for insecure in [false, true] {
            let net = BoundTrackerNet::new_with_tracker_tls(
                device.clone(),
                Names::Servers(vec![]),
                "test".to_owned(),
                "test".to_owned(),
                None,
                insecure,
            );
            let url = Url::parse(&tracker_url).unwrap();
            let answer = TrackerNet::http_get(&*net, url).await;
            assert_eq!(answer.is_ok(), insecure, "{:?}", answer.err());

            // The session's other client: Intake's trackers behind a proxy, web seeds.
            let client = crate::session::http_client_builder()
                .no_proxy()
                .danger_accept_invalid_certs(insecure)
                .build()
                .unwrap();
            let answer = client.get(&tracker_url).send().await;
            assert_eq!(answer.is_ok(), insecure, "{:?}", answer.err());
        }
        assert_eq!(asked.load(Ordering::SeqCst), 0, "asked outside the adapter");
    }

    /// Issue #83: the name is asked of the system, the connection stays on the adapter.
    #[tokio::test]
    async fn the_system_can_be_asked_for_names() {
        let tracker = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://localhost:{}/announce", tracker.local_addr().unwrap().port());
        let url = Url::parse(&url).unwrap();
        let from = tokio::spawn(async move {
            let (mut s, from) = tracker.accept().await.unwrap();
            let _ = s.read(&mut [0u8; 2048]).await;
            let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nde";
            s.write_all(ok).await.unwrap();
            from.ip()
        });
        let net = |names| BoundTrackerNet::new(loopback(), names, "test".to_owned(), None);

        // Nobody to ask through the adapter: the system is not asked instead.
        let refused = TrackerNet::http_get(&*net(Names::Servers(vec![])), url.clone()).await;
        assert!(refused.is_err());

        let answer = TrackerNet::http_get(&*net(Names::System), url).await.unwrap();
        assert_eq!((answer.status, answer.body.as_slice()), (200, &b"de"[..]));
        assert!(from.await.unwrap().is_loopback());
    }

    #[test]
    fn an_address_of_the_systems_has_to_lead_somewhere_from_the_adapter() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let both = vec![ip("2001:db8::1"), ip("203.0.113.5")];
        assert_eq!(reachable(both.clone(), true, true).unwrap(), [both[1], both[0]]);
        assert_eq!(reachable(both.clone(), true, false).unwrap(), [both[1]]);
        assert!(reachable(vec![both[0]], true, false).is_err());
        let e = reachable(vec![ip("198.18.0.7"), ip("198.19.255.1")], true, true).unwrap_err();
        assert!(e.to_string().contains("fake-ip"), "{e}");
        assert!(reachable(vec![ip("198.20.0.1"), ip("198.17.0.1")], true, true).is_ok());
    }

    #[test]
    fn query_roundtrip_parses_a_records_with_compression() {
        let q = build_query(0x1234, "bt.example.org", QTYPE_A).unwrap();
        // Build a reply: header + the question + one A answer using a name pointer.
        let mut r = q.clone();
        r[2] = 0x81;
        r[3] = 0x80;
        r[6] = 0;
        r[7] = 1;
        r.extend_from_slice(&[0xC0, 0x0C, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 10, 1, 2, 3]);
        let (trunc, ips) = parse_response(&r, 0x1234).unwrap();
        assert!(!trunc);
        assert_eq!(ips, vec![IpAddr::V4(Ipv4Addr::new(10, 1, 2, 3))]);
        assert!(parse_response(&r, 0x9999).is_err());
    }
}
