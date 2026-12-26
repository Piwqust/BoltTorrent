//! `StatsApi` over the services.

use super::*;

impl StatsApi for LiveCalls {
    fn history(&self, span: ChartSpan) -> Call<History> {
        self.call(async move |s| Ok(s.history(span)))
    }

    fn window(&self, span: ChartSpan, from_unix: u64, to_unix: u64) -> Call<Vec<WindowShare>> {
        self.call(async move |s| Ok(s.window_shares(span, from_unix, to_unix)))
    }

    fn daily(&self) -> Call<DailyHistory> {
        self.call(async move |s| {
            let (days, archive) = s.daily();
            Ok(DailyHistory {
                days: days
                    .into_iter()
                    .map(|(date, d)| DayTotal {
                        date,
                        up: d.up,
                        down: d.down,
                        peak: d.peak.map(|peak| DayPeak {
                            bytes_per_sec: peak.bytes_per_sec,
                            at_unix: peak.at_unix,
                            kind: peak.kind.into(),
                        }),
                        air: d.air,
                        hours: d.hours,
                        peers_max: d.peers_max,
                    })
                    .collect(),
                archive,
                given: GivenBy {
                    days: [1, 7, 30].map(|days| s.given(days)),
                    months: s.months(),
                },
            })
        })
    }

    fn minutes(&self, hash: &str) -> Call<Vec<u64>> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.minutes(&hash)))
    }

    fn received(&self, hash: &str) -> Call<Received> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.received(&hash)))
    }

    fn upload_days(&self, hash: &str) -> Call<UploadDays> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.upload_days(&hash)))
    }

    fn last_uploads(&self) -> Call<LastUploads> {
        self.call(async move |s| Ok(s.last_uploads()))
    }

    fn session_stats(&self) -> Call<SessionStats> {
        self.call(async move |s| Ok(s.session_stats().into()))
    }
}
