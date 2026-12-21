//! BoltTorrent (issue #14): a full check of a torrent's files where the caller says they are, that
//! only reads them.
//!
//! The check a torrent gets in its session may change the folder it checks: after the pieces it
//! gives every chosen file its length (creating, growing or cutting files), and it starts from the
//! saved piece data when there is some, reading only a sample. Here nothing of that happens. Each
//! file is opened for reading and nothing else (`ReadOnlyStorage::at`): no file or folder is made,
//! written, sized, renamed or deleted. No saved piece data is read or saved: every piece is read.
//! What it found goes back to the caller, who decides what to do with it.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use anyhow::Context;
use bytes::Bytes;
use librqbit_core::torrent_metainfo::NameRules;

use crate::{
    file_ops::FileOps,
    storage::readonly::ReadOnlyStorage,
    torrent_state::{
        CheckFiles, CheckPhase, CheckStats, TorrentMetadata, check_progress::CheckProgress,
    },
};

/// What a [`ReadOnlyCheck`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedPieces {
    /// The pieces found whole, one bit a piece, the first piece in the highest bit of the first
    /// byte: as a session keeps them (`Session::store_fastresume`).
    pub have: Box<[u8]>,
    /// By file index: the bytes of the file in pieces found whole.
    pub good: Vec<u64>,
    /// By file index: a read of the file failed (it is not there, or cannot be read).
    pub unreadable: Vec<bool>,
}

impl CheckedPieces {
    /// How many pieces were found whole.
    pub fn pieces(&self) -> usize {
        self.have.iter().map(|b| b.count_ones() as usize).sum()
    }
}

/// A full check of one torrent's files that only reads (see the module).
pub struct ReadOnlyCheck {
    metadata: TorrentMetadata,
    storage: ReadOnlyStorage,
    progress: CheckProgress,
    stop: AtomicBool,
}

impl ReadOnlyCheck {
    /// The torrent of `torrent_bytes`, its names read by `rules`; `path` says where each of its
    /// files is (its index and its name in the torrent), None for one that is not there. Padding
    /// files are never asked for. Opens the files that are there, for reading.
    pub fn new(
        torrent_bytes: Bytes,
        rules: NameRules,
        mut path: impl FnMut(usize, &Path) -> Option<PathBuf>,
    ) -> anyhow::Result<Self> {
        let parsed = crate::session::torrent_from_bytes(torrent_bytes)?;
        let mut info = parsed.meta.info.data.validate_with(rules)?;
        info.attach_piece_layers(parsed.meta.piece_layers.as_ref())?;
        let metadata =
            TorrentMetadata::new(info, parsed.torrent_bytes, parsed.meta.info.raw_bytes.0)?;
        let paths = metadata
            .file_infos
            .iter()
            .enumerate()
            .map(|(index, fi)| {
                if fi.attrs.padding {
                    None
                } else {
                    path(index, &fi.relative_filename)
                }
            })
            .collect();
        Ok(Self {
            progress: CheckProgress::new(metadata.file_infos.len()),
            storage: ReadOnlyStorage::at(paths),
            metadata,
            stop: AtomicBool::new(false),
        })
    }

    /// Reads every piece and checks it against its hash. Blocks until done; `stop` ends it early
    /// with an error.
    pub fn run(&self) -> anyhow::Result<CheckedPieces> {
        self.progress.restart();
        self.progress.set_phase(CheckPhase::Full);
        let result = FileOps::new(
            &self.metadata.info,
            &self.storage,
            &self.metadata.file_infos,
        )
        .initial_check(&self.progress, &self.stop);
        self.progress.set_phase(CheckPhase::Waiting);
        if self.stop.load(Ordering::Relaxed) {
            anyhow::bail!("The check was stopped");
        }
        let have = result.context("Could not check the files")?;
        let files = self.progress.files(&self.metadata.file_infos);
        Ok(CheckedPieces {
            have: have.into_boxed_slice(),
            good: files.good,
            unreadable: files.unreadable,
        })
    }

    /// Ends a `run` under way (it fails then); one that has not begun ends at once.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Where the check is and the file it reads, as a session's check says it.
    pub fn stats(&self) -> CheckStats {
        self.progress.stats(&self.metadata.file_infos)
    }

    /// What the check found of each file so far.
    pub fn files(&self) -> CheckFiles {
        self.progress.files(&self.metadata.file_infos)
    }

    /// The bytes read so far, of `total_length`.
    pub fn checked_bytes(&self) -> u64 {
        self.progress.bytes()
    }

    pub fn total_length(&self) -> u64 {
        self.metadata.lengths().total_length()
    }

    /// The torrent's files, padding files included, by index.
    pub fn file_infos(&self) -> &crate::FileInfos {
        &self.metadata.file_infos
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, time::SystemTime};

    use super::*;
    use crate::{CreateTorrentOptions, tests::test_util::create_new_file_with_random_content};

    const PIECE: usize = 16384;

    /// Every file and folder under `dir`, with its length and time of change.
    fn snapshot(dir: &Path) -> BTreeMap<PathBuf, (u64, SystemTime, bool)> {
        let mut out = BTreeMap::new();
        for entry in walkdir(dir) {
            let meta = std::fs::symlink_metadata(&entry).unwrap();
            out.insert(
                entry.strip_prefix(dir).unwrap().to_owned(),
                (meta.len(), meta.modified().unwrap(), meta.is_dir()),
            );
        }
        out
    }

    fn walkdir(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.extend(walkdir(&path));
            }
            out.push(path);
        }
        out
    }

    /// A torrent of three files in a folder "Show" of `dir`, in this order: a.bin of two pieces, b/b.bin
    /// of three, c.bin of two (the last one short).
    async fn show(dir: &Path) -> Bytes {
        let show = dir.join("Show");
        std::fs::create_dir_all(show.join("b")).unwrap();
        create_new_file_with_random_content(&show.join("a.bin"), PIECE * 2);
        create_new_file_with_random_content(&show.join("b").join("b.bin"), PIECE * 3);
        create_new_file_with_random_content(&show.join("c.bin"), PIECE + 100);
        crate::create_torrent(
            &show,
            CreateTorrentOptions {
                piece_length: Some(u32::try_from(PIECE).unwrap()),
                ..Default::default()
            },
            &crate::spawn_utils::BlockingSpawner::new(1),
        )
        .await
        .unwrap()
        .as_bytes()
        .unwrap()
    }

    fn at(folder: &Path) -> impl FnMut(usize, &Path) -> Option<PathBuf> + '_ {
        move |_, rel| {
            let path = folder.join(rel);
            path.exists().then_some(path)
        }
    }

    /// Nothing in the folder changes, whatever the check finds: not a length, not a time of
    /// change, no file or folder appears. The files missing stay missing.
    #[tokio::test]
    async fn the_folder_checked_stays_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        let torrent = show(dir.path()).await;
        // Elsewhere, under another name: two of the three files, the second one cut short.
        let other = dir.path().join("Other name");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::copy(dir.path().join("Show/a.bin"), other.join("a.bin")).unwrap();
        let b = std::fs::read(dir.path().join("Show/b/b.bin")).unwrap();
        std::fs::create_dir_all(other.join("b")).unwrap();
        std::fs::write(other.join("b/b.bin"), &b[..PIECE + 10]).unwrap();
        let before = snapshot(&other);

        let check = ReadOnlyCheck::new(torrent, NameRules::Utf8, at(&other)).unwrap();
        let found = check.run().unwrap();

        assert_eq!(snapshot(&other), before);
        assert!(!other.join("c.bin").exists());
        // a.bin whole, b.bin its first piece, c.bin nothing.
        assert_eq!(found.good[0], (PIECE * 2) as u64);
        assert_eq!(found.good[1], PIECE as u64);
        assert_eq!(found.good[2], 0);
        assert_eq!(found.unreadable, [false, true, true]);
        assert_eq!(found.pieces(), 3);
        assert_eq!(check.checked_bytes(), check.total_length());
    }

    /// A piece that reads but is not what the torrent says is found, and nothing is taken from
    /// saved piece data: every piece is read.
    #[tokio::test]
    async fn a_broken_piece_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let torrent = show(dir.path()).await;
        let folder = dir.path().join("Show");
        let b = folder.join("b/b.bin");
        let mut bytes = std::fs::read(&b).unwrap();
        bytes[PIECE * 2 + 5] ^= 0xff;
        std::fs::write(&b, &bytes).unwrap();
        let before = snapshot(&folder);

        let found = ReadOnlyCheck::new(torrent, NameRules::Utf8, at(&folder))
            .unwrap()
            .run()
            .unwrap();
        assert_eq!(snapshot(&folder), before);
        assert_eq!(found.good[0], (PIECE * 2) as u64);
        assert_eq!(found.good[1], (PIECE * 2) as u64, "its last piece is broken");
        assert_eq!(found.unreadable, [false, false, false]);
        // 2 + 3 + 2 pieces, one of them broken.
        assert_eq!(found.pieces(), 6);
    }

    #[tokio::test]
    async fn a_check_stopped_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let torrent = show(dir.path()).await;
        let folder = dir.path().join("Show");
        let check = ReadOnlyCheck::new(torrent, NameRules::Utf8, at(&folder)).unwrap();
        check.stop();
        assert!(check.run().is_err());
    }
}
