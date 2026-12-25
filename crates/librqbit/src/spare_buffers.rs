//! BoltTorrent: buffers for messages of peers and for what is hashed. Every connection had two of its own, 50 KB, from
//! its first byte to its last, and most peers of a seed say nothing for minutes. Now a connection has one only while
//! there are bytes in it, and the next one takes the same memory. When nobody has asked for one in a while, they go
//! back to the system ([`mind`]).

use std::{
    ops::{Deref, DerefMut},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use parking_lot::Mutex;

/// Buffers of `N` bytes that nobody uses now, `KEPT` of them at most: more go back to the system.
pub(crate) struct SpareBuffers<const N: usize, const KEPT: usize = 16>(Shelf);

struct Shelf {
    spare: Mutex<Vec<Box<[u8]>>>,
    /// One was taken since the last look.
    asked: AtomicBool,
    kept: usize,
}

impl<const N: usize, const KEPT: usize> SpareBuffers<N, KEPT> {
    pub(crate) const fn new() -> Self {
        Self(Shelf { spare: Mutex::new(Vec::new()), asked: AtomicBool::new(false), kept: KEPT })
    }

    /// One of them. What is in it is what the last one who had it left there.
    pub(crate) fn take(&'static self) -> Buffer {
        self.0.asked.store(true, Ordering::Relaxed);
        let spare = self.0.spare.lock().pop();
        let bytes = spare.unwrap_or_else(|| vec![0; N].into_boxed_slice());
        Buffer { bytes, home: &self.0 }
    }

    fn look(&self) {
        if !self.0.asked.swap(false, Ordering::Relaxed) {
            *self.0.spare.lock() = Vec::new();
        }
    }
}

/// It goes back to the others when it is dropped.
pub(crate) struct Buffer {
    bytes: Box<[u8]>,
    home: &'static Shelf,
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let mut spare = self.home.spare.lock();
        if spare.len() < self.home.kept {
            spare.push(std::mem::take(&mut self.bytes));
        }
    }
}

impl Deref for Buffer {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.bytes
    }
}

impl DerefMut for Buffer {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }
}

/// The task of a session that gives back what nobody has asked for since its last look.
pub(crate) async fn mind() -> anyhow::Result<()> {
    loop {
        tokio::time::sleep(Duration::from_secs(10)).await;
        crate::read_buf::SPARE.look();
        crate::peer_connection::WRITE_BUFFERS.look();
        crate::file_ops::HASH_BUFFERS.look();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_buffer_goes_from_hand_to_hand() {
        static SPARE: SpareBuffers<64> = SpareBuffers::new();
        let mut one = SPARE.take();
        assert_eq!(*one, [0; 64]);
        one[0] = 7;
        let at = one.as_ptr();
        drop(one);
        let again = SPARE.take();
        assert_eq!(again.as_ptr(), at);
        assert_ne!(SPARE.take().as_ptr(), at, "that one is in use");
        let many: Vec<_> = (0..40).map(|_| SPARE.take()).collect();
        drop((again, many));
        assert_eq!(SPARE.0.spare.lock().len(), 16);
    }

    #[test]
    fn what_nobody_asks_for_goes_back() {
        static SPARE: SpareBuffers<64, 2> = SpareBuffers::new();
        drop((SPARE.take(), SPARE.take(), SPARE.take()));
        let kept = || SPARE.0.spare.lock().len();
        assert_eq!(kept(), 2);
        SPARE.look();
        assert_eq!(kept(), 2, "asked for a moment ago");
        let one = SPARE.take();
        SPARE.look();
        SPARE.look();
        assert_eq!(kept(), 0);
        drop(one);
        assert_eq!(kept(), 1, "it was in use all the time");
        SPARE.look();
        assert_eq!(kept(), 0);
    }
}
