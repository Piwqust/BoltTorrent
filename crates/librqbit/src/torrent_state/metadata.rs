//! What a torrent of the session is: its name, its files, its pieces.
//!
//! BoltTorrent: the .torrent file with the hash of every piece is some tens of KB for a small torrent and a
//! megabyte for a large one, and most torrents of a long list ask for theirs once in a day, when a peer has only a
//! magnet link or a piece is read for its hash. So it is in memory only while pieces come in
//! ([`TorrentMetadata::hold`]), and is read from its copy on the disk when somebody asks ([`TorrentFileSource`]).

use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
    time::Duration,
};

use anyhow::{Context, ensure};
use buffers::ByteBufOwned;
use bytes::Bytes;
use librqbit_core::{
    Id32,
    hash_id::Id20,
    lengths::Lengths,
    torrent_metainfo::{NameRules, ValidatedTorrentMetaV1Info},
};
use parking_lot::Mutex;
use tokio::time::Instant;

use crate::{
    file_info::FileInfo,
    on_demand::OnDemand,
    session::{ParsedTorrentFile, torrent_from_bytes},
    type_aliases::FileInfos,
    v2_layers::needs_piece_layers,
};

/// Reads the copy of the .torrent file a torrent was added with. It may wait for the disk.
pub type TorrentFileSource = Arc<dyn Fn() -> anyhow::Result<Bytes> + Send + Sync>;

/// A .torrent file, read. What is large in it stands apart: somebody who only remembers that there was one
/// (`Kept::lent`) keeps the block of this struct.
pub struct TorrentFile {
    pub info: Box<ValidatedTorrentMetaV1Info<ByteBufOwned>>,
    pub torrent_bytes: Bytes,
    pub info_bytes: Bytes,
}

impl TorrentFile {
    /// Its names read by `rules`.
    pub(crate) fn new(parsed: ParsedTorrentFile, rules: NameRules) -> anyhow::Result<Self> {
        let mut info = parsed.meta.info.data.validate_with(rules)?;
        info.attach_piece_layers(parsed.meta.piece_layers.as_ref())?;
        let info_bytes = parsed.meta.info.raw_bytes.0;
        Ok(Self { info: Box::new(info), torrent_bytes: parsed.torrent_bytes, info_bytes })
    }

    pub(crate) fn is_private(&self) -> bool {
        self.info.info().private
    }

    fn info_hash_v2(&self) -> Option<Id32> {
        self.info.v2().map(|_| Id32::new(librqbit_core::merkle::sha256(&self.info_bytes)))
    }

    /// [`TorrentMetadata::alt_info_hash`].
    pub(crate) fn alt_info_hash(&self) -> Option<Id20> {
        alt_info_hash(self.info_hash_v2(), self.info.has_v1_hashes())
    }
}

fn alt_info_hash(v2: Option<Id32>, has_v1_hashes: bool) -> Option<Id20> {
    v2.filter(|_| has_v1_hashes).map(|v2| v2.truncate_for_dht())
}

pub struct TorrentMetadata {
    name: Option<Box<str>>,
    lengths: Lengths,
    private: bool,
    has_v1_hashes: bool,
    info_len: usize,
    pub file_infos: FileInfos,
    /// BEP 52: the v2 info hash (SHA-256 of the info dict) of a v2 or hybrid torrent.
    pub info_hash_v2: Option<Id32>,
    kept: Mutex<Kept>,
    /// Taken by whoever reads the file again, so that the others wait for the same one.
    reading: Mutex<()>,
    again: Option<Again>,
}

/// The .torrent file as far as it is in memory.
#[derive(Default)]
struct Kept {
    held: Option<Arc<TorrentFile>>,
    /// The one somebody has who asked for it.
    lent: Weak<TorrentFile>,
}

impl Kept {
    fn get(&self) -> Option<Arc<TorrentFile>> {
        self.held.clone().or_else(|| self.lent.upgrade())
    }
}

struct Again {
    source: TorrentFileSource,
    info_hash: Id20,
    rules: NameRules,
    lately: Arc<ReadLately>,
}

impl TorrentMetadata {
    pub(crate) fn new(file: TorrentFile) -> Self {
        let info = &file.info;
        let mut file_infos: FileInfos = info
            .iter_file_details_ext()
            .map(|fd| FileInfo {
                relative_filename: fd.details.filename.to_pathbuf(),
                offset_in_torrent: fd.offset,
                piece_range: fd.pieces,
                len: fd.details.len,
                attrs: fd.details.attrs(),
            })
            .collect();
        // Most torrents have one file, and a list that grows begins with four.
        file_infos.shrink_to_fit();
        Self {
            name: info.name().map(Into::into),
            lengths: *info.lengths(),
            private: file.is_private(),
            has_v1_hashes: info.has_v1_hashes(),
            info_len: file.info_bytes.len(),
            file_infos,
            info_hash_v2: file.info_hash_v2(),
            kept: Mutex::new(Kept { held: Some(Arc::new(file)), lent: Weak::new() }),
            reading: Mutex::new(()),
            again: None,
        }
    }

    /// For tests: the torrent of a .torrent file.
    #[cfg(test)]
    pub(crate) fn of(torrent: Bytes) -> Self {
        let parsed = torrent_from_bytes(torrent).unwrap();
        Self::new(TorrentFile::new(parsed, NameRules::default()).unwrap())
    }

    /// The file can be read again from `source`: it does not stay in memory all day.
    pub(crate) fn read_from(
        mut self,
        source: TorrentFileSource,
        info_hash: Id20,
        lately: Arc<ReadLately>,
    ) -> Self {
        let rules = self.kept.get_mut().held.as_ref().map(|f| f.info.name_rules());
        self.again = rules.map(|rules| Again { source, info_hash, rules, lately });
        self
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn lengths(&self) -> &Lengths {
        &self.lengths
    }

    pub fn is_private(&self) -> bool {
        self.private
    }

    /// The torrent has v1 (SHA-1) piece hashes: a v1 or hybrid torrent.
    pub fn has_v1_hashes(&self) -> bool {
        self.has_v1_hashes
    }

    /// The torrent has v2 (BEP 52) hashes: a v2 or hybrid torrent.
    pub fn has_v2_hashes(&self) -> bool {
        self.info_hash_v2.is_some()
    }

    /// How long the info dict is, which is what a peer with a magnet link asks for.
    pub fn info_len(&self) -> usize {
        self.info_len
    }

    /// BEP 52: the second swarm of a hybrid torrent, known by the v2 hash truncated to 20
    /// bytes (its own info hash is the v1 one). None for v1 and pure v2 torrents.
    pub fn alt_info_hash(&self) -> Option<Id20> {
        alt_info_hash(self.info_hash_v2, self.has_v1_hashes)
    }

    /// The .torrent file: the one in memory, or its copy read again, which waits for the disk.
    pub fn torrent_file(&self) -> anyhow::Result<Arc<TorrentFile>> {
        if let Some(file) = self.kept.lock().get() {
            return Ok(file);
        }
        let _reading = self.reading.lock();
        if let Some(file) = self.kept.lock().get() {
            return Ok(file);
        }
        let again = self.again.as_ref().context("bug: the .torrent file cannot be read again")?;
        let file = Arc::new(again.read().context("the copy of the .torrent file cannot be used")?);
        self.kept.lock().lent = Arc::downgrade(&file);
        again.lately.keep(file.clone());
        Ok(file)
    }

    /// Pieces come in, and each is checked: the file stays in memory until [`Self::rest`]. One that cannot be read
    /// now is asked for again with the first piece.
    pub(crate) fn hold(&self) {
        if self.kept.lock().held.is_some() {
            return;
        }
        match self.torrent_file() {
            Ok(file) => self.kept.lock().held = Some(file),
            Err(e) => tracing::warn!(name = self.name(), "{e:#}"),
        }
    }

    /// No piece comes in any more.
    pub(crate) fn rest(&self) {
        if self.again.is_none() {
            return;
        }
        let mut kept = self.kept.lock();
        if let Some(file) = kept.held.take() {
            kept.lent = if Arc::strong_count(&file) > 1 { Arc::downgrade(&file) } else { Weak::new() };
        }
    }

    #[cfg(test)]
    pub(crate) fn is_in_memory(&self) -> bool {
        self.kept.lock().get().is_some()
    }
}

impl Again {
    fn read(&self) -> anyhow::Result<TorrentFile> {
        let parsed = torrent_from_bytes((self.source)()?)?;
        // The hash is of the whole info dict: names, lengths and the hashes of the pieces.
        ensure!(parsed.meta.info_hash == self.info_hash, "it is of another torrent now");
        let file = TorrentFile::new(parsed, self.rules)?;
        ensure!(!needs_piece_layers(&file), "it has no hashes of the pieces");
        Ok(file)
    }
}

/// The files read again a moment ago, of all torrents. Few come alone: a peer asks for one in parts of 16 KB, and
/// after one piece that is read for its hash come others.
#[derive(Default)]
pub(crate) struct ReadLately {
    files: Mutex<VecDeque<(Instant, Arc<TorrentFile>)>>,
    minding: OnDemand,
}

impl ReadLately {
    const MOST: usize = 8;
    const MOST_BYTES: usize = 8 << 20;
    const LINGER: Duration = Duration::from_millis(if cfg!(test) { 200 } else { 30_000 });

    fn keep(self: &Arc<Self>, file: Arc<TorrentFile>) {
        {
            let mut files = self.files.lock();
            files.push_back((Instant::now(), file));
            while files.len() > 1
                && (files.len() > Self::MOST
                    || files.iter().map(|(_, f)| f.torrent_bytes.len()).sum::<usize>() > Self::MOST_BYTES)
            {
                files.pop_front();
            }
        }
        if self.minding.call() {
            match tokio::runtime::Handle::try_current() {
                Ok(rt) => drop(rt.spawn(self.clone().mind())),
                Err(_) => self.minding.give_up(),
            }
        }
    }

    async fn mind(self: Arc<Self>) {
        loop {
            tokio::time::sleep(Self::LINGER).await;
            let none = {
                let mut files = self.files.lock();
                files.retain(|(read, _)| read.elapsed() < Self::LINGER);
                files.is_empty()
            };
            if none && self.minding.rest() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    const TORRENT: &[u8] =
        include_bytes!("../../resources/ubuntu-21.04-desktop-amd64.iso.torrent");

    fn made(bytes: &'static [u8]) -> (TorrentMetadata, Id20) {
        let bytes = Bytes::from_static(bytes);
        let hash = torrent_from_bytes(bytes.clone()).unwrap().meta.info_hash;
        (TorrentMetadata::of(bytes), hash)
    }

    async fn until_gone(is_there: impl Fn() -> bool) {
        let gone = async {
            while is_there() {
                tokio::time::sleep(ReadLately::LINGER / 10).await;
            }
        };
        tokio::time::timeout(ReadLately::LINGER * 100, gone).await.expect("it is there yet");
    }

    #[tokio::test]
    async fn the_file_is_in_memory_only_while_somebody_needs_it() {
        let reads = Arc::new(AtomicUsize::new(0));
        let (meta, hash) = made(TORRENT);
        let counted = reads.clone();
        let source: TorrentFileSource = Arc::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(Bytes::from_static(TORRENT))
        });
        let meta = meta.read_from(source, hash, Arc::default());
        let first = meta.torrent_file().unwrap();
        assert!(meta.is_in_memory());
        drop(first);
        meta.rest();
        assert!(!meta.is_in_memory(), "nobody needs it");
        assert_eq!(reads.load(Ordering::SeqCst), 0, "it was here all the time");

        let again = meta.torrent_file().unwrap();
        assert_eq!(again.torrent_bytes, TORRENT);
        assert_eq!(again.info_bytes.len(), meta.info_len());
        assert!(again.info.info().compare_hash(0, [0; 20]) == Some(false), "it has the hashes");
        drop(again);
        assert!(meta.torrent_file().is_ok());
        assert_eq!(reads.load(Ordering::SeqCst), 1, "read a moment ago");
        until_gone(|| meta.is_in_memory()).await;

        meta.hold();
        tokio::time::sleep(ReadLately::LINGER * 3).await;
        assert!(meta.is_in_memory(), "pieces come in");
        assert_eq!(reads.load(Ordering::SeqCst), 2);
        meta.rest();
        assert!(!meta.is_in_memory());
    }

    #[tokio::test]
    async fn a_copy_that_is_gone_or_another_one_is_an_error() {
        let (meta, hash) = made(TORRENT);
        let v2 = include_bytes!("../../../librqbit_core/src/resources/test/v2/v2_only.torrent");
        let other = Arc::new(Mutex::new(None::<&'static [u8]>));
        let now = other.clone();
        let source: TorrentFileSource =
            Arc::new(move || now.lock().map(Bytes::from_static).context("no such file"));
        let meta = meta.read_from(source, hash, Arc::default());
        meta.rest();
        assert!(format!("{:#}", meta.torrent_file().err().unwrap()).contains("no such file"));
        *other.lock() = Some(v2);
        assert!(format!("{:#}", meta.torrent_file().err().unwrap()).contains("another torrent"));
        *other.lock() = Some(TORRENT);
        assert!(meta.torrent_file().is_ok(), "it is there again");
    }

    #[test]
    fn without_a_copy_it_stays() {
        let (meta, _) = made(TORRENT);
        meta.rest();
        assert!(meta.is_in_memory());
    }

    #[tokio::test]
    async fn only_a_few_are_kept_for_a_moment() {
        let lately = Arc::new(ReadLately::default());
        let all: Vec<_> = (0..ReadLately::MOST + 3)
            .map(|_| {
                let (meta, hash) = made(TORRENT);
                let source: TorrentFileSource = Arc::new(|| Ok(Bytes::from_static(TORRENT)));
                let meta = meta.read_from(source, hash, lately.clone());
                meta.rest();
                assert!(meta.torrent_file().is_ok());
                meta
            })
            .collect();
        assert_eq!(all.iter().filter(|m| m.is_in_memory()).count(), ReadLately::MOST);
        until_gone(|| all.iter().any(|m| m.is_in_memory())).await;
        // Whoever minded them goes with the last one.
        until_gone(|| Arc::strong_count(&lately) > all.len() + 1).await;
    }
}
