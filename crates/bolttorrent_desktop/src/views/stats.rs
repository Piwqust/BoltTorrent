//! The Statistics screen (Ctrl+3), in Tablo and in Classic: a period switch, four figures with
//! their change against the period before, the chart of every day (or month) split into Air
//! and Intake, the records, the ratio over time, the hours of the week, Air's and Intake's
//! parts, the top torrents, the categories and trackers, the year grid and the badges. The
//! daily history exports as CSV.
//!
//! The numbers come from `stats/data.rs`; the chart from `stats/chart.rs`; the panels under it
//! from `stats/tiles.rs`.

mod badge;
mod chart;
mod data;
mod tiles;
mod ui;

use crate::theme::KeyStop as _;
use std::{cell::Cell, rc::Rc};

use chrono::{Datelike as _, Days, Local, Months, NaiveDate};
use gpui_kit::{
    AsyncApp, Bounds, Context, Div, Entity, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Render, ScrollHandle, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, canvas, div, prelude::FluentBuilder as _, px,
};
use bolttorrent_core::DailyArchive;

use crate::{
    api::{DayPeak, DayTotal},
    format::{self, parse_ymd},
    i18n::{L, Lang, lang},
    model::{AppModel, Gate, ToastTone},
    motion, theme,
    views::dialogs::{downloads_dir, scroll_thumb},
};

use self::{
    chart::ChartMotion,
    data::{Group, History, Period, Rank},
    ui::{Skin, segmented},
};
use super::{
    hero::{readout, split_unit},
    tablo::{
        figure::{figure, split_sign},
        meters::{self, Snap},
    },
};

const WEEKS: usize = 53;
const WEEK: usize = 7;

struct Year {
    today: NaiveDate,
    first: NaiveDate,
    monday: NaiveDate,
    traffic: [u64; WEEKS * WEEK],
    peak: Option<DayPeak>,
}

impl Year {
    fn new(today: NaiveDate) -> Self {
        Self {
            today,
            first: today - Days::new(364),
            monday: today
                - Days::new((WEEKS as u64 - 1) * WEEK as u64)
                - Days::new(today.weekday().num_days_from_monday().into()),
            traffic: [0; WEEKS * WEEK],
            peak: None,
        }
    }

    fn index(&self, date: NaiveDate) -> Option<usize> {
        (self.first..=self.today)
            .contains(&date)
            .then(|| (date - self.monday).num_days() as usize)
    }

    fn record(&mut self, date: NaiveDate, day: &DayTotal) {
        if let Some(i) = self.index(date) {
            self.traffic[i] = day.up.saturating_add(day.down);
            if let Some(peak) = day.peak
                && self
                    .peak
                    .is_none_or(|best| peak.bytes_per_sec > best.bytes_per_sec)
            {
                self.peak = Some(peak);
            }
        }
    }
}

fn summarize(
    days: &[DayTotal],
    archive: &DailyArchive,
    today: NaiveDate,
) -> (DailyArchive, Year, u32) {
    let mut totals = archive.clone();
    let mut year = Year::new(today);
    let mut streak = 0;
    for day in days {
        let Some(date) = parse_ymd(&day.date) else {
            continue;
        };
        year.record(date, day);
        totals.add_day(&day.date, day.up, day.down);
        if day.up > 0 && (date == today || date.succ_opt() == Some(today)) {
            streak = totals.upload_streak;
        }
    }
    (totals, year, streak)
}

fn short_date(date: NaiveDate) -> String {
    format!("{} {}", date.day(), format::month_short(date))
}

/// "10 Nov – 9 Dec 2026": the days a period covers.
fn span_text(span: data::Span) -> String {
    let start = if span.start.year() == span.end.year() {
        short_date(span.start)
    } else {
        format!("{} {}", short_date(span.start), span.start.year())
    };
    if span.start == span.end {
        return format!("{} {}", short_date(span.end), span.end.year());
    }
    format!("{start} – {} {}", short_date(span.end), span.end.year())
}

/// What a figure tile says under its number.
enum Foot {
    /// A change against the period before: the share, whether growth is good news (None:
    /// neither) and what it is measured against.
    Change(f64, Option<bool>, &'static str),
    Text(String),
}

struct Figure {
    id: &'static str,
    title: &'static str,
    value: (String, String),
    foot: Foot,
}

fn figure_tile(f: Figure, skin: &Skin, window: &mut Window, cx: &mut Context<StatsView>) -> Div {
    let p = &skin.p;
    let blank = f.value.0 == "—";
    let digits = figure(
        f.id,
        &f.value.0,
        skin.fig,
        if blank { p.faint } else { p.text },
        window,
        cx,
    );
    // A narrow tile (Classic beside its side panel, a small window) cuts the line under the
    // number: the whole of it is in a tooltip.
    let whole = match &f.foot {
        Foot::Change(share, _, versus) => format!("{} {versus}", data::signed_percent(*share)),
        Foot::Text(text) => text.clone(),
    };
    let foot = match f.foot {
        Foot::Change(share, good, versus) => {
            let color = match good {
                Some(up_is_good) if share.abs() >= 0.005 && (share > 0.) == up_is_good => {
                    skin.accent
                }
                _ => p.text_2,
            };
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .min_w_0()
                .child(
                    div()
                        .flex_shrink_0()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color)
                        .child(data::signed_percent(share)),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(versus),
                )
        }
        Foot::Text(text) => div()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .child(text),
    };
    skin.panel()
        .flex_1()
        .flex_basis(px(150.))
        .min_w(px(150.))
        .h(px(if skin.classic { 108. } else { 132. }))
        .child(skin.head(f.title, None, None))
        .child(readout(digits, f.value.1, skin.fig, p).mt(px(if skin.classic { 4. } else { 8. })))
        .child(
            div()
                .id(gpui_kit::SharedString::from(format!("{}-foot", f.id)))
                .mt_auto()
                .text_size(theme::fs(11.))
                .text_color(p.text_2)
                .when(!whole.is_empty(), |d| {
                    d.tooltip(crate::views::dialogs::tip(whole))
                })
                .child(foot),
        )
}

/// The year grid: a square a day, a week a column, the darker the busier.
fn year_tile(year: Year, streak: u32, skin: &Skin) -> Div {
    let p = &skin.p;
    let days = format::count(streak.into(), ["day", "days"], ["день", "дня", "дней"]);
    let caption = format!(
        "{} · {} {}",
        L("Sent + received", "Отдано + скачано"),
        L("streak", "серия раздач"),
        days
    );
    let start = year.first;
    let end = year.today;
    let month_with_year = |date| format!("{} {}", format::month_short(date), date.year());
    let months = [
        month_with_year(start),
        format::month_short(start + Months::new(3)).to_owned(),
        format::month_short(start + Months::new(6)).to_owned(),
        format::month_short(start + Months::new(9)).to_owned(),
        month_with_year(end),
    ];
    let max = year.traffic.iter().copied().max().unwrap_or(0);
    let accent = skin.accent;
    let (ink, off) = if skin.classic {
        (skin.air, p.piece_miss)
    } else {
        (p.text, p.piece_miss)
    };
    skin.panel()
        .flex_grow(1.6)
        .flex_shrink(1.)
        .flex_basis(px(560.))
        .min_w(px(440.))
        .h(px(210.))
        .child(
            skin.head(
                L("Every day of the year", "Каждый день за год"),
                None,
                Some(
                    div()
                        .text_size(theme::fs(11.5))
                        .text_color(p.text_3)
                        .whitespace_nowrap()
                        .child(caption),
                ),
            ),
        )
        .child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window, _| {
                    // A rounded square a day, a week a column, on whole device pixels.
                    let snap = Snap::new(window);
                    let (left, w) = (f32::from(bounds.origin.x), f32::from(bounds.size.width));
                    let height = f32::from(bounds.size.height);
                    let q = (w / WEEKS as f32).min(height / WEEK as f32);
                    let top = f32::from(bounds.origin.y) + (height - q * WEEK as f32) / 2.;
                    for (i, &total) in year.traffic.iter().enumerate() {
                        let col = i / WEEK;
                        let row = i % WEEK;
                        let color = if total == 0 {
                            off
                        } else {
                            // Four calm steps by share of the best day: only the busiest
                            // days come near full ink, so the year reads as a texture.
                            let frac = total as f64 / max as f64;
                            let opacity = if frac <= 0.25 {
                                0.16
                            } else if frac <= 0.5 {
                                0.3
                            } else if frac <= 0.75 {
                                0.52
                            } else {
                                0.82
                            };
                            let ink = if col == WEEKS - 1 { accent } else { ink };
                            ink.opacity(ink.a * opacity)
                        };
                        let gap = 4.;
                        let (x0, x1) = meters::span(snap, left, w, col, WEEKS, gap);
                        let (y0, y1) = meters::span(snap, top, q * WEEK as f32, row, WEEK, gap);
                        snap.rect(window, [x0, y0, x1, y1], [3.; 4], color);
                    }
                },
            )
            .flex_1()
            .w_full(),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(theme::fs(11.))
                .text_color(p.text_3)
                .children(months.map(|month| div().child(month))),
        )
}

pub struct StatsView {
    model: Entity<AppModel>,
    /// The period picked here; until then the start option's, else 30 days.
    period: Option<Period>,
    /// How the chart moves between frames: its morphs, crossfades and the one growth.
    chart_motion: ChartMotion,
    chart_bounds: Rc<Cell<Bounds<Pixels>>>,
    hover: Option<usize>,
    hours_bounds: Rc<Cell<Bounds<Pixels>>>,
    hours_hover: Option<(usize, usize)>,
    /// The last hour under the pointer, while its highlight fades out.
    hours_last: Option<(usize, usize)>,
    hours_up: bool,
    rank: Rank,
    group: Group,
    /// `--stats-hover` was applied: the pointer owns the hovers from then on.
    start_hover_taken: bool,
    /// The page's focus: its switches take the keyboard with Tab. When the page goes while
    /// one of them has it, the focus goes back to the window (`focus_back`), or the window's
    /// keys would find nobody to answer them.
    focus: FocusHandle,
    held_focus: bool,
    focus_back: Option<Subscription>,
    /// The page's scroll: a soft edge at its foot while more of it is below.
    scroll: ScrollHandle,
    /// Shown in the main window: the toolbar offers a window of its own. False in that
    /// window (`views::popout`).
    pub docked: bool,
}

/// `--stats-hover <column>[,<weekday 1-7>,<hour>]`.
fn start_hover(s: &str) -> (Option<usize>, Option<(usize, usize)>) {
    let n: Vec<usize> = s.split(',').filter_map(|n| n.parse().ok()).collect();
    match n[..] {
        [col, wd, h] => (Some(col), Some((wd.saturating_sub(1).min(6), h.min(23)))),
        [col] => (Some(col), None),
        _ => (None, None),
    }
}

impl StatsView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            period: None,
            chart_motion: ChartMotion::default(),
            chart_bounds: Rc::default(),
            hover: None,
            hours_bounds: Rc::default(),
            hours_hover: None,
            hours_last: None,
            hours_up: true,
            rank: Rank::default(),
            group: Group::default(),
            start_hover_taken: false,
            focus: cx.focus_handle(),
            held_focus: false,
            focus_back: None,
            scroll: ScrollHandle::new(),
            docked: true,
        }
    }

    /// Once the page is drawn: if it goes away while it holds the focus, the focus returns to
    /// the nearest part of the window that can take it.
    fn guard_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.held_focus = self.focus.contains_focused(window, cx);
        if self.focus_back.is_none() {
            self.focus_back = Some(cx.on_focus_lost(window, |this, window, cx| {
                if std::mem::take(&mut this.held_focus)
                    && let Some(back) = window.focus_lost_restore_target(cx)
                {
                    window.focus(&back, cx);
                }
            }));
        }
    }

    fn period(&self, cx: &Context<Self>) -> Period {
        self.period.unwrap_or_else(|| {
            self.model
                .read(cx)
                .stats_start
                .as_deref()
                .and_then(Period::parse)
                .unwrap_or_default()
        })
    }

    fn set_period(&mut self, period: Period, cx: &mut Context<Self>) {
        if self.period(cx) != period {
            self.period = Some(period);
            self.hover = None;
            self.hours_hover = None;
            cx.notify();
        }
    }

    pub(super) fn set_hover(&mut self, hover: Option<usize>, cx: &mut Context<Self>) {
        if self.hover != hover {
            self.hover = hover;
            cx.notify();
        }
    }

    pub(super) fn set_hours_hover(
        &mut self,
        hover: Option<(usize, usize)>,
        cx: &mut Context<Self>,
    ) {
        if self.hours_hover != hover {
            self.hours_hover = hover;
            cx.notify();
        }
    }

    pub(super) fn set_hours_up(&mut self, up: bool, cx: &mut Context<Self>) {
        self.hours_up = up;
        cx.notify();
    }

    pub(super) fn set_rank(&mut self, rank: Rank, cx: &mut Context<Self>) {
        self.rank = rank;
        cx.notify();
    }

    pub(super) fn set_group(&mut self, group: Group, cx: &mut Context<Self>) {
        self.group = group;
        cx.notify();
    }

    /// Asks where to save the daily history as CSV and writes it there.
    fn export(&mut self, cx: &mut Context<Self>) {
        let csv = data::csv(&self.model.read(cx).daily);
        let name = format!("bolttorrent-daily-{}.csv", Local::now().format("%Y-%m-%d"));
        let rx = cx.prompt_for_new_path(&downloads_dir(), Some(&name));
        let model = self.model.clone();
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let what = L(
                "Couldn't save the statistics",
                "Не удалось сохранить статистику",
            );
            let path = match rx.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(e)) => {
                    model.update(cx, |m, cx| m.failed(what, &e, cx));
                    return;
                }
                _ => return,
            };
            let shown = path.to_string_lossy().into_owned();
            let written = cx
                .background_executor()
                .spawn(async move { std::fs::write(&path, csv) })
                .await;
            model.update(cx, |m, cx| match written {
                Ok(()) => {
                    let text = match lang() {
                        Lang::En => format!("Saved: {shown}"),
                        Lang::Ru => format!("Сохранено: {shown}"),
                    };
                    m.toast(text, ToastTone::Ok, None, None, cx);
                }
                Err(e) => m.failed(what, &e.into(), cx),
            });
        })
        .detach();
    }

    fn toolbar(
        &self,
        period: Period,
        dates: String,
        moved: bool,
        skin: &Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = &skin.p;
        let on = Period::ALL.iter().position(|x| *x == period).unwrap_or(0);
        let switch = segmented(
            "stats-period",
            Period::ALL.iter().map(|x| x.label()).collect(),
            on,
            false,
            skin,
            window,
            cx,
            |this, i, cx| this.set_period(Period::ALL[i], cx),
        );
        let radius = if skin.classic { 6. } else { 9. };
        let (hover, press) = (p.raise_2, p.raise_3);
        let export = div()
            .id("stats-export")
            .flex_shrink_0()
            .h(px(32.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(theme::r(radius + 2.))
            .border_1()
            .border_color(p.line_2)
            .text_size(theme::fs(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if moved { p.text } else { p.text_3 })
            .whitespace_nowrap()
            .child(theme::svg_icon_inherit("file-up", 16.))
            .child(L("Export CSV", "Экспорт в CSV"))
            .when(moved, |d| {
                d.cursor_pointer()
                    .key_stop()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(press))
                    .on_click(cx.listener(|this, _, _, cx| this.export(cx)))
            })
            .tooltip(crate::views::dialogs::tip(if skin.split {
                L(
                    "Every day of the history: sent, received, the parts of Air (VPN seeding) and of the regular network, the peak and the peers",
                    "Каждый день истории: отдано, скачано, доли Эфира (раздачи через VPN) и обычной сети, пик и пиры",
                )
            } else {
                L(
                    "Every day of the history: sent, received, the peak and the peers",
                    "Каждый день истории: отдано, скачано, пик и пиры",
                )
            }));
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.))
            .flex_shrink_0()
            .child(switch)
            .child(
                div()
                    .text_size(theme::fs(12.))
                    .text_color(p.text_3)
                    .whitespace_nowrap()
                    .child(dates),
            )
            .child(div().flex_1())
            .child(export)
            .when(self.docked, |d| {
                d.child(crate::views::popout::button(
                    "stats-out",
                    crate::layout::Panel::Stats,
                    p,
                ))
            })
    }
}

/// A row of panels that wraps when the window is narrow.
fn row() -> Div {
    div().flex().flex_wrap().gap(px(10.)).flex_shrink_0()
}

/// A panel's share of a row: it grows from `basis` and wraps below it.
fn cell(basis: f32, grow: f32, child: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_grow(grow)
        .flex_shrink(1.)
        .flex_basis(px(basis))
        .min_w(px(basis.min(320.)))
        .child(child.flex_1())
}

impl Render for StatsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("stats");
        let p = theme::colors(cx);
        let skin = Skin::new(&p, self.model.read(cx).air_on());
        let period = self.period(cx);
        let today = Local::now().date_naive();
        self.guard_focus(window, cx);

        if !self.start_hover_taken
            && let Some(hover) = self.model.read(cx).stats_hover.as_deref()
        {
            (self.hover, self.hours_hover) = start_hover(hover);
            self.start_hover_taken = true;
        }

        // Everything is read out of the model first: the panels need `cx` for their listeners.
        let (daily, archive, snap, achievements, modal) = {
            let m = self.model.read(cx);
            (
                m.daily.clone(),
                m.daily_archive.clone(),
                m.snap.clone(),
                m.awards(),
                m.modal_open(),
            )
        };
        let torrents = snap.as_deref().map_or(&[][..], |s| s.torrents.as_slice());
        let (totals, year, streak) = summarize(&daily, &archive, today);
        let history = History::new(&daily, &archive, today);
        let moved = history.moved();
        let span = history.span(period);
        let sum = history.sum(span);
        let before = span.before();
        let compare = period != Period::All && history.covers(before);
        let prev = compare.then(|| history.sum(before));
        let first_day = history.first() == Some(today);

        // ---- the figures ----
        // A period switch changes them at once: each digit that changed ticks (the figures'
        // own motion), but they never count up, which would hold back the number asked for.
        let blank = || ("—".to_owned(), String::new());
        let all = period == Period::All;
        let (up, down) = if all {
            (totals.up, totals.down)
        } else {
            (sum.up, sum.down)
        };
        // Over the days that have history; said in words when they are fewer than the period's.
        let kept = history.kept_days(span);
        let average = |bytes: u64| {
            let a_day = format!(
                "≈ {} {}",
                format::bytes(bytes / kept),
                L("a day", "в день")
            );
            if kept == span.days() {
                return a_day;
            }
            let over = crate::i18n::count(kept, ["day", "days"], ["день", "дня", "дней"]);
            format!("{a_day}, {} {over}", L("over", "за"))
        };
        let since = history.since().map_or_else(String::new, |date| {
            format!(
                "{} {}",
                L("since", "с"),
                span_text(data::Span {
                    start: date,
                    end: date
                })
            )
        });
        let foot = |now: u64, before: Option<u64>, good: Option<bool>| match before {
            Some(b) => match data::change(now as f64, b as f64) {
                Some(share) => Foot::Change(share, good, period.versus()),
                None => Foot::Text(format!(
                    "{} {}",
                    L("nothing in the", "ничего в прошлые"),
                    period.label().to_lowercase()
                )),
            },
            None if all => Foot::Text(since.clone()),
            None if !moved => Foot::Text(L("nothing yet", "пока ничего").into()),
            None if first_day => Foot::Text(
                L(
                    "first day: comparisons come later",
                    "первый день, сравнение позже",
                )
                .into(),
            ),
            None => Foot::Text(average(now)),
        };
        let ratio_now = data::ratio(up, down);
        let ratio_value = match ratio_now {
            Some(r) => split_sign(&format::ratio(r)),
            None if up > 0 => ("∞".into(), String::new()),
            None => blank(),
        };
        let ratio_foot = match (ratio_now, prev.and_then(|s| s.ratio())) {
            (Some(now), Some(was)) => {
                Foot::Text(format!("{} {}", L("before:", "было:"), format::ratio(was)))
                    .or_change(now, was, period)
            }
            _ if all => Foot::Text(L("sent ÷ received", "отдано ÷ скачано").into()),
            _ => Foot::Text(L("sent ÷ received", "отдано ÷ скачано").into()),
        };
        let peak = if all {
            [sum.peak, history.records(&totals, streak).peak]
                .into_iter()
                .flatten()
                .max_by_key(|p| p.bytes_per_sec)
        } else {
            sum.peak
        };
        // No peak: the foot says why, as the other three do.
        let no_peak = if moved {
            L("nothing in this period", "за этот период ничего")
        } else {
            L("nothing yet", "пока ничего")
        };
        let (peak_value, peak_foot) = peak.map_or_else(
            || (blank(), no_peak.to_owned()),
            |peak| {
                let date = short_date(format::local(peak.at_unix).date_naive());
                let at = format!("{date} {}", format::clock(peak.at_unix, false));
                (format::speed_parts(peak.bytes_per_sec), skin.of_net(peak.kind, at))
            },
        );
        let bytes = |n: u64| {
            if moved || n > 0 {
                split_unit(format::bytes(n))
            } else {
                blank()
            }
        };
        let figures = [
            // One title in every period, like its neighbours': the period is picked right above.
            Figure {
                id: "stats-upload",
                title: L("Shared", "Отдано"),
                value: bytes(up),
                foot: foot(up, prev.map(|s| s.up), Some(true)),
            },
            Figure {
                id: "stats-download",
                title: L("Downloaded", "Скачано"),
                value: bytes(down),
                foot: foot(down, prev.map(|s| s.down), None),
            },
            Figure {
                id: "stats-ratio",
                title: L("Ratio", "Рейтинг"),
                value: ratio_value,
                foot: ratio_foot,
            },
            Figure {
                id: "stats-peak",
                title: L("Peak speed", "Пиковая скорость"),
                value: peak_value,
                foot: Foot::Text(peak_foot),
            },
        ];
        let figures = row().children(
            figures
                .into_iter()
                .map(|f| figure_tile(f, &skin, window, cx)),
        );

        // ---- the chart ----
        let buckets = history.buckets(period, span);
        // What the plot says when its period has nothing: before anything has ever moved, what
        // the screen will show and how to start; later, that these days were quiet.
        let quiet = if moved {
            skin.empty(L(
                "Nothing moved in this period.",
                "За этот период ничего не передано.",
            ))
        } else {
            intro(&skin, &self.model, self.docked)
        };
        let chart = chart::chart(
            chart::ChartArgs {
                buckets: &buckets,
                period,
                monthly: period.monthly(span),
                hover: self.hover,
                bounds: self.chart_bounds.clone(),
                modal,
                first_day,
                quiet,
            },
            &mut self.chart_motion,
            &skin,
            window,
            cx,
        );

        // The totals reach back past the days kept one by one; the charts do not.
        let mut dates = span_text(span);
        if all && history.since() < history.first() {
            dates = format!("{dates}, {} {since}", L("totals", "итоги"));
        }
        let toolbar = self.toolbar(period, dates, moved, &skin, window, cx);
        let badges = div()
            .flex()
            .flex_grow(1.)
            .flex_shrink(1.)
            .flex_basis(px(380.))
            .min_w(px(360.))
            .child(badge::tile(&achievements, &self.model, self.docked, &p));

        let page = div()
            .id("stats")
            .track_focus(&self.focus)
            .track_scroll(&self.scroll)
            .key_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(12.))
            .child(toolbar);
        let thumb = scroll_thumb(&self.scroll, p.line_2);
        // The edge is read from the last layout: the page's first one is drawn once more.
        if self.scroll.bounds().size.height <= px(0.) {
            window.request_animation_frame();
        }
        let framed = |page: gpui_kit::Stateful<Div>| {
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(page)
                .children(thumb)
        };

        if !moved {
            // Nothing has ever moved: the figures and the chart stand as the frame they will
            // fill, the chart saying what comes and how to start, so the first byte changes
            // what is below them and moves nothing; the badges are something to aim at.
            return framed(page.child(figures).child(chart).child(row().child(badges)));
        }

        let records = tiles::records(&history.records(&totals, streak), &skin);
        let ratio = tiles::ratio(&history.ratio_line(span), span, &skin);
        // The hour under the pointer: lit and carded at once when the pointer moves between
        // hours, faded in and out when it comes and goes.
        let hours_on = self.hours_hover.is_some() && !modal;
        if self.hours_hover.is_some() {
            self.hours_last = self.hours_hover;
        }
        let hours_lit = motion::fade(window, cx, "stats-hours-lit", hours_on, motion::HOVER);
        let hours_tip = motion::presence(
            window,
            cx,
            "stats-hours-tip",
            hours_on,
            motion::POP_IN,
            motion::POP_OUT,
        );
        if hours_tip.is_none() && hours_lit <= 0. {
            self.hours_last = None;
        }
        let hours = tiles::hours(
            tiles::HoursArgs {
                week: history.week_hours(span, self.hours_up),
                up: self.hours_up,
                hover: self.hours_hover,
                last: self.hours_last,
                lit: hours_lit,
                tip: hours_tip,
                bounds: self.hours_bounds.clone(),
                modal,
            },
            &skin,
            window,
            cx,
        );
        let unsplit_until = history
            .days
            .iter()
            .rev()
            .find(|(_, d)| d.air.is_none() && (d.up > 0 || d.down > 0))
            .map(|(date, _)| *date + Days::new(1));
        let split = tiles::split(&sum, kept, unsplit_until, &skin);
        let top = tiles::top(torrents, self.rank, &skin, window, cx);
        let groups = tiles::groups(torrents, self.group, &skin, window, cx);

        framed(
            page.child(figures)
                .child(chart)
                .child(
                    row()
                        .child(cell(380., 1., records))
                        .child(cell(380., 1., ratio)),
                )
                .child(
                    row()
                        .child(cell(440., 1.4, hours))
                        .child(cell(300., 1., split)),
                )
                .child(
                    row()
                        .child(cell(380., 1.2, top))
                        .child(cell(340., 1., groups)),
                )
                .child(row().child(year_tile(year, streak, &skin)).child(badges)),
        )
    }
}

impl Foot {
    /// A ratio's change against the period before, as a difference rather than a share.
    fn or_change(self, now: f64, was: f64, period: Period) -> Foot {
        let d = now - was;
        if d.abs() < 0.05 {
            return self;
        }
        Foot::Text(format!(
            "{}{} {}",
            if d > 0. { "+" } else { "−" },
            format::ratio(d.abs()),
            period.versus()
        ))
    }
}

/// What the screen will show, before anything has moved, and the way to start: said inside
/// the chart, so the page has the shape it will have. In the Statistics window of its own
/// (`docked` false) the add dialog opens in the main window, which comes forward.
fn intro(skin: &Skin, model: &Entity<AppModel>, docked: bool) -> Div {
    let p = &skin.p;
    let model = model.clone();
    let (hover, press) = (p.raise_2, p.raise_3);
    let add = div()
        .id("stats-add")
        .mt(px(6.))
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(7.))
        .rounded(theme::r(if skin.classic { 8. } else { 11. }))
        .border_1()
        .border_color(p.line_2)
        .bg(p.menu)
        .text_size(theme::fs(12.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .whitespace_nowrap()
        .cursor_pointer()
        .key_stop()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(press))
        .child(theme::svg_icon_inherit("plus", 16.))
        .child(L("Add a torrent", "Добавить торрент"))
        .child(div().ml(px(2.)).text_color(p.text_3).child(crate::keys::shown("Ctrl+O")))
        .on_click(move |_, _, cx| {
            model.update(cx, |m, cx| {
                let gate = Gate {
                    kind: m.mode,
                    source: None,
                };
                m.open_gate(Some(gate), cx);
            });
            if !docked {
                crate::views::mini::show_main(cx);
            }
        });
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.))
        .px(px(24.))
        .text_center()
        .child(
            div()
                .text_size(theme::fs(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(L(
                    "Statistics start with the first byte",
                    "Статистика начнётся с первого байта",
                )),
        )
        .child(
            div()
                .max_w(px(620.))
                .text_size(theme::fs(12.))
                .line_height(theme::fs(18.))
                .text_color(p.text_2)
                .child(L(
                    "BoltTorrent counts what is sent and received every day and every hour. Add a torrent: the first numbers come within a minute, the records and the hours of the week fill in over the days.",
                    "BoltTorrent считает отданное и скачанное по дням и часам. Добавьте торрент: первые цифры появятся через минуту, рекорды и часы недели заполнятся за несколько дней.",
                )),
        )
        .child(add)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Kind;

    fn date(s: &str) -> NaiveDate {
        parse_ymd(s).unwrap()
    }

    fn day(date: &str, up: u64, down: u64) -> DayTotal {
        DayTotal {
            date: date.into(),
            up,
            down,
            ..DayTotal::default()
        }
    }

    #[test]
    fn year_is_a_monday_aligned_53_week_grid() {
        let year = Year::new(date("2026-12-09"));
        assert_eq!(year.index(date("2025-12-09")), None);
        assert_eq!(year.index(date("2025-12-10")), Some(2));
        assert_eq!(year.index(date("2026-12-06")), Some(51 * 7 + 6));
        assert_eq!(year.index(date("2026-12-07")), Some(52 * 7));
        assert_eq!(year.index(date("2026-12-09")), Some(52 * 7 + 2));
        assert_eq!(year.index(date("2026-12-10")), None);
    }

    #[test]
    fn totals_include_archived_days_and_peak_only_uses_the_year() {
        let peak = DayPeak {
            bytes_per_sec: 100,
            at_unix: 1,
            kind: Kind::Intake,
        };
        let mut archive = DailyArchive::default();
        archive.add_day("2024-01-02", 500, 300);
        let mut days = [
            day("2025-10-28", 22, 33),
            day("2026-12-08", 12, 14),
            day("2026-12-09", 20, 2),
        ];
        days[0].peak = Some(DayPeak {
            bytes_per_sec: 200,
            ..peak
        });
        days[1].peak = Some(peak);
        days[2].peak = Some(DayPeak {
            bytes_per_sec: 80,
            kind: Kind::Air,
            ..peak
        });
        let (totals, year, streak) = summarize(&days, &archive, date("2026-12-09"));
        assert_eq!((totals.up, totals.down), (554, 349));
        assert_eq!(totals.first_day.as_deref(), Some("2024-01-02"));
        assert_eq!(totals.best_day, Some(("2024-01-02".into(), 800)));
        assert_eq!(year.peak, Some(peak));
        assert_eq!(year.traffic[52 * 7 + 1], 26);
        assert_eq!(streak, 2);
    }

    #[test]
    fn upload_streak_keeps_yesterday_until_today_uploads_and_resets_after_a_gap() {
        let mut archive = DailyArchive::default();
        let today = date("2026-12-09");
        for n in (2..=30).rev() {
            archive.add_day(&(today - Days::new(n)).to_string(), 1, 0);
        }
        let mut days = [day("2026-12-08", 1, 0), day("2026-12-09", 0, 5)];
        let (totals, _, streak) = summarize(&days, &archive, today);
        assert_eq!(streak, 30);
        assert_eq!(totals.longest_upload_streak, 30);
        let (totals, _, streak) = summarize(&days, &archive, today + Days::new(1));
        assert_eq!(streak, 0);
        assert!(badge::marathon_earned(totals.longest_upload_streak));
        days[1].up = 1;
        assert_eq!(summarize(&days, &archive, today).2, 31);
        assert_eq!(summarize(&days[1..], &archive, today).2, 1);
    }

    #[test]
    fn spans_read_as_dates() {
        let _g = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set_lang(Lang::En);
        let span = data::Span {
            start: date("2025-12-20"),
            end: date("2026-01-02"),
        };
        assert_eq!(span_text(span), "20 Dec 2025 – 2 Jan 2026");
        let span = data::Span {
            start: date("2026-11-10"),
            end: date("2026-12-09"),
        };
        assert_eq!(span_text(span), "10 Nov – 9 Dec 2026");
        let one = data::Span {
            start: date("2026-12-09"),
            end: date("2026-12-09"),
        };
        assert_eq!(span_text(one), "9 Dec 2026");
    }
}
