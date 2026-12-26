//! What was given and taken, by time: the charts, the days, the session's numbers.

use super::{
    Call, ChartSpan, DailyHistory, History, LastUploads, Received, SessionStats, UploadDays,
    WindowShare,
};

pub trait StatsApi: Send + Sync + 'static {
    fn history(&self, span: ChartSpan) -> Call<History>;
    /// What each torrent moved between two moments of the history of `span` (the hero's brush).
    fn window(&self, span: ChartSpan, from_unix: u64, to_unix: u64) -> Call<Vec<WindowShare>>;
    fn daily(&self) -> Call<DailyHistory>;
    /// Bytes the torrent uploaded in each of the last 30 minutes, oldest first (30 values; the
    /// last is the current minute so far).
    fn minutes(&self, hash: &str) -> Call<Vec<u64>>;
    /// What a download received by the minute, the hour and the quarter of a day.
    fn received(&self, hash: &str) -> Call<Received>;
    /// The torrent's upload by the quarter of a day, a month back.
    fn upload_days(&self, hash: &str) -> Call<UploadDays>;
    /// When each torrent uploaded last, all in one answer.
    fn last_uploads(&self) -> Call<LastUploads>;
    fn session_stats(&self) -> Call<SessionStats>;
}
