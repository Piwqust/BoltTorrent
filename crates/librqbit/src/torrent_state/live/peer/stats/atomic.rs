use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::Duration,
};

#[derive(Default, Debug)]
pub(crate) struct PeerCountersAtomic {
    pub fetched_bytes: AtomicU64,
    pub uploaded_bytes: AtomicU64,
    pub total_time_connecting_ms: AtomicU64,
    pub incoming_connections: AtomicU32,
    pub outgoing_connection_attempts: AtomicU32,
    pub outgoing_connections: AtomicU32,
    pub errors: AtomicU32,
    pub fetched_chunks: AtomicU32,
    pub downloaded_and_checked_pieces: AtomicU32,
    pub downloaded_and_checked_bytes: AtomicU64,
    pub total_piece_download_ms: AtomicU64,
    pub times_stolen_from_me: AtomicU32,
    pub times_i_stole: AtomicU32,
    /// Connections whose payload was RC4-encrypted (MSE).
    pub encrypted_connections: AtomicU32,
}

impl PeerCountersAtomic {
    const fn new() -> Self {
        Self {
            fetched_bytes: AtomicU64::new(0),
            uploaded_bytes: AtomicU64::new(0),
            total_time_connecting_ms: AtomicU64::new(0),
            incoming_connections: AtomicU32::new(0),
            outgoing_connection_attempts: AtomicU32::new(0),
            outgoing_connections: AtomicU32::new(0),
            errors: AtomicU32::new(0),
            fetched_chunks: AtomicU32::new(0),
            downloaded_and_checked_pieces: AtomicU32::new(0),
            downloaded_and_checked_bytes: AtomicU64::new(0),
            total_piece_download_ms: AtomicU64::new(0),
            times_stolen_from_me: AtomicU32::new(0),
            times_i_stole: AtomicU32::new(0),
            encrypted_connections: AtomicU32::new(0),
        }
    }

    pub(crate) fn on_piece_completed(&self, piece_len: u64, elapsed: Duration) {
        #[allow(clippy::cast_possible_truncation)]
        let elapsed = elapsed.as_millis() as u64;
        self.total_piece_download_ms
            .fetch_add(elapsed, Ordering::Release);
        self.downloaded_and_checked_pieces
            .fetch_add(1, Ordering::Release);
        self.downloaded_and_checked_bytes
            .fetch_add(piece_len, Ordering::Relaxed);
    }

    pub(crate) fn average_piece_download_time(&self) -> Option<Duration> {
        let downloaded_pieces = self.downloaded_and_checked_pieces.load(Ordering::Acquire);
        let total_download_time = self.total_piece_download_ms.load(Ordering::Acquire);
        if total_download_time == 0 || downloaded_pieces == 0 {
            return None;
        }
        Some(Duration::from_millis(
            total_download_time / downloaded_pieces as u64,
        ))
    }
}

/// BoltTorrent: the pauses before a peer that was lost is tried again, as rqbit has them: ten seconds, then six times
/// as long each time and an hour at most, with a random part on top so that not everybody is tried at once. After a
/// day of them it is given up.
#[derive(Debug, Default)]
pub(crate) struct Backoff {
    tries: u8,
    waited_secs: u32,
}

impl Backoff {
    const LONGEST: u32 = 3600;
    const ALL_TOGETHER: u32 = 86_400;

    pub fn next(&mut self) -> Option<Duration> {
        let plain = 10u32.saturating_mul(6u32.saturating_pow(self.tries.into())).min(Self::LONGEST);
        let pause = Duration::from_secs(plain.into()).mul_f32(1. + rand::random::<f32>());
        let waited = self.waited_secs + u32::try_from(pause.as_secs()).unwrap_or(u32::MAX);
        if waited > Self::ALL_TOGETHER {
            self.waited_secs = Self::ALL_TOGETHER;
            return None;
        }
        self.waited_secs = waited;
        self.tries = self.tries.saturating_add(1);
        Some(pause)
    }
}

/// BoltTorrent: what was counted of a peer. Most peers a torrent knows are only addresses, with nothing to count.
#[derive(Debug, Default)]
pub(crate) struct PeerStats {
    counters: Option<Arc<PeerCountersAtomic>>,
    pub backoff: Backoff,
}

impl PeerStats {
    /// To read.
    pub fn counted(&self) -> &PeerCountersAtomic {
        static NOTHING: PeerCountersAtomic = PeerCountersAtomic::new();
        self.counters.as_deref().unwrap_or(&NOTHING)
    }

    /// To count in.
    pub fn counters(&mut self) -> &Arc<PeerCountersAtomic> {
        self.counters.get_or_insert_default()
    }

    pub fn reset_backoff(&mut self) {
        self.backoff = Backoff::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_peer_is_tried_less_and_less_often_for_a_day() {
        let mut backoff = Backoff::default();
        let pauses: Vec<f32> = std::iter::from_fn(|| backoff.next()).map(|p| p.as_secs_f32()).collect();
        for (pause, plain) in pauses.iter().zip([10., 60., 360., 2160., 3600., 3600.]) {
            assert!((plain..=plain * 2.).contains(pause), "{pauses:?}");
        }
        let all: f32 = pauses.iter().sum();
        assert!(all <= 86_400. && all > 86_400. - 7200., "{all}: {pauses:?}");
        assert!(backoff.next().is_none() && backoff.next().is_none(), "given up for good");
    }

    #[test]
    fn nothing_is_counted_of_a_peer_never_met() {
        let mut stats = PeerStats::default();
        assert_eq!(stats.counted().uploaded_bytes.load(Ordering::Relaxed), 0);
        assert!(stats.counters.is_none());
        stats.counters().uploaded_bytes.fetch_add(5, Ordering::Relaxed);
        assert_eq!(stats.counted().uploaded_bytes.load(Ordering::Relaxed), 5);
        assert_eq!(PeerStats::default().counted().uploaded_bytes.load(Ordering::Relaxed), 0);
    }
}
