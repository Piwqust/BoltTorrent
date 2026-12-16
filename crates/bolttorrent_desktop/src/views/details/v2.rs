//! BEP 52 facts of a torrent for "About the torrent" in both looks: its format and its v2
//! info hash (the v1 hash is in the hash bar).

use crate::{api::TorrentInfo, i18n::L};

/// (label, value) rows for a v2 or hybrid torrent; none for a v1 torrent. `info_hash` is the
/// torrent's own (v1, or the v2 hash truncated to 40 digits for a pure v2 torrent).
pub(super) fn v2_facts(info_hash: &str, info: &TorrentInfo) -> Vec<(&'static str, String)> {
    let Some(v2) = &info.info_hash_v2 else {
        return Vec::new();
    };
    let format = if v2.starts_with(info_hash) {
        L("v2 (BitTorrent v2 only)", "v2 (только BitTorrent v2)")
    } else {
        L("hybrid: v1 and v2", "гибрид: v1 и v2")
    };
    vec![
        (L("Format", "Формат"), format.to_owned()),
        (L("v2 info hash", "Хеш v2"), v2.clone()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(v2: Option<&str>) -> TorrentInfo {
        TorrentInfo {
            comment: None,
            created_by: None,
            creation_unix: None,
            piece_length: 16384,
            pieces: 1,
            private: false,
            info_hash_v2: v2.map(str::to_owned),
        }
    }

    #[test]
    fn rows_for_each_format() {
        let v2 = "ab".repeat(32);
        assert!(v2_facts(&"cd".repeat(20), &info(None)).is_empty());
        let hybrid = v2_facts(&"cd".repeat(20), &info(Some(&v2)));
        assert_eq!(hybrid.len(), 2);
        assert_eq!(hybrid[1].1, v2);
        let pure = v2_facts(&v2[..40], &info(Some(&v2)));
        assert_ne!(pure[0].1, hybrid[0].1);
    }
}
