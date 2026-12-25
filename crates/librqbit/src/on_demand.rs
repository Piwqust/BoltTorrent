//! BoltTorrent: work that comes now and then, done by a task that is there only while there is some. rqbit gives
//! each kind of work of each torrent a task that waits for it and a channel to wake it: some 25 KB for a torrent that
//! nobody asks anything of, and that is what most torrents of a long list are.

use std::sync::atomic::{AtomicU8, Ordering};

const NOBODY: u8 = 0;
/// Somebody is at it, and has seen all there was when it looked last.
const AT_WORK: u8 = 1;
/// Somebody is at it, and there may be more to do since it looked last.
const CALLED: u8 = 2;

/// Whether somebody does this work now.
#[derive(Default)]
pub(crate) struct OnDemand(AtomicU8);

impl OnDemand {
    /// There is something to do; what it is was written down before this. True when nobody is at it: the caller
    /// starts a task for it, and that one works until [`Self::rest`] lets it go.
    #[must_use = "nobody does the work unless a task is started"]
    pub fn call(&self) -> bool {
        self.0.swap(CALLED, Ordering::AcqRel) == NOBODY
    }

    /// Whoever is at it sees nothing more to do. True: it ends. False: it was called since it looked last, and
    /// looks again.
    pub fn rest(&self) -> bool {
        let free = self.0.compare_exchange(AT_WORK, NOBODY, Ordering::AcqRel, Ordering::Acquire);
        if free.is_err() {
            self.0.swap(AT_WORK, Ordering::AcqRel);
        }
        free.is_ok()
    }

    /// Whoever was at it could not go on: the next call starts somebody anew.
    pub fn give_up(&self) {
        self.0.store(NOBODY, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::OnDemand;

    #[test]
    fn one_at_a_time_and_nothing_is_missed() {
        let work = OnDemand::default();
        assert!(work.call(), "nobody is at it");
        assert!(!work.call() && !work.call());
        assert!(!work.rest(), "there may be more to do");
        assert!(work.rest());
        assert!(work.call(), "it had ended");
        work.give_up();
        assert!(work.call());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn what_is_written_down_before_the_call_is_done() {
        #[derive(Default)]
        struct Shop {
            asked: AtomicUsize,
            done: AtomicUsize,
            at_once: AtomicUsize,
            work: OnDemand,
        }
        let shop = Arc::new(Shop::default());
        let ask = |shop: Arc<Shop>| async move {
            for _ in 0..2000 {
                shop.asked.fetch_add(1, Ordering::SeqCst);
                if shop.work.call() {
                    let shop = shop.clone();
                    tokio::spawn(async move {
                        assert_eq!(shop.at_once.fetch_add(1, Ordering::SeqCst), 0, "two at the same work");
                        loop {
                            let all = shop.asked.load(Ordering::SeqCst);
                            shop.done.store(all, Ordering::SeqCst);
                            shop.at_once.fetch_sub(1, Ordering::SeqCst);
                            if shop.work.rest() {
                                return;
                            }
                            assert_eq!(shop.at_once.fetch_add(1, Ordering::SeqCst), 0);
                        }
                    });
                }
                tokio::task::yield_now().await;
            }
        };
        let all: Vec<_> = (0..4).map(|_| tokio::spawn(ask(shop.clone()))).collect();
        for asked in all {
            asked.await.unwrap();
        }
        // The last one that was started ends when it has seen everything.
        while shop.done.load(Ordering::SeqCst) < 8000 {
            tokio::task::yield_now().await;
        }
    }
}
