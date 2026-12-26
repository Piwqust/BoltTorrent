//! A single ordered writer for both timer snapshots and fallible commands. The writer
//! has the text of the list only; it never takes the engine lock, even on a failed write.
//!
//! Handing a text over never waits for the disk: whoever does it holds the list. So there is one
//! place for a text that waits, not a line of them. One that comes while another waits there takes
//! its place: it was made later under the same lock, so every change of the one before is in it.
use super::Store;
use anyhow::{Context, anyhow, bail};
use parking_lot::Mutex;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};
use tokio::sync::oneshot;

type Result = anyhow::Result<()>;
type Reply = Box<dyn FnOnce(Result) + Send>;

struct Write {
    path: PathBuf,
    /// Made while the list is locked: a copy of a long list, and the text made of that, took three times the room.
    text: Vec<u8>,
    /// Of whoever waits for this text, and before it of those whose texts it took the place of.
    replies: Vec<Reply>,
}

impl Write {
    /// One write for all who wait for it: the change of each is on the disk with it, or of none.
    fn run(self) {
        let result = super::write_list(&self.path, &self.text);
        // Gone before anybody hears of it and makes the next one.
        drop(self.text);
        let mut replies = self.replies;
        let newest = replies.pop();
        for reply in replies {
            reply(match &result {
                Ok(()) => Ok(()),
                Err(e) => Err(anyhow!("{e:#}")),
            });
        }
        if let Some(reply) = newest {
            reply(result);
        }
    }
}

#[derive(Clone)]
pub(super) struct Writer {
    /// The newest text, until the thread takes it. With the one being written two are kept, however slow the disk
    /// and however many wait for it.
    next: Arc<Mutex<Option<Write>>>,
    /// Wakes the thread, which ends with the last of these. Full, it is about to look anyway.
    wake: mpsc::SyncSender<()>,
    /// How long the last text was: the next one is much the same.
    length: Arc<AtomicUsize>,
}

impl std::fmt::Debug for Writer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Writer")
    }
}

impl Store {
    pub(crate) fn start_writer(&mut self) -> Result {
        let (wake, woken) = mpsc::sync_channel(1);
        let next = Arc::new(Mutex::new(None::<Write>));
        let waiting = next.clone();
        std::thread::Builder::new()
            .name("bolttorrent-list".into())
            .spawn(move || {
                for () in woken {
                    let write = waiting.lock().take();
                    // None: it went with the look before.
                    if let Some(write) = write {
                        write.run();
                    }
                }
            })
            .context("Could not start torrent list writer")?;
        self.writer = Some(Writer { next, wake, length: Arc::default() });
        Ok(())
    }

    fn submit(&self, reply: impl FnOnce(Result) + Send + 'static) -> Result {
        let Writer { next, wake, length } = self
            .writer
            .as_ref()
            .context("List writer was not started")?;
        // Before the one that waits is let go of: a text that cannot be made takes nobody's place.
        let last = length.load(Ordering::Relaxed);
        let text = self.text(last + last / 64)?;
        length.store(text.len(), Ordering::Relaxed);
        let mut waiting = next.lock();
        let mut replies = waiting.take().map_or_else(Vec::new, |before| before.replies);
        replies.push(Box::new(reply));
        *waiting = Some(Write {
            path: self.path.clone(),
            text,
            replies,
        });
        drop(waiting);
        if let Err(mpsc::TrySendError::Disconnected(())) = wake.try_send(()) {
            // The others who wait for it hear the same: their replies go unanswered.
            next.lock().take();
            bail!("List writer stopped");
        }
        Ok(())
    }

    /// The caller takes this receipt out of the store lock before awaiting it.
    pub(crate) fn enqueue(&self) -> anyhow::Result<oneshot::Receiver<Result>> {
        let (tx, rx) = oneshot::channel();
        self.submit(move |result| {
            let _ = tx.send(result);
        })?;
        Ok(rx)
    }

    /// `enqueue` for a thread that blocks until the list is on the disk: what this gives does that, and is
    /// called out of the store lock too.
    pub(crate) fn enqueue_to_block(
        &self,
    ) -> anyhow::Result<impl FnOnce() -> Result + use<>> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.submit(move |result| {
            let _ = tx.send(result);
        })?;
        Ok(move || {
            rx.recv()
                .context("List writer stopped before confirming the save")?
        })
    }

    /// Saves a list that nobody else waits for, and blocks until it is on the disk. The commands of a
    /// running engine go through `Shared::commit`, which lets go of the list meanwhile.
    pub fn save(&self) -> Result {
        if self.writer.is_none() {
            return super::write_list(&self.path, &self.text(0)?);
        }
        self.enqueue_to_block()?()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::stalled::Stalled;
    use std::{fs, time::Duration};

    #[test]
    fn reader_can_work_while_a_slow_write_waits_and_commands_cannot_overtake_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("seeds.json");
        let mut store = Store::load(path.clone()).unwrap();
        store.start_writer().unwrap();
        let (started, ready) = mpsc::channel();
        let (resume, wait) = mpsc::channel();
        // Stall the writer deterministically rather than depending on disk speed.
        store
            .submit(move |result| {
                result.unwrap();
                started.send(()).unwrap();
                wait.recv_timeout(Duration::from_secs(10)).unwrap();
            })
            .unwrap();
        ready.recv_timeout(Duration::from_secs(10)).unwrap();
        let store = parking_lot::Mutex::new(store);
        let mut first = {
            let mut s = store.lock();
            s.settings.max_active_downloads = 10;
            s.enqueue().unwrap()
        };
        assert!(matches!(
            first.try_recv(),
            Err(oneshot::error::TryRecvError::Empty)
        ));
        assert_eq!(store.try_lock().unwrap().settings.max_active_downloads, 10);
        resume.send(()).unwrap();
        first.blocking_recv().unwrap().unwrap();
        let mut s = store.lock();
        s.settings.max_active_downloads = 20;
        s.save().unwrap();
        assert_eq!(
            Store::load(path.clone())
                .unwrap()
                .settings
                .max_active_downloads,
            20
        );
        assert_eq!(
            Store::load(path.with_extension("json.bak"))
                .unwrap()
                .settings
                .max_active_downloads,
            10
        );
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(s.enqueue().unwrap().blocking_recv().unwrap().is_err());
        fs::remove_dir(&path).unwrap();
        s.save().unwrap();
    }

    /// Three come while the disk is busy with the one before them: nobody waits to hand a text over, no line of
    /// texts builds up, and the one write that follows, of the newest, answers them all.
    #[test]
    fn what_waits_for_the_disk_goes_there_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("seeds.json");
        let mut store = Store::load(path.clone()).unwrap();
        store.start_writer().unwrap();
        let active = |of: &std::path::Path| {
            Store::load(of.to_owned()).unwrap().settings.max_active_downloads
        };
        let mut hand_over = |n| {
            store.settings.max_active_downloads = n;
            (store.enqueue().unwrap(), store.writer.clone().unwrap())
        };
        let disk = Stalled::writes_of(&path);
        let (first, writer) = hand_over(10);
        disk.wait_for_a_write();
        let mut waiting: Vec<_> = [20, 30, 40].map(|n| hand_over(n).0).into();
        assert_eq!(writer.next.lock().as_ref().unwrap().replies.len(), 3, "one text, three who wait for it");
        assert!(waiting.iter_mut().all(|r| r.try_recv().is_err()), "nothing is on the disk yet");
        drop(disk);
        first.blocking_recv().unwrap().unwrap();
        waiting.into_iter().for_each(|r| r.blocking_recv().unwrap().unwrap());
        assert_eq!(active(&path), 40);
        assert_eq!(active(&path.with_extension("json.bak")), 10, "20 and 30 were not written by themselves");
    }

    /// The disk refuses the one write that carries the changes of several: none of them is there, and each hears why.
    #[test]
    fn a_refused_write_is_told_to_all_who_waited_for_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("seeds.json");
        let mut store = Store::load(path.clone()).unwrap();
        store.start_writer().unwrap();
        crate::store::saves_fail_after(&path, 1);
        let disk = Stalled::writes_of(&path);
        let first = store.enqueue().unwrap();
        disk.wait_for_a_write();
        store.settings.max_active_downloads = 77;
        let refused = [store.enqueue().unwrap(), store.enqueue().unwrap()];
        drop(disk);
        first.blocking_recv().unwrap().unwrap();
        for receipt in refused {
            let e = receipt.blocking_recv().unwrap().unwrap_err();
            assert!(format!("{e:#}").contains("a test said so"), "{e:#}");
        }
        assert_ne!(Store::load(path.clone()).unwrap().settings.max_active_downloads, 77);
        crate::store::saves_work_again(&path);
        store.save().unwrap();
        assert_eq!(Store::load(path).unwrap().settings.max_active_downloads, 77);
    }

    /// What was handed over is written also when the list goes in the same moment, as at the end of the program.
    #[test]
    fn the_last_text_is_written_after_the_list_is_gone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("seeds.json");
        let mut store = Store::load(path.clone()).unwrap();
        store.start_writer().unwrap();
        let disk = Stalled::writes_of(&path);
        let _first = store.enqueue().unwrap();
        disk.wait_for_a_write();
        store.settings.max_active_downloads = 55;
        let last = store.enqueue().unwrap();
        drop(store);
        drop(disk);
        last.blocking_recv().unwrap().unwrap();
        assert_eq!(Store::load(path).unwrap().settings.max_active_downloads, 55);
    }
}
