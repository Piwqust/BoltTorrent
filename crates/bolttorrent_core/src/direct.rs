//! Direct downloads (issue #46): an http(s) link to a file, not to a .torrent. Each is a row of
//! the list beside the torrents ([`TorrentRow::direct`](crate::TorrentRow)) with an id that looks
//! like an info hash, so every command that takes one finds it.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use reqwest::header::{self, HeaderMap};
use serde::{Deserialize, Serialize};

use crate::{disk::name_units, store::PauseReason};

mod spans;
pub(crate) use spans::{Runs, Spans, share_out};

/// What the list says of a direct download beside what every row says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirectRow {
    /// Only the host: an address may carry a personal key. The whole link is
    /// `Engine::magnet_link`'s answer.
    pub host: String,
    /// The server said how large the file is. Until then `total_bytes` is 0 and there is no
    /// percent and no time left to tell.
    pub size_known: bool,
    /// The server sends the rest of a file: a pause keeps what is here. Otherwise going on
    /// starts it over.
    pub resumes: bool,
    /// It failed and is asked again by itself.
    pub retry: Option<DirectRetry>,
    /// Connections that bring it now (issue #226).
    pub connections: u32,
    /// It came with a sign-in, which is kept in memory only and is gone: a fresh one is needed to go on.
    pub needs_sign_in: bool,
    /// A video from a page (issue #227), which yt-dlp brings.
    pub video: bool,
}

/// A direct download between two tries; its state is still "downloading".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectRetry {
    pub in_secs: u64,
    /// Failed tries in a row so far.
    pub tries: u32,
    /// Why the last one failed.
    pub why: String,
}

/// What a link gives, as the add dialog shows it before anything is downloaded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DirectLook {
    pub host: String,
    pub size_known: bool,
    pub resumes: bool,
    /// The ways to have the video of a page (issue #227); `Preview::name` and the size are those of the first.
    pub video: Option<crate::video::VideoLook>,
}

/// What another link would give for a download that is not whole yet ("Use a new link", issue #226).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLink {
    pub host: String,
    /// How large the file behind it is, when the server says so.
    pub total: Option<u64>,
    /// How large the file of the download is, when its server said so.
    pub had: Option<u64>,
    /// What is on the disk of it.
    pub here: u64,
    pub fits: Fits,
}

/// Whether a download can go on from another link with what it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fits {
    /// Nothing is here yet, so nothing can be lost.
    Fresh,
    /// The same size, and no sign that it is another file.
    Same,
    /// A size is not known: nobody can tell.
    Unknown,
    /// The same size and no ETag to compare, but the times of the last change differ. Mirrors do that with the
    /// same file, and so does a new version of it.
    OtherDate,
    /// The size is the same and the ETag is not.
    OtherVersion,
    OtherSize,
    /// This server sends a file only whole.
    OnlyWhole,
}

impl Fits {
    pub fn goes_on(self) -> bool {
        matches!(self, Self::Fresh | Self::Same | Self::Unknown | Self::OtherDate)
    }

    /// Nothing can be lost and nothing speaks against it.
    pub fn is_sure(self) -> bool {
        matches!(self, Self::Fresh | Self::Same)
    }

    /// Whether the download may go on when somebody agreed to `seen` and it is this now.
    pub fn is_as_good_as(self, seen: Self) -> bool {
        self.is_sure() || self.goes_on() && self == seen
    }

    pub(crate) fn of(d: &Direct, said: &Said) -> Self {
        let differ = |a: &Option<String>, b: &Option<String>| matches!((a, b), (Some(a), Some(b)) if a != b);
        match (d.total, said.total) {
            _ if d.here() == 0 => Self::Fresh,
            (Some(had), Some(new)) if had != new => Self::OtherSize,
            (_, Some(new)) if new < Spans::of(d.have, &d.parts).end() => Self::OtherSize,
            _ if differ(&d.etag, &said.etag) => Self::OtherVersion,
            // All of it is here, and only its name is missing (`try_once`).
            _ if d.total == Some(d.have) => Self::Same,
            _ if !said.resumes => Self::OnlyWhole,
            // Where the tags are the same the times say nothing.
            (Some(_), Some(_)) if (d.etag.is_none() || said.etag.is_none()) && differ(&d.modified, &said.modified) => Self::OtherDate,
            (Some(_), Some(_)) => Self::Same,
            _ => Self::Unknown,
        }
    }
}

/// One direct download as `direct.json` keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Direct {
    pub id: String,
    pub url: String,
    /// The file's name in `folder`; while it downloads it has `ending` after it.
    pub name: String,
    pub folder: PathBuf,
    pub ending: String,
    pub added_unix: u64,
    #[serde(default)]
    pub finished_unix: Option<u64>,
    /// None: the server did not say.
    #[serde(default)]
    pub total: Option<u64>,
    /// Bytes on the disk for certain (flushed): what is after them in the file is dropped when it
    /// goes on, for a power cut can leave zeros there.
    #[serde(default)]
    pub have: u64,
    /// Parts behind `have`, `[from, to)`, on the disk for certain too: several connections brought
    /// them (issue #226). A version before that reads `have` only and gets the rest again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<(u64, u64)>,
    /// Everything received, what was thrown away too.
    #[serde(default)]
    pub fetched: u64,
    /// What says that the rest is of the same file (`If-Range`).
    #[serde(default)]
    pub etag: Option<String>,
    #[serde(default)]
    pub modified: Option<String>,
    #[serde(default)]
    pub resumes: bool,
    /// `Manual` or `DiskGuard`; the session's pause is the session's own.
    #[serde(default)]
    pub paused: Option<PauseReason>,
    #[serde(default)]
    pub paused_with_all: bool,
    #[serde(default)]
    pub forced: bool,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub display_name: Option<String>,
    /// It stopped and does not go on by itself.
    #[serde(default)]
    pub error: Option<String>,
    /// Its link came with a sign-in (`copied.rs`). Only that it did: the sign-in itself is never written down.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub signed: bool,
    /// A video from the page at `url` (issue #227). A version without this field sees a download that stopped with
    /// `video::OLD_VERSION` (`save`), so it asks nobody for the page as a file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video: Option<crate::video::VideoPick>,
}

impl Direct {
    pub fn shown_name(&self) -> &str {
        self.display_name.as_deref().unwrap_or(&self.name)
    }

    pub fn file(&self) -> PathBuf {
        self.folder.join(&self.name)
    }

    /// It is a video from a page, or was one before a version that does not know of them saved the list: that one drops
    /// `video` and hands `ending` on.
    pub fn is_video(&self) -> bool {
        self.video.is_some() || crate::video::is_parts_ending(&self.ending)
    }

    /// The file while it downloads; of a video the folder its parts are in, whose name `ending` has after a dot
    /// (`video::new_ending`). None: nothing on the disk is its part. Without an ending that would be the folder of
    /// somebody's downloads, or a file there that has the name this one is to get.
    pub fn part(&self) -> Option<PathBuf> {
        if self.ending.is_empty() && self.finished_unix.is_none() {
            return None;
        }
        if !self.is_video() {
            return Some(self.folder.join(format!("{}{}", self.name, self.ending)));
        }
        let name = self.ending.strip_prefix('.').filter(|_| crate::video::is_parts_ending(&self.ending))?;
        Some(self.folder.join(name))
    }

    /// It downloads as soon as there is a place for it.
    pub fn runs(&self) -> bool {
        self.finished_unix.is_none() && self.paused.is_none() && self.error.is_none()
    }

    /// Whether `link`, which has no password in it (`SignedLink`), is where it comes from. A version up to 2.9.5
    /// saved the address with one.
    pub fn is_from(&self, link: &str) -> bool {
        self.url == link || self.url.contains('@') && crate::SignedLink::from(&self.url).url == link
    }

    pub fn start_over(&mut self) {
        self.have = 0;
        self.parts.clear();
        self.etag = None;
        self.modified = None;
    }

    pub fn host(&self) -> String {
        host(&self.url)
    }

    /// Bytes on the disk, the parts behind the beginning too.
    pub fn here(&self) -> u64 {
        Spans::of(self.have, &self.parts).bytes()
    }

    /// What names this version of the file on its server.
    pub fn version(&self) -> Option<&str> {
        self.etag.as_deref().or(self.modified.as_deref())
    }

    /// The answer is of another file for certain.
    pub fn is_another(&self, said: &Said) -> bool {
        let differ = |a: &Option<String>, b: &Option<String>| matches!((a, b), (Some(a), Some(b)) if a != b);
        // The times count where the tags cannot be compared.
        let by_time = (self.etag.is_none() || said.etag.is_none()) && differ(&self.modified, &said.modified);
        matches!((self.total, said.total), (Some(a), Some(b)) if a != b) || differ(&self.etag, &said.etag) || by_time
    }

    /// The answer names the same version. One that names none cannot be told from another.
    pub fn is_version_of(&self, said: &Said) -> bool {
        match &self.etag {
            Some(tag) => said.etag.as_ref() == Some(tag),
            None => self.modified.is_some() && said.modified == self.modified,
        }
    }
}

/// The downloads that may run now, in the order of the list: the forced ones, and as many others
/// as there are places.
pub(crate) fn wanted(list: &[Direct], places: u32) -> Vec<String> {
    let mut left = places;
    let mut out = Vec::new();
    for d in list.iter().filter(|d| d.runs()) {
        if !d.forced {
            if left == 0 {
                continue;
            }
            left -= 1;
        }
        out.push(d.id.clone());
    }
    out
}

#[derive(Default, Serialize, Deserialize)]
struct File {
    #[serde(default)]
    downloads: Vec<Direct>,
}

/// The saved list. A file that cannot be read never stops the start: the copy of the save before
/// it is taken, and what was damaged is kept beside it.
pub(crate) fn load(path: &Path) -> Vec<Direct> {
    let read = |p: &Path| -> anyhow::Result<Option<File>> {
        match std::fs::read(p) {
            Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    };
    let e = match read(path) {
        Ok(file) => return of_ours(file),
        Err(e) => e,
    };
    let aside = path.with_extension("json.damaged");
    tracing::error!("{} is damaged ({e:#}); it is kept as {}", path.display(), aside.display());
    if let Err(e) = std::fs::copy(path, &aside) {
        tracing::error!("Could not keep {}: {e}", aside.display());
    }
    match read(&path.with_extension("json.bak")) {
        Ok(file) => of_ours(file),
        Err(_) => Vec::new(),
    }
}

/// What `save` says to an older version is none of this one's errors.
fn of_ours(file: Option<File>) -> Vec<Direct> {
    let mut list = file.unwrap_or_default().downloads;
    for d in list.iter_mut().filter(|d| d.video.is_some() && d.error.as_deref().is_some_and(crate::video::is_old_version)) {
        d.error = None;
    }
    list
}

pub(crate) fn save(path: &Path, list: &[Direct]) -> anyhow::Result<()> {
    let mut downloads = list.to_vec();
    for d in downloads.iter_mut().filter(|d| d.video.is_some() && d.finished_unix.is_none() && d.error.is_none()) {
        d.error = Some(crate::video::OLD_VERSION.to_owned());
    }
    crate::store::save_json_with_backup(path, &File { downloads })
}

/// An id in the form of an info hash, the same for the same link.
pub fn id_of(url: &str) -> String {
    let fnv = |seed: u64| {
        let step = |h: u64, b: &u8| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        url.as_bytes().iter().fold(0xcbf2_9ce4_8422_2325 ^ seed, step)
    };
    let all = format!("{:016x}{:016x}{:016x}", fnv(0), fnv(0x9e37_79b9), fnv(0x7f4a_7c15));
    all[..40].to_owned()
}

/// The same, and no other download's: one that took a new link keeps the id of its first.
pub(crate) fn free_id(list: &[Direct], url: &str) -> String {
    let mut id = id_of(url);
    while list.iter().any(|d| d.id == id) {
        id = id_of(&id);
    }
    id
}

/// Only the host of a link: the rest can hold a personal key.
pub(crate) fn host(url: &str) -> String {
    let parsed = url::Url::parse(url).ok();
    parsed.and_then(|u| u.host_str().map(str::to_owned)).unwrap_or_default()
}

/// What the headers of an answer say of its file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Said {
    pub name: String,
    pub total: Option<u64>,
    pub resumes: bool,
    /// Not a file but a page to look at: a download that needs a sign-in answers so, too.
    pub page: bool,
    pub etag: Option<String>,
    pub modified: Option<String>,
}

impl Said {
    /// `status` 200 or 206; `url`: where the redirects led.
    pub fn of(status: u16, headers: &HeaderMap, url: &url::Url) -> Self {
        let text = |name: header::HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
        let kind = text(header::CONTENT_TYPE)
            .and_then(|t| t.split(';').next())
            .map(|t| t.trim().to_ascii_lowercase())
            .unwrap_or_default();
        let disposition = headers.get(header::CONTENT_DISPOSITION).map(|v| latin_or_utf8(v.as_bytes()));
        let attached = disposition.as_deref().is_some_and(|d| {
            d.trim_start().to_ascii_lowercase().starts_with("attachment") || filename_in(d).is_some()
        });
        let length = text(header::CONTENT_LENGTH).and_then(|l| l.trim().parse().ok());
        let (total, resumes) = if status == 206 {
            (range_of(headers).and_then(|(_, total)| total), true)
        } else {
            let takes = text(header::ACCEPT_RANGES).is_some_and(|r| r.trim().eq_ignore_ascii_case("bytes"));
            (length, takes)
        };
        Self {
            name: file_name(disposition.as_deref(), url, &kind),
            total,
            resumes,
            page: matches!(kind.as_str(), "text/html" | "application/xhtml+xml") && !attached,
            // A weak one says only that the two look alike, not that the bytes are the same.
            etag: text(header::ETAG).filter(|e| !e.starts_with("W/")).map(str::to_owned),
            modified: text(header::LAST_MODIFIED).map(str::to_owned),
        }
    }
}

/// `Content-Range: bytes 100-199/200`: where the answer starts and how large the whole file is.
pub(crate) fn range_of(headers: &HeaderMap) -> Option<(u64, Option<u64>)> {
    let text = headers.get(header::CONTENT_RANGE)?.to_str().ok()?;
    let (range, total) = text.trim().strip_prefix("bytes")?.trim().split_once('/')?;
    let start = range.split_once('-')?.0.trim().parse().ok()?;
    Some((start, total.trim().parse().ok()))
}

/// The last byte of such a part, when the server names it.
pub(crate) fn range_end(headers: &HeaderMap) -> Option<u64> {
    let text = headers.get(header::CONTENT_RANGE)?.to_str().ok()?;
    text.split_once('/')?.0.split_once('-')?.1.trim().parse().ok()
}

/// How large the file is, by the refusal of a part that lies behind its end: `bytes */200`.
pub(crate) fn size_when_refused(headers: &HeaderMap) -> Option<u64> {
    headers.get(header::CONTENT_RANGE)?.to_str().ok()?.trim().strip_prefix("bytes")?.trim().strip_prefix("*/")?.trim().parse().ok()
}

/// The bytes a .torrent starts with: a dictionary whose first key is a string.
pub(crate) fn looks_like_torrent(start: &[u8]) -> bool {
    start.first() == Some(&b'd') && start.get(1).is_some_and(u8::is_ascii_digit)
}

pub(crate) fn looks_like_page(start: &[u8]) -> bool {
    let start = String::from_utf8_lossy(&start[..start.len().min(256)]).trim_start().to_ascii_lowercase();
    let start = start.trim_start_matches('\u{feff}');
    start.starts_with("<!doctype html") || start.starts_with("<html")
}

fn latin_or_utf8(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    }
}

/// `%D0%BC` as the letters it stands for; None when they are no UTF-8.
fn unescape(text: &str) -> Option<String> {
    String::from_utf8(unescape_bytes(text)).ok()
}

pub(crate) fn unescape_bytes(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |at: usize| bytes.get(at).and_then(|&b| char::from(b).to_digit(16));
        if bytes[i] == b'%' && let (Some(a), Some(b)) = (hex(i + 1), hex(i + 2)) {
            out.push((a * 16 + b) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// The name in a Content-Disposition: `filename*` (RFC 5987) before `filename`.
fn filename_in(disposition: &str) -> Option<String> {
    let mut plain = None;
    for (key, value) in parameters(disposition) {
        match key.as_str() {
            "filename*" => {
                let mut parts = value.splitn(3, '\'');
                let (charset, _, name) = (parts.next()?, parts.next(), parts.next());
                let name = name.and_then(|n| {
                    if charset.eq_ignore_ascii_case("utf-8") { unescape(n) } else { None }
                });
                if let Some(name) = name.filter(|n| !n.trim().is_empty()) {
                    return Some(name);
                }
            }
            // Servers escape it like an address, and browsers take that back.
            "filename" => plain = Some(unescape(&value).unwrap_or(value)),
            _ => {}
        }
    }
    plain.filter(|n| !n.trim().is_empty())
}

/// The `key=value` parts of a header; a value in quotes may hold `;` and `\"`.
fn parameters(header: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut parts = vec![String::new()];
    let (mut quoted, mut escaped) = (false, false);
    for c in header.chars() {
        let part = parts.last_mut().expect("never empty");
        match c {
            _ if escaped => {
                part.push(c);
                escaped = false;
            }
            // A bare path from an old server ("C:\file.zip") is no escape.
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ';' if !quoted => parts.push(String::new()),
            c => part.push(c),
        }
    }
    for part in parts {
        if let Some((key, value)) = part.split_once('=') {
            out.push((key.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    out
}

/// The name the file gets: what the server calls it, or the last part of the address.
fn file_name(disposition: Option<&str>, url: &url::Url, kind: &str) -> String {
    let given = disposition.and_then(filename_in);
    let named = given.or_else(|| {
        let last = url.path_segments()?.rfind(|s| !s.is_empty())?;
        Some(unescape(last).unwrap_or_else(|| last.to_owned()))
    });
    let mut name = named.map(|n| clean_name(&n)).filter(|n| !n.is_empty()).unwrap_or_else(|| "download".to_owned());
    if !name.contains('.') && let Some(ending) = ending_of(kind) {
        name.push_str(ending);
    }
    name
}

/// The endings of the kinds people download, for an address like `/get?id=5`.
fn ending_of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "application/zip" => ".zip",
        "application/x-7z-compressed" => ".7z",
        "application/vnd.rar" | "application/x-rar-compressed" => ".rar",
        "application/gzip" => ".gz",
        "application/pdf" => ".pdf",
        "application/epub+zip" => ".epub",
        "application/x-iso9660-image" => ".iso",
        "application/x-apple-diskimage" => ".dmg",
        "video/mp4" => ".mp4",
        "video/x-matroska" => ".mkv",
        "video/webm" => ".webm",
        "audio/mpeg" => ".mp3",
        "audio/flac" => ".flac",
        "image/jpeg" => ".jpg",
        "image/png" => ".png",
        "text/plain" => ".txt",
        _ => return None,
    })
}

/// A name that is fine on every system, made of one from the network: never a path, no
/// characters Windows refuses, none that turn the text around to hide what kind of file it is.
pub(crate) fn clean_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let turns = |c: char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let mut out: String = last
        .chars()
        .filter(|&c| !turns(c))
        .map(|c| if c.is_control() || ":*?\"<>|".contains(c) { '_' } else { c })
        .collect();
    out = out.trim().trim_end_matches(['.', ' ']).to_owned();
    if name_units(&out) > LONGEST_NAME {
        let (stem, ending) = split_ending(&out);
        let ending = if name_units(ending) < 16 { ending.to_owned() } else { String::new() };
        let mut room = LONGEST_NAME - name_units(&ending);
        let mut short: String = stem
            .chars()
            .take_while(|c| match room.checked_sub(name_units(c.encode_utf8(&mut [0; 4]))) {
                Some(left) => {
                    room = left;
                    true
                }
                None => false,
            })
            .collect();
        short.truncate(short.trim_end_matches(['.', ' ']).len());
        out = short + &ending;
    }
    match crate::adding::folder_name_problem(&out) {
        None if crate::disk::is_ours(&out) => format!("_{out}"),
        None => out,
        // A device's name (CON, NUL.txt) or the ending of unfinished files.
        Some(crate::adding::FolderNameProblem::Device) => format!("_{out}"),
        Some(crate::adding::FolderNameProblem::Unfinished) => format!("{out}_"),
        Some(_) => String::new(),
    }
}

/// Room is left for the ending of an unfinished file and for " (2)".
const LONGEST_NAME: usize = 200;

/// "film.mkv" → ("film", ".mkv").
fn split_ending(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    }
}

/// `name`, or "name (2).ext" and on while it is taken.
pub(crate) fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ending) = split_ending(name);
    (2..)
        .map(|n| format!("{stem} ({n}){ending}"))
        .find(|n| !taken(n))
        .expect("numbers do not end")
}

/// Failed tries in a row, none of which brought a byte, before it stops and says why.
pub(crate) const MOST_TRIES: u32 = 10;

/// How long it waits after so many failed tries in a row; `asked`: what the server asked for.
pub(crate) fn wait_after(tries: u32, asked: Option<Duration>) -> Duration {
    const LONGEST: Duration = Duration::from_secs(300);
    let own = Duration::from_secs(5).saturating_mul(1 << tries.saturating_sub(1).min(10));
    own.max(asked.unwrap_or_default()).min(LONGEST)
}

/// Why a server that answered with an error does not give the file, and whether asking again may
/// help.
pub(crate) fn refusal(status: u16) -> (String, bool) {
    match status {
        404 | 410 => (format!("The server has no such file any more (HTTP {status})"), false),
        401 | 402 | 403 | 407 | 451 => (
            format!("The server refused the file (HTTP {status}). The link may have expired or need a sign-in"),
            false,
        ),
        408 | 425 | 429 | 500..=599 => (format!("The server is busy or has a problem (HTTP {status})"), true),
        _ => (format!("The server answered with HTTP status {status}"), false),
    }
}

pub(crate) const SIGN_IN_GONE: &str =
    "The sign-in of this link was not saved and is gone. Give it once more with a new link, as the request copied in the browser as cURL or as the address with the name and password in it";

pub(crate) const PAGE_NOW: &str =
    "The link opens a web page now, not the file. It may have expired or need a sign-in";

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(list: &[(&str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in list {
            let name = header::HeaderName::from_bytes(k.as_bytes()).unwrap();
            h.insert(name, header::HeaderValue::from_bytes(v.as_bytes()).unwrap());
        }
        h
    }

    fn named(url: &str, list: &[(&str, &str)]) -> String {
        Said::of(200, &headers(list), &url::Url::parse(url).unwrap()).name
    }

    #[test]
    fn the_name_comes_from_the_server_or_the_address() {
        let cd = "content-disposition";
        assert_eq!(named("https://h/a/file.zip?x=1", &[]), "file.zip");
        assert_eq!(named("https://h/%D0%BC%D0%B8%D1%80.pdf", &[]), "мир.pdf");
        assert_eq!(named("https://h/get", &[(cd, "attachment; filename=\"a; b.zip\"")]), "a; b.zip");
        assert_eq!(
            named("https://h/get", &[(cd, "attachment; filename=\"x.zip\"; filename*=UTF-8''%D0%BC.zip")]),
            "м.zip"
        );
        assert_eq!(named("https://h/get", &[(cd, "attachment; filename=мир.zip")]), "мир.zip");
        assert_eq!(named("https://h/get", &[(cd, "attachment; filename=My%20file.zip")]), "My file.zip");
        assert_eq!(named("https://h/", &[]), "download");
        assert_eq!(named("https://h/get?id=5", &[("content-type", "application/pdf; q=1")]), "get.pdf");
    }

    /// A name from the network never leaves the folder, and never looks like another kind of file.
    #[test]
    fn a_name_from_the_network_is_only_a_name() {
        let cd = |v: &str| named("https://h/get", &[("content-disposition", v)]);
        assert_eq!(cd("attachment; filename=\"../../evil.exe\""), "evil.exe");
        assert_eq!(cd("attachment; filename*=UTF-8''..%5C..%5Cevil.exe"), "evil.exe");
        assert_eq!(clean_name("C:\\Windows\\a.dll"), "a.dll");
        assert_eq!(clean_name("photo\u{202e}gpj.exe"), "photogpj.exe");
        assert_eq!(clean_name("a:b*c?.txt"), "a_b_c_.txt");
        assert_eq!(clean_name("name. . "), "name");
        assert_eq!(clean_name("NUL.txt"), "_NUL.txt");
        assert_eq!(clean_name(".BoltTorrent-parts. "), "_.BoltTorrent-parts");
        assert_eq!(clean_name("a.!qB"), "a.!qB_");
        assert_eq!(clean_name(".."), "");
        let long = clean_name(&format!("{}.mkv", "ж".repeat(400)));
        assert!(long.ends_with(".mkv") && name_units(&long) <= LONGEST_NAME, "{long}");
        for name in ["a:b", "NUL", "x.!qB", "tail. ", "ok.zip"] {
            assert_eq!(crate::adding::folder_name_problem(&clean_name(name)), None, "{name}");
        }
    }

    #[test]
    fn a_page_is_no_file_unless_it_is_sent_as_one() {
        let url = url::Url::parse("https://h/x").unwrap();
        let page = |list: &[(&str, &str)]| Said::of(200, &headers(list), &url).page;
        assert!(page(&[("content-type", "text/html; charset=utf-8")]));
        assert!(!page(&[("content-type", "text/html"), ("content-disposition", "attachment")]));
        assert!(!page(&[("content-type", "application/zip")]));
        assert!(!page(&[]));
        assert!(looks_like_page(b"\n <!DOCTYPE html><p>"));
        assert!(!looks_like_page(b"PK\x03\x04"));
        assert!(looks_like_torrent(b"d8:announce"));
        assert!(!looks_like_torrent(b"data,more"));
    }

    #[test]
    fn sizes_and_ranges() {
        let url = url::Url::parse("https://h/x").unwrap();
        let whole = Said::of(200, &headers(&[("content-length", "10"), ("accept-ranges", "bytes")]), &url);
        assert_eq!((whole.total, whole.resumes), (Some(10), true));
        let part = Said::of(206, &headers(&[("content-length", "6"), ("content-range", "bytes 4-9/10")]), &url);
        assert_eq!((part.total, part.resumes), (Some(10), true));
        assert_eq!(range_of(&headers(&[("content-range", "bytes 4-9/*")])), Some((4, None)));
        assert_eq!(range_end(&headers(&[("content-range", "bytes 4-9/10")])), Some(9));
        assert_eq!(size_when_refused(&headers(&[("content-range", "bytes */10")])), Some(10));
        assert_eq!(size_when_refused(&headers(&[("content-range", "bytes 4-9/10")])), None);
        let weak = Said::of(200, &headers(&[("etag", "W/\"a\"")]), &url);
        assert_eq!((weak.etag, weak.total, weak.resumes), (None, None, false));
    }

    #[test]
    fn another_link_fits_by_its_size_and_its_etag() {
        let d = Direct { total: Some(100), have: 40, etag: Some("\"a\"".into()), ..one("a") };
        let said = Said { total: Some(100), resumes: true, ..Said::default() };
        let tagged = |t: &str| Said { etag: Some(t.into()), ..said.clone() };
        assert_eq!(Fits::of(&d, &said), Fits::Same, "the size alone, where there is no ETag");
        assert_eq!(Fits::of(&d, &tagged("\"a\"")), Fits::Same);
        assert_eq!(Fits::of(&d, &tagged("\"b\"")), Fits::OtherVersion);
        assert_eq!(Fits::of(&d, &Said { total: Some(99), ..tagged("\"a\"") }), Fits::OtherSize);
        assert_eq!(Fits::of(&d, &Said { total: None, ..said.clone() }), Fits::Unknown);
        assert_eq!(Fits::of(&d, &Said { resumes: false, ..said.clone() }), Fits::OnlyWhole);
        let dated = |at: &str| Said { modified: Some(at.into()), ..said.clone() };
        let old = Direct { modified: Some("Mon".into()), ..d.clone() };
        assert_eq!(Fits::of(&old, &dated("Tue")), Fits::OtherDate);
        assert_eq!(Fits::of(&old, &dated("Mon")), Fits::Same);
        assert_eq!(Fits::of(&d, &dated("Tue")), Fits::Same, "only one of the two is known");
        assert_eq!(Fits::of(&old, &Said { modified: Some("Tue".into()), ..tagged("\"a\"") }), Fits::Same, "the tags say it");
        let whole = Direct { have: 100, ..d.clone() };
        assert_eq!(Fits::of(&whole, &Said { resumes: false, ..said.clone() }), Fits::Same, "nothing is asked for any more");
        assert_eq!(Fits::of(&whole, &tagged("\"b\"")), Fits::OtherVersion);
        // What somebody agreed to is no yes to something worse.
        assert!(Fits::Same.is_as_good_as(Fits::Unknown) && Fits::OtherDate.is_as_good_as(Fits::OtherDate));
        assert!(!Fits::OtherDate.is_as_good_as(Fits::Same) && !Fits::OtherDate.is_as_good_as(Fits::Unknown));
        assert!(!Fits::OtherVersion.is_as_good_as(Fits::OtherVersion));
        let unsaid = Direct { total: None, etag: None, ..d.clone() };
        assert_eq!(Fits::of(&unsaid, &said), Fits::Unknown);
        assert_eq!(Fits::of(&unsaid, &Said { total: Some(39), ..said.clone() }), Fits::OtherSize, "less than is here");
        assert_eq!(Fits::of(&Direct { have: 0, ..d }, &Said::default()), Fits::Fresh);
    }

    fn one(id: &str) -> Direct {
        Direct {
            id: id.into(),
            url: "https://h/x".into(),
            name: "x".into(),
            folder: PathBuf::new(),
            ending: ".!qB".into(),
            added_unix: 0,
            finished_unix: None,
            total: None,
            have: 0,
            parts: Vec::new(),
            fetched: 0,
            etag: None,
            modified: None,
            resumes: false,
            paused: None,
            paused_with_all: false,
            forced: false,
            category: None,
            tags: Vec::new(),
            display_name: None,
            error: None,
            signed: false,
            video: None,
        }
    }

    #[test]
    fn the_places_go_in_the_order_of_the_list() {
        let mut list: Vec<Direct> = ["a", "b", "c", "d", "e"].into_iter().map(one).collect();
        list[0].paused = Some(PauseReason::Manual);
        list[1].error = Some("no".into());
        list[4].forced = true;
        assert_eq!(wanted(&list, 1), ["c", "e"]);
        assert_eq!(wanted(&list, 2), ["c", "d", "e"]);
        assert_eq!(wanted(&list, 0), ["e"]);
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let there = ["a.zip", "a (2).zip"];
        assert_eq!(free_name("a.zip", |n| there.contains(&n)), "a (3).zip");
        assert_eq!(free_name("b.zip", |n| there.contains(&n)), "b.zip");
        assert_eq!(free_name(".env", |n| n == ".env"), ".env (2)");
    }

    #[test]
    fn it_waits_longer_each_time_and_as_long_as_it_is_asked() {
        let secs = |tries, asked| wait_after(tries, asked).as_secs();
        assert_eq!([1, 2, 3, 4, 20].map(|t| secs(t, None)), [5, 10, 20, 40, 300]);
        assert_eq!(secs(1, Some(Duration::from_secs(60))), 60);
        assert_eq!(secs(1, Some(Duration::from_secs(90_000))), 300);
        assert!(refusal(503).1 && !refusal(404).1 && !refusal(403).1);
    }

    /// The parts are kept beside `have`, and a list without them, as 2.9.5 wrote it, is read too.
    #[test]
    fn the_parts_are_kept_and_an_older_version_goes_on_without_them() {
        let d = Direct { have: 10, parts: vec![(20, 30)], total: Some(40), ..one("a") };
        let text = serde_json::to_string(&d).unwrap();
        assert!(text.contains(r#""have":10,"parts":[[20,30]]"#), "{text}");
        assert_eq!(serde_json::from_str::<Direct>(&text).unwrap(), d);
        assert_eq!(d.here(), 20);
        let plain = serde_json::to_string(&one("a")).unwrap();
        assert!(!plain.contains("parts"), "{plain}");
        assert_eq!(serde_json::from_str::<Direct>(&plain).unwrap(), one("a"));
    }

    /// A damaged list starts from the save before it, and the damaged one is kept.
    #[test]
    fn a_damaged_list_is_kept_and_the_one_before_it_taken() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("direct.json");
        assert!(load(&path).is_empty(), "none yet");
        let a = r#"{"downloads":[{"id":"a","url":"https://h/x","name":"x","folder":"f","ending":".!qB","added_unix":1}]}"#;
        std::fs::write(&path, a).unwrap();
        let list = load(&path);
        assert_eq!(list.len(), 1, "what a later version leaves out has a default");
        save(&path, &list).unwrap();
        save(&path, &[]).unwrap();
        std::fs::write(&path, [0u8; 64]).unwrap();
        assert_eq!(load(&path), list);
        assert!(dir.path().join("direct.json.damaged").is_file());
    }

    #[test]
    fn an_id_looks_like_an_info_hash() {
        let id = id_of("https://h/a.zip");
        assert!(id.len() == 40 && id.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(id, id_of("https://h/a.zip"));
        assert_ne!(id, id_of("https://h/b.zip"));
    }
}
