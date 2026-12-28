//! Extensions in the data folder (`extensions/<id>/extension.json`), wired to the engine's
//! events and the host's API. Each enabled one is a `Session` of `bolttorrent-extensions`:
//! its own process, its own permissions checked by the manifest, and a failure of one
//! leaves the others and BoltTorrent running.
//!
//! `extensions.json` in the data folder remembers which ones the person switched on. They
//! are off until switched on, by a person, after the folder was put there by hand.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context as _, Result};
use bolttorrent_core::{AddOptions, AddRequest, EventKind, Kind, Source, TorrentRow};
use bolttorrent_extensions::{Backend, EventPayload, Manifest, RpcError, Session, TorrentInfo};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{notify, state::AppState};

mod archive;
mod catalog;

pub use catalog::CatalogEntry;

/// The extensions on offer, without a store to ask.
pub fn catalog_entries() -> Vec<CatalogEntry> {
    catalog::catalog()
}

/// Where the extensions sit in the data folder.
pub const DIR: &str = "extensions";
/// The largest .zip (packed) an extension install may fetch.
pub const MAX_ARCHIVE: usize = archive::MAX_PACKED;
const FILE: &str = "extensions.json";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct Stored {
    /// The ids switched on.
    #[serde(default)]
    enabled: Vec<String>,
}

/// What the window shows of one extension.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ExtensionRow {
    pub manifest: Manifest,
    pub enabled: bool,
    /// Why an enabled extension is not running.
    #[serde(default)]
    pub error: Option<String>,
}

/// The host's side of the extensions: what is installed, what is switched on, and what is
/// running right now.
pub struct Extensions {
    dir: PathBuf,
    file: PathBuf,
    stored: Mutex<Stored>,
    errors: Mutex<HashMap<String, String>>,
    /// Tells the running host to start again with what `extensions.json` says now.
    reload: Mutex<Option<tokio::sync::mpsc::UnboundedSender<()>>>,
}

impl Extensions {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join(FILE);
        let stored = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            dir: data_dir.join(DIR),
            file,
            stored: Mutex::new(stored),
            errors: Mutex::default(),
            reload: Mutex::new(None),
        }
    }

    /// Where the extensions live: `<data>/extensions/`.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Every folder with a valid manifest, in id order. A broken manifest is skipped with a
    /// line in the log; one whose folder name isn't its id is skipped too, so enabling an id
    /// always means one folder.
    pub fn installed(&self) -> Vec<Manifest> {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut out: Vec<Manifest> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let folder = path.file_name().and_then(|n| n.to_str());
            match Manifest::load(&path) {
                Ok(m) if folder == Some(m.id.as_str()) => out.push(m),
                Ok(m) => tracing::warn!(
                    "extension in {} calls itself {:?}: its folder must have that name",
                    path.display(),
                    m.id
                ),
                Err(e) => tracing::warn!("extension in {}: {e:#}", path.display()),
            }
        }
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.stored.lock().enabled.iter().any(|x| x == id)
    }

    /// What the window lists.
    pub fn rows(&self) -> Vec<ExtensionRow> {
        let errors = self.errors.lock().clone();
        let enabled = self.stored.lock().enabled.clone();
        self.installed()
            .into_iter()
            .map(|manifest| ExtensionRow {
                enabled: enabled.contains(&manifest.id),
                error: errors.get(&manifest.id).cloned(),
                manifest,
            })
            .collect()
    }

    /// Switches an installed extension on or off and saves it. The host starts or stops it
    /// at once; a permission is granted with the switch, as the manifest lists them.
    pub fn set_enabled(&self, id: &str, on: bool) -> Result<()> {
        if !self.installed().iter().any(|m| m.id == id) {
            anyhow::bail!("no extension {id} in {}", self.dir.display());
        }
        {
            let mut s = self.stored.lock();
            s.enabled.retain(|x| x != id);
            if on {
                s.enabled.push(id.to_owned());
            }
            crate::files::writable(&self.file)?;
            if let Some(parent) = self.file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let text = serde_json::to_vec_pretty(&*s)?;
            std::fs::write(&self.file, text)
                .with_context(|| format!("writing {}", self.file.display()))?;
        }
        self.reload_now();
        Ok(())
    }

    fn reload_now(&self) {
        if let Some(tx) = self.reload.lock().as_ref() {
            let _ = tx.send(());
        }
    }

    /// Installs an extension from a folder holding `extension.json`. The manifest is checked
    /// before anything is written; an id already installed is refused.
    pub fn install_folder(&self, folder: &Path) -> Result<Manifest> {
        let manifest = Manifest::load(folder)
            .with_context(|| format!("in {}", folder.display()))?;
        let mut files = Vec::new();
        let mut total = 0usize;
        let mut rel = String::new();
        collect_files(folder, &mut rel, &mut files, &mut total)?;
        self.write_extension(&manifest, files)?;
        Ok(manifest)
    }

    /// Installs from the bytes of a .zip: `extension.json` at the root, or in the archive's one
    /// top-level folder. Nothing is written when the manifest is refused.
    pub fn install_zip(&self, bytes: &[u8]) -> Result<Manifest> {
        let entries = archive::read(bytes)?;
        let prefix = archive::root(&entries)?;
        let manifest_name = format!("{prefix}extension.json");
        let text = entries
            .iter()
            .find(|(n, _)| n == &manifest_name)
            .map(|(_, b)| b)
            .context("the archive has no extension.json")?;
        let text = std::str::from_utf8(text).context("extension.json is not UTF-8")?;
        let manifest = Manifest::parse(text)?;
        let files: Vec<(String, Vec<u8>)> = entries
            .into_iter()
            .filter_map(|(n, b)| n.strip_prefix(&prefix).map(|r| (r.to_owned(), b)))
            .collect();
        self.write_extension(&manifest, files)?;
        Ok(manifest)
    }

    fn write_extension(&self, manifest: &Manifest, files: Vec<(String, Vec<u8>)>) -> Result<()> {
        let target = self.dir.join(&manifest.id);
        if target.exists() {
            anyhow::bail!("{} is already installed", manifest.name);
        }
        std::fs::create_dir_all(&self.dir)?;
        let staging = self.dir.join(format!(".{}.installing", manifest.id));
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging)?;
        let write = (|| -> Result<()> {
            for (rel, bytes) in &files {
                let path = staging.join(rel);
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&path, bytes)?;
            }
            std::fs::rename(&staging, &target)
                .with_context(|| format!("placing {}", target.display()))?;
            Ok(())
        })();
        if write.is_err() {
            let _ = std::fs::remove_dir_all(&staging);
        }
        write
    }

    /// The extensions on offer on the Plugins page.
    pub fn catalog(&self) -> Vec<CatalogEntry> {
        catalog_entries()
    }

    /// Installs a bundled extension by the id its catalog card has.
    pub fn install_bundled(&self, id: &str) -> Result<Manifest> {
        let files = catalog::bundled(id).context("this extension is not bundled")?;
        let text = files
            .iter()
            .find(|(n, _)| n == "extension.json")
            .map(|(_, b)| b)
            .context("the bundled extension has no extension.json")?;
        let text = std::str::from_utf8(text).context("extension.json is not UTF-8")?;
        let manifest = Manifest::parse(text)?;
        if manifest.id != id {
            anyhow::bail!("the bundled extension calls itself {}", manifest.id);
        }
        self.write_extension(&manifest, files)?;
        Ok(manifest)
    }

    /// Removes an extension: switches it off, ends its process and deletes its folder.
    pub fn uninstall(&self, id: &str) -> Result<()> {
        if !valid_id(id) {
            anyhow::bail!("not an extension id: {id:?}");
        }
        let folder = self.dir.join(id);
        if !folder.is_dir() {
            anyhow::bail!("no extension {id}");
        }
        if self.is_enabled(id) {
            self.set_enabled(id, false)?;
        }
        std::fs::remove_dir_all(&folder)
            .with_context(|| format!("removing {}", folder.display()))?;
        self.errors.lock().remove(id);
        self.reload_now();
        Ok(())
    }
}

fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn collect_files(
    dir: &Path,
    rel: &mut String,
    out: &mut Vec<(String, Vec<u8>)>,
    total: &mut usize,
) -> Result<()> {
    for entry in std::fs::read_dir(dir)?.flatten() {
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let before = rel.len();
        if !rel.is_empty() {
            rel.push('/');
        }
        rel.push_str(&name);
        if ty.is_dir() {
            collect_files(&entry.path(), rel, out, total)?;
        } else {
            let bytes = std::fs::read(entry.path())?;
            *total += bytes.len();
            if *total > archive::MAX_UNPACKED {
                anyhow::bail!(
                    "the extension is larger than {} MB",
                    archive::MAX_UNPACKED / (1024 * 1024)
                );
            }
            out.push((rel.clone(), bytes));
        }
        rel.truncate(before);
    }
    Ok(())
}

/// Starts the host: the watch on the engine's events and the sessions of the enabled
/// extensions. Called once with the rest of the services.
pub fn start(state: &Arc<AppState>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    *state.extensions.reload.lock() = Some(tx);
    let st = state.clone();
    state.tasks.spawn(async move { host(st, rx).await });
}

async fn host(state: Arc<AppState>, mut reload: tokio::sync::mpsc::UnboundedReceiver<()>) {
    let backend: Arc<dyn Backend> = Arc::new(Host {
        state: state.clone(),
    });
    let mut sessions = boot(&state, &backend).await;
    // Like `automation`: told by the journal's revision, each event once, none from before
    // the start; not by the time on them.
    let (mut seen, _) = state.engine.events_since(u64::MAX);
    let mut rx = state.engine.subscribe();
    loop {
        tokio::select! {
            _ = state.tasks.stopped() => {
                let payload = EventPayload {
                    kind: "app.stopping".to_owned(),
                    torrent: None,
                    at_unix: now_unix(),
                    text: String::new(),
                    hash: None,
                };
                for s in sessions.values() {
                    s.event(&payload);
                    s.shutdown();
                }
                break;
            }
            Some(()) = reload.recv() => {
                for s in sessions.values() {
                    s.shutdown();
                }
                sessions = boot(&state, &backend).await;
            }
            changed = rx.changed() => {
                if changed.is_err() {
                    break;
                }
                if rx.borrow_and_update().events_rev == seen {
                    continue;
                }
                let (latest, events) = state.engine.events_since(seen);
                seen = latest;
                for e in events.iter().rev() {
                    let Some(kind) = event_name(e.kind) else {
                        continue;
                    };
                    let snapshot = state.engine.snapshot();
                    let torrent = e
                        .info_hash
                        .as_deref()
                        .and_then(|h| snapshot.torrents.iter().find(|t| t.info_hash == h))
                        .map(info_of);
                    let payload = EventPayload {
                        kind: kind.to_owned(),
                        torrent,
                        at_unix: e.at_unix,
                        text: e.text.clone(),
                        hash: e.info_hash.clone(),
                    };
                    for s in sessions.values() {
                        s.event(&payload);
                    }
                }
            }
        }
    }
}

/// Starts the sessions of the switched-on extensions; records why any didn't start.
async fn boot(state: &Arc<AppState>, backend: &Arc<dyn Backend>) -> HashMap<String, Arc<Session>> {
    let mut sessions = HashMap::new();
    let mut errors = HashMap::new();
    for manifest in state.extensions.installed() {
        if !state.extensions.is_enabled(&manifest.id) {
            continue;
        }
        let dir = state.extensions.dir().join(&manifest.id);
        match Session::start(manifest.clone(), &dir, backend.clone(), json!({})).await {
            Ok(session) => {
                session.event(&EventPayload {
                    kind: "app.started".to_owned(),
                    torrent: None,
                    at_unix: now_unix(),
                    text: String::new(),
                    hash: None,
                });
                sessions.insert(manifest.id, Arc::new(session));
            }
            Err(e) => {
                tracing::warn!("extension {} did not start: {e:#}", manifest.id);
                errors.insert(manifest.id, format!("{e:#}"));
            }
        }
    }
    *state.extensions.errors.lock() = errors;
    sessions
}

/// The event's name as extensions know it; None for what they are not told of.
fn event_name(kind: EventKind) -> Option<&'static str> {
    match kind {
        EventKind::Added => Some("torrent.added"),
        EventKind::DownloadDone => Some("torrent.completed"),
        EventKind::Removed => Some("torrent.removed"),
        EventKind::CheckDone => Some("torrent.check.done"),
        EventKind::RatioReached => Some("torrent.ratio.reached"),
        EventKind::TorrentError => Some("torrent.error"),
        _ => None,
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A torrent as an extension sees it.
fn info_of(row: &TorrentRow) -> TorrentInfo {
    let total = row.total_bytes.max(1) as f64;
    let content = row
        .folder
        .join(row.root.as_deref().unwrap_or(row.name.as_str()));
    TorrentInfo {
        hash: row.info_hash.clone(),
        name: row.name.clone(),
        category: row.category.clone().unwrap_or_default(),
        tags: row.tags.clone(),
        save_path: row.folder.display().to_string(),
        content_path: content.display().to_string(),
        size: row.total_bytes,
        progress: (row.progress_bytes as f64 / total).clamp(0.0, 1.0),
        ratio: if row.downloaded_bytes > 0 {
            row.uploaded_bytes as f64 / row.downloaded_bytes as f64
        } else {
            0.0
        },
        added_unix: row.added_unix,
    }
}

/// The host's API, done against the engine and the rest of the services. `api.rs` of
/// `bolttorrent-extensions` has already checked that the manifest asked for the permission.
struct Host {
    state: Arc<AppState>,
}

#[async_trait::async_trait]
impl Backend for Host {
    async fn call(&self, plugin: &str, method: &str, params: Value) -> Result<Value, RpcError> {
        match method {
            "torrent.list" => {
                let snapshot = self.state.engine.snapshot();
                let list: Vec<TorrentInfo> = snapshot.torrents.iter().map(info_of).collect();
                serde_json::to_value(list).map_err(|e| RpcError::bad_params(e.to_string()))
            }
            "torrent.get" => {
                let hash = hash_of(&params)?;
                let snapshot = self.state.engine.snapshot();
                let row = snapshot
                    .torrents
                    .iter()
                    .find(|t| t.info_hash.eq_ignore_ascii_case(&hash))
                    .ok_or_else(|| RpcError::bad_params(format!("no torrent with hash {hash}")))?;
                serde_json::to_value(info_of(row)).map_err(|e| RpcError::bad_params(e.to_string()))
            }
            "torrent.add" => self.add(&params).await,
            "torrent.remove" => {
                let hash = hash_of(&params)?;
                let delete = params
                    .get("delete_files")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                self.state.engine.remove(&hash, delete).await.map_err(why)?;
                Ok(Value::Null)
            }
            "torrent.pause" | "torrent.resume" => {
                let hash = hash_of(&params)?;
                self.state
                    .engine
                    .set_paused(&hash, method == "torrent.pause")
                    .await
                    .map_err(why)?;
                Ok(Value::Null)
            }
            "torrent.set_category" => {
                let hash = hash_of(&params)?;
                let category = params
                    .get("category")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                let tags = self.tags_of(&hash)?;
                self.state
                    .engine
                    .set_torrent_meta(&hash, None, category, tags)
                    .await
                    .map_err(why)?;
                Ok(Value::Null)
            }
            "torrent.add_tags" => {
                let hash = hash_of(&params)?;
                let extra: Vec<String> = params
                    .get("tags")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let mut tags = self.tags_of(&hash)?;
                for tag in extra {
                    if !tags.iter().any(|t| t.eq_ignore_ascii_case(&tag)) {
                        tags.push(tag);
                    }
                }
                let snapshot = self.state.engine.snapshot();
                let row = snapshot
                    .torrents
                    .iter()
                    .find(|t| t.info_hash.eq_ignore_ascii_case(&hash))
                    .ok_or_else(|| RpcError::bad_params(format!("no torrent with hash {hash}")))?;
                let category = row.category.clone();
                self.state
                    .engine
                    .set_torrent_meta(&hash, None, category, tags)
                    .await
                    .map_err(why)?;
                Ok(Value::Null)
            }
            "notify" => {
                let title = params
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("BoltTorrent")
                    .to_owned();
                let body = params
                    .get("body")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                notify::show_text(&self.state, &title, body);
                Ok(Value::Null)
            }
            "log" => {
                let level = params
                    .get("level")
                    .and_then(Value::as_str)
                    .unwrap_or("info");
                let message = params
                    .get("message")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                match level {
                    "warn" | "warning" => {
                        tracing::warn!(target: "bolttorrent::extensions", "[{plugin}] {message}")
                    }
                    "error" => {
                        tracing::error!(target: "bolttorrent::extensions", "[{plugin}] {message}")
                    }
                    _ => tracing::info!(target: "bolttorrent::extensions", "[{plugin}] {message}"),
                }
                Ok(Value::Null)
            }
            "storage.get" => {
                let key = params
                    .get("key")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RpcError::bad_params("key is missing"))?;
                let store = self.load_state(plugin);
                Ok(store.get(key).cloned().unwrap_or(Value::Null))
            }
            "storage.set" => {
                let key = params
                    .get("key")
                    .and_then(Value::as_str)
                    .ok_or_else(|| RpcError::bad_params("key is missing"))?;
                let value = params.get("value").cloned().unwrap_or(Value::Null);
                let mut store = self.load_state(plugin);
                store.insert(key.to_owned(), value);
                self.save_state(plugin, &store)?;
                Ok(Value::Null)
            }
            _ => Err(RpcError::method_not_found(method)),
        }
    }
}

impl Host {
    async fn add(&self, params: &Value) -> Result<Value, RpcError> {
        let source_text = params
            .get("source")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| RpcError::bad_params("source is missing"))?;
        let source = if source_text.starts_with("magnet:") {
            Source::Magnet(source_text.to_owned())
        } else if source_text.starts_with("http://") || source_text.starts_with("https://") {
            Source::Url(source_text.to_owned())
        } else {
            Source::File(PathBuf::from(source_text))
        };
        let folder = params
            .get("save_path")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(self.state.settings.lock().download_dir.clone()));
        let category = params
            .get("category")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let tags: Vec<String> = params
            .get("tags")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.trim().to_owned()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let req = AddRequest {
            source,
            kind: Kind::Intake,
            folder,
            only_files: None,
            start_paused: params
                .get("start_paused")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ratio_limit: None,
            opts: AddOptions {
                category: category.clone(),
                ..Default::default()
            },
        };
        let hash = self.state.engine.add_request(req).await.map_err(why)?;
        if !tags.is_empty() {
            self.state
                .engine
                .set_torrent_meta(&hash, None, category, tags)
                .await
                .map_err(why)?;
        }
        Ok(json!({"hash": hash}))
    }

    fn tags_of(&self, hash: &str) -> Result<Vec<String>, RpcError> {
        let snapshot = self.state.engine.snapshot();
        let row = snapshot
            .torrents
            .iter()
            .find(|t| t.info_hash.eq_ignore_ascii_case(hash))
            .ok_or_else(|| RpcError::bad_params(format!("no torrent with hash {hash}")))?;
        Ok(row.tags.clone())
    }

    fn state_path(&self, plugin: &str) -> PathBuf {
        self.state.extensions.dir().join(plugin).join("state.json")
    }

    fn load_state(&self, plugin: &str) -> serde_json::Map<String, Value> {
        std::fs::read(self.state_path(plugin))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    fn save_state(
        &self,
        plugin: &str,
        store: &serde_json::Map<String, Value>,
    ) -> Result<(), RpcError> {
        let path = self.state_path(plugin);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| RpcError::bad_params(e.to_string()))?;
        }
        let bytes =
            serde_json::to_vec_pretty(store).map_err(|e| RpcError::bad_params(e.to_string()))?;
        std::fs::write(&path, bytes).map_err(|e| RpcError::bad_params(e.to_string()))
    }
}

fn hash_of(params: &Value) -> Result<String, RpcError> {
    params
        .get("hash")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| RpcError::bad_params("hash is missing"))
}

fn why(e: anyhow::Error) -> RpcError {
    RpcError::new(-32002, format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_extension(dir: &Path, id: &str) {
        let folder = dir.join("extensions").join(id);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("extension.json"),
            format!(
                r#"{{"id":"{id}","name":"{id}","version":"1","api":1,"entry":["does-not-run"],
                    "events":["torrent.added"],"permissions":["torrent.read"]}}"#
            ),
        )
        .unwrap();
    }

    #[test]
    fn lists_what_is_installed_and_remembers_what_is_on() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path();
        write_extension(data, "beta");
        write_extension(data, "alpha");
        // A folder whose manifest calls itself something else is not an extension of that id.
        let wrong = data.join("extensions").join("misnamed");
        std::fs::create_dir_all(&wrong).unwrap();
        std::fs::write(
            wrong.join("extension.json"),
            r#"{"id":"other","name":"Other","version":"1","api":1,"entry":["x"]}"#,
        )
        .unwrap();
        // And a broken manifest is skipped, not a reason to fail.
        let broken = data.join("extensions").join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join("extension.json"), "{ nope").unwrap();

        let ext = Extensions::load(data);
        let ids: Vec<String> = ext.installed().into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["alpha", "beta"]);
        assert!(!ext.is_enabled("alpha"));

        ext.set_enabled("alpha", true).unwrap();
        assert!(ext.is_enabled("alpha"));
        let rows = ext.rows();
        assert!(rows[0].enabled);
        assert!(!rows[1].enabled);
        assert!(ext.set_enabled("ghost", true).is_err());

        // A second load sees the saved choice.
        let again = Extensions::load(data);
        assert!(again.is_enabled("alpha"));
        assert!(!again.is_enabled("beta"));

        again.set_enabled("alpha", false).unwrap();
        assert!(!Extensions::load(data).is_enabled("alpha"));
    }

    #[test]
    fn installs_from_a_folder_and_removes_it_again() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let src = tmp.path().join("auto-sort");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("extension.json"),
            r#"{"id":"auto-sort","name":"Auto Sort","version":"1","api":1,"entry":["python","main.py"],"events":["torrent.completed"]}"#,
        )
        .unwrap();
        std::fs::write(src.join("main.py"), "print('hi')").unwrap();

        let ext = Extensions::load(&data);
        let m = ext.install_folder(&src).unwrap();
        assert_eq!(m.id, "auto-sort");
        assert_eq!(
            std::fs::read_to_string(data.join("extensions/auto-sort/main.py")).unwrap(),
            "print('hi')"
        );
        assert_eq!(ext.installed().len(), 1);
        // The same id twice is refused and the first copy stays as it was.
        assert!(ext.install_folder(&src).is_err());

        // A folder without a manifest installs nothing.
        let bad = tmp.path().join("bad");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("extension.json"), "{}").unwrap();
        assert!(ext.install_folder(&bad).is_err());
        assert!(!data.join("extensions/bad").exists());

        ext.set_enabled("auto-sort", true).unwrap();
        ext.uninstall("auto-sort").unwrap();
        assert!(!data.join("extensions/auto-sort").exists());
        assert!(!ext.is_enabled("auto-sort"));
        assert!(ext.uninstall("../escape").is_err());
    }

    #[test]
    fn installs_from_a_zip_with_a_top_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path();
        let manifest = br#"{"id":"zipped","name":"Zipped","version":"1","api":1,"entry":["x"]}"#;
        let zip = super::archive::stored(&[
            ("Zipped-main/extension.json", manifest.as_slice()),
            ("Zipped-main/run.sh", b"echo hi"),
        ]);
        let ext = Extensions::load(data);
        let m = ext.install_zip(&zip).unwrap();
        assert_eq!(m.id, "zipped");
        assert_eq!(
            std::fs::read_to_string(data.join("extensions/zipped/run.sh")).unwrap(),
            "echo hi"
        );
        assert!(!data.join("extensions/zipped/Zipped-main").exists());
        assert!(ext.install_zip(b"not a zip").is_err());
    }
}
