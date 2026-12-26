//! `StatsApi` of the demo.

use super::*;

impl StatsApi for DemoCalls {
    fn history(&self, span: ChartSpan) -> Call<History> {
        self.now(|s| {
            Ok(match span {
                ChartSpan::HalfHour => s.history(),
                long => s.long_history(long),
            })
        })
    }

    fn window(&self, span: ChartSpan, from_unix: u64, to_unix: u64) -> Call<Vec<WindowShare>> {
        self.now(|s| {
            Ok(match span {
                ChartSpan::HalfHour => s.window(from_unix, to_unix),
                long => s.long_window(long, from_unix, to_unix),
            })
        })
    }

    fn daily(&self) -> Call<DailyHistory> {
        self.now(|s| {
            Ok(DailyHistory {
                days: s.days.clone(),
                archive: Default::default(),
                given: s.given_by(),
            })
        })
    }

    fn minutes(&self, hash: &str) -> Call<Vec<u64>> {
        self.now(|s| {
            let t = s.find(hash)?;
            // The torrent's half hour of seconds, summed by the minute.
            let up = &t.hist.up;
            let start = up.len().saturating_sub(30 * 60);
            let mut out = vec![0u64; 30];
            for (i, v) in up[start..].iter().enumerate() {
                let k = (i + 30 * 60 - (up.len() - start)) / 60;
                out[k.min(29)] += *v as u64;
            }
            Ok(out)
        })
    }

    fn received(&self, hash: &str) -> Call<Received> {
        self.now(|s| s.received(hash))
    }

    fn upload_days(&self, hash: &str) -> Call<UploadDays> {
        self.now(|s| Ok(s.upload_days(hash)))
    }

    fn last_uploads(&self) -> Call<LastUploads> {
        self.now(|s| Ok(s.last_uploads()))
    }

    fn session_stats(&self) -> Call<SessionStats> {
        self.now(|s| Ok(s.session_stats()))
    }
}
