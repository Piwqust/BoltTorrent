//! `extension.json`: what an extension is called, how to start it, what events it wants and
//! which permissions it asks for. Everything is checked here, so a manifest that loaded is
//! one the host can hand to a session without looking at it again.

use anyhow::{Context as _, Result, bail};
use serde::{Deserialize, Serialize};

use crate::protocol::{API_VERSION, EVENTS, Permission};

/// The file an extension's folder holds.
pub const MANIFEST_FILE: &str = "extension.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Manifest {
    /// The folder's name. Lowercase letters, digits, `-` and `_`, so the folder and the id
    /// read the same on every system.
    pub id: String,
    pub name: String,
    pub version: String,
    /// The protocol version the extension speaks (`API_VERSION`).
    pub api: u32,
    /// The program and its arguments, started in the extension's folder.
    pub entry: Vec<String>,
    /// The events it subscribes to (`EVENTS`).
    #[serde(default)]
    pub events: Vec<String>,
    /// Actions it adds to a torrent's menu.
    #[serde(default)]
    pub commands: Vec<Command>,
    /// What it may do to the host.
    #[serde(default)]
    pub permissions: Vec<Permission>,
}

/// One action in a torrent's menu; choosing it sends `command` with `id` to the extension.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub id: String,
    pub title: String,
}

impl Manifest {
    /// Reads the text of an `extension.json` and checks it.
    pub fn parse(text: &str) -> Result<Self> {
        let m: Manifest = serde_json::from_str(text).context("extension.json is not valid JSON")?;
        m.check()?;
        Ok(m)
    }

    /// Reads `dir/extension.json`.
    pub fn load(dir: &std::path::Path) -> Result<Self> {
        let path = dir.join(MANIFEST_FILE);
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("in {}", path.display()))
    }

    /// Everything a host would trip over later, said now with the field's name.
    pub fn check(&self) -> Result<()> {
        if !valid_id(&self.id) {
            bail!(
                "id {:?} must be lowercase letters, digits, '-' or '_', starting with a letter or digit",
                self.id
            );
        }
        if self.name.trim().is_empty() {
            bail!("name is empty");
        }
        if self.version.trim().is_empty() {
            bail!("version is empty");
        }
        if self.api != API_VERSION {
            bail!(
                "speaks api {} but this BoltTorrent speaks api {API_VERSION}",
                self.api
            );
        }
        if self.entry.first().is_none_or(|p| p.trim().is_empty()) {
            bail!("entry is empty");
        }
        let mut seen_events = Vec::new();
        for event in &self.events {
            if !EVENTS.contains(&event.as_str()) {
                bail!("unknown event {event:?}");
            }
            if seen_events.contains(&event) {
                bail!("event {event:?} is listed twice");
            }
            seen_events.push(event);
        }
        let mut seen_commands: Vec<&str> = Vec::new();
        for command in &self.commands {
            if !valid_id(&command.id) {
                bail!("command id {:?} is not a valid id", command.id);
            }
            if command.title.trim().is_empty() {
                bail!("command {:?} has no title", command.id);
            }
            if seen_commands.contains(&command.id.as_str()) {
                bail!("command {:?} is listed twice", command.id);
            }
            seen_commands.push(&command.id);
        }
        Ok(())
    }

    pub fn subscribes(&self, event: &str) -> bool {
        self.events.iter().any(|e| e == event)
    }

    pub fn may(&self, permission: Permission) -> bool {
        self.permissions.contains(&permission)
    }
}

/// A folder name and an id at once: lowercase ASCII letters, digits, `-` and `_`, not starting
/// with a separator.
pub fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    let first = chars.next();
    matches!(first, Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{
        "id": "auto-sort",
        "name": "Auto Sort",
        "version": "0.1.0",
        "api": 1,
        "entry": ["python", "main.py"],
        "events": ["torrent.completed", "torrent.removed"],
        "commands": [{"id": "sort-now", "title": "Auto Sort Now"}],
        "permissions": ["torrent.read", "torrent.modify", "notify"]
    }"#;

    #[test]
    fn reads_a_manifest() {
        let m = Manifest::parse(GOOD).unwrap();
        assert_eq!(m.id, "auto-sort");
        assert!(m.subscribes("torrent.completed"));
        assert!(!m.subscribes("torrent.added"));
        assert!(m.may(Permission::TorrentRead));
        assert!(m.may(Permission::TorrentModify));
        assert!(m.may(Permission::Notify));
        assert_eq!(m.commands[0].title, "Auto Sort Now");
    }

    #[test]
    fn optional_lists_may_be_left_out() {
        let m = Manifest::parse(r#"{"id":"a","name":"A","version":"1","api":1,"entry":["a.exe"]}"#)
            .unwrap();
        assert!(m.events.is_empty());
        assert!(m.commands.is_empty());
        assert!(m.permissions.is_empty());
    }

    fn refused(text: &str, says: &str) {
        let e = Manifest::parse(text).unwrap_err();
        let all = format!("{e:#}");
        assert!(all.contains(says), "{all}");
    }

    #[test]
    fn refuses_what_the_host_cannot_keep() {
        refused(
            r#"{"id":"Auto Sort","name":"A","version":"1","api":1,"entry":["a"]}"#,
            "id",
        );
        refused(
            r#"{"id":"../escape","name":"A","version":"1","api":1,"entry":["a"]}"#,
            "id",
        );
        refused(
            r#"{"id":"a","name":"","version":"1","api":1,"entry":["a"]}"#,
            "name",
        );
        refused(
            r#"{"id":"a","name":"A","version":"1","api":2,"entry":["a"]}"#,
            "speaks api 2",
        );
        refused(
            r#"{"id":"a","name":"A","version":"1","api":1,"entry":[]}"#,
            "entry",
        );
        refused(
            r#"{"id":"a","name":"A","version":"1","api":1,"entry":["a"],"events":["torrent.exploded"]}"#,
            "unknown event",
        );
        refused(
            r#"{"id":"a","name":"A","version":"1","api":1,"entry":["a"],"events":["torrent.added","torrent.added"]}"#,
            "twice",
        );
        refused(
            r#"{"id":"a","name":"A","version":"1","api":1,"entry":["a"],"commands":[{"id":"Go Now","title":"Go"}]}"#,
            "command id",
        );
        refused(
            r#"{"id":"a","name":"A","version":"1","api":1,"entry":["a"],"permissions":["root"]}"#,
            "unknown variant",
        );
        refused("{ not json", "JSON");
    }
}
