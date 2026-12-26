//! What happened to a torrent lately, for the rows: when it was taken last, and what a download received.
//! The hours of a seed's day come with every torrent and the week's sums with the statistics; only two
//! things are asked of the engine for the rows, and rarely: when each torrent gave last (one answer for
//! all of them, every half hour) and what the downloads in sight received by the minute and by the hour.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use gpui_kit::Context;

use crate::{
    api::{Kind, LastUploads, StateName, Torrent},
    format::days_between,
    i18n::{L, Lf},
};

use super::ListView;

/// The answer about everybody is good for so long.
const LAST_FOR: Duration = Duration::from_secs(30 * 60);
/// A download's minutes are asked for again after so long.
const MINUTES_FOR: Duration = Duration::from_secs(30);
/// No more downloads than this are asked about: the rows of one screen.
const MOST: usize = 24;

#[derive(Default)]
pub(super) struct Lately {
    last: LastUploads,
    asked: Option<Instant>,
    /// What came by torrent, and when it was asked for.
    came: HashMap<String, (Instant, Came)>,
}

/// What a download received in each of the last 30 minutes, and in each of the last 24 hours.
#[derive(Clone, Default)]
struct Came {
    minutes: Vec<u64>,
    hours: Vec<u64>,
}

impl Lately {
    /// When somebody took it last, as far as it is known.
    pub fn last(&self, t: &Torrent, now: u64) -> Option<Last> {
        Last::of(t, self.last.at_unix.get(&t.info_hash).copied(), self.last.since_unix, now)
    }

    /// How long it has not been taken, in seconds: the longest where nobody knows.
    pub fn ago(&self, t: &Torrent, now: u64) -> u64 {
        match self.last(t, now) {
            Some(Last::Hour) => 0,
            Some(Last::Hours(h)) => h * 3600,
            Some(Last::Days(d)) => d.max(1) * 86_400,
            Some(Last::Over(d)) => (d + 1) * 86_400,
            None => u64::MAX,
        }
    }

    /// What a download received by the hour of the last day, or by the minute of the last half hour.
    pub fn came(&self, t: &Torrent, half_hour: bool) -> &[u64] {
        match self.came.get(&t.info_hash) {
            Some((_, came)) if half_hour => &came.minutes,
            Some((_, came)) => &came.hours,
            None => &[],
        }
    }
}

/// When a torrent was taken last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Last {
    /// In the hour that runs.
    Hour,
    /// So many hours ago, up to a day.
    Hours(u64),
    /// So many days ago by the calendar.
    Days(u64),
    /// Longer ago than the engine remembers: over so many days.
    Over(u64),
}

impl Last {
    /// By the hours of the last day, else by the quarter of a day the engine remembers (`at` is its end); one it
    /// does not know was taken before it began to count, at `since`.
    pub fn of(t: &Torrent, at: Option<u64>, since: Option<u64>, now: u64) -> Option<Last> {
        if t.uploaded_bytes == 0 {
            return None;
        }
        if let Some(back) = t.up_hours.iter().rev().position(|v| *v > 0) {
            return Some(if back == 0 { Last::Hour } else { Last::Hours(back as u64) });
        }
        Some(match at {
            // The hours above say that it was not in the last day.
            Some(at) => Last::Days(days_between(at.saturating_sub(1), now).max(1) as u64),
            None => Last::Over(now.saturating_sub(since?) / 86_400),
        })
    }

    /// Under the heading "Last taken": "3 h ago".
    pub fn words(self) -> String {
        match self {
            Last::Hour => L("this hour", "в этом часу").to_owned(),
            Last::Hours(n) => Lf!("{n} h ago", "{n} ч назад"),
            Last::Days(1) => L("yesterday", "вчера").to_owned(),
            Last::Days(n) => Lf!("{n} d ago", "{n} дн. назад"),
            Last::Over(0) => String::new(),
            Last::Over(n @ 1..=6) => Lf!("over {n} d ago", "больше {n} дн. назад"),
            Last::Over(7..=29) => L("over a week ago", "больше недели назад").to_owned(),
            Last::Over(_) => L("over a month ago", "больше месяца назад").to_owned(),
        }
    }
}

impl ListView {
    /// Asks what the rows in sight want to know and nobody has told yet. A frame that has it all
    /// asks for nothing, and no clock runs for it: the list is drawn anew by the engine's news.
    pub(super) fn ask_lately(&mut self, rows: &[&Torrent], cx: &mut Context<Self>) {
        let now = Instant::now();
        let old = |at: Instant, dur| now.duration_since(at) >= dur;
        if self.lately.asked.is_none_or(|at| old(at, LAST_FOR)) {
            self.lately.asked = Some(now);
            let call = self.model.read(cx).backend().stats().last_uploads();
            cx.spawn(async move |this, cx| {
                if let Ok(last) = call.await {
                    let _ = this.update(cx, |v, cx| {
                        v.lately.last = last;
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        // One that stands is asked about too: what came before it stopped is in its day.
        let running = |t: &&&Torrent| {
            t.kind == Kind::Intake && !t.finished && t.downloaded_bytes > 0 && t.state != StateName::Error
        };
        for t in rows.iter().filter(running).take(MOST) {
            if self.lately.came.get(&t.info_hash).is_some_and(|m| !old(m.0, MINUTES_FOR)) {
                continue;
            }
            // What is there stays until the answer comes.
            let was = self.lately.came.remove(&t.info_hash).map(|m| m.1).unwrap_or_default();
            self.lately.came.insert(t.info_hash.clone(), (now, was));
            let hash = t.info_hash.clone();
            let call = self.model.read(cx).backend().stats().received(&hash);
            cx.spawn(async move |this, cx| {
                if let Ok(got) = call.await {
                    let _ = this.update(cx, |v, cx| {
                        let came = Came { minutes: got.minutes, hours: got.hours };
                        v.lately.came.insert(hash, (Instant::now(), came));
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        if self.lately.came.len() > 4 * MOST {
            self.lately.came.retain(|_, m| !old(m.0, 4 * MINUTES_FOR));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::list::sort::tests::torrent;

    #[test]
    fn the_last_time_comes_from_the_hours_then_from_the_days() {
        // Noon, wherever this runs.
        let noon = chrono::NaiveDate::from_ymd_opt(2026, 12, 22).unwrap().and_hms_opt(12, 0, 0).unwrap();
        let now = noon.and_local_timezone(chrono::Local).unwrap().timestamp() as u64;
        let mut t = torrent("t", Kind::Air, StateName::Seeding);
        t.uploaded_bytes = 5;
        t.up_hours = vec![0; 24];
        let of = |t: &Torrent, at, since| Last::of(t, at, since, now);
        assert_eq!(of(&t, None, None), None, "nobody knows yet");
        assert_eq!(of(&t, Some(now - 3 * 86_400), None), Some(Last::Days(3)));
        // The time it remembers is a quarter of a day wide, and this one ended at midnight: never «0 d ago».
        assert_eq!(of(&t, Some(now - 12 * 3600), None), Some(Last::Days(1)));
        // It gave a lot, and before anything was counted: that is not «nobody yet».
        assert_eq!(of(&t, None, Some(now - 9 * 86_400)), Some(Last::Over(9)));
        t.up_hours[20] = 9;
        assert_eq!(of(&t, Some(now - 3 * 86_400), None), Some(Last::Hours(3)));
        t.up_hours[23] = 1;
        assert_eq!(of(&t, None, None), Some(Last::Hour));
        t.uploaded_bytes = 0;
        assert_eq!(of(&t, None, Some(1)), None, "nothing went out of it yet");
    }

    #[test]
    fn long_ago_is_said_in_a_few_words() {
        let _g = crate::i18n::own_lang();
        crate::i18n::set_lang(crate::i18n::Lang::En);
        let words = [Last::Hour, Last::Hours(8), Last::Days(1), Last::Days(5), Last::Over(0), Last::Over(3), Last::Over(9), Last::Over(80)]
            .map(Last::words);
        assert_eq!(words, ["this hour", "8 h ago", "yesterday", "5 d ago", "", "over 3 d ago", "over a week ago", "over a month ago"]);
    }
}
