//! The panels under the chart: the records, the line beside them (the ratio over time, or how
//! one direction's total grew), the hours of the week, the top torrents, the categories and
//! trackers. Two stand in a row; the one of the two that is a picture takes the height the
//! other's rows need, so neither has a hole.

use std::{cell::Cell, rc::Rc};

use chrono::{Datelike as _, Days, NaiveDate};
use gpui_kit::{
    Bounds, Context, DispatchPhase, Div, FontWeight, Hsla, InteractiveElement as _, MouseMoveEvent,
    ParentElement as _, PathBuilder, Pixels, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, point, prelude::FluentBuilder as _, px, relative,
};

use crate::{
    api::{Kind, Torrent},
    format,
    i18n::{L, Lang, lang},
    motion,
    prefs::Flow,
    theme,
    views::{
        dialogs::tip,
        tablo::meters::{self, Snap},
    },
};

use super::{
    StatsView,
    chart::hour_name,
    data::{self, Group, GroupRow, Pace, Period, Rank, RatioLine, Records, Span, WeekHours},
    ui::{Skin, bubble, em, segmented, stat_row},
};

pub fn short_date(date: NaiveDate) -> String {
    format!("{} {}", date.day(), format::month_short(date))
}

/// "16–22 Nov", "30 Nov – 6 Dec", "1 Dec 2025 – 1 Dec 2026" (a streak may last a year); one
/// day alone is just its date.
fn days_text(from: NaiveDate, to: NaiveDate) -> String {
    if from == to {
        short_date(from)
    } else if from.year() != to.year() {
        format!(
            "{} {} – {} {}",
            short_date(from),
            from.year(),
            short_date(to),
            to.year()
        )
    } else if from.month() == to.month() {
        format!("{}–{} {}", from.day(), to.day(), format::month_short(from))
    } else {
        format!("{} – {}", short_date(from), short_date(to))
    }
}

/// "Mon, 7 Dec, 21:00–22:00".
pub fn hour_text(h: &data::BestHour) -> String {
    format!("{}, {}", format::day(h.date), hour_name(h.hour))
}

// ---- records ---------------------------------------------------------------------------------

/// The records' rows: label, value, when. What the figures above already tell (`told`) is left
/// to them.
fn record_rows(
    r: &Records,
    told: Told,
    flow: Flow,
    skin: &Skin,
) -> Vec<(&'static str, String, String)> {
    let days = |n: u32| format::count(n.into(), ["day", "days"], ["день", "дня", "дней"]);
    let alone = flow != Flow::All;
    let mut rows = Vec::new();
    if let Some(b) = r.day.filter(|_| !told.day) {
        rows.push((
            L("Best day", "Лучший день"),
            format::bytes(b.value),
            format::day(b.date),
        ));
    }
    if let Some(b) = r.week {
        // This week's: up to today, not to its Sunday to come.
        let end = r.week_end.unwrap_or(b.date + Days::new(6));
        rows.push((
            L("Best week", "Лучшая неделя"),
            format::bytes(b.value),
            days_text(b.date, end),
        ));
    }
    if let Some(b) = r.month {
        rows.push((
            L("Best month", "Лучший месяц"),
            format::bytes(b.value),
            format!("{} {}", data::month_name(b.date), b.date.year()),
        ));
    }
    if let Some(h) = r.hour.filter(|_| alone && !told.hour) {
        rows.push((
            L("Best hour", "Лучший час"),
            format::bytes(h.value),
            hour_text(&h),
        ));
    }
    if let Some(peak) = r.peak.filter(|_| !alone && !told.peak) {
        let at = format::local(peak.at_unix);
        rows.push((
            L("Peak speed", "Пиковая скорость"),
            format::speed(peak.bytes_per_sec),
            skin.of_net(
                peak.kind,
                format!(
                    "{} {}",
                    short_date(at.date_naive()),
                    format::clock(peak.at_unix, false)
                ),
            ),
        ));
    }
    // A streak that is the longest one is told once.
    if r.streak > 0 && r.streak < r.longest_streak {
        rows.push((
            match flow {
                Flow::Down => L("Download streak now", "Серия загрузок сейчас"),
                _ => L("Seeding streak now", "Серия раздач сейчас"),
            },
            days(r.streak),
            L("in a row", "подряд").to_owned(),
        ));
    }
    if r.longest_streak > 0 {
        // Its days, as the other rows have theirs; one rolled out of the daily history keeps
        // only its length.
        let note = match r.longest_from {
            _ if r.streak == r.longest_streak => {
                L("going on now", "идёт сейчас").to_owned()
            }
            Some(from) => days_text(
                from,
                from + Days::new(u64::from(r.longest_streak.saturating_sub(1))),
            ),
            None => L("earlier", "раньше").to_owned(),
        };
        rows.push((
            match flow {
                _ if r.streak < r.longest_streak && r.streak > 0 => {
                    L("Longest streak", "Самая длинная серия")
                }
                Flow::Down => L("Download streak", "Серия загрузок"),
                _ => L("Seeding streak", "Серия раздач"),
            },
            days(r.longest_streak),
            note,
        ));
    }
    if let Some(b) = r.peers.filter(|_| !alone) {
        rows.push((
            L("Most peers at once", "Больше всего пиров сразу"),
            b.value.to_string(),
            format::day(b.date),
        ));
    }
    rows
}

/// Which records the period shown holds, so the figures show them as its best.
#[derive(Clone, Copy, Debug, Default)]
pub struct Told {
    pub day: bool,
    pub hour: bool,
    pub peak: bool,
}

/// `kept_from`: the first day one direction's records know of, when the history is older.
pub fn records(
    r: &Records,
    told: Told,
    flow: Flow,
    kept_from: Option<NaiveDate>,
    skin: &Skin,
) -> Div {
    let p = &skin.p;
    let rows = record_rows(r, told, flow, skin);
    let caption = match (flow, kept_from) {
        (Flow::All, _) => L("all time · sent + received", "за всё время · отдано + скачано").into(),
        (_, Some(date)) => format!("{} {} {}", L("since", "с"), short_date(date), date.year()),
        (_, None) => L("all time", "за всё время").into(),
    };
    // What a young history has no rivals for yet.
    let to_come = match (r.day, r.week, r.month) {
        (None, ..) => Some(L(
            "The best day, week and month come once there is something to compare.",
            "Лучшие день, неделя и месяц появятся, когда будет с чем сравнивать.",
        )),
        (_, None, _) => Some(L(
            "The best week and month come once there is something to compare.",
            "Лучшие неделя и месяц появятся, когда будет с чем сравнивать.",
        )),
        (.., None) => Some(L(
            "The best month comes once there is a second one to compare.",
            "Лучший месяц появится, когда будет с чем сравнивать.",
        )),
        _ => None,
    };
    skin.panel()
        .gap(px(2.))
        .child(skin.head(L("Records", "Рекорды"), Some(caption), None))
        .child(div().h(px(4.)))
        .children(
            rows.into_iter()
                .enumerate()
                .map(|(i, (label, value, note))| {
                    stat_row(label, value, note, skin)
                        .when(i > 0, |d| d.border_t_1().border_color(p.line))
                }),
        )
        .children(to_come.map(|text| {
            div()
                .pt(px(8.))
                .text_size(theme::fs(11.5))
                .line_height(theme::fs(16.))
                .text_color(p.text_3)
                .child(text)
        }))
}

// ---- the line beside the records ---------------------------------------------------------------

/// A line of a small chart: points of (how far along, 0..1; the value).
struct Curve {
    points: Vec<(f64, f64)>,
    color: Hsla,
    /// The flat fill under the line.
    fill: Option<Hsla>,
    width: f32,
    /// What the label at its right end says, and its colour.
    end: String,
    end_color: Hsla,
}

struct Lines {
    /// Drawn in this order.
    curves: Vec<Curve>,
    lo: f64,
    hi: f64,
    /// A dashed rule at this value: as much sent as received.
    level: Option<f64>,
    /// What the ends of the scale say; none where a curve's label says it better.
    top: Option<String>,
    bottom: Option<String>,
    from: String,
    to: String,
}

const GRAPH_H: f32 = 104.;

impl Lines {
    /// A value's place, 0 at the top.
    fn at(&self, v: f64) -> f32 {
        if self.hi > self.lo {
            (1. - (v - self.lo) / (self.hi - self.lo)) as f32
        } else {
            1.
        }
    }
}

fn paint_lines(l: &Lines, grid: Hsla, rule: Hsla, bounds: Bounds<Pixels>, window: &mut Window) {
    let snap = Snap::new(window);
    let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
    let (top, h) = (bounds.origin.y.as_f32(), bounds.size.height.as_f32());
    let y_of = |v: f64| top + l.at(v) * h;
    snap.rect(
        window,
        [left, top + h - snap.one(), left + w, top + h],
        [0.; 4],
        grid,
    );
    let dashes = |window: &mut Window, from: f32, y: f32, step: f32, c: Hsla| {
        let y = snap.edge(y);
        let mut x = from;
        while x < left + w {
            let end = (x + step / 2.).min(left + w);
            snap.rect(window, [x, y, end, y + snap.one()], [0.; 4], c);
            x += step;
        }
    };
    if let Some(v) = l.level.filter(|v| (l.lo..=l.hi).contains(v)) {
        dashes(window, left, y_of(v), 8., rule);
    }
    for c in &l.curves {
        let pts: Vec<(f32, f32)> = c
            .points
            .iter()
            .map(|(x, v)| (left + *x as f32 * w, y_of(*v)))
            .collect();
        let Some(&(x, y)) = pts.last() else {
            continue;
        };
        if pts.len() > 1 {
            if let Some(fill) = c.fill {
                let mut area = PathBuilder::fill();
                area.move_to(point(px(pts[0].0), px(top + h)));
                for &(x, y) in &pts {
                    area.line_to(point(px(x), px(y)));
                }
                area.line_to(point(px(x), px(top + h)));
                area.close();
                // «Спокойно»: one flat pale fill under the line, no gradient.
                if let Ok(path) = area.build() {
                    window.paint_path(path, fill);
                }
            }
            let mut stroke = PathBuilder::stroke(px(c.width));
            stroke.move_to(point(px(pts[0].0), px(pts[0].1)));
            for &(x, y) in &pts[1..] {
                stroke.line_to(point(px(x), px(y)));
            }
            if let Ok(path) = stroke.build() {
                window.paint_path(path, c.color);
            }
        }
        // A line that ends before the edge (today) is led to its label.
        if x < left + w - 8. {
            dashes(window, x + 8., y, 6., rule);
        }
        let r = c.width * 1.75;
        snap.rect(window, [x - r, y - r, x + r, y + r], [r; 4], c.color);
    }
}

/// The places of the labels at the right, 0 at the top: each by its value, moved apart when
/// they would touch. `room`: a label's height as a share of the graph's.
fn spread(mut at: Vec<f32>, room: f32) -> Vec<f32> {
    if let [a, b] = at[..]
        && (a - b).abs() < room
    {
        let mid = ((a + b) / 2.).clamp(room / 2., 1. - room / 2.);
        let up = if a <= b { -room / 2. } else { room / 2. };
        at = vec![mid + up, mid - up];
    }
    at
}

fn lines(l: Lines, skin: &Skin) -> Div {
    let p = &skin.p;
    let (grid, rule) = (p.line, p.text_3.opacity(0.5));
    let tall = theme::fs(13.).as_f32();
    let label = |text: String, at: f32, color: Hsla| {
        div()
            .absolute()
            .left(px(10.))
            .top(relative(at))
            .mt(px(-tall / 2.))
            .text_size(theme::fs(10.5))
            .line_height(px(tall))
            .text_color(color)
            .whitespace_nowrap()
            .child(text)
    };
    let room = tall / GRAPH_H;
    let ends = spread(
        l.curves
            .iter()
            .filter_map(|c| c.points.last())
            .map(|(_, v)| l.at(*v))
            .collect(),
        room,
    );
    let clear = |at: f32| ends.iter().all(|e| (e - at).abs() >= room);
    let mut gutter = skin
        .tnum()
        .relative()
        .w(em(10.5, 4.9))
        .h_full()
        .flex_shrink_0();
    for (text, at) in [(&l.top, 0.), (&l.bottom, 1.)] {
        if let Some(text) = text.clone().filter(|_| clear(at)) {
            gutter = gutter.child(label(text, at, p.text_3));
        }
    }
    let drawn = l.curves.iter().filter(|c| !c.points.is_empty());
    for (c, at) in drawn.zip(&ends) {
        gutter = gutter.child(
            label(c.end.clone(), *at, c.end_color).font_weight(FontWeight::SEMIBOLD),
        );
    }
    let axis = div()
        .mr(em(10.5, 4.9))
        .flex()
        .justify_between()
        .text_size(theme::fs(10.5))
        .text_color(p.text_3)
        .child(l.from.clone())
        .child(l.to.clone());
    div()
        .mt(px(6.))
        .flex_1()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex_1()
                .min_h(px(GRAPH_H))
                .flex()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| paint_lines(&l, grid, rule, bounds, window),
                    )
                    .flex_1()
                    .h_full(),
                )
                .child(gutter),
        )
        .child(axis)
}

/// The first day under a small chart, with its year when that is not this one.
fn axis_day(span: Span) -> String {
    if span.start.year() == span.end.year() {
        short_date(span.start)
    } else {
        format!("{} {}", short_date(span.start), span.start.year())
    }
}

/// The quiet words at the right of a small chart's title.
fn note(text: String, color: Hsla) -> Div {
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .text_size(theme::fs(11.5))
        .text_color(color)
        .child(text)
}

/// The ratio after each day of `span` (each hour of today), since the first day of all.
pub fn ratio(line: &RatioLine, span: Span, skin: &Skin) -> Div {
    let p = &skin.p;
    let title = L("Ratio over time", "Рейтинг во времени");
    let caption = Some(
        L("since the first day", "за всё время").to_owned(),
    );
    let Some(now) = line.points.iter().rev().flatten().next().copied() else {
        return skin
            .panel()
            .child(skin.head(title, caption, None))
            .child(skin.empty(L(
                "Nothing received yet, so there is nothing to divide by. The line starts with the first download.",
                "Скачанного пока нет, делить не на что. Линия начнётся с первой загрузки.",
            )));
    };
    let n = line.points.len();
    let lead = line.points.iter().take_while(|v| v.is_none()).count();
    // Each point stands where its day (hour) ends; the line sets off from what was before, or
    // level from the start of the day the ratio begins with.
    let start = match line.before {
        Some(v) => Some((0., v)),
        None => line
            .points
            .get(lead)
            .and_then(|v| Some((lead as f64 / n as f64, (*v)?))),
    };
    let points: Vec<(f64, f64)> = start
        .into_iter()
        .chain(
            line.points
                .iter()
                .enumerate()
                .filter_map(|(i, v)| Some(((i + 1) as f64 / n as f64, (*v)?))),
        )
        .collect();
    let first = points.first().map_or(now, |(_, v)| *v);
    let change = now - first;
    let today = span.start == span.end;
    // The line starts where the ratio does: the span's first day, or the first download.
    let from = if line.before.is_some() || today {
        span.start
    } else {
        span.start + Days::new(lead as u64)
    };
    let since = if today {
        L("since midnight", "с\u{a0}полуночи").to_owned()
    } else {
        format!("{}\u{a0}{}", L("since", "с"), short_date(from))
    };
    let said = if !today && from == span.end {
        // The first day of all: there is no day to have changed since.
        String::new()
    } else if points.len() < 2 {
        since
    } else if change.abs() >= 0.05 {
        format!(
            "{}{} {since}",
            if change > 0. { "+" } else { "−" },
            format::ratio(change.abs())
        )
    } else {
        format!("{} {since}", L("steady", "без изменений"))
    };
    let color = if change >= 0.05 { skin.accent } else { p.text_2 };
    let lo = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let hi = points.iter().map(|p| p.1).fold(0., f64::max);
    let pad = ((hi - lo) * 0.15).max(hi * 0.04).max(0.02);
    let (lo, hi) = ((lo - pad).max(0.), hi + pad);
    skin.panel()
        .child(skin.head(title, caption, Some(note(said, color))))
        .child(lines(
            Lines {
                curves: vec![Curve {
                    points,
                    color: skin.accent,
                    fill: Some(skin.accent.opacity(if p.dark { 0.12 } else { 0.08 })),
                    width: 2.,
                    end: format::ratio(now),
                    end_color: p.text,
                }],
                level: Some(1.),
                top: Some(format::ratio(hi)),
                bottom: Some(format::ratio(lo)),
                lo,
                hi,
                from: if today {
                    "00:00".into()
                } else {
                    axis_day(span)
                },
                to: if today {
                    "24:00".into()
                } else {
                    L("today", "сегодня").into()
                },
            },
            skin,
        ))
}

/// How one direction's total grew over the period, with the period before it behind.
pub fn pace(pace: &Pace, flow: Flow, period: Period, span: Span, skin: &Skin) -> Div {
    let p = &skin.p;
    let sent = flow != Flow::Down;
    let over = match (period, lang()) {
        (Period::Day, Lang::En) => "today".to_owned(),
        (Period::Day, Lang::Ru) => "сегодня".to_owned(),
        (Period::Day, Lang::PtBr) => "hoje".to_owned(),
        (Period::All, Lang::En) => "over all time".to_owned(),
        (Period::All, Lang::Ru) => "за всё время".to_owned(),
        (Period::All, Lang::PtBr) => "em todo o período".to_owned(),
        (_, Lang::En) => format!("over {}", period.label()),
        (_, Lang::Ru) => format!("за {}", period.label()),
        (_, Lang::PtBr) => format!("em {}", period.label()),
    };
    let caption = format!(
        "{} {over}",
        if sent {
            L("sent", "отдано")
        } else {
            L("received", "скачано")
        }
    );
    let color = skin.ink(flow);
    let past = skin.past();
    let total = |line: &[(f64, f64)]| line.last().map_or(0., |(_, v)| *v);
    let (now, was) = (total(&pace.now), total(&pace.before));
    // Nothing to compare with, or nothing then: the period has the graph to itself.
    let compared = was > 0.;
    let legend = compared.then(|| {
        let (this, that) = if period == Period::Day {
            (L("today", "сегодня"), L("yesterday", "вчера"))
        } else {
            (L("now", "сейчас"), L("the period before", "прошлый период"))
        };
        div()
            .flex()
            .flex_shrink_0()
            .gap(px(12.))
            .child(skin.key(color, this))
            .child(skin.key(past, that))
    });
    let head = skin.head(
        L("Running total", "Нарастающим итогом"),
        Some(caption),
        legend,
    );
    let lo = pace.now.first().map_or(0., |(_, v)| *v);
    let hi = now.max(was);
    if hi <= lo {
        return skin.panel().child(head).child(skin.empty(quiet(period, flow)));
    }
    let size = |v: f64| format::bytes(v as u64);
    let mut curves = Vec::new();
    if compared {
        curves.push(Curve {
            points: pace.before.clone(),
            color: past,
            fill: None,
            width: 1.5,
            end: size(was),
            end_color: p.text_3,
        });
    }
    curves.push(Curve {
        points: pace.now.clone(),
        color,
        fill: Some(color.opacity(color.a * if p.dark { 0.12 } else { 0.08 })),
        width: 2.,
        end: size(now),
        end_color: p.text,
    });
    let today = period == Period::Day;
    skin.panel().child(head).child(lines(
        Lines {
            curves,
            lo,
            hi: hi + (hi - lo) * 0.06,
            level: None,
            top: None,
            bottom: Some(if lo > 0. { size(lo) } else { "0".into() }),
            from: if today {
                "00:00".into()
            } else {
                axis_day(span)
            },
            to: if today {
                "24:00".into()
            } else {
                L("today", "сегодня").into()
            },
        },
        skin,
    ))
}

/// What a panel says when its period has nothing of `flow`.
pub fn quiet(period: Period, flow: Flow) -> &'static str {
    match (period == Period::Day, flow) {
        (true, Flow::All) => L("Nothing has moved today yet.", "Сегодня пока ничего не передано."),
        (true, Flow::Up) => L("Nothing sent today yet.", "Сегодня пока ничего не отдано."),
        (true, Flow::Down) => L("Nothing received today yet.", "Сегодня пока ничего не скачано."),
        (false, Flow::All) => L(
            "Nothing moved in this period.",
            "За этот период ничего не передано.",
        ),
        (false, Flow::Up) => L(
            "Nothing sent in this period.",
            "За этот период ничего не отдано.",
        ),
        (false, Flow::Down) => L(
            "Nothing received in this period.",
            "За этот период ничего не скачано.",
        ),
    }
}

// ---- the hours of the week ---------------------------------------------------------------------

pub struct HoursArgs {
    pub week: WeekHours,
    pub flow: Flow,
    pub hover: Option<(usize, usize)>,
    /// The last hour under the pointer, kept while its highlight and card fade out.
    pub last: Option<(usize, usize)>,
    /// How lit the hour under the pointer is, 0..1, and its card's presence.
    pub lit: f32,
    pub tip: Option<f32>,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
    pub modal: bool,
}

/// The column of the weekdays' names, and the least height of the week's grid.
const DAY_COL: f32 = 30.;
const GRID_H: f32 = 148.;

/// Monday first: 0 is Monday.
fn weekday_name(wd: usize) -> &'static str {
    format::weekday_short((wd + 1) % 7)
}

pub fn hours(a: HoursArgs, skin: &Skin, cx: &mut Context<StatsView>) -> Div {
    let p = &skin.p;
    let week = a.week;
    let max = week.max();
    let ink = skin.ink(a.flow);
    let (off, lit_ink) = (skin.off(), p.text);
    let hover = a.hover.filter(|_| !a.modal);
    let lit = if a.modal { 0. } else { a.lit };
    let last = a.last.filter(|_| lit > 0.);
    let title = match a.flow {
        Flow::All => L("When it moves", "Когда идёт обмен"),
        Flow::Up => L("When it sends", "Когда идёт отдача"),
        Flow::Down => L("When it receives", "Когда идёт загрузка"),
    };
    let known = week.known.iter().sum::<u32>();
    let caption = (known > 0).then(|| {
        format!(
            "{} · {}",
            L("an average day", "в среднем за день"),
            format::count(known.into(), ["day", "days"], ["день", "дня", "дней"])
        )
    });
    // The busiest hour is worth a word once every weekday has had its turn.
    let busiest = if known > 0 && week.known.contains(&0) {
        Some(note(
            L("fills in over a week", "заполнится за неделю").into(),
            p.text_3,
        ))
    } else {
        week.busiest().map(|(wd, hr)| {
            note(
                format!(
                    "{} {}, {}",
                    L("busiest", "чаще всего"),
                    weekday_name(wd),
                    hour_name(hr)
                ),
                p.text_2,
            )
        })
    };
    let head = skin.head(title, caption, busiest);
    if known == 0 {
        return skin.panel().child(head).child(skin.empty(L(
            "The hours are kept from this version on: the map fills in as the days go by.",
            "Часы копятся с этой версии: карта заполнится за несколько дней.",
        )));
    }
    let cell = a.bounds.clone();
    let weak = cx.entity().downgrade();
    let modal = a.modal;
    let grid = canvas(
        move |bounds, _, _| cell.set(bounds),
        move |bounds, (), window, _| {
            let snap = Snap::new(window);
            let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
            let (top, h) = (bounds.origin.y.as_f32(), bounds.size.height.as_f32());
            for (wd, row) in week.cells.iter().enumerate() {
                let (y0, y1) = meters::span(snap, top, h, wd, 7, 3.);
                // A weekday the history has not come to is a shade of the quiet ones.
                let off = if week.known[wd] == 0 {
                    off.opacity(off.a * 0.5)
                } else {
                    off
                };
                for (hr, &v) in row.iter().enumerate() {
                    let (x0, x1) = meters::span(snap, left, w, hr, 24, 3.);
                    let mut c = if v <= 0. || max <= 0. {
                        off
                    } else {
                        // Five steps by share of the busiest hour; the faintest still reads
                        // apart from an hour without traffic.
                        let f = v / max;
                        let a = if f <= 0.2 {
                            0.24
                        } else if f <= 0.4 {
                            0.4
                        } else if f <= 0.6 {
                            0.57
                        } else if f <= 0.8 {
                            0.76
                        } else {
                            0.96
                        };
                        ink.opacity(ink.a * a)
                    };
                    // The hour's row and column stay; the rest dims as the highlight fades in.
                    if last.is_some_and(|(hw, hh)| hw != wd && hh != hr) {
                        c = c.opacity(1. - 0.45 * lit);
                    }
                    snap.rect(window, [x0, y0, x1, y1], [2.5; 4], c);
                    // The hour itself is full ink, whatever its neighbours are.
                    if last == Some((wd, hr)) {
                        let full = lit_ink.opacity(lit);
                        snap.rect(window, [x0, y0, x1, y1], [2.5; 4], full);
                    }
                }
            }
            let visible = bounds.intersect(&window.content_mask().bounds);
            let weak = weak.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let inside = visible.contains(&e.position) && !modal;
                let at = inside.then(|| {
                    let x = (e.position.x - bounds.origin.x).as_f32() / bounds.size.width.as_f32();
                    let y = (e.position.y - bounds.origin.y).as_f32() / bounds.size.height.as_f32();
                    (
                        ((y * 7.).floor() as usize).min(6),
                        ((x * 24.).floor() as usize).min(23),
                    )
                });
                let _ = weak.update(cx, |this, cx| this.set_hours_hover(at, cx));
            });
        },
    )
    .flex_1()
    .h_full();

    let days = div()
        .flex()
        .flex_col()
        .w(px(DAY_COL))
        .h_full()
        .flex_shrink_0()
        .children((0..7).map(|wd| {
            div()
                .flex_1()
                .flex()
                .items_center()
                .text_size(theme::fs(10.5))
                .text_color(if hover.is_some_and(|(hw, _)| hw == wd) {
                    p.text
                } else {
                    p.text_3
                })
                .child(weekday_name(wd))
        }));
    let hours_row = div()
        .flex()
        .ml(px(DAY_COL))
        .h(px(14.))
        .children((0..24).map(|hr| {
            div().relative().flex_1().when(hr % 3 == 0, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .text_size(theme::fs(10.5))
                        .whitespace_nowrap()
                        .text_color(if hover.is_some_and(|(_, hh)| hh == hr) {
                            p.text
                        } else {
                            p.text_3
                        })
                        .child(format!("{hr:02}")),
                )
            })
        }));
    // The card comes in quickly by the hour and leaves where it was; from hour to hour it moves
    // with the pointer.
    let shown = a.tip.filter(|_| !a.modal).zip(hover.or(a.last));
    let bubble = shown.map(|(v, (wd, hr))| {
        let size = a.bounds.get().size;
        let (w, h) = (
            size.width.as_f32().max(1.),
            size.height.as_f32().max(GRID_H),
        );
        let x = DAY_COL + (hr as f32 + 0.5) * w / 24.;
        // Under the cell in the top rows, over it in the bottom ones: the card stays inside.
        let row_h = h / 7.;
        let below = wd < 4;
        let y = if below {
            (wd as f32 + 1.) * row_h + 6.
        } else {
            wd as f32 * row_h - 50.
        };
        let nudge = motion::DROP * (1. - v) * if below { -1. } else { 1. };
        let left = if x + 150. < DAY_COL + w {
            x - 20.
        } else {
            x - 150.
        };
        let what = match a.flow {
            Flow::All => L("on average", "в среднем"),
            Flow::Up => L("sent on average", "отдано в среднем"),
            Flow::Down => L("received on average", "скачано в среднем"),
        };
        bubble(skin)
            .left(px(left))
            .top(px(y + nudge))
            .opacity(v)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(format!("{}, {}", weekday_name(wd), hour_name(hr))),
            )
            .child(if week.known[wd] == 0 {
                L("This weekday is still to come", "Этот день недели ещё впереди").to_owned()
            } else {
                format!("{} {what}", format::bytes(week.cells[wd][hr] as u64))
            })
    });
    skin.panel().child(head).child(
        div()
            .relative()
            .mt(px(4.))
            .flex_1()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h(px(GRID_H))
                    .flex()
                    .child(days)
                    .child(grid),
            )
            .child(hours_row)
            .children(bubble),
    )
}

// ---- the torrents ----------------------------------------------------------------------------

fn rank_value(rank: Rank, v: f64) -> String {
    match rank {
        Rank::Uploaded | Rank::Downloaded => format::bytes(v as u64),
        Rank::Ratio => format::ratio(v),
        Rank::Seeding => format::duration(v as u64),
    }
}

/// A name that may not fit: cut with an ellipsis, whole in a tooltip.
fn long_name(id: String, name: String, color: Hsla) -> impl gpui_kit::IntoElement {
    div()
        .id(SharedString::from(id))
        .min_w_0()
        .overflow_hidden()
        .text_ellipsis()
        .whitespace_nowrap()
        .text_color(color)
        .child(name.clone())
        .tooltip(tip(name))
}

/// The rows of the top torrents that stand beside the week's map; up to `FEW` torrents have
/// the room for a line about themselves each.
const TOP: usize = 7;
const FEW: usize = 4;

/// What a torrent of a short list says under its name: what the ranking does not.
fn about(t: &Torrent, rank: Rank, flow: Flow) -> String {
    if flow == Flow::Down {
        return match t.finished_unix.filter(|_| t.finished) {
            Some(at) => format!(
                "{} {}",
                L("finished", "скачан"),
                short_date(format::local(at).date_naive())
            ),
            None if t.finished => L("finished", "скачан").to_owned(),
            None => format!(
                "{} {}",
                format::percent(t.progress_bytes as f64 / t.selected_bytes.max(1) as f64),
                L("done", "готово")
            ),
        };
    }
    let mut parts = Vec::new();
    if rank != Rank::Uploaded {
        parts.push(format!(
            "{} {}",
            L("sent", "отдано"),
            format::bytes(t.uploaded_bytes)
        ));
    }
    if rank != Rank::Ratio {
        parts.push(format!(
            "{} {}",
            L("ratio", "рейтинг"),
            format::ratio(crate::present::copies(t))
        ));
    }
    if rank != Rank::Seeding && t.seeding_secs > 0 {
        parts.push(format!(
            "{} {}",
            L("seeding for", "раздаётся"),
            format::duration(t.seeding_secs)
        ));
    }
    parts.join(" · ")
}

/// `roomy`: the panel has the width for its switch and a caption.
pub fn top(
    torrents: &[Torrent],
    rank: Rank,
    flow: Flow,
    roomy: bool,
    skin: &Skin,
    window: &mut Window,
    cx: &mut Context<StatsView>,
) -> Div {
    let p = &skin.p;
    let ranks = Rank::of(flow);
    let on = ranks.iter().position(|r| *r == rank).unwrap_or(0);
    let rank = ranks[on];
    let ranked = data::top(torrents, rank, TOP);
    let max = ranked.first().map_or(1., |(_, v)| *v);
    let tabs = (ranks.len() > 1).then(|| {
        segmented(
            "stats-rank",
            ranks.iter().map(|r| r.label()).collect(),
            on,
            true,
            skin,
            window,
            cx,
            |this, i, cx| this.set_rank(ranks[i], cx),
        )
    });
    let title = match flow {
        Flow::All => L("Torrents", "Торренты"),
        Flow::Up => L("Top uploads", "Лучшие раздачи"),
        Flow::Down => L("Biggest downloads", "Самые большие загрузки"),
    };
    let color = skin.ink(if rank == Rank::Downloaded {
        Flow::Down
    } else {
        Flow::Up
    });
    let few = ranked.len() <= FEW;
    let many = ranked.len() >= TOP - 1;
    let empty = ranked.is_empty().then(|| {
        skin.empty(match rank {
            Rank::Seeding => L("Nothing has seeded yet.", "Пока ничего не раздавалось."),
            Rank::Downloaded => L(
                "None of the torrents in the list was downloaded here.",
                "Среди торрентов в списке скачанных здесь нет.",
            ),
            _ => L("No uploads yet.", "Пока ничего не отдано."),
        })
    });
    let rows = ranked.into_iter().map(|(t, v)| {
        let (dot, _) = p.accent(t.kind);
        let dot = if skin.classic {
            dot
        } else if t.kind == Kind::Air {
            skin.air
        } else {
            skin.intake
        };
        let name = long_name(
            format!("stats-top-{}", t.info_hash),
            t.name.clone(),
            p.text,
        );
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(if few { 38. } else { 24. }))
            .text_size(theme::fs(12.))
            // The dot tells the network: without Air there is one, and downloads have one.
            .when(skin.split && rank != Rank::Downloaded, |d| {
                d.child(div().size(px(7.)).rounded_full().flex_shrink_0().bg(dot))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().min_w_0().flex().child(name))
                    .when(few, |d| {
                        d.child(
                            div()
                                .text_size(theme::fs(11.))
                                .text_color(p.text_3)
                                .whitespace_nowrap()
                                .overflow_hidden()
                                .text_ellipsis()
                                .child(about(t, rank, flow)),
                        )
                    }),
            )
            .child(meters::meter((v / max) as f32, 5., color, p.piece_miss).w(px(96.)))
            .child(
                skin.tnum()
                    .min_w(em(12., 5.3))
                    .text_right()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .child(rank_value(rank, v)),
            )
    });
    skin.panel()
        .child(skin.head(
            title,
            // Beside the switch the words go when they would be cut.
            (roomy || tabs.is_none()).then(|| L("all time", "за всё время").into()),
            tabs,
        ))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                // A full list spreads over the height it shares with the week's map.
                .when(many, |d| d.justify_between())
                .children(empty)
                .children(rows),
        )
}

// ---- the categories and trackers ---------------------------------------------------------------

/// The rows a list of categories or trackers shows; the rest are added up in a line.
const GROUPS: usize = 6;

/// The categories and the trackers side by side, each with what its torrents moved. A list of
/// one says nothing the totals do not: it is left out, and so is the whole panel without any.
pub fn places(torrents: &[Torrent], flow: Flow, skin: &Skin) -> Option<Div> {
    let lists: Vec<(Group, Vec<GroupRow>)> = Group::ALL
        .into_iter()
        .map(|by| (by, data::groups(torrents, by, flow)))
        .filter(|(_, rows)| rows.len() > 1)
        .collect();
    let title = match lists.as_slice() {
        [] => return None,
        [(Group::Category, _)] => L("By category", "По категориям"),
        [(Group::Tracker, _)] => L("By tracker", "По трекерам"),
        _ => L("By category and tracker", "По категориям и трекерам"),
    };
    let caption = match flow {
        Flow::All => L(
            "sent and received in all by the torrents in the list",
            "отдано и скачано за всё время торрентами из списка",
        ),
        Flow::Up => L(
            "sent in all by the torrents in the list",
            "отдано за всё время торрентами из списка",
        ),
        Flow::Down => L(
            "received in all by the torrents in the list",
            "скачано за всё время торрентами из списка",
        ),
    };
    let both = lists.len() > 1;
    Some(
        skin.panel()
            .flex_1()
            .min_w_0()
            .child(skin.head(title, Some(caption.into()), None))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(32.))
                    .gap_y(px(10.))
                    .children(
                        lists
                            .into_iter()
                            .map(|(by, rows)| group_list(by, rows, flow, both, skin)),
                    ),
            ),
    )
}

/// A bar of what was sent and what was received, one after the other.
fn two_tone(shares: [f32; 2], colors: [Hsla; 2], miss: Hsla) -> impl gpui_kit::IntoElement {
    canvas(
        |_, _, _| {},
        move |b, (), window, _| {
            let snap = Snap::new(window);
            let (x, w) = (b.origin.x.as_f32(), b.size.width.as_f32());
            let (y0, y1) = (
                b.origin.y.as_f32(),
                b.origin.y.as_f32() + b.size.height.as_f32(),
            );
            let r = (y1 - y0) / 2.;
            snap.rect(window, [x, y0, x + w, y1], [r; 4], miss);
            let mid = x + w * shares[0];
            let end = mid + w * shares[1];
            let cut = |on: bool| if on { 0. } else { r };
            let (first, second) = (shares[0] > 0., shares[1] > 0.);
            if first {
                let c = cut(second);
                snap.rect(window, [x, y0, mid, y1], [r, c, c, r], colors[0]);
            }
            if second {
                let c = cut(first);
                // A hair of the track between the two.
                let from = if first { mid + snap.one() } else { mid };
                snap.rect(window, [from, y0, end, y1], [c, r, r, c], colors[1]);
            }
        },
    )
    .h(px(5.))
}

fn group_list(by: Group, rows: Vec<GroupRow>, flow: Flow, both: bool, skin: &Skin) -> Div {
    let p = &skin.p;
    let value = |r: &GroupRow| flow.of(r.up, r.down);
    let max = rows.iter().map(value).max().unwrap_or(0).max(1) as f32;
    let name = |r: &GroupRow| {
        r.name.clone().unwrap_or_else(|| match by {
            Group::Category => L("No category", "Без категории").to_owned(),
            Group::Tracker => L("No tracker (DHT)", "Без трекера (DHT)").to_owned(),
        })
    };
    let colors = [skin.accent, if flow == Flow::All { skin.intake } else { skin.ink(flow) }];
    let size = |text: String, w: f32| {
        skin.tnum()
            .min_w(em(12., w))
            .flex_shrink_0()
            .text_right()
            .whitespace_nowrap()
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .child(text)
    };
    let rest = rows.get(GROUPS..).unwrap_or_default();
    let rest = (!rest.is_empty()).then(|| {
        let sum: u64 = rest.iter().map(value).sum();
        div()
            .mt(px(4.))
            .text_size(theme::fs(11.5))
            .text_color(p.text_3)
            .child(format!(
                "{} {} · {}",
                L("and", "и ещё"),
                rest.len(),
                format::bytes(sum)
            ))
    });
    div()
        .flex()
        .flex_col()
        .flex_1()
        .flex_basis(px(340.))
        .min_w(px(300.))
        .when(both, |d| {
            d.child(
                div()
                    .mt(px(2.))
                    .text_size(theme::fs(11.))
                    .text_color(p.text_3)
                    .child(by.label()),
            )
        })
        .children(rows.iter().take(GROUPS).enumerate().map(|(i, r)| {
            div()
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(10.))
                .min_h(px(22.))
                .text_size(theme::fs(12.))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .gap(px(6.))
                        // Alone the list is as wide as the page: the names keep to a column, so
                        // the bars start near them. Side by side they come before the bars.
                        .map(|d| {
                            if both {
                                d.flex_grow(1.5).flex_shrink(1.).flex_basis(px(0.))
                            } else {
                                d.w(px(220.))
                            }
                        })
                        .child(long_name(
                            format!("stats-group-{by:?}-{i}"),
                            name(r),
                            if r.name.is_some() { p.text } else { p.text_2 },
                        ))
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_color(p.text_3)
                                .child(r.torrents.to_string()),
                        ),
                )
                .child(
                    div().flex_1().min_w(px(60.)).child(two_tone(
                        match flow {
                            Flow::Down => [0., r.down as f32 / max],
                            Flow::Up => [r.up as f32 / max, 0.],
                            Flow::All => [r.up as f32 / max, r.down as f32 / max],
                        },
                        colors,
                        p.piece_miss,
                    )),
                )
                .map(|d| match flow {
                    Flow::All => d.child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .child(size(format!("↑ {}", format::bytes(r.up)), 5.7))
                            .child(size(format!("↓ {}", format::bytes(r.down)), 6.3)),
                    ),
                    _ => d.child(size(format::bytes(value(r)), 5.3)),
                })
        }))
        .children(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_that_would_touch_stand_apart() {
        assert_eq!(spread(vec![0.2, 0.8], 0.1), [0.2, 0.8]);
        let close = spread(vec![0.50, 0.52], 0.1);
        assert!((close[1] - close[0] - 0.1).abs() < 1e-5 && close[0] < 0.51);
        let edge = spread(vec![0.01, 0.], 0.1);
        assert!(edge[1] >= -1e-5 && edge[0] > edge[1], "{edge:?}");
        assert_eq!(spread(vec![0.3], 0.1), [0.3]);
    }
}
