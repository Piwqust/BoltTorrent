//! BoltTorrent: the buffers that messages of peers are read into and written from. Every connection had two of its
//! own, 50 KB, from its first byte to its last, and most peers of a seed say nothing for minutes. Now a connection
//! has one only while there are bytes in it, and the next one takes the same memory.

use std::ops::{Deref, DerefMut};

use parking_lot::Mutex;

/// Buffers of `N` bytes that nobody uses now.
pub(crate) struct SpareBuffers<const N: usize>(Mutex<Vec<Box<[u8]>>>);

impl<const N: usize> SpareBuffers<N> {
    /// As many as this wait for the next message; more of them go back to the system.
    const KEPT: usize = 16;

    pub(crate) const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// One of them. What is in it is what the last one who had it left there.
    pub(crate) fn take(&'static self) -> Buffer {
        let spare = self.0.lock().pop();
        let bytes = spare.unwrap_or_else(|| vec![0; N].into_boxed_slice());
        Buffer { bytes, home: &self.0, kept: Self::KEPT }
    }
}

/// It goes back to the others when it is dropped.
pub(crate) struct Buffer {
    bytes: Box<[u8]>,
    home: &'static Mutex<Vec<Box<[u8]>>>,
    kept: usize,
}

impl Drop for Buffer {
    fn drop(&mut self) {
        let mut spare = self.home.lock();
        if spare.len() < self.kept {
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
        assert_eq!(SPARE.0.lock().len(), 16);
    }
}
