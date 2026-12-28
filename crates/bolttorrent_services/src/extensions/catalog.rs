//! What the Plugins page shows as cards: extensions BoltTorrent knows of. The bundled ones are
//! installed without the network; an entry with `url` is a .zip fetched from there.

use bolttorrent_extensions::Permission;
use serde::{Deserialize, Serialize};

/// One card of the Plugins page.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    #[serde(default)]
    pub author: String,
    /// The events it subscribes to.
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<Permission>,
    /// Built into BoltTorrent: installed without a link.
    #[serde(default)]
    pub bundled: bool,
    /// Else the .zip to fetch.
    #[serde(default)]
    pub url: Option<String>,
}

fn entry(
    id: &str,
    name: &str,
    description: &str,
    events: &[&str],
    permissions: &[Permission],
) -> CatalogEntry {
    CatalogEntry {
        id: id.to_owned(),
        name: name.to_owned(),
        version: "0.1.0".to_owned(),
        description: description.to_owned(),
        author: "BoltTorrent".to_owned(),
        events: events.iter().map(|e| (*e).to_owned()).collect(),
        permissions: permissions.to_vec(),
        bundled: true,
        url: None,
    }
}

/// The extensions on offer, in the order the page shows them.
pub fn catalog() -> Vec<CatalogEntry> {
    vec![
        entry(
            "auto-sort",
            "Auto Sort",
            "Files a finished download under Linux, Films or Books by what its name says, and tells you where it went.",
            &["torrent.completed"],
            &[Permission::TorrentModify, Permission::Notify],
        ),
        entry(
            "notify-done",
            "Notify on complete",
            "A desktop notification whenever a download finishes.",
            &["torrent.completed"],
            &[Permission::Notify],
        ),
    ]
}

/// The files of a bundled extension: `extension.json` and `main.py`.
pub fn bundled(id: &str) -> Option<Vec<(String, Vec<u8>)>> {
    let pair = |a: &[u8], b: &[u8]| {
        Some(vec![
            ("extension.json".to_owned(), a.to_vec()),
            ("main.py".to_owned(), b.to_vec()),
        ])
    };
    match id {
        "auto-sort" => pair(
            include_bytes!("bundled/auto-sort/extension.json"),
            include_bytes!("bundled/auto-sort/main.py"),
        ),
        "notify-done" => pair(
            include_bytes!("bundled/notify-done/extension.json"),
            include_bytes!("bundled/notify-done/main.py"),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_a_manifest_that_agrees_with_it() {
        for e in catalog() {
            assert!(e.bundled, "{}", e.id);
            let files = bundled(&e.id).unwrap();
            let text = std::str::from_utf8(
                &files.iter().find(|(n, _)| n == "extension.json").unwrap().1,
            )
            .unwrap();
            let m = bolttorrent_extensions::Manifest::parse(text).unwrap();
            assert_eq!(m.id, e.id);
            assert_eq!(m.name, e.name);
            assert_eq!(m.version, e.version);
            assert_eq!(m.events, e.events);
            assert_eq!(m.permissions, e.permissions);
        }
    }
}
