//! The numbers of the Statistics screen, apart from how they are drawn: the periods, the
//! columns of the chart, the records, the ratio over time, the hours of the week, the
//! breakdowns of the torrents and the CSV export. Everything here is plain data, so it is
//! tested without a window.

use std::collections::BTreeMap;

use chrono::{Datelike as _, Days, Months, NaiveDate};
use bolttorrent_core::{DailyArchive, UpDown};

use crate::{
    api::{DayPeak, DayTotal, Kind, Torrent},
    format::{self, parse_ymd},
    i18n::{L, Lang, lang},
};

/// What the screen sums up: the figures, the chart, the ratio line, the hours and Air's part
/// follow it; the records and the year grid do not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Period {
    Week,
    #[default]
    Month,
    Year,
    All,
}

impl Period {
    pub const ALL: [Period; 4] = [Period::Week, Period::Month, Period::Year, Period::All];

    /// `--stats-period`: 7d, 30d, 12m or all.
    pub fn parse(s: &str) -> Option<Period> {
        match s {
            "7d" => Some(Period::Week),
            "30d" => Some(Period::Month),
            "12m" => Some(Period::Year),
            "all" => Some(Period::All),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Period::Week => L("7 days", "7 дней"),
            Period::Month => L("30 days", "30 дней"),
            Period::Year => L("12 months", "12 месяцев"),
            Period::All => L("All time", "Всё время"),
        }
    }

    /// What a change is measured against: "vs the previous 7 days".
    pub fn versus(self) -> &'static str {
        match self {
            Period::Week => L("vs the previous 7 days", "к прошлым 7 дням"),
            Period::Month => L("vs the previous 30 days", "к прошлым 30 дням"),
            Period::Year => L("vs the previous 12 months", "к прошлым 12 месяцам"),
            Period::All => "",
        }
    }

    /// The days the period covers, up to today; `first` is the first day of the daily
    /// history. Twelve months are whole calendar months, the current one so far.
    pub fn span(self, today: NaiveDate, first: Option<NaiveDate>) -> Span {
        let start = match self {
            Period::Week => today - Days::new(6),
            Period::Month => today - Days::new(29),
            Period::Year => month_start(today) - Months::new(11),
            Period::All => first.unwrap_or(today).min(today),
        };
        Span { start, end: today }
    }

    /// Long periods are drawn a column a month.
    pub fn monthly(self, span: Span) -> bool {
        match self {
            Period::Week | Period::Month => false,
            Period::Year => true,
            Period::All => span.days() > 62,
        }
    }
}

/// Days from `start` to `end`, both included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl Span {
    pub fn days(self) -> u64 {
        (self.end - self.start).num_days().max(0) as u64 + 1
    }

    pub fn contains(self, date: NaiveDate) -> bool {
        (self.start..=self.end).contains(&date)
    }

    /// The span as long right before this one, to compare with.
    pub fn before(self) -> Span {
        let end = self.start - Days::new(1);
        Span {
            start: end - Days::new(self.days() - 1),
            end,
        }
    }
}

/// A month on its own, "May" / "май": the short names of `format` are for dates ("9 мая").
pub fn month_name(date: NaiveDate) -> &'static str {
    match format::month_short(date) {
        "мая" => "май",
        other => other,
    }
}

pub fn month_start(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

fn month_end(date: NaiveDate) -> NaiveDate {
    (month_start(date) + Months::new(1)) - Days::new(1)
}

/// Months from `a`'s to `b`'s.
fn months_between(a: NaiveDate, b: NaiveDate) -> i64 {
    (b.year() as i64 * 12 + b.month0() as i64) - (a.year() as i64 * 12 + a.month0() as i64)
}

/// The Monday of `date`'s week.
pub fn week_start(date: NaiveDate) -> NaiveDate {
    date - Days::new(date.weekday().num_days_from_monday().into())
}

/// Traffic added up over some days.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sum {
    pub up: u64,
    pub down: u64,
    /// Air's part, from the days that kept it.
    pub air: UpDown,
    /// The traffic of days that kept no split (their traffic came before it was kept).
    pub unsplit: UpDown,
    pub peak: Option<DayPeak>,
    pub peers: u32,
    /// Days with something sent.
    pub active: u32,
}

impl Sum {
    fn add(&mut self, day: &DayTotal) {
        self.up = self.up.saturating_add(day.up);
        self.down = self.down.saturating_add(day.down);
        match day.air {
            Some(air) => {
                self.air.up = self.air.up.saturating_add(air.up);
                self.air.down = self.air.down.saturating_add(air.down);
            }
            None => {
                self.unsplit.up = self.unsplit.up.saturating_add(day.up);
                self.unsplit.down = self.unsplit.down.saturating_add(day.down);
            }
        }
        if let Some(peak) = day.peak
            && self
                .peak
                .is_none_or(|best| peak.bytes_per_sec > best.bytes_per_sec)
        {
            self.peak = Some(peak);
        }
        self.peers = self.peers.max(day.peers_max);
        self.active += u32::from(day.up > 0);
    }

    /// Intake's part: what is neither Air's nor unsplit.
    pub fn intake(&self) -> UpDown {
        UpDown {
            up: self.up.saturating_sub(self.air.up + self.unsplit.up),
            down: self.down.saturating_sub(self.air.down + self.unsplit.down),
        }
    }

    pub fn ratio(&self) -> Option<f64> {
        ratio(self.up, self.down)
    }
}

pub fn ratio(up: u64, down: u64) -> Option<f64> {
    (down > 0).then(|| up as f64 / down as f64)
}

/// The change from `before` to `now` as a share (0.12 for +12 %); None when there was nothing
/// before to compare with.
pub fn change(now: f64, before: f64) -> Option<f64> {
    (before > 0.).then(|| now / before - 1.)
}

/// "+12 %" / "−8 %" (Russian puts a space before the sign, English does not).
pub fn signed_percent(share: f64) -> String {
    let p = (share * 100.).round();
    let space = match lang() {
        Lang::En => "",
        Lang::Ru => " ",
    };
    let sign = if p > 0. {
        "+"
    } else if p < 0. {
        "−"
    } else {
        "±"
    };
    format!("{sign}{}{space}%", group_digits(p.abs() as u64))
}

/// 12345 as "12 345" / "12,345".
pub fn group_digits(n: u64) -> String {
    let digits = n.to_string();
    let sep = match lang() {
        Lang::En => ',',
        Lang::Ru => '\u{a0}',
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(c);
    }
    out
}

/// One column of the chart: a day, or a month of long periods.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bucket {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub sum: Sum,
}

/// The best of something and when.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Best<T> {
    pub date: NaiveDate,
    pub value: T,
}

/// The all-time highs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Records {
    /// Sent and received in a day, a week (Monday on) and a calendar month.
    pub day: Option<Best<u64>>,
    pub week: Option<Best<u64>>,
    /// The best week's last day so far: its Sunday, or today for this week.
    pub week_end: Option<NaiveDate>,
    pub month: Option<Best<u64>>,
    pub peak: Option<DayPeak>,
    pub streak: u32,
    pub longest_streak: u32,
    /// The first day of the longest streak, when the kept days still hold it.
    pub longest_from: Option<NaiveDate>,
    pub peers: Option<Best<u32>>,
}

/// The ratio after each day of a span, sent over received since the first day of all.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RatioLine {
    /// The ratio when the span began; None while nothing was received.
    pub before: Option<f64>,
    pub points: Vec<Option<f64>>,
}

/// Traffic by weekday (Monday first) and hour: the average day of each weekday.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeekHours {
    pub cells: [[f64; 24]; 7],
    /// Days whose hours are known.
    pub days: u32,
}

impl WeekHours {
    pub fn max(&self) -> f64 {
        self.cells.iter().flatten().copied().fold(0., f64::max)
    }

    /// The busiest weekday and hour.
    pub fn busiest(&self) -> Option<(usize, usize)> {
        let mut best = None;
        let mut top = 0.;
        for (wd, row) in self.cells.iter().enumerate() {
            for (h, &v) in row.iter().enumerate() {
                if v > top {
                    top = v;
                    best = Some((wd, h));
                }
            }
        }
        best
    }
}

/// The daily history with its dates read, oldest first.
pub struct History<'a> {
    pub days: Vec<(NaiveDate, &'a DayTotal)>,
    pub archive: &'a DailyArchive,
    pub today: NaiveDate,
}

impl<'a> History<'a> {
    pub fn new(days: &'a [DayTotal], archive: &'a DailyArchive, today: NaiveDate) -> Self {
        let mut days: Vec<_> = days
            .iter()
            .filter_map(|day| Some((parse_ymd(&day.date)?, day)))
            .filter(|(date, _)| *date <= today)
            .collect();
        days.sort_by_key(|(date, _)| *date);
        Self {
            days,
            archive,
            today,
        }
    }

    /// The first day of the daily history.
    pub fn first(&self) -> Option<NaiveDate> {
        self.days.first().map(|(date, _)| *date)
    }

    /// The first day anything was noted, the archive's included.
    pub fn since(&self) -> Option<NaiveDate> {
        let archived = self.archive.first_day.as_deref().and_then(parse_ymd);
        match (archived, self.first()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Whether anything was ever sent or received.
    pub fn moved(&self) -> bool {
        self.archive.up > 0
            || self.archive.down > 0
            || self.days.iter().any(|(_, d)| d.up > 0 || d.down > 0)
    }

    pub fn span(&self, period: Period) -> Span {
        period.span(self.today, self.first())
    }

    fn within(&self, span: Span) -> impl Iterator<Item = &(NaiveDate, &'a DayTotal)> {
        self.days
            .iter()
            .filter(move |(date, _)| span.contains(*date))
    }

    pub fn sum(&self, span: Span) -> Sum {
        let mut sum = Sum::default();
        for (_, day) in self.within(span) {
            sum.add(day);
        }
        sum
    }

    /// How many days of `span` have history: what "a day" is an average over. The program may
    /// be younger than the period, or was not started on some of its days.
    pub fn kept_days(&self, span: Span) -> u64 {
        (self.within(span).count() as u64).max(1)
    }

    /// Whether the daily history reaches back to the start of `span`, so its sum is whole.
    pub fn covers(&self, span: Span) -> bool {
        self.first().is_some_and(|first| first <= span.start)
    }

    /// The columns of the chart: a day each, or a month each for long periods.
    pub fn buckets(&self, period: Period, span: Span) -> Vec<Bucket> {
        let monthly = period.monthly(span);
        let mut buckets: Vec<Bucket> = if monthly {
            (0..=months_between(span.start, span.end))
                .map(|i| {
                    let month = month_start(span.start) + Months::new(i as u32);
                    Bucket {
                        start: month.max(span.start),
                        end: month_end(month).min(span.end),
                        sum: Sum::default(),
                    }
                })
                .collect()
        } else {
            span.start
                .iter_days()
                .take(span.days() as usize)
                .map(|date| Bucket {
                    start: date,
                    end: date,
                    sum: Sum::default(),
                })
                .collect()
        };
        for (date, day) in self.within(span) {
            let i = if monthly {
                months_between(span.start, *date) as usize
            } else {
                (*date - span.start).num_days() as usize
            };
            if let Some(bucket) = buckets.get_mut(i) {
                bucket.sum.add(day);
            }
        }
        buckets
    }

    /// The all-time highs. `totals` is the archive with every day added (it knows the best day
    /// and the longest streak of all time), `streak` the current streak.
    pub fn records(&self, totals: &DailyArchive, streak: u32) -> Records {
        let mut weeks: BTreeMap<NaiveDate, u64> = BTreeMap::new();
        let mut months: BTreeMap<NaiveDate, u64> = BTreeMap::new();
        let mut peak = self.archive.peak.map(|p| DayPeak {
            bytes_per_sec: p.bytes_per_sec,
            at_unix: p.at_unix,
            kind: p.kind.into(),
        });
        let mut peers = self.archive.most_peers.as_ref().and_then(|(date, n)| {
            Some(Best {
                date: parse_ymd(date)?,
                value: *n,
            })
        });
        for (date, day) in &self.days {
            let total = day.up.saturating_add(day.down);
            *weeks.entry(week_start(*date)).or_default() += total;
            *months.entry(month_start(*date)).or_default() += total;
            if let Some(p) = day.peak
                && peak.is_none_or(|best| p.bytes_per_sec > best.bytes_per_sec)
            {
                peak = Some(p);
            }
            if day.peers_max > 0 && peers.is_none_or(|best| day.peers_max > best.value) {
                peers = Some(Best {
                    date: *date,
                    value: day.peers_max,
                });
            }
        }
        let best = |map: BTreeMap<NaiveDate, u64>| {
            map.into_iter()
                .filter(|(_, v)| *v > 0)
                // The earliest of equals: `max_by_key` keeps the last, so walk backwards.
                .rev()
                .max_by_key(|(_, v)| *v)
                .map(|(date, value)| Best { date, value })
        };
        let week = best(weeks);
        let longest = totals.longest_upload_streak;
        Records {
            day: totals.best_day.as_ref().and_then(|(date, value)| {
                Some(Best {
                    date: parse_ymd(date)?,
                    value: *value,
                })
            }),
            week,
            // This week's days to come are not part of it yet.
            week_end: week.map(|b| (b.date + Days::new(6)).min(self.today)),
            month: best(months),
            peak,
            streak,
            longest_streak: longest,
            longest_from: self.run_of(longest),
            peers,
        }
    }

    /// The first day of the earliest run of `n` days in a row with an upload, if the kept days
    /// hold one (an older one has gone into the archive, which keeps only its length).
    fn run_of(&self, n: u32) -> Option<NaiveDate> {
        if n == 0 {
            return None;
        }
        let mut run: Option<(NaiveDate, NaiveDate, u32)> = None;
        for (date, day) in &self.days {
            if day.up == 0 {
                run = None;
                continue;
            }
            run = match run {
                Some((from, last, len)) if last.succ_opt() == Some(*date) => {
                    Some((from, *date, len + 1))
                }
                _ => Some((*date, *date, 1)),
            };
            if let Some((from, _, len)) = run
                && len >= n
            {
                return Some(from);
            }
        }
        None
    }

    /// The ratio after each day of `span`, counting everything since the first day of all.
    pub fn ratio_line(&self, span: Span) -> RatioLine {
        let (mut up, mut down) = (self.archive.up, self.archive.down);
        for (date, day) in &self.days {
            if *date < span.start {
                up = up.saturating_add(day.up);
                down = down.saturating_add(day.down);
            }
        }
        let before = ratio(up, down);
        let mut points = Vec::with_capacity(span.days() as usize);
        let mut days = self.within(span).peekable();
        for date in span.start.iter_days().take(span.days() as usize) {
            while let Some((_, day)) = days.next_if(|(d, _)| *d == date) {
                up = up.saturating_add(day.up);
                down = down.saturating_add(day.down);
            }
            points.push(ratio(up, down));
        }
        RatioLine { before, points }
    }

    /// The average day of each weekday by the hour, over the days of `span` whose hours are
    /// known: sent (`up`) or received. A day without traffic counts as a quiet one.
    pub fn week_hours(&self, span: Span, up: bool) -> WeekHours {
        let mut sums = [[0u64; 24]; 7];
        let mut count = [0u32; 7];
        for (date, day) in self.within(span) {
            let wd = date.weekday().num_days_from_monday() as usize;
            match &day.hours {
                Some(hours) => {
                    let row = if up { &hours.up } else { &hours.down };
                    for (sum, v) in sums[wd].iter_mut().zip(row) {
                        *sum = sum.saturating_add(*v);
                    }
                }
                None if day.up == 0 && day.down == 0 => {}
                None => continue,
            }
            count[wd] += 1;
        }
        let mut out = WeekHours {
            days: count.iter().sum(),
            ..WeekHours::default()
        };
        for wd in 0..7 {
            if count[wd] > 0 {
                for h in 0..24 {
                    out.cells[wd][h] = sums[wd][h] as f64 / count[wd] as f64;
                }
            }
        }
        if !self.within(span).any(|(_, day)| day.hours.is_some()) {
            out.days = 0;
        }
        out
    }
}

// ---- the torrents of the snapshot --------------------------------------------------------------

/// How the top torrents are ranked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rank {
    #[default]
    Uploaded,
    Ratio,
    Seeding,
}

impl Rank {
    pub const ALL: [Rank; 3] = [Rank::Uploaded, Rank::Ratio, Rank::Seeding];

    pub fn label(self) -> &'static str {
        match self {
            Rank::Uploaded => L("Sent", "Отдано"),
            Rank::Ratio => L("Ratio", "Рейтинг"),
            Rank::Seeding => L("Seeding time", "Время раздачи"),
        }
    }
}

/// The first `n` torrents by `rank`, best first, with their value.
pub fn top(torrents: &[Torrent], rank: Rank, n: usize) -> Vec<(&Torrent, f64)> {
    let mut ranked: Vec<(&Torrent, f64)> = torrents
        .iter()
        .filter_map(|t| {
            let v = match rank {
                Rank::Uploaded => t.uploaded_bytes as f64,
                // The same number the list and the details show.
                Rank::Ratio => crate::present::copies(t),
                Rank::Seeding => t.seeding_secs as f64,
            };
            (v > 0.).then_some((t, v))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.name.cmp(&b.0.name)));
    ranked.truncate(n);
    ranked
}

/// What the torrents are grouped by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Group {
    #[default]
    Category,
    Tracker,
}

impl Group {
    pub const ALL: [Group; 2] = [Group::Category, Group::Tracker];

    pub fn label(self) -> &'static str {
        match self {
            Group::Category => L("Categories", "Категории"),
            Group::Tracker => L("Trackers", "Трекеры"),
        }
    }
}

/// A category or a tracker with its torrents' traffic. `name` None: the torrents without one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRow {
    pub name: Option<String>,
    pub torrents: u32,
    pub up: u64,
    pub down: u64,
}

/// The torrents of the snapshot by category or by their first tracker, the most sent first.
pub fn groups(torrents: &[Torrent], by: Group) -> Vec<GroupRow> {
    let mut rows: BTreeMap<Option<String>, GroupRow> = BTreeMap::new();
    for t in torrents {
        let name = match by {
            Group::Category => t.category.clone().filter(|c| !c.is_empty()),
            Group::Tracker => t.trackers.first().map(|tr| tr.host.clone()),
        };
        let row = rows.entry(name.clone()).or_insert(GroupRow {
            name,
            torrents: 0,
            up: 0,
            down: 0,
        });
        row.torrents += 1;
        row.up = row.up.saturating_add(t.uploaded_bytes);
        row.down = row.down.saturating_add(t.downloaded_bytes);
    }
    let mut rows: Vec<GroupRow> = rows.into_values().collect();
    // The named ones by what they sent; the torrents without a name last.
    rows.sort_by(|a, b| {
        a.name
            .is_none()
            .cmp(&b.name.is_none())
            .then(b.up.cmp(&a.up))
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

// ---- export ----------------------------------------------------------------------------------

/// The daily history as CSV, oldest first: bytes, Air's and Intake's parts (empty on days that
/// kept no split), the peak speed with its local time and tab, the most peers at once.
///
/// The first line names the separator for Excel: opened with a double click, it would split by
/// Windows' list separator, which is a semicolon with Russian settings, and put every row in
/// one column. Excel does not show the line; a program that reads the file on its own skips it.
pub fn csv(days: &[DayTotal]) -> String {
    let mut rows: Vec<&DayTotal> = days.iter().collect();
    rows.sort_by(|a, b| a.date.cmp(&b.date));
    let mut out = String::from(
        "sep=,\r\n\
         date,uploaded_bytes,downloaded_bytes,air_uploaded_bytes,air_downloaded_bytes,\
         intake_uploaded_bytes,intake_downloaded_bytes,peak_bytes_per_sec,peak_at,peak_tab,\
         peers_max\r\n",
    );
    for day in rows {
        let split = match day.air {
            Some(air) => [
                air.up,
                air.down,
                day.up.saturating_sub(air.up),
                day.down.saturating_sub(air.down),
            ]
            .map(|v| v.to_string())
            .join(","),
            None if day.up == 0 && day.down == 0 => "0,0,0,0".to_owned(),
            None => ",,,".to_owned(),
        };
        let peak = match day.peak {
            Some(peak) => format!(
                "{},{},{}",
                peak.bytes_per_sec,
                format::local(peak.at_unix).format("%Y-%m-%d %H:%M"),
                match peak.kind {
                    Kind::Air => "air",
                    Kind::Intake => "intake",
                }
            ),
            None => ",,".to_owned(),
        };
        out.push_str(&format!(
            "{},{},{},{split},{peak},{}\r\n",
            day.date, day.up, day.down, day.peers_max
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{TEST_LOCK, set_lang};
    use bolttorrent_core::DayHours;

    fn date(s: &str) -> NaiveDate {
        parse_ymd(s).unwrap()
    }

    fn day(d: &str, up: u64, down: u64) -> DayTotal {
        DayTotal {
            date: d.into(),
            up,
            down,
            air: Some(UpDown {
                up: up / 2,
                down: 0,
            }),
            ..DayTotal::default()
        }
    }

    #[test]
    fn periods_cover_their_days_and_compare_with_as_many_before() {
        let today = date("2026-12-09");
        let week = Period::Week.span(today, None);
        assert_eq!((week.start, week.days()), (date("2026-12-03"), 7));
        assert_eq!(
            week.before(),
            Span {
                start: date("2026-11-26"),
                end: date("2026-12-02")
            }
        );
        assert_eq!(Period::Month.span(today, None).days(), 30);
        let year = Period::Year.span(today, None);
        assert_eq!(year.start, date("2026-01-01"));
        assert_eq!(year.before().end, date("2025-12-31"));
        assert_eq!(year.before().days(), year.days());
        assert_eq!(
            Period::All.span(today, Some(date("2026-11-01"))).start,
            date("2026-11-01")
        );
        assert_eq!(Period::All.span(today, None).days(), 1);
        assert!(!Period::All.monthly(Period::All.span(today, Some(date("2026-10-10")))));
        assert!(Period::All.monthly(Period::All.span(today, Some(date("2026-01-10")))));
        assert_eq!(Period::parse("12m"), Some(Period::Year));
        assert_eq!(Period::parse("year"), None);
    }

    #[test]
    fn sums_split_air_intake_and_days_without_the_split() {
        let archive = DailyArchive::default();
        let mut days = vec![day("2026-12-08", 100, 40), day("2026-12-09", 60, 0)];
        days.push(DayTotal {
            date: "2026-12-07".into(),
            up: 10,
            down: 10,
            peers_max: 9,
            ..DayTotal::default()
        });
        days[0].peers_max = 4;
        let h = History::new(&days, &archive, date("2026-12-09"));
        assert_eq!(h.first(), Some(date("2026-12-07")));
        let sum = h.sum(Period::Week.span(h.today, h.first()));
        assert_eq!((sum.up, sum.down, sum.active, sum.peers), (170, 50, 3, 9));
        assert_eq!(sum.air, UpDown { up: 80, down: 0 });
        assert_eq!(sum.unsplit, UpDown { up: 10, down: 10 });
        assert_eq!(sum.intake(), UpDown { up: 80, down: 40 });
        assert_eq!(sum.ratio(), Some(3.4));
        assert!(h.covers(Span {
            start: date("2026-12-07"),
            end: date("2026-12-09")
        }));
        assert!(!h.covers(Period::Week.span(h.today, None)));
    }

    #[test]
    fn an_average_day_is_one_that_has_history() {
        let archive = DailyArchive::default();
        let days = [
            day("2026-12-07", 10, 0),
            day("2026-12-08", 20, 0),
            day("2026-12-09", 0, 0),
        ];
        let h = History::new(&days, &archive, date("2026-12-09"));
        let span = h.span(Period::Month);
        assert_eq!((span.days(), h.kept_days(span)), (30, 3));
        assert_eq!(h.sum(span).up / h.kept_days(span), 10);
        // Nothing kept yet: no division by zero.
        assert_eq!(History::new(&[], &archive, h.today).kept_days(span), 1);
    }

    /// The history keeps two years, so twelve months have twelve to compare with.
    #[test]
    fn twelve_months_compare_with_the_twelve_before() {
        let archive = DailyArchive::default();
        let today = date("2026-12-31");
        let days: Vec<DayTotal> = (0..762)
            .map(|i| day(&(today - Days::new(i)).to_string(), 1, 0))
            .collect();
        let h = History::new(&days, &archive, today);
        let before = h.span(Period::Year).before();
        assert!(h.covers(before), "{before:?}");
        assert_eq!(h.sum(before).up, before.days());
    }

    #[test]
    fn buckets_are_days_or_calendar_months() {
        let archive = DailyArchive::default();
        let days = [
            day("2026-01-15", 5, 0),
            day("2026-11-30", 7, 1),
            day("2026-12-01", 3, 0),
            day("2026-12-09", 1, 1),
        ];
        let h = History::new(&days, &archive, date("2026-12-09"));
        let span = h.span(Period::Month);
        let daily = h.buckets(Period::Month, span);
        assert_eq!(daily.len(), 30);
        assert_eq!(daily[0].start, date("2026-11-10"));
        assert_eq!(daily[20].sum.up, 7);
        assert_eq!(daily[29].sum.down, 1);
        let span = h.span(Period::Year);
        let monthly = h.buckets(Period::Year, span);
        assert_eq!(monthly.len(), 12);
        assert_eq!(
            (monthly[0].start, monthly[0].end),
            (date("2026-01-01"), date("2026-01-31"))
        );
        assert_eq!(monthly[0].sum.up, 5);
        assert_eq!((monthly[10].sum.up, monthly[11].sum.up), (7, 4));
        assert_eq!(monthly[11].end, date("2026-12-09"));
        let all = h.buckets(Period::All, h.span(Period::All));
        assert_eq!(all.len(), 12);
        assert_eq!(all[0].start, date("2026-01-15"));
    }

    #[test]
    fn records_take_weeks_months_peaks_and_peers_from_days_and_the_archive() {
        let mut archive = DailyArchive::default();
        archive.add_day("2024-03-01", 900, 0);
        archive.most_peers = Some(("2024-03-01".into(), 50));
        archive.peak = Some(bolttorrent_core::DayPeak {
            bytes_per_sec: 10,
            at_unix: 1,
            kind: bolttorrent_core::Kind::Air,
        });
        let mut days = vec![
            day("2026-11-30", 100, 0),
            day("2026-12-01", 100, 0),
            day("2026-12-06", 150, 0),
            day("2026-12-07", 120, 0),
        ];
        days[3].peers_max = 70;
        days[1].peak = Some(DayPeak {
            bytes_per_sec: 99,
            at_unix: 5,
            kind: Kind::Intake,
        });
        let h = History::new(&days, &archive, date("2026-12-09"));
        let mut totals = archive.clone();
        for (_, d) in &h.days {
            totals.add_day(&d.date, d.up, d.down);
        }
        let r = h.records(&totals, 0);
        assert_eq!(
            r.day.map(|b| (b.date, b.value)),
            Some((date("2024-03-01"), 900))
        );
        // Mon 30 Nov – Sun 6 Dec.
        assert_eq!(
            r.week.map(|b| (b.date, b.value)),
            Some((date("2026-11-30"), 350))
        );
        assert_eq!(
            r.month.map(|b| (b.date, b.value)),
            Some((date("2026-12-01"), 370))
        );
        assert_eq!(r.peak.map(|p| p.bytes_per_sec), Some(99));
        assert_eq!(
            r.peers.map(|b| (b.date, b.value)),
            Some((date("2026-12-07"), 70))
        );
        assert_eq!(r.longest_streak, 2);
        // The best week is a finished one; the earliest of the two two-day runs is found.
        assert_eq!(r.week_end, Some(date("2026-12-06")));
        assert_eq!(r.longest_from, Some(date("2026-11-30")));
        // This week, so far: it ends today, not on a Sunday to come.
        let days = [day("2026-12-07", 500, 0), day("2026-12-08", 1, 0)];
        let h = History::new(&days, &archive, date("2026-12-09"));
        let r = h.records(&archive, 0);
        assert_eq!(r.week.map(|b| b.date), Some(date("2026-12-07")));
        assert_eq!(r.week_end, Some(date("2026-12-09")));
    }

    #[test]
    fn the_ratio_line_counts_from_the_first_day_of_all() {
        let mut archive = DailyArchive::default();
        archive.add_day("2025-01-01", 10, 10);
        let days = [
            day("2026-12-01", 30, 0),
            day("2026-12-07", 0, 20),
            day("2026-12-08", 60, 0),
        ];
        let h = History::new(&days, &archive, date("2026-12-09"));
        let line = h.ratio_line(Period::Week.span(h.today, h.first()));
        assert_eq!(line.before, Some(4.));
        assert_eq!(line.points.len(), 7);
        assert_eq!(line.points[0], Some(4.));
        assert_eq!(line.points[4], Some(40. / 30.));
        assert_eq!(line.points[6], Some(100. / 30.));
        let empty = DailyArchive::default();
        let h = History::new(&days[..1], &empty, date("2026-12-09"));
        assert_eq!(h.ratio_line(h.span(Period::Week)).points[6], None);
    }

    #[test]
    fn week_hours_average_each_weekday_and_skip_unknown_days() {
        let archive = DailyArchive::default();
        let hours = |h: usize, v: u64| {
            let mut row = DayHours::default();
            row.up[h] = v;
            row.down[h] = v / 2;
            Some(row)
        };
        let days = [
            // Two Mondays: 21:00 averages 100 and 300.
            DayTotal {
                hours: hours(21, 100),
                ..day("2026-11-30", 100, 50)
            },
            DayTotal {
                hours: hours(21, 300),
                ..day("2026-12-07", 300, 150)
            },
            // A quiet Tuesday counts; a Wednesday with traffic but no hours does not.
            day("2026-12-08", 0, 0),
            day("2026-12-09", 40, 0),
        ];
        let h = History::new(&days, &archive, date("2026-12-09"));
        let week = h.week_hours(h.span(Period::Month), true);
        assert_eq!(week.days, 3);
        assert_eq!(week.cells[0][21], 200.);
        assert_eq!(week.busiest(), Some((0, 21)));
        assert_eq!(
            h.week_hours(h.span(Period::Month), false).cells[0][21],
            100.
        );
        let none = History::new(&days[2..], &archive, date("2026-12-09"));
        assert_eq!(none.week_hours(none.span(Period::Month), true).days, 0);
    }

    fn torrent(name: &str, up: u64, size: u64, secs: u64) -> Torrent {
        let mut t = crate::views::list::sort::tests::torrent(
            name,
            Kind::Air,
            crate::api::StateName::Seeding,
        );
        t.uploaded_bytes = up;
        (t.total_bytes, t.selected_bytes) = (size, size);
        t.seeding_secs = secs;
        t
    }

    /// With a tenth of its files chosen, a torrent's ratio counts the chosen ones, as the list
    /// and the details do.
    #[test]
    fn the_top_shows_the_lists_ratio() {
        let mut t = torrent("part", 200, 1000, 10);
        t.selected_bytes = 100;
        assert_eq!(top(std::slice::from_ref(&t), Rank::Ratio, 5)[0].1, 2.);
        assert_eq!(crate::present::copies(&t), 2.);
    }

    #[test]
    fn torrents_rank_and_group() {
        let mut a = torrent("a", 300, 100, 10);
        let b = torrent("b", 500, 1000, 50);
        let mut c = torrent("c", 0, 100, 0);
        a.category = Some("Linux".into());
        c.category = Some("Video".into());
        let tracker = vec![crate::api::Tracker {
            host: "tracker.example".into(),
            seeders: None,
            leechers: None,
            last_ok_secs: None,
            next_announce_secs: None,
            error: None,
            contacted: false,
            warning: None,
        }];
        a.trackers = tracker.clone();
        let list = [a, b, c];
        let names = |v: Vec<(&Torrent, f64)>| {
            v.into_iter()
                .map(|(t, _)| t.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(top(&list, Rank::Uploaded, 5)), ["b", "a"]);
        assert_eq!(names(top(&list, Rank::Ratio, 5)), ["a", "b"]);
        assert_eq!(names(top(&list, Rank::Seeding, 1)), ["b"]);
        let cats = groups(&list, Group::Category);
        let row = |r: &GroupRow| (r.name.clone(), r.torrents, r.up);
        assert_eq!(
            cats.iter().map(row).collect::<Vec<_>>(),
            [
                (Some("Linux".into()), 1, 300),
                (Some("Video".into()), 1, 0),
                (None, 1, 500)
            ]
        );
        let trackers = groups(&list, Group::Tracker);
        assert_eq!(trackers.len(), 2);
        assert_eq!(trackers[0].name, Some(tracker[0].host.clone()));
    }

    #[test]
    fn csv_has_a_row_a_day_and_blank_split_for_old_days() {
        let mut days = vec![day("2026-12-09", 10, 4), day("2026-12-08", 0, 0)];
        days.push(DayTotal {
            date: "2026-12-07".into(),
            up: 3,
            down: 1,
            ..DayTotal::default()
        });
        days[0].peers_max = 12;
        let text = csv(&days);
        assert!(text.starts_with("sep=,\r\n"), "Excel splits it with any list separator");
        let lines: Vec<&str> = text.lines().skip(1).collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[0].starts_with("date,uploaded_bytes"));
        assert_eq!(lines[0].split(',').count(), 11);
        assert_eq!(lines[1], "2026-12-07,3,1,,,,,,,,0");
        assert_eq!(lines[2], "2026-12-08,0,0,0,0,0,0,,,,0");
        assert_eq!(lines[3], "2026-12-09,10,4,5,0,5,4,,,,12");
        assert!(lines.iter().all(|l| l.split(',').count() == 11));
    }

    #[test]
    fn changes_read_as_signed_percents() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::Ru);
        assert_eq!(signed_percent(0.124), "+12 %");
        assert_eq!(signed_percent(-0.08), "−8 %");
        assert_eq!(signed_percent(0.001), "±0 %");
        assert_eq!(signed_percent(12.3), "+1\u{a0}230 %");
        set_lang(Lang::En);
        assert_eq!(signed_percent(0.5), "+50%");
        assert_eq!(group_digits(1234567), "1,234,567");
        assert_eq!(change(110., 100.).map(|c| (c * 100.).round()), Some(10.));
        assert_eq!(change(5., 0.), None);
    }
}
