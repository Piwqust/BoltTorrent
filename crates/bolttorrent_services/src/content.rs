use std::{collections::HashMap, sync::Arc};

use parking_lot::Mutex;
use bolttorrent_core::TorrentRow;

use crate::state::AppState;

/// What the biggest chosen file of a torrent is: what a torrent is known by in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainFile {
    /// "video", "disk" …; "other" where the ending says nothing.
    pub content: &'static str,
    /// Its ending in small letters, without the dot; empty when it has none.
    pub ending: Arc<str>,
    /// Its place among the files of the torrent.
    pub index: usize,
}

impl MainFile {
    /// A file of this name.
    pub fn named(name: &str) -> Self {
        let ending = ending_of(name);
        MainFile { content: content_by(&ending), ending: ending.into(), index: 0 }
    }
}

impl AppState {
    /// The largest chosen file, looked for once per torrent.
    pub fn main_file(&self, t: &TorrentRow) -> MainFile {
        if t.direct.is_some() {
            // Its file has another ending while it downloads.
            return MainFile::named(&t.original_name);
        }
        self.content.get_or(&t.info_hash, || {
            let files = self.engine.files(&t.info_hash).ok()?;
            let most = files.iter().filter(|f| f.included).max_by_key(|f| f.length);
            Some(match most {
                Some(f) => MainFile { index: f.index, ..MainFile::named(f.path.last().map_or("", String::as_str)) },
                None => MainFile::named(""),
            })
        })
    }

    /// Content of the largest chosen file.
    pub fn content_hint(&self, t: &TorrentRow) -> &'static str {
        self.main_file(t).content
    }
}

fn ending_of(name: &str) -> String {
    name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

/// What a file is by its ending; for the library tiles.
fn content_by(ending: &str) -> &'static str {
    match ending {
        "mkv" | "mp4" | "avi" | "mov" | "m4v" | "webm" | "ts" | "m2ts" | "wmv" | "mpg" => "video",
        "flac" | "mp3" | "m4a" | "ogg" | "opus" | "wav" | "ape" | "aac" | "wv" | "dsf" => "audio",
        "jpg" | "jpeg" | "png" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "raw" | "tif" | "tiff"
        | "heic" | "webp" => "image",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" => "archive",
        "iso" | "img" | "vhd" | "vhdx" | "dmg" | "bin" | "mdf" => "disk",
        "pdf" | "epub" | "fb2" | "djvu" | "mobi" | "azw3" | "cbz" | "cbr" => "book",
        "exe" | "msi" | "apk" | "appimage" | "deb" | "rpm" | "pck" => "app",
        _ => "other",
    }
}

/// The main files, looked for once per torrent in its file list.
#[derive(Default)]
pub struct ContentCache(Mutex<HashMap<String, MainFile>>);

impl ContentCache {
    pub fn get_or(&self, hash: &str, compute: impl FnOnce() -> Option<MainFile>) -> MainFile {
        if let Some(c) = self.0.lock().get(hash) {
            return c.clone();
        }
        match compute() {
            Some(c) => {
                self.0.lock().insert(hash.to_owned(), c.clone());
                c
            }
            None => MainFile::named(""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_known_by_its_ending() {
        let of = |name: &str| {
            let f = MainFile::named(name);
            (f.content, f.ending.to_string())
        };
        assert_eq!(of("movie.MKV"), ("video", "mkv".to_owned()));
        assert_eq!(of("disk.iso"), ("disk", "iso".to_owned()));
        assert_eq!(of("backup-2026.tar.zst"), ("archive", "zst".to_owned()));
        assert_eq!(of("readme"), ("other", String::new()));
        assert_eq!(of(""), ("other", String::new()));
    }

    #[test]
    fn a_torrent_without_its_files_is_looked_at_again() {
        let cache = ContentCache::default();
        assert_eq!(cache.get_or("a", || None).content, "other");
        assert_eq!(cache.get_or("a", || Some(MainFile::named("a.flac"))).content, "audio");
        assert_eq!(cache.get_or("a", || panic!("it is known")).ending.as_ref(), "flac");
    }
}
