//! What the charts and Statistics draw (`ChartsState`), and the long history behind the speed charts:
//! what span each chart shows, and a copy of the engine's history for it that grows with every second
//! the window hears of.

use std::sync::Arc;

use gpui_kit::Context;

use crate::views::after::After as _;
use crate::{
    api::{ChartSpan, DailyHistory, DayTotal, GivenBy, History, Sample, Snapshot, WindowShare},
    i18n::{L, Lf},
    model::{AppModel, Brush},
};

/// The engine's histories as the window has them, and the stretch picked in one.
#[derive(Default)]
pub struct ChartsState {
    /// The last half hour, second by second.
    pub history: Option<History>,
    /// The longer histories the charts show now, and how many times a chart was asked for another
    /// one.
    pub(crate) trends: Vec<(ChartSpan, History)>,
    turn: u32,
    pub brush: Option<Brush>,
    /// What each torrent moved in that stretch.
    pub shares: Option<Vec<WindowShare>>,
    pub daily: Vec<DayTotal>,
    /// It was read at least once.
    daily_read: bool,
    pub daily_archive: bolttorrent_core::DailyArchive,
    /// What each torrent gave in the last days and by the month.
    pub given: Arc<GivenBy>,
}

impl ChartsState {
    pub(crate) fn take_daily(&mut self, daily: DailyHistory) {
        self.daily = daily.days;
        self.daily_read = true;
        self.daily_archive = daily.archive;
        self.given = Arc::new(daily.given);
    }

    /// The days came at least once: what they show is so, and not only empty.
    pub(crate) fn days_known(&self) -> bool {
        self.daily_read
    }
}

/// A chart that keeps a span of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartAt {
    /// Tablo's speed tile.
    Tile,
    /// Classic's «Скорость» tab; without a span it shows its five minutes.
    Pane,
    /// The graph at the foot of Classic's sidebar; without a span it shows its three minutes.
    Side,
}

/// The spans by name, as a menu says them.
pub fn span_name(s: ChartSpan) -> &'static str {
    match s {
        ChartSpan::HalfHour => L("30 minutes", "30 минут"),
        ChartSpan::Hours3 => L("3 hours", "3 часа"),
        ChartSpan::Hours12 => L("12 hours", "12 часов"),
        ChartSpan::Day => L("24 hours", "Сутки"),
        ChartSpan::Week => L("Week", "Неделя"),
        ChartSpan::Month => L("Month", "Месяц"),
    }
}

/// Short, for a button.
pub fn span_short(s: ChartSpan) -> &'static str {
    match s {
        ChartSpan::HalfHour => L("30 min", "30 мин"),
        ChartSpan::Hours3 => L("3 h", "3 ч"),
        ChartSpan::Hours12 => L("12 h", "12 ч"),
        ChartSpan::Day => L("24 h", "Сутки"),
        ChartSpan::Week => L("Week", "Неделя"),
        ChartSpan::Month => L("Month", "Месяц"),
    }
}

impl AppModel {
    /// What the chart of Tablo's speed tile shows.
    pub fn chart_span(&self) -> ChartSpan {
        self.prefs.charts.tile
    }

    /// The history of a span; none until the engine gave it.
    pub fn history_of(&self, span: ChartSpan) -> Option<&History> {
        if span == ChartSpan::HalfHour {
            return self.charts.history.as_ref();
        }
        self.charts.trends.iter().find(|(s, _)| *s == span).map(|(_, h)| h)
    }

    /// The spans past the half hour some chart shows.
    fn long_spans(&self) -> Vec<ChartSpan> {
        let mut out = vec![self.prefs.charts.tile];
        for span in [self.prefs.charts.pane, self.prefs.charts.side].into_iter().flatten() {
            if !out.contains(&span) {
                out.push(span);
            }
        }
        out.retain(|s| *s != ChartSpan::HalfHour);
        out
    }

    /// Shows another span in a chart, and keeps it for the next start. The chart changes once
    /// its history is here, so it never blinks empty in between.
    pub fn set_chart(&mut self, at: ChartAt, span: Option<ChartSpan>, cx: &mut Context<Self>) {
        self.charts.turn += 1;
        let turn = self.charts.turn;
        let Some(long) = span.filter(|s| self.history_of(*s).is_none()) else {
            return self.show_chart(at, span, cx);
        };
        let call = self.backend().stats().history(long);
        cx.after(call, move |m, got, cx| {
            if m.charts.turn != turn {
                return;
            }
            match got {
                Ok(h) => {
                    m.charts.trends.push((long, h));
                    m.show_chart(at, span, cx);
                }
                Err(e) => m.failed(
                    L("Couldn't load the chart", "Не удалось загрузить график"),
                    &e,
                    cx,
                ),
            }
        });
    }

    fn show_chart(&mut self, at: ChartAt, span: Option<ChartSpan>, cx: &mut Context<Self>) {
        let charts = &mut self.prefs.charts;
        match at {
            ChartAt::Tile => {
                let span = span.unwrap_or_default();
                if charts.tile != span && self.charts.brush.is_some() {
                    // The stretch was picked on another scale.
                    self.set_brush(None, cx);
                }
                self.prefs.charts.tile = span;
            }
            ChartAt::Pane => charts.pane = span,
            ChartAt::Side => charts.side = span,
        }
        let wanted = self.long_spans();
        self.charts.trends.retain(|(s, _)| wanted.contains(s));
        self.keep_charts(cx);
    }

    /// Classic's speed tab: all torrents together, or the one picked.
    pub fn set_pane_all(&mut self, all: bool, cx: &mut Context<Self>) {
        self.prefs.charts.pane_all = all;
        self.keep_charts(cx);
    }

    fn keep_charts(&mut self, cx: &mut Context<Self>) {
        let charts = self.prefs.charts;
        self.keep(|path| charts.save_to(path), cx);
        cx.notify();
    }

    /// Reads the long histories again: at the start, once a minute (the peaks are the engine's
    /// to count), and when the clock was set back.
    pub(crate) fn load_trends(&mut self, cx: &mut Context<Self>) {
        for span in self.long_spans() {
            let call = self.backend().stats().history(span);
            cx.after_ok(call, move |m, h, cx| {
                if !m.long_spans().contains(&span) {
                    return;
                }
                match m.charts.trends.iter_mut().find(|(s, _)| *s == span) {
                    Some((_, old)) => *old = h,
                    None => m.charts.trends.push((span, h)),
                }
                cx.notify();
            });
        }
    }

    /// The second a snapshot brought goes into the long histories too.
    pub(crate) fn note_trends(&mut self, s: &Snapshot, cx: &mut Context<Self>) {
        let Some(smp) = s.sample else { return };
        // The stretch picked has left the chart: the list lets go of it too.
        let span = self.chart_span();
        let start = (smp.at_unix / span.step() * span.step()).saturating_sub(span.secs() - span.step());
        if self.charts.brush.is_some_and(|b| b.to < start) {
            self.set_brush(None, cx);
        }
        if self.charts.trends.iter().any(|(_, h)| smp.at_unix + 5 < h.end_unix) {
            return self.load_trends(cx);
        }
        for (_, h) in &mut self.charts.trends {
            add_second(h, &smp);
        }
    }

    /// The chosen span in words, for the commands («График скорости: неделя»).
    pub fn chart_command(span: ChartSpan) -> String {
        let name = span_name(span);
        Lf!("Speed chart: {name}", "График скорости: {name}", name = name.to_lowercase())
    }
}

/// Adds one second to a history of longer steps, moving it on when a new step begins.
fn add_second(h: &mut History, smp: &Sample) {
    let n = h.up.len();
    if smp.at_unix <= h.end_unix || n == 0 || h.step == 0 {
        return;
    }
    let on = ((smp.at_unix / h.step - h.end_unix / h.step) as usize).min(n);
    if on > 0 {
        h.secs.drain(..on);
        h.secs.resize(n, 0);
        for v in [
            &mut h.up,
            &mut h.air_up,
            &mut h.down,
            &mut h.disk,
            &mut h.peak_up,
            &mut h.peak_air_up,
            &mut h.peak_down,
        ] {
            v.drain(..on);
            v.resize(n, 0);
        }
    }
    // After a minute without news the computer slept.
    let gap = smp.at_unix - h.end_unix;
    let ran = if gap > 60 { 1 } else { gap };
    let last = n - 1;
    h.secs[last] = (u64::from(h.secs[last]) + ran).min(h.step) as u32;
    h.up[last] += smp.up;
    h.air_up[last] += smp.air_up;
    h.down[last] += smp.down;
    h.disk[last] += smp.disk;
    h.end_unix = smp.at_unix;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_history_grows_by_the_second_and_moves_on_by_the_step() {
        let mut h = History {
            end_unix: 1198,
            step: 60,
            secs: vec![60, 0, 59],
            up: vec![1, 0, 3],
            air_up: vec![1, 0, 3],
            down: vec![0; 3],
            disk: vec![0; 3],
            peak_up: vec![9, 0, 8],
            peak_air_up: vec![9, 0, 8],
            peak_down: vec![0; 3],
        };
        let second = |at_unix, up| Sample { at_unix, up, air_up: up, down: 7, disk: 7 };
        add_second(&mut h, &second(1199, 5));
        assert_eq!((h.secs.clone(), h.up.clone()), (vec![60, 0, 60], vec![1, 0, 8]));
        // The same second again, and an older one: nothing.
        add_second(&mut h, &second(1199, 5));
        add_second(&mut h, &second(1100, 5));
        assert_eq!(h.up, [1, 0, 8]);
        add_second(&mut h, &second(1202, 2));
        assert_eq!((h.secs.clone(), h.up.clone()), (vec![0, 60, 3], vec![0, 8, 2]));
        assert_eq!(h.peak_up, [0, 8, 0]);
        // Asleep for a day: only the last second ran.
        add_second(&mut h, &second(90_000, 4));
        assert_eq!((h.secs.clone(), h.up.clone()), (vec![0, 0, 1], vec![0, 0, 4]));
        assert_eq!(h.end_unix, 90_000);
    }
}
