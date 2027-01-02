//! BoltTorrent (issue #46): one HTTP(S) GET whose body is read as it comes, for files that are
//! not torrents. It goes the session's way like a .torrent link does: through its proxy, and in a
//! session bound to a network adapter through that adapter only, names included.

use std::time::Duration;

use anyhow::{Context, bail};
use bytes::Bytes;
use http::HeaderMap;

use crate::session::Session;

/// An answer: what the server said, and its body a piece at a time.
pub struct HttpAnswer {
    pub status: u16,
    /// Where the redirects led.
    pub url: url::Url,
    pub headers: HeaderMap,
    body: Body,
}

enum Body {
    Client(reqwest::Response),
    Bound(crate::bound_net::BoundBody),
}

impl HttpAnswer {
    fn of(response: reqwest::Response) -> Self {
        Self {
            status: response.status().as_u16(),
            url: response.url().clone(),
            headers: response.headers().clone(),
            body: Body::Client(response),
        }
    }

    /// Issue #127: the magnet link it redirects to, as some indexers do. Nobody followed it there.
    pub fn magnet(&self) -> Option<String> {
        if !(300..400).contains(&self.status) {
            return None;
        }
        // Not `to_str`: a name in it may be written in plain UTF-8.
        let to = String::from_utf8_lossy(self.headers.get(http::header::LOCATION)?.as_bytes());
        let to = to.trim();
        is_magnet(to).then(|| to.to_owned())
    }

    /// Where it sends whoever asked on to, of an answer nobody followed (`Session::http_get_once`). None: it
    /// is the last one, or leads to a magnet link.
    pub fn leads_to(&self) -> anyhow::Result<Option<url::Url>> {
        if !matches!(self.status, 301 | 302 | 303 | 307 | 308) {
            return Ok(None);
        }
        let Some(to) = self.headers.get(http::header::LOCATION) else { return Ok(None) };
        let to = String::from_utf8_lossy(to.as_bytes());
        // The address stays out of the message: it can hold a key.
        let mut next = self.url.join(to.trim()).ok().context("the server redirected to a bad address")?;
        next.set_fragment(None);
        Ok((next.scheme() != "magnet").then_some(next))
    }

    /// The next bytes; None at the end. A body that ends before the length the server gave is an
    /// error.
    pub async fn chunk(&mut self) -> anyhow::Result<Option<Bytes>> {
        match &mut self.body {
            // The address stays out of the message: it can hold a personal key.
            Body::Client(r) => Ok(r.chunk().await.map_err(|e| e.without_url())?),
            Body::Bound(b) => b.chunk().await,
        }
    }
}

fn is_magnet(link: &str) -> bool {
    link.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("magnet:"))
}

/// Asks a program of this computer directly: no proxy stands between two of them. Redirects are
/// followed only while they stay on this computer (`stays`).
pub async fn get_local(
    url: url::Url,
    headers: HeaderMap,
    stays: fn(&url::Url) -> bool,
) -> anyhow::Result<HttpAnswer> {
    let policy = reqwest::redirect::Policy::custom(move |attempt| {
        if attempt.previous().len() > 5 {
            attempt.error("too many redirects")
        } else if stays(attempt.url()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(policy)
        .connect_timeout(Duration::from_secs(10))
        .build()
        .context("Could not set up the HTTP client")?;
    let response = client.get(url).headers(headers).send().await;
    Ok(HttpAnswer::of(response.map_err(|e| e.without_url())?))
}

impl Session {
    /// GET with these headers, following up to `max_redirects` redirects. Whatever the server
    /// answers is an answer, a 404 too; an error is that it could not be asked.
    pub async fn http_get(
        &self,
        url: url::Url,
        headers: HeaderMap,
        max_redirects: usize,
    ) -> anyhow::Result<HttpAnswer> {
        if !matches!(url.scheme(), "http" | "https") {
            bail!("unsupported URL scheme {:?}", url.scheme());
        }
        if let Some(net) = self.bound_net() {
            let (status, url, headers, body) = net.get_streamed(url, headers, max_redirects).await?;
            return Ok(HttpAnswer { status, url, headers, body: Body::Bound(body) });
        }
        // The session's client follows ten at most, which is its own limit.
        let _ = max_redirects;
        let response = self.http_client().get(url).headers(headers).send().await;
        Ok(HttpAnswer::of(response.map_err(|e| e.without_url())?))
    }

    /// `http_get` that follows nothing: what is asked of the next address, and with which headers, is the
    /// caller's to say (`HttpAnswer::leads_to`).
    pub async fn http_get_once(&self, url: url::Url, headers: HeaderMap) -> anyhow::Result<HttpAnswer> {
        if !matches!(url.scheme(), "http" | "https") {
            bail!("unsupported URL scheme {:?}", url.scheme());
        }
        if let Some(net) = self.bound_net() {
            let (status, headers, body) = net.get_once(&url, headers).await?;
            return Ok(HttpAnswer { status, url, headers, body: Body::Bound(body) });
        }
        let response = self.http_client_once()?.get(url).headers(headers).send().await;
        Ok(HttpAnswer::of(response.map_err(|e| e.without_url())?))
    }
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use crate::{Session, SessionOptions, TorrentLink};

    /// Issue #127: also after another redirect, and with a name that is not written as a link asks.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_redirect_to_a_magnet_link_gives_the_link() {
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let magnet = "magnet:?xt=urn:btih:a621779b5e3d486e127c3efbca9b6f8d135f52e5&dn=Фильм";
        tokio::spawn(async move {
            while let Ok((mut conn, _)) = server.accept().await {
                let mut head = [0; 2048];
                let n = conn.read(&mut head).await.unwrap();
                let to = match head[..n].starts_with(b"GET /first ") {
                    true => "/then",
                    false => magnet,
                };
                let answer = format!("HTTP/1.1 302 X\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                conn.write_all(answer.as_bytes()).await.unwrap();
            }
        });
        let tmp = tempfile::tempdir().unwrap();
        let options = SessionOptions { dht: None, disable_local_service_discovery: true, ..Default::default() };
        let session = Session::new_with_opts(tmp.path().to_owned(), options).await.unwrap();
        let TorrentLink::Magnet(link) = session.fetch_torrent_link(&format!("{base}/first"), 1000, 5).await.unwrap()
        else {
            panic!("no file is there");
        };
        assert_eq!(link, magnet);
        assert!(session.fetch_torrent_url(&format!("{base}/first"), 1000, 5).await.is_err());

        // Asked once, a redirect is the answer, and where it leads is for the caller to say.
        let first = session.http_get_once(format!("{base}/first").parse().unwrap(), Default::default()).await.unwrap();
        assert_eq!((first.status, first.leads_to().unwrap().unwrap().path()), (302, "/then"));
        let then = session.http_get_once(format!("{base}/then").parse().unwrap(), Default::default()).await.unwrap();
        assert!(then.leads_to().unwrap().is_none() && then.magnet().is_some());
        session.stop().await;
    }
}
