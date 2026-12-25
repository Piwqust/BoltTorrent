//! The network access trackers need: HTTP GET and hostname lookup.
//!
//! Everything the tracker code sends goes through this trait, so a client can route
//! tracker traffic (including DNS) through one network adapter, which the default
//! implementation cannot do.

use std::{net::IpAddr, time::Duration};

use futures::future::BoxFuture;
use url::Url;

/// The longest an HTTP announce may take in all, and the longest answer (the same as of the
/// client bound to an adapter).
const HTTP_TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 60 });
const MAX_BODY: usize = 4 * 1024 * 1024;

pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Somebody answered, and the answer is of no use: the tracker is there, and has something against
/// this request. Every other error of an announce means that nobody answered at its host, which
/// goes for all the torrents that have a tracker there.
#[derive(Debug)]
pub struct BadAnswer(pub String);

impl std::fmt::Display for BadAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BadAnswer {}

pub trait TrackerNet: Send + Sync + 'static {
    /// GET the URL (following a few redirects) and return status and body. The error is a
    /// [`BadAnswer`] when there was an answer.
    fn http_get(&self, url: Url) -> BoxFuture<'static, anyhow::Result<HttpResponse>>;
    /// Resolve a hostname to IP addresses.
    fn resolve(&self, host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>>;
}

/// Default: reqwest plus the system resolver.
pub struct SystemTrackerNet {
    client: reqwest::Client,
}

impl SystemTrackerNet {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }
}

impl TrackerNet for SystemTrackerNet {
    fn http_get(&self, url: Url) -> BoxFuture<'static, anyhow::Result<HttpResponse>> {
        let client = self.client.clone();
        Box::pin(async move {
            // BoltTorrent: reqwest has no limits of its own. A tracker that took the connection and
            // never answered held this announce, and its place among the session's, for ever.
            // The address stays out of its errors: it can hold a key, and the error of one torrent
            // is told to all that have a tracker there.
            let response = client.get(url).timeout(HTTP_TIMEOUT).send().await;
            let mut response = response.map_err(|e| {
                let useless = e.is_redirect() || e.is_builder();
                let e = anyhow::Error::new(e.without_url());
                if useless { BadAnswer(format!("{e:#}")).into() } else { e }
            })?;
            let status = response.status().as_u16();
            let mut body = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|e| e.without_url())? {
                if body.len() + chunk.len() > MAX_BODY {
                    return Err(BadAnswer(format!("the answer is longer than {MAX_BODY} bytes")).into());
                }
                body.extend_from_slice(&chunk);
            }
            Ok(HttpResponse { status, body })
        })
    }

    fn resolve(&self, host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>> {
        Box::pin(async move {
            Ok(tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .map(|a| a.ip())
                .collect())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Serves `head` and then zeros without an end, or nothing more.
    async fn server(head: &'static [u8], endless: bool) -> Url {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/announce", l.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut s, _) = l.accept().await.unwrap();
            let _ = s.read(&mut [0u8; 4096]).await;
            let _ = s.write_all(head).await;
            while endless && s.write_all(&[b'0'; 65536]).await.is_ok() {}
            std::future::pending::<()>().await;
        });
        Url::parse(&url).unwrap()
    }

    #[tokio::test]
    async fn a_tracker_that_never_ends_its_answer_is_given_up() {
        // Straight to the local server, not through a proxy of the environment.
        let net = SystemTrackerNet::new(reqwest::Client::builder().no_proxy().build().unwrap());
        let wait = Duration::from_secs(20);
        let silent = server(b"", false).await;
        let r = tokio::time::timeout(wait, net.http_get(silent)).await;
        assert!(r.expect("no time limit").is_err());
        let endless = server(b"HTTP/1.1 200 OK\r\n\r\n", true).await;
        let r = tokio::time::timeout(wait, net.http_get(endless)).await;
        let e = r.expect("no limit of size").err().unwrap();
        assert!(e.is::<BadAnswer>() || format!("{e:#}").contains("timed out"), "{e:#}");
        let good = server(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nde", false).await;
        let r = tokio::time::timeout(wait, net.http_get(good)).await;
        assert_eq!(r.unwrap().unwrap().body, b"de");
    }
}
