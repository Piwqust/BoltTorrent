//! qBittorrent's Behaviour and Advanced options that the engine itself honours: starting the
//! session paused, Mark-of-the-Web on downloaded files, peer timeouts and DHT entry points.
//! Kept in `seeds.json` (`EngineSettings::behaviour`); every field has a default that keeps
//! the behaviour of older versions.

use std::{path::Path, time::Duration};

use serde::{Deserialize, Serialize};

use crate::store::Kind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Behaviour {
    /// Every torrent starts stopped by the session's pause; resuming the session starts them
    /// (qBittorrent 5.3 "Start session paused"). Off by default.
    pub start_paused: bool,
    /// Intake's finished files get a Mark-of-the-Web (`Zone.Identifier`, the Internet zone)
    /// as qBittorrent 5.0 does on Windows. On by default, as there. Air never writes.
    pub mark_of_the_web: bool,
    /// Peer connect timeout, seconds; None: `config.toml` for Air, the library's for Intake.
    pub peer_connect_timeout_secs: Option<u64>,
    /// Peer read/write timeout, seconds; None as above.
    pub peer_read_write_timeout_secs: Option<u64>,
    /// DHT entry points (`host:port`), for both sessions; empty: the built-in ones. Air
    /// resolves them through the adapter's DNS, as before.
    pub dht_bootstrap: Vec<String>,
}

impl Default for Behaviour {
    fn default() -> Self {
        Self {
            start_paused: false,
            mark_of_the_web: true,
            peer_connect_timeout_secs: None,
            peer_read_write_timeout_secs: None,
            dht_bootstrap: Vec::new(),
        }
    }
}

/// The longest timeout accepted, an hour.
pub const MAX_TIMEOUT_SECS: u64 = 3600;

impl Behaviour {
    /// Checked and tidied: timeouts 1 s to an hour (0 means "none"), entry points `host:port`
    /// with a port, trimmed and without repeats.
    pub fn validated(mut self) -> anyhow::Result<Self> {
        for (name, t) in [
            ("peer connect timeout", &mut self.peer_connect_timeout_secs),
            (
                "peer read/write timeout",
                &mut self.peer_read_write_timeout_secs,
            ),
        ] {
            if *t == Some(0) {
                *t = None;
            }
            if let Some(s) = *t {
                anyhow::ensure!(
                    s <= MAX_TIMEOUT_SECS,
                    "The {name} must be from 1 to {MAX_TIMEOUT_SECS} seconds"
                );
            }
        }
        let mut nodes: Vec<String> = Vec::new();
        for n in &self.dht_bootstrap {
            let n = n.trim();
            if n.is_empty() {
                continue;
            }
            check_node(n)?;
            if !nodes.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                nodes.push(n.to_owned());
            }
        }
        self.dht_bootstrap = nodes;
        Ok(self)
    }

    /// The peer timeouts for a session of `kind`: ours when set, else Air's `config.toml`.
    pub fn timeouts(
        &self,
        kind: Kind,
        cfg: &crate::Config,
    ) -> (Option<Duration>, Option<Duration>) {
        let pick = |own: Option<u64>, air_cfg: Option<u64>| {
            own.or(if kind == Kind::Air { air_cfg } else { None })
                .map(Duration::from_secs)
        };
        (
            pick(
                self.peer_connect_timeout_secs,
                cfg.peer_connect_timeout_secs,
            ),
            pick(
                self.peer_read_write_timeout_secs,
                cfg.peer_read_write_timeout_secs,
            ),
        )
    }
}

/// `host:port` (a name, an IPv4 address or `[IPv6]`) with a port from 1 to 65535.
pub fn check_node(n: &str) -> anyhow::Result<()> {
    let bad = || anyhow::anyhow!("\"{n}\" is not host:port");
    let (host, port) = n.rsplit_once(':').ok_or_else(bad)?;
    let port: u16 = port.parse().map_err(|_| bad())?;
    anyhow::ensure!(port > 0, bad());
    let host = host.trim_start_matches('[').trim_end_matches(']');
    anyhow::ensure!(
        !host.is_empty() && !host.chars().any(|c| c.is_whitespace() || c == '/'),
        bad()
    );
    Ok(())
}

/// What is written in a file's `Zone.Identifier` stream: the Internet zone, and where the
/// file came from when that is known (qBittorrent writes `about:internet` otherwise).
pub fn zone_identifier(source_url: Option<&str>) -> String {
    let url = source_url
        .map(str::trim)
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .unwrap_or("about:internet");
    format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={url}\r\n")
}

/// Marks `file` as downloaded from the Internet (an NTFS alternate data stream named
/// `Zone.Identifier`). Windows only; a file system without streams (FAT32, exFAT) refuses it.
#[cfg(windows)]
pub fn mark_of_the_web(file: &Path, source_url: Option<&str>) -> std::io::Result<()> {
    let mut stream = file.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::write(stream, zone_identifier(source_url))
}

#[cfg(not(windows))]
pub fn mark_of_the_web(_file: &Path, _source_url: Option<&str>) -> std::io::Result<()> {
    Ok(())
}

/// Reads a file's `Zone.Identifier` back, if it has one.
#[cfg(windows)]
pub fn read_zone_identifier(file: &Path) -> Option<String> {
    let mut stream = file.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    std::fs::read_to_string(stream).ok()
}

/// Gives the copy of a file the mark its original has. A drive without streams keeps none.
pub(crate) fn copy_zone_identifier(from: &Path, to: &Path) {
    #[cfg(windows)]
    if let Some(zone) = read_zone_identifier(from) {
        let mut stream = to.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        if let Err(e) = std::fs::write(stream, zone) {
            tracing::debug!("No Mark-of-the-Web on {}: {e}", to.display());
        }
    }
    #[cfg(not(windows))]
    let _ = (from, to);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_read_as_before() {
        let b: Behaviour = serde_json::from_str("{}").unwrap();
        assert_eq!(b, Behaviour::default());
        assert!(b.mark_of_the_web && !b.start_paused);
    }

    #[test]
    fn validation_tidies_timeouts_and_nodes() {
        let b = Behaviour {
            peer_connect_timeout_secs: Some(0),
            peer_read_write_timeout_secs: Some(20),
            dht_bootstrap: vec![
                " router.bittorrent.com:6881 ".into(),
                "".into(),
                "ROUTER.bittorrent.com:6881".into(),
                "[2001:db8::1]:6881".into(),
                "10.0.0.1:1".into(),
            ],
            ..Default::default()
        }
        .validated()
        .unwrap();
        assert_eq!(b.peer_connect_timeout_secs, None);
        assert_eq!(b.peer_read_write_timeout_secs, Some(20));
        assert_eq!(
            b.dht_bootstrap,
            [
                "router.bittorrent.com:6881",
                "[2001:db8::1]:6881",
                "10.0.0.1:1"
            ]
        );
        for bad in ["router.bittorrent.com", "a:0", "a:70000", ":6881", "a b:1"] {
            assert!(check_node(bad).is_err(), "{bad}");
        }
        let too_long = Behaviour {
            peer_connect_timeout_secs: Some(MAX_TIMEOUT_SECS + 1),
            ..Default::default()
        };
        assert!(too_long.validated().is_err());
    }

    #[test]
    fn timeouts_fall_back_to_config_for_air_only() {
        let cfg = crate::Config {
            peer_connect_timeout_secs: Some(7),
            ..Default::default()
        };
        let b = Behaviour::default();
        assert_eq!(b.timeouts(Kind::Air, &cfg).0, Some(Duration::from_secs(7)));
        assert_eq!(b.timeouts(Kind::Intake, &cfg).0, None);
        let own = Behaviour {
            peer_connect_timeout_secs: Some(3),
            ..Default::default()
        };
        assert_eq!(
            own.timeouts(Kind::Intake, &cfg).0,
            Some(Duration::from_secs(3))
        );
        assert_eq!(
            own.timeouts(Kind::Air, &cfg).0,
            Some(Duration::from_secs(3))
        );
    }

    #[test]
    fn the_zone_names_the_internet_and_the_source() {
        assert_eq!(
            zone_identifier(None),
            "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=about:internet\r\n"
        );
        assert!(
            zone_identifier(Some("https://example.org/a.torrent"))
                .contains("HostUrl=https://example.org/a.torrent\r\n")
        );
        // A magnet link is no place to go back to.
        assert!(zone_identifier(Some("magnet:?xt=urn:btih:00")).contains("about:internet"));
    }

    #[cfg(windows)]
    #[test]
    fn the_mark_is_an_alternate_stream_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("movie.mkv");
        std::fs::write(&file, b"data").unwrap();
        mark_of_the_web(&file, Some("https://example.org/x.torrent")).unwrap();
        let zone = read_zone_identifier(&file).expect("the stream is there");
        assert!(zone.starts_with("[ZoneTransfer]\r\nZoneId=3\r\n"));
        assert!(zone.contains("HostUrl=https://example.org/x.torrent"));
        // The file itself is untouched.
        assert_eq!(std::fs::read(&file).unwrap(), b"data");
    }
}
