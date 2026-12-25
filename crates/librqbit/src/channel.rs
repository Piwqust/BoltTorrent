//! BoltTorrent: a channel without a limit that takes memory for what is in it only. tokio's has room for 32 messages
//! from the moment it is made, and for what is written to a peer that was 7 KB for each one, silent or not.

use std::{
    collections::VecDeque,
    future::poll_fn,
    sync::Arc,
    task::{Context, Poll, Waker},
};

use parking_lot::Mutex;
use tokio::sync::Notify;

struct Shared<T> {
    state: Mutex<State<T>>,
    /// Told when the receiver is gone.
    closed: Notify,
}

struct State<T> {
    queue: VecDeque<T>,
    senders: usize,
    is_closed: bool,
    receiver: Option<Waker>,
}

pub(crate) struct Sender<T>(Arc<Shared<T>>);

pub(crate) struct Receiver<T>(Arc<Shared<T>>);

/// The receiver is gone.
#[derive(Debug, thiserror::Error)]
#[error("channel closed")]
pub struct Closed;

#[cfg(test)]
#[derive(Debug)]
pub(crate) struct Empty;

pub(crate) fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let state = State { queue: VecDeque::new(), senders: 1, is_closed: false, receiver: None };
    let shared = Arc::new(Shared { state: Mutex::new(state), closed: Notify::new() });
    (Sender(shared.clone()), Receiver(shared))
}

impl<T> Sender<T> {
    pub(crate) fn send(&self, message: T) -> Result<(), Closed> {
        let waker = {
            let mut state = self.0.state.lock();
            if state.is_closed {
                return Err(Closed);
            }
            state.queue.push_back(message);
            state.receiver.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
        Ok(())
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.0.state.lock().is_closed
    }

    /// Returns when the receiver is gone.
    pub(crate) async fn closed(&self) {
        let mut closed = std::pin::pin!(self.0.closed.notified());
        closed.as_mut().enable();
        if !self.is_closed() {
            closed.await;
        }
    }

    pub(crate) fn same_channel(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        self.0.state.lock().senders += 1;
        Self(self.0.clone())
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let waker = {
            let mut state = self.0.state.lock();
            state.senders -= 1;
            if state.senders > 0 {
                return;
            }
            state.receiver.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> std::fmt::Debug for Sender<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sender")
    }
}

impl<T> Receiver<T> {
    /// The next message; None when there is no sender any more. A wait that is dropped loses nothing.
    pub(crate) async fn recv(&mut self) -> Option<T> {
        poll_fn(|cx| self.poll_recv(cx)).await
    }

    fn poll_recv(&mut self, cx: &Context<'_>) -> Poll<Option<T>> {
        let mut state = self.0.state.lock();
        if let Some(message) = state.queue.pop_front() {
            return Poll::Ready(Some(message));
        }
        if state.senders == 0 {
            return Poll::Ready(None);
        }
        // Nothing to come for a while, as far as anybody knows.
        state.queue = VecDeque::new();
        match &mut state.receiver {
            Some(waker) => waker.clone_from(cx.waker()),
            none => *none = Some(cx.waker().clone()),
        }
        Poll::Pending
    }

    #[cfg(test)]
    pub(crate) fn try_recv(&mut self) -> Result<T, Empty> {
        self.0.state.lock().queue.pop_front().ok_or(Empty)
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        let left = {
            let mut state = self.0.state.lock();
            state.is_closed = true;
            std::mem::take(&mut state.queue)
        };
        self.0.closed.notify_waiters();
        // Not with the lock held: a message may have a sender in it.
        drop(left);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn everything_comes_in_its_order_and_then_the_end() {
        let (tx, mut rx) = channel();
        let all: Vec<_> = (0..4u32)
            .map(|who| {
                let tx = tx.clone();
                tokio::spawn(async move {
                    for i in 0..5000u32 {
                        tx.send((who, i)).unwrap();
                        if i % 97 == 0 {
                            tokio::task::yield_now().await;
                        }
                    }
                })
            })
            .collect();
        drop(tx);
        let mut next = [0; 4];
        while let Some((who, i)) = rx.recv().await {
            assert_eq!(i, next[who as usize]);
            next[who as usize] += 1;
        }
        assert_eq!(next, [5000; 4]);
        for sent in all {
            sent.await.unwrap();
        }
    }

    #[tokio::test]
    async fn a_sender_hears_that_the_receiver_is_gone() {
        let (tx, rx) = channel();
        let other = tx.clone();
        assert!(tx.same_channel(&other) && !tx.same_channel(&channel().0));
        tx.send(1).unwrap();
        let short = Duration::from_millis(20);
        assert!(tokio::time::timeout(short, tx.closed()).await.is_err());
        let (heard, ()) = tokio::join!(tokio::time::timeout(short * 100, tx.closed()), async {
            tokio::task::yield_now().await;
            drop(rx);
        });
        assert!(heard.is_ok() && other.is_closed() && other.send(2).is_err());
        other.closed().await;
    }

    #[tokio::test]
    async fn an_empty_one_takes_nothing() {
        let (tx, mut rx) = channel();
        for i in 0..100 {
            tx.send(i).unwrap();
        }
        for i in 0..100 {
            assert_eq!(rx.recv().await, Some(i));
        }
        assert!(tokio::time::timeout(Duration::from_millis(10), rx.recv()).await.is_err());
        assert_eq!(tx.0.state.lock().queue.capacity(), 0);
        assert!(rx.try_recv().is_err());
    }
}
