//! The IP blocklist: asked for until its address answers, read again once a day, when its file
//! has changed and at a press, and kept on disk as it last loaded. BoltTorrent starts with
//! Windows, often before the network is up.
use super::*;

/// The last list that loaded; its first line names where it came from.
const COPY: &str = "blocklist.txt";
const REFRESH: Duration = Duration::from_secs(24 * 60 * 60);

/// The wait after a failed try: 3 seconds at first, an hour at most.
fn retry_in(failures: u32) -> Duration {
    Duration::from_secs(3u64.saturating_pow(failures.max(1)).min(60 * 60))
}

fn header(source: &str) -> String {
    format!("# {source}\n")
}

/// When the file of a list was written and how long it is.
pub(super) type Stamp = (SystemTime, u64);

/// None for an address on the network, and for a file that is not there. Asks the disk.
fn stamp_of(source: &str) -> Option<Stamp> {
    let lower = source.to_ascii_lowercase();
    let path = if lower.starts_with("http://") || lower.starts_with("https://") {
        return None;
    } else if lower.starts_with("file://") {
        url::Url::parse(source).ok()?.to_file_path().ok()?
    } else {
        PathBuf::from(source)
    };
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// A list as it has just loaded.
pub(super) struct Loaded {
    list: IpRanges,
    /// Of its file before it was read: written to meanwhile, it counts as changed.
    stamp: Option<Stamp>,
}

impl Engine {
    /// Loads the saved blocklist again now: how many IP ranges it has. When that fails, the list from
    /// before stays in force.
    pub fn reload_blocklist(&self) -> Answer<usize> {
        self.run(|sh| async move { sh.reload_blocklist().await })
    }
}

impl Shared {
    fn blocklist_source(&self) -> Option<String> {
        self.store.lock().settings.blocklist.clone()
    }

    /// Puts the list that loaded last in force, before the first connection is made.
    pub(super) async fn load_blocklist_copy(&self) {
        let Some(source) = self.blocklist_source() else {
            return;
        };
        let Ok(copy) = tokio::fs::read(self.data_dir.join(COPY)).await else {
            return;
        };
        let Some(text) = copy.strip_prefix(header(&source).as_bytes()) else {
            return; // Of another address.
        };
        match IpRanges::load_from_bytes(text).await {
            Ok(list) if !list.is_empty() => self.put_blocklist(&source, Arc::new(list)),
            Ok(_) => {}
            Err(e) => tracing::warn!("The saved copy of the blocklist is damaged: {e:#}"),
        }
    }

    async fn reload_blocklist(&self) -> anyhow::Result<usize> {
        let source = self.blocklist_source().context("There is no blocklist to load")?;
        let route = self.app_http_route();
        let loaded = tokio::select! {
            _ = self.shutdown.cancelled() => bail!("Engine stopped"),
            loaded = fetch_blocklist(&source, &route) => loaded?,
        };
        let count = loaded.list.len();
        let _options = self.options_lock.lock().await;
        ensure!(
            self.blocklist_source().as_ref() == Some(&source),
            "Another blocklist was chosen meanwhile"
        );
        self.install_blocklist(&source, loaded);
        // The next look at it is a day from now.
        self.blocklist_changed.notify_one();
        Ok(count)
    }

    /// Whether the list's own file was written since it was read: then it is read again. Asks the disk.
    pub(super) fn look_at_blocklist_file(&self) {
        let Some(source) = self.blocklist_source() else {
            return;
        };
        let Some(stamp) = stamp_of(&source) else {
            return;
        };
        let read = self.blocklist_read.lock().clone();
        if read.is_some_and(|(of, was)| of == source && was != stamp) {
            self.blocklist_stale.notify_one();
        }
    }

    /// Gives a list that has just loaded to the running sessions and keeps it on disk.
    pub(super) fn install_blocklist(&self, source: &str, Loaded { list, stamp }: Loaded) {
        tracing::info!("Blocklist loaded: {} IP ranges", list.len());
        *self.blocklist_read.lock() = stamp.map(|s| (source.to_owned(), s));
        let list = Arc::new(list);
        self.put_blocklist(source, list.clone());
        let path = self.data_dir.join(COPY);
        let header = header(source);
        tokio::task::spawn_blocking(move || {
            let text = header + &list.to_text();
            if let Err(e) = crate::store::write_atomic(&path, text.as_bytes()) {
                tracing::warn!("Could not save a copy of the blocklist: {e:#}");
            }
        });
    }

    fn put_blocklist(&self, source: &str, list: Arc<IpRanges>) {
        *self.blocklist.lock() = Some((source.to_owned(), list));
        self.apply_filters_to_sessions();
        self.publish();
    }

    /// The user wants no list any more.
    pub(super) fn drop_blocklist(&self) {
        *self.blocklist.lock() = None;
        let _ = std::fs::remove_file(self.data_dir.join(COPY));
        self.apply_filters_to_sessions();
    }

    /// Runs as long as the engine.
    pub(super) async fn keep_blocklist(&self) {
        let mut failures = 0;
        let mut wait = Duration::ZERO;
        loop {
            tokio::select! {
                _ = self.shutdown.cancelled() => return,
                // Another address, loaded already when it was saved, or none.
                _ = self.blocklist_changed.notified() => {
                    failures = 0;
                    wait = REFRESH;
                    continue;
                }
                _ = self.blocklist_stale.notified() => {}
                _ = tokio::time::sleep(wait) => {}
            }
            wait = REFRESH;
            let Some(source) = self.blocklist_source() else {
                continue;
            };
            let route = self.app_http_route();
            let loaded = tokio::select! {
                _ = self.shutdown.cancelled() => return,
                loaded = fetch_blocklist(&source, &route) => loaded,
            };
            match loaded {
                Ok(loaded) => {
                    failures = 0;
                    let _options = self.options_lock.lock().await;
                    // Saved options may have named another list while this one loaded.
                    if self.blocklist_source().as_ref() == Some(&source) {
                        self.install_blocklist(&source, loaded);
                    }
                }
                Err(e) => {
                    failures += 1;
                    wait = retry_in(failures);
                    tracing::warn!("{e:#}. The next try is in {} s", wait.as_secs());
                }
            }
        }
    }
}

/// Loads a blocklist (an http(s) URL is fetched over the regular network with a client of its
/// own, the way of BoltTorrent's own requests, never Air's).
pub(super) async fn fetch_blocklist(
    source: &str,
    route: &librqbit::HttpRoute,
) -> anyhow::Result<Loaded> {
    let load = async {
        let of = source.to_owned();
        let stamp = tokio::task::spawn_blocking(move || stamp_of(&of)).await?;
        let list = IpRanges::load(source, route, crate::identity::NAME).await?;
        // A page with an error in place of the list, for one.
        ensure!(!list.is_empty(), "there are no IP ranges in it");
        anyhow::Ok(Loaded { list, stamp })
    };
    tokio::time::timeout(Duration::from_secs(120), load)
        .await
        .map_err(|_| {
            anyhow!(
                "The blocklist at {} did not load within 2 minutes. Check the address",
                sanitize(source)
            )
        })?
        .map_err(|e| {
            anyhow!(
                "Could not load the blocklist from {}: {}. Check the address or the file",
                sanitize(source),
                sanitize(&format!("{e:#}"))
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    #[tokio::test]
    async fn the_site_of_a_blocklist_hears_our_name() {
        let site = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/list.txt", site.local_addr().unwrap());
        let asked = tokio::spawn(async move {
            let (mut s, _) = site.accept().await.unwrap();
            let (mut head, mut chunk) = (Vec::new(), [0u8; 1024]);
            while !head.ends_with(b"\r\n\r\n") {
                let n = s.read(&mut chunk).await.unwrap();
                assert_ne!(n, 0);
                head.extend_from_slice(&chunk[..n]);
            }
            let list = "bad:10.0.0.1-10.0.0.2\n";
            let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}", list.len());
            s.write_all(answer.as_bytes()).await.unwrap();
            String::from_utf8(head).unwrap().to_ascii_lowercase()
        });
        fetch_blocklist(&url, &librqbit::HttpRoute::Direct).await.unwrap();
        let head = asked.await.unwrap();
        let name = format!("user-agent: {}\r\n", crate::identity::NAME.to_ascii_lowercase());
        assert!(head.contains(&name) && !head.contains("rqbit"), "{head}");
    }

    /// Issue #225: a changed file is noticed by its date and length, and is loaded again at a press.
    #[tokio::test]
    async fn a_changed_file_is_noticed_and_loaded_again() {
        let dir = tempfile::tempdir().unwrap();
        let engine = offline_in(dir.path());
        let sh = engine.shared.clone();
        let stale = || tokio::time::timeout(Duration::from_millis(50), sh.blocklist_stale.notified());
        assert!(engine.reload_blocklist().await.is_err(), "there is no list");
        let file = dir.path().join("list.txt");
        std::fs::write(&file, "some:10.1.1.0-10.1.1.255\n").unwrap();
        let blocklist = Some(file.display().to_string());
        engine.set_engine_options(EngineOptions { blocklist, ..Default::default() }).await.unwrap();
        sh.look_at_blocklist_file();
        assert!(stale().await.is_err(), "nothing was written to it");

        std::fs::write(&file, "some:10.1.1.0-10.1.1.255\nmore:10.3.0.0-10.3.0.9\n").unwrap();
        sh.look_at_blocklist_file();
        assert!(stale().await.is_ok());
        assert_eq!(engine.reload_blocklist().await.unwrap(), 2);
        assert_eq!(engine.snapshot().blocklist_count, 2);
        sh.look_at_blocklist_file();
        assert!(stale().await.is_err(), "it is read");

        // A file with no ranges, or none at all: the list from before stays.
        for broken in [true, false] {
            if broken {
                std::fs::write(&file, "<html>").unwrap();
            } else {
                std::fs::remove_file(&file).unwrap();
            }
            assert!(engine.reload_blocklist().await.is_err());
            assert_eq!(engine.snapshot().blocklist_count, 2);
        }
        sh.look_at_blocklist_file();
        assert!(stale().await.is_err(), "a file that is gone is no news");
    }

    #[test]
    fn the_pauses_grow_to_an_hour() {
        let secs: Vec<u64> = (1..10).map(|n| retry_in(n).as_secs()).collect();
        assert_eq!(secs, [3, 9, 27, 81, 243, 729, 2187, 3600, 3600]);
        assert_eq!(retry_in(u32::MAX).as_secs(), 3600);
    }
}
