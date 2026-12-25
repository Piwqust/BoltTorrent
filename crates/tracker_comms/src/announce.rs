//! One announce: the request a tracker gets, and what its answer says.

use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, bail};
use futures::future::{Either, select};
use tracing::{Instrument, debug, trace, trace_span};
use url::Url;

use crate::{
    address::TrackerUrl,
    net::{BadAnswer, TrackerNet},
    tracker_comms::{Shared, Torrent, TrackerCommsStats, UdpTrackerResolveResult},
    tracker_comms_http, tracker_comms_udp,
};

/// BoltTorrent: what an announce tells the tracker (BEP 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Started,
    Completed,
    Stopped,
}

/// BoltTorrent: a tracker's answer.
pub(crate) struct Announced {
    pub interval: Duration,
    /// How soon it allows the next announce at most.
    pub min_interval: Duration,
    pub seeders: Option<u32>,
    pub leechers: Option<u32>,
    pub peers: Vec<SocketAddr>,
    pub warning: Option<Arc<str>>,
}

/// A tracker on this very computer may ask for less.
const MIN_INTERVAL: Duration = Duration::from_secs(60);
const MAX_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
/// When the tracker names none (libtorrent's default).
const DEFAULT_INTERVAL: Duration = Duration::from_secs(30 * 60);
/// A UDP tracker has an address of each family and one has answered: how long the other one has
/// still. Every torrent of the tracker would wait the whole time out for an address that is dead.
const SECOND_FAMILY: Duration = Duration::from_secs(2);

/// The wait until the next announce for the interval a tracker named: within reason, so a tracker
/// that names none is not asked in a loop and a huge number is not an endless wait.
pub(crate) fn announce_interval(tracker: &Url, secs: u64) -> Duration {
    if secs == 0 {
        return DEFAULT_INTERVAL;
    }
    let local = match tracker.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };
    let least = if local { Duration::from_secs(1) } else { MIN_INTERVAL };
    Duration::from_secs(secs).clamp(least, MAX_INTERVAL)
}

/// What a server in front of a tracker says when the tracker behind it is away, or when it has had
/// enough of us: nothing about the torrent.
fn is_of_the_host(status: u16) -> bool {
    matches!(status, 429 | 502..=504 | 520..=527 | 530)
}

pub(crate) async fn udp_tracker_to_socket_addrs(
    host: url::Host<&str>,
    port: u16,
    net: &dyn TrackerNet,
) -> anyhow::Result<UdpTrackerResolveResult> {
    let name = match host {
        // An IPv4 address too: a URL knows them only under http and the like.
        url::Host::Domain(name) => match name.parse() {
            Ok(ip) => return Ok(UdpTrackerResolveResult::One(SocketAddr::new(ip, port))),
            Err(_) => name,
        },
        url::Host::Ipv4(addr) => return Ok(UdpTrackerResolveResult::One((addr, port).into())),
        url::Host::Ipv6(addr) => return Ok(UdpTrackerResolveResult::One((addr, port).into())),
    };
    let found = net
        .resolve(name.to_owned())
        .await
        .with_context(|| format!("error looking up hostname {name}"))?;
    // Use the first IPv4 and the first IPv6 addresses only.
    let v4 = found.iter().find_map(|ip| match SocketAddr::new(*ip, port) {
        SocketAddr::V4(addr) => Some(addr),
        SocketAddr::V6(_) => None,
    });
    let v6 = found.iter().find_map(|ip| match SocketAddr::new(*ip, port) {
        SocketAddr::V6(addr) => Some(addr),
        SocketAddr::V4(_) => None,
    });
    let res = match (v4, v6) {
        (Some(v4), Some(v6)) => UdpTrackerResolveResult::Two(v4, v6),
        (Some(v4), None) => UdpTrackerResolveResult::One(v4.into()),
        (None, Some(v6)) => UdpTrackerResolveResult::One(v6.into()),
        _ => bail!("zero addresses returned looking up {name}"),
    };
    trace!(?res, "resolved");
    Ok(res)
}

impl Shared {
    /// Sends one announce and reads the answer. The error is a [`BadAnswer`] when there was one; any
    /// other means that nobody answers at this host.
    pub async fn request(
        &self,
        torrent: &Torrent,
        tracker: &TrackerUrl,
        host: u32,
        event: Option<Event>,
        stats: &TrackerCommsStats,
    ) -> anyhow::Result<Announced> {
        let url = tracker.url();
        if url.scheme() != "udp" {
            return self.request_http(torrent, url, event, stats).await;
        }
        let name = url.host().context("missing host")?;
        let port = url.port().context("missing port")?;
        let addrs = match self.with_udp_addresses(host, |found, now| found.get(now, false)).flatten() {
            Some(addrs) => addrs,
            None => {
                let looked_up = udp_tracker_to_socket_addrs(name, port, self.config.net.as_ref())
                    .instrument(trace_span!("resolve"))
                    .await;
                // Those of the last lookup are used while its name does not resolve.
                self.with_udp_addresses(host, |found, now| {
                    if let Ok(new) = &looked_up {
                        found.set(*new, now);
                    }
                    found.get(now, true)
                })
                .flatten()
                .map_or(looked_up, Ok)?
            }
        };
        let mut a = self.request_udp(torrent, addrs, host, event, stats).await?;
        a.interval = announce_interval(&url, a.interval.as_secs());
        Ok(a)
    }

    async fn request_http(
        &self,
        torrent: &Torrent,
        tracker: Url,
        event: Option<Event>,
        stats: &TrackerCommsStats,
    ) -> anyhow::Result<Announced> {
        let request = tracker_comms_http::TrackerRequest {
            info_hash: &torrent.info_hash,
            peer_id: &self.config.peer_id,
            port: self.config.announce_port,
            uploaded: stats.uploaded_bytes,
            downloaded: stats.fetched_bytes,
            left: stats.get_left_to_download_bytes(),
            compact: true,
            no_peer_id: false,
            event: event.map(|e| match e {
                Event::Started => tracker_comms_http::TrackerRequestEvent::Started,
                Event::Completed => tracker_comms_http::TrackerRequestEvent::Completed,
                Event::Stopped => tracker_comms_http::TrackerRequestEvent::Stopped,
            }),
            ip: self.config.options.announce_ip,
            numwant: None,
            key: Some(torrent.key),
            trackerid: None,
        };

        let mut url = tracker.clone();
        let mut queries = request.as_querystring();
        if let Some(url_query) = url.query() {
            queries.push('&');
            queries.push_str(url_query);
        }
        url.set_query(Some(&queries));
        drop(queries);

        let response = self.config.net.http_get(url).await?;
        if !(200..300).contains(&response.status) {
            let text = format!("tracker responded with HTTP {}", response.status);
            if is_of_the_host(response.status) {
                bail!(text);
            }
            bail!(BadAnswer(text));
        }
        read_answer(&tracker, &response.body).map_err(|e| BadAnswer(format!("{e:#}")).into())
    }

    /// One UDP announce to the tracker's addresses (both families at once when it has both and
    /// we do). It worked if one of them answered.
    async fn request_udp(
        &self,
        torrent: &Torrent,
        addrs: UdpTrackerResolveResult,
        host: u32,
        event: Option<Event>,
        stats: &TrackerCommsStats,
    ) -> anyhow::Result<Announced> {
        let one = async |addr: SocketAddr| {
            if !self.config.udp_client.can_send_to(&addr) {
                let kind = if addr.is_ipv6() { "IPv6" } else { "IPv4" };
                bail!("the tracker at {addr} is unreachable: there is no {kind} here");
            }
            self.request_udp_addr(torrent, addr, event, stats)
                .instrument(trace_span!("udp request", ?addr))
                .await
                .inspect_err(|e| debug!(?addr, "error reading announce response: {e:#}"))
        };
        let (v4, v6) = match addrs {
            UdpTrackerResolveResult::One(addr) => return one(addr).await,
            UdpTrackerResolveResult::Two(v4, v6) => (SocketAddr::from(v4), SocketAddr::from(v6)),
        };
        let (four, six) = (std::pin::pin!(one(v4)), std::pin::pin!(one(v6)));
        let (first, is_four, other) = match select(four, six).await {
            Either::Left((first, other)) => (first, true, Either::Left(other)),
            Either::Right((first, other)) => (first, false, Either::Right(other)),
        };
        let mut a = match first {
            Ok(a) => a,
            // The other one has all its time. What is said of the tracker is what IPv4 came to.
            Err(e) => return other.await.map_err(|o| if is_four { e } else { o }),
        };
        match tokio::time::timeout(SECOND_FAMILY, other).await {
            Ok(Ok(b)) => {
                a.interval = a.interval.min(b.interval);
                a.seeders = a.seeders.max(b.seeders);
                a.leechers = a.leechers.max(b.leechers);
                a.peers.extend(b.peers);
            }
            Ok(Err(_)) => {}
            Err(_) => {
                let silent = if is_four { v6 } else { v4 };
                self.with_udp_addresses(host, |found, now| found.leave_out(&silent, now));
            }
        }
        Ok(a)
    }

    async fn request_udp_addr(
        &self,
        torrent: &Torrent,
        addr: SocketAddr,
        event: Option<Event>,
        stats: &TrackerCommsStats,
    ) -> anyhow::Result<Announced> {
        use tracker_comms_udp::*;

        let request = AnnounceFields {
            info_hash: torrent.info_hash,
            peer_id: self.config.peer_id,
            downloaded: stats.fetched_bytes,
            left: stats.get_left_to_download_bytes(),
            uploaded: stats.uploaded_bytes,
            event: match event {
                None => EVENT_NONE,
                Some(Event::Started) => EVENT_STARTED,
                Some(Event::Completed) => EVENT_COMPLETED,
                Some(Event::Stopped) => EVENT_STOPPED,
            },
            key: torrent.key,
            port: self.config.announce_port,
            ip: match self.config.options.announce_ip {
                Some(IpAddr::V4(ip)) if addr.is_ipv4() => ip.to_bits(),
                _ => 0,
            },
        };
        let response = self.config.udp_client.announce(addr, request).await?;
        trace!(len = response.addrs.len(), "received announce response");
        Ok(Announced {
            interval: Duration::from_secs(response.interval.into()),
            min_interval: Duration::ZERO,
            seeders: Some(response.seeders),
            leechers: Some(response.leechers),
            peers: response.addrs,
            warning: None,
        })
    }
}

fn read_answer(tracker: &Url, bytes: &[u8]) -> anyhow::Result<Announced> {
    if let Ok((error, _)) = bencode::from_bytes_with_rest::<tracker_comms_http::TrackerError>(bytes) {
        bail!("tracker returned failure. Failure reason: {}", error.failure_reason)
    };
    let response = bencode::from_bytes_with_rest::<tracker_comms_http::TrackerResponse>(bytes)
        .map_err(|e| {
            trace!("error deserializing TrackerResponse: {e:#}");
            e.into_kind()
        })?
        .0;
    let number = |v: Option<u64>| v.map(|v| u32::try_from(v).unwrap_or(u32::MAX));
    Ok(Announced {
        interval: announce_interval(tracker, response.interval),
        min_interval: Duration::from_secs(
            response.min_interval.unwrap_or(0).min(MAX_INTERVAL.as_secs()),
        ),
        seeders: number(response.complete),
        leechers: number(response.incomplete),
        peers: response.iter_peers().collect(),
        warning: response
            .warning_message
            .as_ref()
            .map(|w| String::from_utf8_lossy(w.0).trim().into())
            .filter(|w: &Arc<str>| !w.is_empty()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_are_kept_within_reason() {
        let secs_at = |url: &str, v| announce_interval(&Url::parse(url).unwrap(), v).as_secs();
        let secs = |v| secs_at("http://t.test/announce", v);
        assert_eq!(secs(0), 1800);
        assert_eq!(secs(1), 60);
        assert_eq!(secs(1800), 1800);
        assert_eq!(secs(u64::MAX), 86400);
        assert_eq!(secs_at("http://127.0.0.1/announce", 2), 2);
        assert_eq!(secs_at("udp://[::1]:80", 2), 2);
        assert_eq!(secs_at("udp://1.2.3.4:80", 2), 60);
    }
}
