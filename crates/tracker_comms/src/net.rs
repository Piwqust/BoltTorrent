//! The network access trackers need: HTTP GET and hostname lookup.
//!
//! Everything the tracker code sends goes through this trait, so a client can route
//! tracker traffic (including DNS) through one network adapter, which the default
//! implementation cannot do.

use std::net::IpAddr;

use futures::future::BoxFuture;
use url::Url;

pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait TrackerNet: Send + Sync + 'static {
    /// GET the URL (following a few redirects) and return status and body.
    fn http_get(&self, url: Url) -> BoxFuture<'static, anyhow::Result<HttpResponse>>;
    /// Resolve a hostname to IP addresses.
    fn resolve(&self, host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>>;
}

/// Lets at most `limit` HTTP announces of a session run at once (libtorrent's
/// `max_concurrent_http_announces`); the others wait their turn. Lookups are not limited.
pub struct LimitedTrackerNet {
    inner: std::sync::Arc<dyn TrackerNet>,
    permits: std::sync::Arc<tokio::sync::Semaphore>,
}

impl LimitedTrackerNet {
    pub fn new(inner: std::sync::Arc<dyn TrackerNet>, limit: usize) -> Self {
        Self {
            inner,
            permits: std::sync::Arc::new(tokio::sync::Semaphore::new(limit.max(1))),
        }
    }
}

impl TrackerNet for LimitedTrackerNet {
    fn http_get(&self, url: Url) -> BoxFuture<'static, anyhow::Result<HttpResponse>> {
        let inner = self.inner.clone();
        let permits = self.permits.clone();
        Box::pin(async move {
            let _permit = permits.acquire_owned().await?;
            inner.http_get(url).await
        })
    }

    fn resolve(&self, host: String) -> BoxFuture<'static, anyhow::Result<Vec<IpAddr>>> {
        self.inner.resolve(host)
    }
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
            let response = client.get(url).send().await?;
            let status = response.status().as_u16();
            let body = response.bytes().await?.to_vec();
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
