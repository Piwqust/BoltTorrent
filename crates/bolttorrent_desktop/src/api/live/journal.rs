//! `JournalApi` over the services.

use super::*;

impl JournalApi for LiveCalls {
    fn engine_events(&self) -> Call<Journal> {
        self.call(async move |s| {
            let (rev, rows) = s.journal();
            let rows = rows
                .into_iter()
                .map(|(id, e)| EngineEvent { id, ..e.into() })
                .collect();
            Ok((rev, rows))
        })
    }

    fn hide_events(&self, ids: Vec<u64>, hidden: bool) -> Call<u64> {
        self.call(async move |s| s.hide_events(&ids, hidden).await)
    }

    fn torrent_log(
        &self,
        hash: &str,
        peer: Option<String>,
        after: Option<u64>,
    ) -> Call<Vec<JournalLine>> {
        let filter = core::JournalFilter {
            info_hash: Some(hash.to_owned()),
            peer,
            after,
            ..Default::default()
        };
        self.call(async move |s| s.torrent_log(&filter))
    }

    fn logs(&self) -> Call<Vec<LogLine>> {
        self.call(async move |s| Ok(s.logs().into_iter().map(log_line).collect()))
    }
}
