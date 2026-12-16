//! A quick look at a .torrent and a folder before adding: do the files exist with the
//! right sizes? This costs a few `stat` calls, no hashing, so the UI can show the answer
//! while the user is still choosing.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, anyhow, bail};
use librqbit::torrent_from_bytes;

use crate::{engine::PreviewFile, status::host_of};

#[derive(Debug, Clone)]
pub struct Analysis {
    /// Lower-case hex.
    pub info_hash: String,
    pub name: String,
    pub total_bytes: u64,
    pub files_total: usize,
    pub files_found: usize,
    pub missing: Vec<String>,
    pub wrong_size: Vec<String>,
    /// The folder the files are really read from (the chosen one, or the release folder
    /// inside it).
    pub folder: PathBuf,
    pub private: bool,
    pub tracker_hosts: Vec<String>,
}

impl Analysis {
    pub fn is_complete(&self) -> bool {
        self.missing.is_empty() && self.wrong_size.is_empty()
    }

    /// Why this torrent cannot be seeded from the chosen folder, in plain words.
    pub fn problem(&self) -> Option<String> {
        if self.is_complete() {
            return None;
        }
        let show = |v: &[String]| {
            let mut s = v.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            if v.len() > 3 {
                s.push_str(&format!(" and {} more", v.len() - 3));
            }
            s
        };
        let mut parts = Vec::new();
        if !self.missing.is_empty() {
            parts.push(format!("missing files: {}", show(&self.missing)));
        }
        if !self.wrong_size.is_empty() {
            parts.push(format!("size mismatch: {}", show(&self.wrong_size)));
        }
        Some(format!(
            "In {}, found {} of {} files. {}",
            self.folder.display(),
            self.files_found,
            self.files_total,
            parts.join("; ")
        ))
    }
}

fn sizes_match(base: &Path, files: &[(PathBuf, u64)]) -> usize {
    files
        .iter()
        .filter(|(rel, len)| {
            std::fs::metadata(base.join(rel))
                .map(|m| m.is_file() && m.len() == *len)
                .unwrap_or(false)
        })
        .count()
}

#[derive(Debug, Clone)]
pub(crate) struct Metainfo {
    pub info_hash: String,
    pub name: String,
    pub total_bytes: u64,
    pub private: bool,
    pub tracker_hosts: Vec<String>,
    /// Announce URLs with their tier, in the file's order.
    pub trackers: Vec<(String, u32)>,
    pub files: Vec<PreviewFile>,
    pub multi_file: bool,
    pub comment: Option<String>,
    pub created_by: Option<String>,
    pub creation_unix: Option<u64>,
    pub piece_length: u32,
    pub pieces: u32,
    /// HTTP sources (http and https): BEP 19 web seeds in the file's `url-list` and BEP 17
    /// HTTP seeds in its `httpseeds`, together.
    pub web_seeds: u32,
    /// BEP 52: the v2 info hash (lower-case hex, 64 digits) of a v2 or hybrid torrent.
    pub info_hash_v2: Option<String>,
    /// BEP 52: a v2 torrent without v1 piece hashes (`info_hash` is the v2 hash truncated).
    pub v2_only: bool,
    /// The BEP 19 web seeds, their URLs.
    pub web_seed_urls: Vec<String>,
    /// The BEP 17 HTTP seeds, their URLs.
    pub http_seed_urls: Vec<String>,
}

impl Metainfo {
    pub fn parse(bytes: &[u8]) -> anyhow::Result<Self> {
        let meta = torrent_from_bytes(bytes).map_err(|e| anyhow!("Invalid .torrent file ({e})"))?;
        Self::from_torrent(meta)
    }

    pub fn from_torrent<B: AsRef<[u8]> + Clone + From<librqbit::StaticBytes>>(
        meta: librqbit::TorrentMetaV1<B>,
    ) -> anyhow::Result<Self> {
        let mut tracker_hosts: Vec<_> = meta
            .iter_announce()
            .filter_map(|t| std::str::from_utf8(t.as_ref()).ok())
            .map(host_of)
            .collect();
        tracker_hosts.sort_unstable();
        tracker_hosts.dedup();
        let text = |b: &B| String::from_utf8_lossy(b.as_ref()).into_owned();
        let tiers: Vec<Vec<&B>> = if meta.announce_list.iter().flatten().next().is_some() {
            meta.announce_list
                .iter()
                .map(|tier| tier.iter().collect())
                .collect()
        } else {
            meta.announce.iter().map(|a| vec![a]).collect()
        };
        let mut trackers: Vec<(String, u32)> = Vec::new();
        for (tier, urls) in tiers.into_iter().filter(|t| !t.is_empty()).enumerate() {
            for url in urls {
                let Ok(url) = std::str::from_utf8(url.as_ref()) else {
                    continue;
                };
                if !trackers.iter().any(|(known, _)| known == url) {
                    trackers.push((url.to_owned(), u32::try_from(tier).unwrap_or(u32::MAX)));
                }
            }
        }
        fn http_only<B: AsRef<[u8]>>(list: &[B]) -> Vec<String> {
            list.iter()
                .filter_map(|u| std::str::from_utf8(u.as_ref()).ok())
                .filter(|u| {
                    url::Url::parse(u.trim())
                        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
                })
                .map(|u| u.trim().to_owned())
                .collect()
        }
        let web_seed_urls = http_only(&meta.url_list);
        let http_seed_urls = http_only(&meta.httpseeds);
        let web_seeds = web_seed_urls.len() + http_seed_urls.len();
        let comment = meta.comment.as_ref().map(text);
        let created_by = meta.created_by.as_ref().map(text);
        let creation_unix = meta.creation_date.map(|d| d as u64);
        let info = meta
            .info
            .data
            .validate()
            .map_err(|e| anyhow!("Corrupt .torrent file: {e}"))?;

        let mut files = Vec::new();
        let mut total_bytes = 0u64;
        for (index, fd) in info.iter_file_details().enumerate() {
            if fd.attrs().padding {
                continue;
            }
            let path: Vec<_> = fd
                .filename
                .iter_components()
                .map(|c| c.into_owned())
                .collect();
            for component in &path {
                validate_component(component)?;
            }
            total_bytes += fd.len;
            files.push(PreviewFile {
                index,
                path,
                length: fd.len,
            });
        }
        anyhow::ensure!(!files.is_empty(), "The .torrent file contains no files");

        let name = info.name().map(|n| n.into_owned()).unwrap_or_default();
        if !name.is_empty() {
            validate_component(&name)?;
        }
        Ok(Self {
            info_hash: meta.info_hash.as_string(),
            name,
            total_bytes,
            private: info.info().private,
            tracker_hosts,
            trackers,
            files,
            multi_file: info.info().files.is_some(),
            comment,
            created_by,
            creation_unix,
            piece_length: info.info().piece_length,
            pieces: info.lengths().total_pieces(),
            web_seeds: u32::try_from(web_seeds).unwrap_or(u32::MAX),
            info_hash_v2: meta.info_hash_v2.map(|h| h.as_string()),
            v2_only: info.v2().is_some() && !info.has_v1_hashes(),
            web_seed_urls,
            http_seed_urls,
        })
    }

    pub fn selected_bytes(&self, selection: Option<&[usize]>) -> u64 {
        match selection {
            None => self.total_bytes,
            Some(indices) => indices
                .iter()
                .filter_map(|i| self.files.binary_search_by_key(i, |f| f.index).ok())
                .map(|pos| self.files[pos].length)
                .sum(),
        }
    }

    pub fn validate_selection(&self, selection: &mut Vec<usize>) -> anyhow::Result<()> {
        selection.sort_unstable();
        selection.dedup();
        anyhow::ensure!(!selection.is_empty(), "Select at least one file");
        for index in selection {
            anyhow::ensure!(
                self.files.binary_search_by_key(index, |f| f.index).is_ok(),
                "No selectable file at index {index} in the .torrent file"
            );
        }
        Ok(())
    }

    pub fn paths(&self) -> impl Iterator<Item = (PathBuf, u64)> + '_ {
        self.files
            .iter()
            .map(|f| (f.path.iter().collect(), f.length))
    }
}

pub(crate) fn validate_component(name: &str) -> anyhow::Result<()> {
    let path = Path::new(name);
    let mut parts = path.components();
    let normal = matches!(parts.next(), Some(Component::Normal(part)) if part == name);
    if !normal || parts.next().is_some() || name.contains(['/', '\\', '\0']) {
        bail!("Unsafe name in .torrent file: {name}");
    }
    #[cfg(windows)]
    {
        let device = name
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        let reserved = matches!(
            device.as_str(),
            "CON" | "CONIN$" | "CONOUT$" | "PRN" | "AUX" | "NUL"
        ) || ["COM", "LPT"].iter().any(|prefix| {
            device.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        });
        if reserved
            || name.ends_with(['.', ' '])
            || name.chars().any(|c| c < ' ' || ":<>\"|?*".contains(c))
        {
            bail!("Unsafe Windows name in .torrent file: {name}");
        }
    }
    Ok(())
}

/// Parses the torrent and compares it with the folder. The folder may be the release
/// folder itself or the folder that contains it.
pub fn analyze(torrent_bytes: &[u8], chosen: &Path) -> anyhow::Result<Analysis> {
    analyze_metainfo(&Metainfo::parse(torrent_bytes)?, chosen)
}

pub(crate) fn analyze_metainfo(meta: &Metainfo, chosen: &Path) -> anyhow::Result<Analysis> {
    let files: Vec<_> = meta.paths().collect();
    let mut candidates = Vec::new();
    if chosen.is_file() {
        if let Some(parent) = chosen.parent() {
            candidates.push(parent.to_path_buf());
        }
    } else {
        candidates.push(chosen.to_path_buf());
        if meta.multi_file && !meta.name.is_empty() {
            candidates.push(chosen.join(&meta.name));
        }
    }
    let folder = candidates
        .iter()
        .max_by_key(|c| {
            // max_by_key keeps the last of equal elements; prefer the first (chosen) one.
            (
                sizes_match(c, &files),
                std::cmp::Reverse(c.as_os_str().len()),
            )
        })
        .cloned()
        .context("no folder")?;

    let mut missing = Vec::new();
    let mut wrong_size = Vec::new();
    let mut found = 0;
    for (rel, len) in &files {
        match std::fs::metadata(folder.join(rel)) {
            Ok(m) if m.is_file() && m.len() == *len => found += 1,
            Ok(m) if m.is_file() => wrong_size.push(rel.display().to_string()),
            _ => missing.push(rel.display().to_string()),
        }
    }

    Ok(Analysis {
        info_hash: meta.info_hash.clone(),
        name: meta.name.clone(),
        total_bytes: meta.total_bytes,
        files_total: files.len(),
        files_found: found,
        missing,
        wrong_size,
        folder,
        private: meta.private,
        tracker_hosts: meta.tracker_hosts.clone(),
    })
}
