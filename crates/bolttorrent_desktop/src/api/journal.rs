//! What happened: the engine's journal, the journal of a torrent, the program's log.

use super::{Call, EngineEvent, JournalLine, LogLine};

/// The journal's revision and its rows, newest first (cleared ones too: `EngineEvent::hidden`).
pub type Journal = (u64, Vec<EngineEvent>);

pub trait JournalApi: Send + Sync + 'static {
    /// `events()` of api.ts: the journal of engine events, newest first (`Backend::events` is the news
    /// stream).
    fn engine_events(&self) -> Call<Journal>;
    /// Clears rows (`EngineEvent::id`) from the journal's lists, or brings them back (`hidden`
    /// false); nothing is removed. Answers the journal's new revision.
    fn hide_events(&self, ids: Vec<u64>, hidden: bool) -> Call<u64>;
    /// The journal of this torrent, or of one `peer` of it (`JournalLine::peer`; an address
    /// without a port is all its connections): the entries after `after`, oldest first.
    fn torrent_log(
        &self,
        hash: &str,
        peer: Option<String>,
        after: Option<u64>,
    ) -> Call<Vec<JournalLine>>;
    fn logs(&self) -> Call<Vec<LogLine>>;
}
