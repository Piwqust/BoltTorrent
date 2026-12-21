//! BoltTorrent: which way an HTTP client of the program goes.
//!
//! Left to itself, reqwest follows the proxies the environment gives every program (HTTP_PROXY,
//! HTTPS_PROXY, ALL_PROXY, NO_PROXY). BoltTorrent never lets it: a variable meant for other
//! programs, such as a developer's local proxy, would send the trackers and .torrent links of a
//! download one way and its peers another, which qBittorrent never does either. Each client is
//! given its way here instead: straight out, the proxy of the settings, or the environment's
//! proxies when the owner asked for them. Those never stand between two programs of this computer.

use anyhow::Context as _;
use reqwest::{ClientBuilder, NoProxy, Proxy};

/// This computer's own names and addresses, always reached straight.
const THIS_COMPUTER: &str = "localhost,127.0.0.0/8,::1";

/// The proxies the environment gives every program, read as curl reads them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EnvProxy {
    pub http: Option<String>,
    pub https: Option<String>,
    pub all: Option<String>,
    /// Names and networks reached without a proxy, separated by commas.
    pub no: Option<String>,
}

impl EnvProxy {
    /// The variables of this process.
    pub fn from_process() -> Self {
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// Any set of variables: `var` gives the value of one by its name.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Self {
        // A CGI program takes none: a request's "Proxy:" header would arrive as HTTP_PROXY.
        if var("REQUEST_METHOD").is_some() {
            return Self::default();
        }
        let first = |names: [&str; 2]| {
            names
                .into_iter()
                .find_map(&var)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        Self {
            http: first(["HTTP_PROXY", "http_proxy"]),
            https: first(["HTTPS_PROXY", "https_proxy"]),
            all: first(["ALL_PROXY", "all_proxy"]),
            no: first(["NO_PROXY", "no_proxy"]),
        }
    }

    /// No proxy in it at all.
    pub fn is_empty(&self) -> bool {
        self.http.is_none() && self.https.is_none() && self.all.is_none()
    }

    fn apply(&self, mut builder: ClientBuilder) -> ClientBuilder {
        let no = match self.no.as_deref() {
            Some(no) => format!("{no},{THIS_COMPUTER}"),
            None => THIS_COMPUTER.to_owned(),
        };
        // The first one that takes an address wins: an http:// address takes HTTP_PROXY before
        // ALL_PROXY, an https:// one HTTPS_PROXY, as with curl.
        type Make = fn(&str) -> reqwest::Result<Proxy>;
        let each: [(&Option<String>, Make); 3] = [
            (&self.http, |u| Proxy::http(u)),
            (&self.https, |u| Proxy::https(u)),
            (&self.all, |u| Proxy::all(u)),
        ];
        for (url, make) in each {
            let Some(url) = url else { continue };
            match make(url) {
                Ok(proxy) => builder = builder.proxy(proxy.no_proxy(NoProxy::from_string(&no))),
                // Left out, as reqwest left out one it could not read. Not named: it may hold a
                // password.
                Err(_) => tracing::debug!("a proxy of the environment that isn't an address was left out"),
            }
        }
        builder
    }
}

/// The way of one HTTP client.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum HttpRoute {
    /// Straight out, never through a proxy.
    #[default]
    Direct,
    /// Through this proxy (the settings' socks5:// or socks5h://), for every address.
    Own(String),
    /// Through the environment's proxies, as curl goes; this computer's own addresses straight.
    Env(EnvProxy),
}

impl HttpRoute {
    /// Gives `builder` this way. reqwest's own look at the environment is always switched off.
    pub fn apply(&self, builder: ClientBuilder) -> anyhow::Result<ClientBuilder> {
        let builder = builder.no_proxy();
        Ok(match self {
            HttpRoute::Direct => builder,
            HttpRoute::Own(url) => builder.proxy(
                Proxy::all(url.as_str()).context("error creating socks5 proxy for HTTP")?,
            ),
            HttpRoute::Env(env) => env.apply(builder),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use tokio::{
        io::{AsyncReadExt as _, AsyncWriteExt as _},
        net::TcpListener,
    };

    use super::*;

    #[test]
    fn the_variables_are_read_as_curl_reads_them() {
        let vars = |list: &'static [(&'static str, &'static str)]| {
            EnvProxy::from_vars(move |name| {
                list.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned())
            })
        };
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(vars(&[]), EnvProxy::default());
        assert!(vars(&[]).is_empty());
        let got = vars(&[
            ("HTTP_PROXY", "http://127.0.0.1:10808"),
            ("https_proxy", " http://127.0.0.1:10809 "),
            ("all_proxy", "socks5h://127.0.0.1:1080"),
            ("NO_PROXY", "example.org"),
        ]);
        assert_eq!(
            got,
            EnvProxy {
                http: some("http://127.0.0.1:10808"),
                https: some("http://127.0.0.1:10809"),
                all: some("socks5h://127.0.0.1:1080"),
                no: some("example.org"),
            }
        );
        // The capital name first; an empty value is none.
        let got = vars(&[("HTTP_PROXY", "http://a:1"), ("http_proxy", "http://b:1")]);
        assert_eq!(got.http, some("http://a:1"));
        let got = vars(&[("HTTPS_PROXY", " "), ("NO_PROXY", "x")]);
        assert!(got.is_empty(), "{got:?}");
        // A CGI program takes none.
        let got = vars(&[("REQUEST_METHOD", "GET"), ("HTTP_PROXY", "http://a:1")]);
        assert_eq!(got, EnvProxy::default());
    }

    /// A server that counts its connections and answers every request with `body`.
    async fn counting(body: &'static str) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                seen.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    let mut buf = [0u8; 4096];
                    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                        match s.read(&mut buf).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => head.extend_from_slice(&buf[..n]),
                        }
                    }
                    let answer = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(answer.as_bytes()).await;
                });
            }
        });
        (format!("http://{addr}"), count)
    }

    async fn fetch(route: &HttpRoute, url: &str) -> Option<String> {
        let client = route
            .apply(reqwest::Client::builder())
            .unwrap()
            .connect_timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap();
        let resp = client.get(url).send().await.ok()?;
        resp.text().await.ok()
    }

    /// The proxy is a server of this computer that answers for any address; the address asked
    /// for is a name that never resolves (`.invalid`), so only a request through the proxy gets
    /// an answer, and the proxy's count says which way each request went.
    #[tokio::test]
    async fn each_way_goes_where_it_says() {
        let (proxy, through) = counting("proxy").await;
        let (target, _) = counting("target").await;
        let far = "http://far.invalid/x";
        let env = |e: EnvProxy| HttpRoute::Env(e);
        let http = EnvProxy {
            http: Some(proxy.clone()),
            ..Default::default()
        };

        // Straight: the proxy hears nothing.
        let _ = fetch(&HttpRoute::Direct, far).await;
        assert_eq!(through.load(Ordering::SeqCst), 0);
        assert_eq!(fetch(&HttpRoute::Direct, &target).await.as_deref(), Some("target"));

        // The environment's proxy, for the far address only.
        assert_eq!(fetch(&env(http.clone()), far).await.as_deref(), Some("proxy"));
        assert_eq!(through.load(Ordering::SeqCst), 1);
        assert_eq!(fetch(&env(http.clone()), &target).await.as_deref(), Some("target"));
        let localhost = target.replace("127.0.0.1", "localhost");
        let _ = fetch(&env(http.clone()), &localhost).await;
        assert_eq!(through.load(Ordering::SeqCst), 1, "this computer straight");

        // NO_PROXY, and a proxy for the other scheme only.
        let no = EnvProxy {
            no: Some("example.org, .invalid".into()),
            ..http.clone()
        };
        let _ = fetch(&env(no), far).await;
        let https_only = EnvProxy {
            https: Some(proxy.clone()),
            ..Default::default()
        };
        let _ = fetch(&env(https_only), far).await;
        assert_eq!(through.load(Ordering::SeqCst), 1);

        // ALL_PROXY, and one that isn't an address: left out, the client still builds.
        let all = EnvProxy {
            http: Some("http://[not an address".into()),
            all: Some(proxy.clone()),
            ..Default::default()
        };
        assert_eq!(fetch(&env(all), far).await.as_deref(), Some("proxy"));
        assert_eq!(through.load(Ordering::SeqCst), 2);

        // The settings' proxy takes every address, this computer's too.
        let own = HttpRoute::Own(proxy.clone());
        assert_eq!(fetch(&own, &target).await.as_deref(), Some("proxy"));
        assert_eq!(through.load(Ordering::SeqCst), 3);
    }
}
