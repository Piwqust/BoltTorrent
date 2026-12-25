//! The address of a tracker, kept once however many torrents have it.

use std::{
    borrow::Borrow,
    collections::HashSet,
    hash::{Hash, Hasher},
    sync::Arc,
};

use parking_lot::Mutex;
use url::Url;

/// The announce address of a tracker. It may hold a personal key: only the host is for showing.
#[derive(Clone)]
pub struct TrackerUrl(Arc<Address>);

struct Address {
    /// As a URL writes it.
    url: Box<str>,
    /// For the journals of all the torrents that have it.
    host: Arc<str>,
}

impl TrackerUrl {
    pub fn as_str(&self) -> &str {
        &self.0.url
    }

    pub fn url(&self) -> Url {
        Url::parse(&self.0.url).expect("it was written by a URL")
    }

    /// As `Url::host_str` has it, empty where there is none.
    pub fn host(&self) -> &Arc<str> {
        &self.0.host
    }
}

impl From<&Url> for TrackerUrl {
    fn from(url: &Url) -> Self {
        Self(Arc::new(Address {
            url: url.as_str().into(),
            host: url.host_str().unwrap_or_default().into(),
        }))
    }
}

impl PartialEq for TrackerUrl {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.as_str() == other.as_str()
    }
}

impl Eq for TrackerUrl {}

impl PartialOrd for TrackerUrl {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TrackerUrl {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Hash for TrackerUrl {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl std::fmt::Display for TrackerUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::fmt::Debug for TrackerUrl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

impl Borrow<str> for TrackerUrl {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

/// So many are remembered before it is looked through who has them.
const FEW: usize = 256;

/// Gives one [`TrackerUrl`] for one address. The trackers of public torrents are the same few in
/// thousands of them. One that a single torrent has, with a key of its own in it, is not kept here
/// for long.
#[derive(Default)]
pub struct TrackerUrls(Mutex<Known>);

#[derive(Default)]
struct Known {
    all: HashSet<TrackerUrl>,
    /// How many there may be until those that one torrent alone has are let go.
    most: usize,
}

impl TrackerUrls {
    pub fn of(&self, url: &Url) -> TrackerUrl {
        let mut known = self.0.lock();
        if let Some(same) = known.all.get(url.as_str()) {
            return same.clone();
        }
        if known.all.len() >= known.most.max(FEW) {
            // One here, and two of a torrent that runs: what it knows of the tracker, and the schedule.
            known.all.retain(|t| Arc::strong_count(&t.0) > 3);
            known.all.shrink_to_fit();
            known.most = known.all.len() * 2;
        }
        let new = TrackerUrl::from(url);
        known.all.insert(new.clone());
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A thousand torrents of the same trackers have each address once; those of their own do not
    /// pile up here.
    #[test]
    fn an_address_is_kept_once_and_those_with_a_key_are_let_go() {
        let urls = TrackerUrls::default();
        let public = Url::parse("udp://open.example:1337/announce").unwrap();
        let torrents: Vec<[TrackerUrl; 2]> = (0..1000)
            .map(|i| {
                let own = Url::parse(&format!("http://t.example/announce?key={i}")).unwrap();
                [urls.of(&public), urls.of(&own)]
            })
            .collect();
        assert!(torrents.iter().all(|t| Arc::ptr_eq(&t[0].0, &torrents[0][0].0)));
        assert_eq!(Arc::strong_count(&torrents[0][0].0), 1001);
        assert!(urls.0.lock().all.len() <= FEW);
    }
}
