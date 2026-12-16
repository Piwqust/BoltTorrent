//! Small JSON files in the data folder (rss.json, indexers.json, schedule.json), ids and time.

use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Serialize, de::DeserializeOwned};

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}

/// FNV-1a: stable across runs, which item ids need (an item keeps its id on every refresh).
pub fn fnv(parts: &[&str]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            h = (h ^ 0x1f).wrapping_mul(0x100000001b3);
        }
        for b in p.bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// A fresh short id for a feed or a rule.
pub fn new_id(seed: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let h = fnv(&[seed, &nanos.to_string(), &n.to_string()]);
    format!("{:012x}", h & 0xffff_ffff_ffff)
}

/// The previous good version of `path`, kept by `save`.
fn backup_of(path: &Path) -> std::path::PathBuf {
    path.with_extension("json.bak")
}

/// A name for a damaged file that no earlier one has: `x.json.bad-<unix time>[-n]`.
fn bad_name(path: &Path) -> std::path::PathBuf {
    let stamp = now_unix();
    let mut n = 0u32;
    loop {
        let ext = if n == 0 {
            format!("json.bad-{stamp}")
        } else {
            format!("json.bad-{stamp}-{n}")
        };
        let p = path.with_extension(ext);
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

/// Reads a file; a missing one gives the default. A damaged one is set aside under a name of
/// its own (`.bad-<time>`, so a second damage never overwrites the first), and the previous
/// good version `save` kept (`.bak`) is read instead when there is one.
pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(bytes) = std::fs::read(path) else {
        return T::default();
    };
    match serde_json::from_slice(&bytes) {
        Ok(v) => v,
        Err(e) => {
            let bad = bad_name(path);
            tracing::warn!(
                "{} is damaged ({e}); kept as {}",
                path.display(),
                bad.display()
            );
            let _ = std::fs::rename(path, &bad);
            let bak = backup_of(path);
            match std::fs::read(&bak)
                .ok()
                .and_then(|b| serde_json::from_slice::<T>(&b).ok())
            {
                Some(v) => {
                    tracing::warn!("{}: read the previous version {}", path.display(), bak.display());
                    // put it back in place, so the next start reads it even before a save
                    let _ = std::fs::copy(&bak, path);
                    v
                }
                None => {
                    tracing::warn!("{}: no previous version, started anew", path.display());
                    T::default()
                }
            }
        }
    }
}

/// The file looks like what `save` writes (JSON text), not zeros or nothing: only such a file
/// becomes the `.bak`.
fn looks_whole(path: &Path) -> bool {
    use std::io::Read as _;
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = [0u8; 64];
    let Ok(n) = f.read(&mut head) else {
        return false;
    };
    head[..n]
        .iter()
        .find(|b| !b.is_ascii_whitespace())
        .is_some_and(|b| matches!(b, b'{' | b'['))
}

/// Writes through a temporary file flushed to the disk before it takes the file's place, so
/// neither a crash nor a power cut leaves half a file or a file of zeros. The version it
/// replaces stays as `.bak` (when it looks whole).
pub fn save<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<()> {
    use std::io::Write as _;
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&serde_json::to_vec_pretty(value)?)?;
        f.sync_all()?;
    }
    if looks_whole(path) {
        let bak = backup_of(path);
        let _ = std::fs::remove_file(&bak);
        // a second name for the same data (no copy); a copy where links are not possible
        if std::fs::hard_link(path, &bak).is_err() {
            let _ = std::fs::copy(path, &bak);
        }
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_or_fresh_as_needed() {
        assert_eq!(fnv(&["a", "b"]), fnv(&["a", "b"]));
        assert_ne!(fnv(&["ab", ""]), fnv(&["a", "b"]));
        assert_ne!(new_id("x"), new_id("x"));
        assert_eq!(new_id("x").len(), 12);
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.json");
        std::fs::write(&path, b"{not json").unwrap();
        let v: Vec<u32> = load(&path);
        assert!(v.is_empty());
        let bads = |dir: &Path| {
            std::fs::read_dir(dir)
                .unwrap()
                .filter_map(Result::ok)
                .filter(|e| e.file_name().to_string_lossy().starts_with("x.json.bad-"))
                .count()
        };
        assert_eq!(bads(dir.path()), 1);
        save(&path, &vec![1u32, 2]).unwrap();
        assert_eq!(load::<Vec<u32>>(&path), vec![1, 2]);
        save(&path, &vec![3u32]).unwrap();
        // the version before is kept
        assert_eq!(load::<Vec<u32>>(&dir.path().join("x.json.bak")), vec![1, 2]);
        // a file of zeros (an unclean shutdown): set aside next to the first one, and the
        // previous good version comes back
        std::fs::write(&path, [0u8; 100]).unwrap();
        assert_eq!(load::<Vec<u32>>(&path), vec![1, 2]);
        assert_eq!(bads(dir.path()), 2);
        assert_eq!(load::<Vec<u32>>(&path), vec![1, 2], "put back in place");
        // zeros never become the .bak
        std::fs::write(&path, [0u8; 100]).unwrap();
        save(&path, &vec![4u32]).unwrap();
        assert_eq!(load::<Vec<u32>>(&dir.path().join("x.json.bak")), vec![1, 2]);
    }
}
