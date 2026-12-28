//! A small .zip reader for installing an extension from a link: stored and deflated files,
//! no encryption and no zip64. Enough for a folder packed by GitHub or by a person.

use anyhow::{Context as _, Result, bail};
use flate2::read::DeflateDecoder;
use std::io::Read as _;

/// The most an archive may unpack to, and the most it may weigh packed.
pub const MAX_UNPACKED: usize = 64 * 1024 * 1024;
pub const MAX_PACKED: usize = 32 * 1024 * 1024;
const EOCD: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
const CENTRAL: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];
const LOCAL: [u8; 4] = [0x50, 0x4b, 0x03, 0x04];

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The files of an archive: their names with `/` separators, relative, and their bytes.
pub fn read(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    if bytes.len() > MAX_PACKED {
        bail!("the archive is larger than {} MB", MAX_PACKED / (1024 * 1024));
    }
    let last = bytes.len().min(22 + u16::MAX as usize);
    let tail = &bytes[bytes.len() - last..];
    let at = tail
        .windows(4)
        .rposition(|w| w == EOCD)
        .context("not a .zip file")?;
    let eocd = bytes.len() - last + at;
    let count = u16_at(bytes, eocd + 10).context("cut-off .zip")? as usize;
    let dir_at = u32_at(bytes, eocd + 16).context("cut-off .zip")? as usize;
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut pos = dir_at;
    for _ in 0..count {
        if bytes.get(pos..pos + 4) != Some(&CENTRAL) {
            bail!("the archive's directory is damaged");
        }
        let flags = u16_at(bytes, pos + 8).context("cut-off .zip")?;
        let method = u16_at(bytes, pos + 10).context("cut-off .zip")?;
        let packed = u32_at(bytes, pos + 20).context("cut-off .zip")? as usize;
        let unpacked = u32_at(bytes, pos + 24).context("cut-off .zip")? as usize;
        let name_len = u16_at(bytes, pos + 28).context("cut-off .zip")? as usize;
        let extra_len = u16_at(bytes, pos + 30).context("cut-off .zip")? as usize;
        let note_len = u16_at(bytes, pos + 32).context("cut-off .zip")? as usize;
        let local = u32_at(bytes, pos + 42).context("cut-off .zip")? as usize;
        let name = bytes
            .get(pos + 46..pos + 46 + name_len)
            .context("cut-off .zip")?;
        let name = String::from_utf8(name.to_vec()).context("a file's name is not UTF-8")?;
        pos += 46 + name_len + extra_len + note_len;
        if flags & 1 != 0 {
            bail!("{name}: the archive is password-protected");
        }
        if packed == u32::MAX as usize || unpacked == u32::MAX as usize {
            bail!("{name}: zip64 archives are not supported");
        }
        if name.ends_with('/') {
            continue;
        }
        let name = checked_name(&name)?;
        if bytes.get(local..local + 4) != Some(&LOCAL) {
            bail!("{name}: the file's head is damaged");
        }
        let head = local + 30;
        let n = u16_at(bytes, head - 4).context("cut-off .zip")? as usize;
        let e = u16_at(bytes, head - 2).context("cut-off .zip")? as usize;
        let data = bytes
            .get(head + n + e..head + n + e + packed)
            .with_context(|| format!("{name}: cut off"))?;
        let file = match method {
            0 => data.to_vec(),
            8 => {
                let mut file = Vec::with_capacity(unpacked.min(MAX_UNPACKED));
                DeflateDecoder::new(data)
                    .take((MAX_UNPACKED - total) as u64 + 1)
                    .read_to_end(&mut file)
                    .with_context(|| format!("{name}: could not be unpacked"))?;
                file
            }
            m => bail!("{name}: compression {m} is not supported"),
        };
        total += file.len();
        if total > MAX_UNPACKED {
            bail!("the archive unpacks to more than {} MB", MAX_UNPACKED / (1024 * 1024));
        }
        out.push((name, file));
    }
    Ok(out)
}

/// A name inside the archive made safe to join to a folder: relative, no `..`, no drive, no
/// backslash.
fn checked_name(name: &str) -> Result<String> {
    let name = name.replace('\\', "/");
    let trimmed = name.trim_start_matches('/');
    if name.starts_with('/') || name.contains(':') || trimmed.is_empty() {
        bail!("the archive carries an unsafe name: {name:?}");
    }
    let parts: Vec<&str> = trimmed.split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == "..") {
        bail!("the archive carries an unsafe name: {name:?}");
    }
    Ok(parts.join("/"))
}

/// Where the extension's `extension.json` sits inside the archive: at the root, or in one
/// top-level folder (as GitHub packs a repository). Returns the prefix of the extension's
/// files, `""` or `"folder/"`.
pub fn root(files: &[(String, Vec<u8>)]) -> Result<String> {
    if files.iter().any(|(n, _)| n == "extension.json") {
        return Ok(String::new());
    }
    let mut folders: Vec<&str> = files
        .iter()
        .filter_map(|(n, _)| n.split_once('/').map(|(f, _)| f))
        .collect();
    folders.sort_unstable();
    folders.dedup();
    if folders.len() == 1 {
        let prefix = format!("{}/", folders[0]);
        if files.iter().any(|(n, _)| n == &format!("{prefix}extension.json")) {
            return Ok(prefix);
        }
    }
    bail!("the archive has no extension.json at its top");
}

#[cfg(test)]
pub fn stored(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut dir = Vec::new();
    for (name, data) in files {
        let at = out.len() as u32;
        let n = name.len() as u16;
        out.extend_from_slice(&LOCAL);
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&n.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(data);
        dir.extend_from_slice(&CENTRAL);
        dir.extend_from_slice(&20u16.to_le_bytes());
        dir.extend_from_slice(&20u16.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u32.to_le_bytes());
        dir.extend_from_slice(&(data.len() as u32).to_le_bytes());
        dir.extend_from_slice(&(data.len() as u32).to_le_bytes());
        dir.extend_from_slice(&n.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u16.to_le_bytes());
        dir.extend_from_slice(&0u32.to_le_bytes());
        dir.extend_from_slice(&at.to_le_bytes());
        dir.extend_from_slice(name.as_bytes());
    }
    let dir_at = out.len() as u32;
    let dir_len = dir.len() as u32;
    out.extend_from_slice(&dir);
    out.extend_from_slice(&EOCD);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&dir_len.to_le_bytes());
    out.extend_from_slice(&dir_at.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_files_and_finds_the_folder_of_the_extension() {
        let zip = stored(&[
            ("auto-sort/extension.json", b"{}"),
            ("auto-sort/main.py", b"print(1)"),
        ]);
        let files = read(&zip).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[1].0, "auto-sort/main.py");
        assert_eq!(root(&files).unwrap(), "auto-sort/");
        assert_eq!(read(&stored(&[("extension.json", b"{}")])).unwrap()[0].1, b"{}");
    }

    #[test]
    fn refuses_traversal_and_junk() {
        assert!(read(b"not a zip").is_err());
        assert!(checked_name("../evil.py").is_err());
        assert!(checked_name("/etc/passwd").is_err());
        assert!(checked_name("C:/x.py").is_err());
        assert!(checked_name("a\\..\\x.py").is_err());
        let no_manifest = stored(&[("a/readme.txt", b"x")]);
        assert!(root(&read(&no_manifest).unwrap()).is_err());
    }
}
