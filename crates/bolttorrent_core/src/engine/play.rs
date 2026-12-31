//! Issue #174: what a player reads of a torrent. A file that is whole plays whatever state the torrent is
//! in: paused, with its session down, an Air torrent without its VPN. Reading it sends nothing out, so
//! nothing is started for it. A download that is not complete is started by Play, as by Resume, and its
//! session gives the player the pieces it waits for first.

use std::io::SeekFrom;

use librqbit::TorrentLayout;
use tokio::io::{AsyncRead, AsyncSeek, ReadBuf};

use super::{batch::{PastLimit, Which}, *};

/// How long Play waits for the download it has started: a new one makes its files and looks at them.
const TO_START: Duration = Duration::from_secs(5);

const CHECKED: &str = "Torrent is still being checked";
const RESERVES: &str = "Disk space for the download is being reserved. It plays once that is done";
const FAILED: &str = "Torrent is in an error state";
const LEFT_OUT: &str = "File is not selected for download";

/// A file of a torrent on its way to a player.
pub enum FileStream {
    /// By its session: a read waits for a piece that is not there yet.
    Session(librqbit::FileStream),
    /// A whole one, from the disk.
    Disk(tokio::fs::File),
}

impl AsyncRead for FileStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        match self.get_mut() {
            Self::Session(s) => Pin::new(s).poll_read(cx, buf),
            Self::Disk(f) => Pin::new(f).poll_read(cx, buf),
        }
    }
}

impl AsyncSeek for FileStream {
    fn start_seek(self: Pin<&mut Self>, to: SeekFrom) -> std::io::Result<()> {
        match self.get_mut() {
            Self::Session(s) => Pin::new(s).start_seek(to),
            Self::Disk(f) => Pin::new(f).start_seek(to),
        }
    }

    fn poll_complete(self: Pin<&mut Self>, cx: &mut std::task::Context<'_>) -> Poll<std::io::Result<u64>> {
        match self.get_mut() {
            Self::Session(s) => Pin::new(s).poll_complete(cx),
            Self::Disk(f) => Pin::new(f).poll_complete(cx),
        }
    }
}

/// Where a file is read from.
enum Way {
    Session { handle: Arc<ManagedTorrent>, whole: bool },
    /// It is whole, and its torrent is not open now.
    Disk(PathBuf),
}

/// Of the files somebody wants to play.
#[derive(Default)]
struct Looked {
    /// Those a player can read now: whole ones, and those that download.
    now: Vec<usize>,
    /// Why the first of the others cannot be read, when that is known.
    refused: Option<anyhow::Error>,
}

impl Engine {
    /// Reads a file of the torrent. For a download the pieces under the read position are fetched
    /// first; a read waits for a piece that is not there yet (forever while the download is paused:
    /// `ready_to_play` starts it). A whole file is read also while its torrent is not open.
    /// Returns the stream and the file's length.
    pub fn stream(&self, hash: &str, file_index: usize) -> anyhow::Result<(FileStream, u64)> {
        let (way, length) = self.shared.way_to_read(hash, file_index)?;
        let stream = match way {
            Way::Session { handle, .. } => {
                if handle.unread_files().get(file_index).is_some_and(|unread| *unread > 0) {
                    // A read of it waits for the check of the file (issue #32): that comes first now.
                    self.shared.check_soon(hash);
                }
                let stream = handle.stream_now(file_index);
                FileStream::Session(stream.map_err(|e| anyhow!("Could not open file: {e:#}"))?)
            }
            Way::Disk(path) => {
                let file = off_workers(|| std::fs::File::open(&path));
                FileStream::Disk(file.map_err(|e| anyhow!("Could not open file: {e}"))?.into())
            }
        };
        Ok((stream, length))
    }

    /// Where file `index` lies when it is whole and nothing is being done with it: a player can open it by itself
    /// (issue #198). None when in doubt: `stream` reads it then. Asks the disk.
    pub fn whole_file(&self, hash: &str, index: usize) -> Option<PathBuf> {
        let sh = &self.shared;
        let (way, length) = sh.way_to_read(hash, index).ok()?;
        sh.ensure_not_moving(hash).ok()?;
        let path = match way {
            Way::Disk(path) => path,
            Way::Session { whole: false, .. } => return None,
            // Its bytes were not all read since they came to be there (issue #32).
            Way::Session { handle, .. } if handle.unread_files().get(index).is_some_and(|n| *n > 0) => return None,
            Way::Session { .. } => off_workers(|| self.file_place(hash, index)).ok()?,
        };
        let there = off_workers(|| std::fs::metadata(&path)).is_ok_and(|m| m.is_file() && m.len() == length);
        there.then_some(path)
    }

    /// Before a player is opened: which of `files` it can read now. A download that is not complete is
    /// started for it, as Resume does, with the queue and the limits; one that has these files already
    /// stays as it is. When it can read none, the reason.
    pub fn ready_to_play(&self, hash: &str, files: Vec<usize>) -> Answer<Vec<usize>> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.ready_to_play(&hash, &files).await })
    }
}

impl Shared {
    fn way_to_read(&self, hash: &str, index: usize) -> anyhow::Result<(Way, u64)> {
        let seed = self.seed(hash)?;
        let meta = self.metainfo(hash)?;
        let file = meta.files.iter().find(|f| f.index == index);
        let file = file.context("File not found in torrent")?;
        ensure!(!meta.deleted.contains_key(&index), "This file was deleted from the disk");
        let left_out = seed.kind == Kind::Intake
            && seed.only_files.as_ref().is_some_and(|files| !files.contains(&index));
        let session = self.session(seed.kind);
        let mut why = match &session {
            Some(_) => self.not_open(hash),
            None => network_unavailable(seed.kind),
        };
        if let Some(handle) = torrent_handle(session.as_ref(), hash) {
            let stats = handle.stats();
            match stats.state {
                // Paused before its check, as each one is after a start: that check does not come.
                state if checking::held(state, seed.pause_reason.is_some()) => why = CHECKED,
                // Issue #176: its check is over, and what it found whole is saved.
                TorrentStatsState::Initializing { .. } if stats.reserving.is_some() => why = RESERVES,
                TorrentStatsState::Initializing { .. } => bail!(CHECKED),
                TorrentStatsState::Error => bail!(FAILED),
                TorrentStatsState::Live | TorrentStatsState::Paused => {
                    let whole = stats.file_progress.get(index) == Some(&file.length);
                    // A file left out of the download is never fetched: reading it would wait forever.
                    ensure!(whole || !left_out, LEFT_OUT);
                    return Ok((Way::Session { handle, whole }, file.length));
                }
            }
        }
        self.ensure_not_moving(hash)?;
        ensure!(!self.verifying.lock().contains_key(hash), CHECKED);
        ensure!(!self.seed_errors.lock().contains_key(hash), FAILED);
        let whole = match seed.kind {
            Kind::Air => true,
            Kind::Intake if seed.finished_unix.is_some() && !left_out => true,
            Kind::Intake => off_workers(|| self.has_saved(&seed, index)),
        };
        if !whole {
            bail!(if left_out { LEFT_OUT } else { why });
        }
        let own = seed.file_folder(index).join(file.path.iter().collect::<PathBuf>());
        let is_there = |path: &PathBuf| {
            std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() >= file.length)
        };
        let path = off_workers(|| crate::disk::names_of(&own, &seed.endings()).into_iter().find(is_there));
        let path = path.with_context(|| format!("File not found: {}", own.display()))?;
        Ok((Way::Disk(path), file.length))
    }

    /// Whether the saved pieces of a download that is not open have all of this file.
    fn has_saved(&self, seed: &Seed, index: usize) -> bool {
        let Ok(id) = Id20::from_str(&seed.info_hash) else { return false };
        // Some of its pieces were not read yet (issue #32): what is saved says too much.
        if drop_files::has_unread(&self.data_dir, id) {
            return false;
        }
        let Some(have) = drop_files::saved_pieces(&self.data_dir, id) else { return false };
        let Ok(torrent) = std::fs::read(&seed.torrent_file) else { return false };
        TorrentLayout::of(torrent.into(), seed.name_rules()).is_ok_and(|layout| {
            layout.pieces_of_file(index).all(|piece| parts::has(&have, piece))
        })
    }

    async fn ready_to_play(self: &Arc<Self>, hash: &str, files: &[usize]) -> anyhow::Result<Vec<usize>> {
        let mut looked = self.look_for_player(hash, files);
        let seed = self.seed(hash)?;
        let stopped = seed.paused && seed.pause_reason != Some(PauseReason::Queue);
        if looked.now.len() < files.len()
            && stopped
            && seed.kind == Kind::Intake
            && seed.finished_unix.is_none()
        {
            let started = self.pause_many(Which::One(hash.to_owned()), false, PastLimit::Tell).await;
            if let Err(e) = started.and_then(Batch::one) {
                return if looked.now.is_empty() { Err(e) } else { Ok(looked.now) };
            }
            let end = Instant::now() + TO_START;
            loop {
                looked = self.look_for_player(hash, files);
                let over = self.seed(hash)?.paused
                    || self.session(Kind::Intake).is_none()
                    || self.errored().contains(hash)
                    || Instant::now() > end;
                if looked.now.len() == files.len() || over {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
        if !looked.now.is_empty() {
            return Ok(looked.now);
        }
        // A player would stay black: it is told here why.
        Err(match self.seed(hash)?.pause_reason {
            _ if self.errored().contains(hash) => anyhow!(FAILED),
            Some(PauseReason::Queue) => anyhow!(
                "The download waits in the queue. It plays when its turn comes, or at once with Force start"
            ),
            Some(PauseReason::Session) => anyhow!("All downloads are paused. Resume them first"),
            Some(PauseReason::DiskGuard) => anyhow!("The download is stopped because its drive is almost full"),
            _ => looked.refused.unwrap_or_else(|| {
                anyhow!("The download has not started yet. Try again in a moment")
            }),
        })
    }

    fn look_for_player(&self, hash: &str, files: &[usize]) -> Looked {
        let paused = self.store.lock().find(hash).is_none_or(|seed| seed.paused);
        let mut looked = Looked::default();
        for &index in files {
            match self.way_to_read(hash, index) {
                Ok((Way::Disk(_) | Way::Session { whole: true, .. }, _)) => looked.now.push(index),
                Ok((Way::Session { handle, .. }, _)) => {
                    if !paused && handle.live().is_some() {
                        looked.now.push(index);
                    }
                }
                Err(e) => {
                    looked.refused.get_or_insert(e);
                }
            }
        }
        looked
    }
}
