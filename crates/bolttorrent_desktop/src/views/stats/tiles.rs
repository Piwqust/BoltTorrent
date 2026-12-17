//! The panels under the chart: the records, the ratio over time, the hours of the week, Air's
//! and Intake's parts, the top torrents and the categories and trackers.

use std::{cell::Cell, rc::Rc};

use chrono::{Datelike as _, Days, NaiveDate};
use gpui_kit::{
    Bounds, Context, DispatchPhase, Div, FontWeight, Hsla, InteractiveElement as _, MouseMoveEvent,
    ParentElement as _, PathBuilder, Pixels, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, canvas, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, Torrent},
    format,
    i18n::L,
    motion,
    views::{
        dialogs::tip,
        tablo::meters::{self, Snap},
    },
};

use super::{
    StatsView,
    data::{self, Group, GroupRow, Rank, RatioLine, Records, Span, Sum, WeekHours},
    ui::{Skin, bubble, segmented, stat_row},
};

fn short_date(date: NaiveDate) -> String {
    format!("{} {}", date.day(), format::month_short(date))
}


// ---- records ---------------------------------------------------------------------------------

pub fn records(r: &Records, skin: &Skin) -> Div {
    let p = &skin.p;
    let days = |n: u32| format::count(n.into(), ["day", "days"], ["день", "дня", "дней"]);
    let none = || ("—".to_owned(), String::new());
    let traffic = |best: Option<data::Best<u64>>, note: &dyn Fn(NaiveDate) -> String| {
        best.map_or_else(none, |b| (format::bytes(b.value), note(b.date)))
    };
    // "16–22 Nov", "30 Nov – 6 Dec", "1 Dec 2025 – 1 Dec 2026" (a streak may last a year);
    // one day alone is just its date.
    let span = |from: NaiveDate, to: NaiveDate| {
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
    };
    let rows = [
        (
            L("Best day", "Лучший день"),
            traffic(r.day, &|d| format::day(d)),
        ),
        (
            L("Best week", "Лучшая неделя"),
            // This week's: up to today, not to its Sunday to come.
            traffic(r.week, &|d| span(d, r.week_end.unwrap_or(d + Days::new(6)))),
        ),
        (
            L("Best month", "Лучший месяц"),
            traffic(r.month, &|d| {
                format!("{} {}", data::month_name(d), d.year())
            }),
        ),
        (
            L("Peak speed", "Пиковая скорость"),
            r.peak.map_or_else(none, |peak| {
                let at = format::local(peak.at_unix);
                (
                    format::speed(peak.bytes_per_sec),
                    skin.of_net(
                        peak.kind,
                        format!(
                            "{} {}",
                            short_date(at.date_naive()),
                            format::clock(peak.at_unix, false)
                        ),
                    ),
                )
            }),
        ),
        (
            L("Seeding streak now", "Серия раздач сейчас"),
            (
                days(r.streak),
                if r.streak > 0 {
                    L("days in a row", "подряд").to_owned()
                } else {
                    L("upload today to start", "начнётся с раздачи").to_owned()
                },
            ),
        ),
        (
            L("Longest streak", "Самая длинная серия"),
            // Its days, as the other rows have theirs; one rolled out of the daily history
            // keeps only its length, and is the current one or an earlier one.
            if r.longest_streak > 0 {
                let note = match r.longest_from {
                    Some(from) => span(
                        from,
                        from + Days::new(u64::from(r.longest_streak.saturating_sub(1))),
                    ),
                    None if r.longest_streak == r.streak => L("now", "сейчас").to_owned(),
                    None => L("earlier", "раньше").to_owned(),
                };
                (days(r.longest_streak), note)
            } else {
                none()
            },
        ),
        (
            L("Most peers at once", "Больше всего пиров"),
            r.peers
                .map_or_else(none, |b| (b.value.to_string(), format::day(b.date))),
        ),
    ];
    skin.panel()
        .gap(px(2.))
        .child(
            skin.head(
                L("Records", "Рекорды"),
                Some(
                    L(
                        "all time · sent + received",
                        "за всё время · отдано + скачано",
                    )
                    .into(),
                ),
                None,
            ),
        )
        .child(div().h(px(4.)))
        .children(
            rows.into_iter()
                .enumerate()
                .map(|(i, (label, (value, note)))| {
                    stat_row(label, value, note, skin)
                        .when(i > 0, |d| d.border_t_1().border_color(p.line))
                }),
        )
}

// ---- the ratio over time ---------------------------------------------------------------------

struct Line {
    points: Vec<Option<f64>>,
    lo: f64,
    hi: f64,
    color: Hsla,
    /// The flat fill under the line.
    fill: Hsla,
    rule: Hsla,
    grid: Hsla,
}

fn paint_line(l: &Line, bounds: Bounds<Pixels>, window: &mut Window) {
    let snap = Snap::new(window);
    let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
    let (top, h) = (bounds.origin.y.as_f32(), bounds.size.height.as_f32());
    let n = l.points.len();
    let y_of = |v: f64| top + h - ((v - l.lo) / (l.hi - l.lo)) as f32 * h;
    let x_of = |i: usize| {
        left + if n > 1 {
            i as f32 / (n - 1) as f32 * w
        } else {
            w
        }
    };
    snap.rect(
        window,
        [left, top + h - snap.one(), left + w, top + h],
        [0.; 4],
        l.grid,
    );
    // 1×: as much sent as received, dashed.
    if (l.lo..=l.hi).contains(&1.) {
        let y = snap.edge(y_of(1.));
        let mut x = left;
        while x < left + w {
            snap.rect(
                window,
                [x, y, (x + 4.).min(left + w), y + snap.one()],
                [0.; 4],
                l.rule,
            );
            x += 8.;
        }
    }
    let pts: Vec<(f32, f32)> = l
        .points
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|v| (x_of(i), y_of(v))))
        .collect();
    if pts.len() < 2 {
        if let Some(&(x, y)) = pts.first() {
            snap.rect(window, [x - 3., y - 3., x + 3., y + 3.], [3.; 4], l.color);
        }
        return;
    }
    let mut area = PathBuilder::fill();
    area.move_to(point(px(pts[0].0), px(top + h)));
    for &(x, y) in &pts {
        area.line_to(point(px(x), px(y)));
    }
    area.line_to(point(px(pts[pts.len() - 1].0), px(top + h)));
    area.close();
    // «Спокойно»: one flat pale fill under the line, no gradient.
    if let Ok(path) = area.build() {
        window.paint_path(path, l.fill);
    }
    let mut stroke = PathBuilder::stroke(px(2.));
    stroke.move_to(point(px(pts[0].0), px(pts[0].1)));
    for &(x, y) in &pts[1..] {
        stroke.line_to(point(px(x), px(y)));
    }
    if let Ok(path) = stroke.build() {
        window.paint_path(path, l.color);
    }
    let (x, y) = pts[pts.len() - 1];
    snap.rect(
        window,
        [x - 3.5, y - 3.5, x + 3.5, y + 3.5],
        [3.5; 4],
        l.color,
    );
}

pub fn ratio(line: &RatioLine, span: Span, skin: &Skin) -> Div {
    let p = &skin.p;
    let now = line.points.last().copied().flatten();
    let first = line
        .before
        .or_else(|| line.points.iter().flatten().next().copied());
    let known: Vec<f64> = line.points.iter().flatten().copied().collect();
    let head = skin.head(
        L("Ratio over time", "Рейтинг во времени"),
        Some(
            L(
                "sent ÷ received, all along",
                "отдано ÷ скачано, нарастающим итогом",
            )
            .into(),
        ),
        None,
    );
    let figure = |text: String| {
        div()
            .font_family(crate::theme::font_display())
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(crate::theme::fs(if skin.classic { 24. } else { 30. }))
            .line_height(crate::theme::fs(if skin.classic { 26. } else { 32. }))
            .text_color(p.text)
            .child(text)
    };
    let Some(now) = now else {
        let text = if !line.points.is_empty() {
            L(
                "Nothing received yet, so the ratio has no end. It starts with the first download.",
                "Скачанного пока нет, рейтинг бесконечен. Линия начнётся с первой загрузки.",
            )
        } else {
            L("No days yet.", "Пока нет ни одного дня.")
        };
        return skin
            .panel()
            .child(head)
            .child(figure("∞".into()).mt(px(6.)))
            .child(skin.empty(text));
    };
    let change = first.map(|f| now - f);
    // The line starts where the ratio does: the span's first day, or the first download.
    let from = if line.before.is_some() {
        span.start
    } else {
        let lead = line.points.iter().take_while(|v| v.is_none()).count() as u64;
        span.start + Days::new(lead)
    };
    let note = match change {
        Some(c) if c.abs() >= 0.05 => format!(
            "{}{} {} {}",
            if c > 0. { "+" } else { "−" },
            format::ratio(c.abs()),
            L("since", "с"),
            short_date(from)
        ),
        Some(_) => format!(
            "{} {}",
            L("steady since", "без изменений с"),
            short_date(from)
        ),
        None => format!("{} {}", L("since", "с"), short_date(from)),
    };
    let lo = known.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = known.iter().copied().fold(0., f64::max);
    let pad = ((hi - lo) * 0.15).max(hi * 0.04).max(0.02);
    let l = Line {
        points: line.points.clone(),
        lo: (lo - pad).max(0.),
        hi: hi + pad,
        color: skin.accent,
        fill: skin.accent.opacity(if p.dark { 0.12 } else { 0.08 }),
        rule: p.text_3.opacity(0.5),
        grid: p.line,
    };
    let (lo, hi) = (l.lo, l.hi);
    let graph = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint_line(&l, bounds, window),
    )
    .flex_1()
    .h(px(104.));
    let scale = |text: String| {
        div()
            .absolute()
            .left(px(8.))
            .text_size(crate::theme::fs(10.5))
            .text_color(p.text_3)
            .whitespace_nowrap()
            .child(text)
    };
    skin.panel()
        .child(head)
        .child(
            div()
                .mt(px(4.))
                .flex()
                .items_end()
                .gap(px(10.))
                .child(figure(format::ratio(now)))
                .child(
                    div()
                        .mb(px(3.))
                        .text_size(crate::theme::fs(11.5))
                        .text_color(match change {
                            Some(c) if c >= 0.05 => skin.accent,
                            _ => p.text_2,
                        })
                        .child(note),
                ),
        )
        .child(
            div().mt(px(6.)).flex().child(graph).child(
                div()
                    .relative()
                    .w(px(44.))
                    .h(px(104.))
                    .flex_shrink_0()
                    .child(scale(format::ratio(hi)).top(px(-6.)))
                    .child(scale(format::ratio(lo)).bottom(px(-6.))),
            ),
        )
        .child(
            div()
                .mr(px(44.))
                .flex()
                .justify_between()
                .text_size(crate::theme::fs(10.5))
                .text_color(p.text_3)
                .child(short_date(span.start))
                .child(L("today", "сегодня")),
        )
}

// ---- the hours of the week ---------------------------------------------------------------------

pub struct HoursArgs {
    pub week: WeekHours,
    pub up: bool,
    pub hover: Option<(usize, usize)>,
    /// The last hour under the pointer, kept while its highlight and card fade out.
    pub last: Option<(usize, usize)>,
    /// How lit the hour under the pointer is, 0..1, and its card's presence.
    pub lit: f32,
    pub tip: Option<f32>,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
    pub modal: bool,
}

/// The column of the weekdays' names, and the height of the week's grid.
const DAY_COL: f32 = 30.;
const GRID_H: f32 = 148.;

/// Monday first: 0 is Monday.
fn weekday_name(wd: usize) -> &'static str {
    format::weekday_short((wd + 1) % 7)
}

pub fn hours(a: HoursArgs, skin: &Skin, window: &mut Window, cx: &mut Context<StatsView>) -> Div {
    let p = &skin.p;
    let week = a.week;
    let max = week.max();
    let ink = if a.up { skin.accent } else { skin.intake };
    let off = p.piece_miss.opacity(if skin.classic { 0.7 } else { 1. });
    let hover = a.hover.filter(|_| !a.modal);
    let lit = if a.modal { 0. } else { a.lit };
    let last = a.last.filter(|_| lit > 0.);
    let tabs = segmented(
        "stats-hours",
        vec![L("Sent", "Отдача"), L("Received", "Загрузка")],
        usize::from(!a.up),
        true,
        skin,
        window,
        cx,
        |this, i, cx| this.set_hours_up(i == 0, cx),
    );
    let caption = (week.days > 0).then(|| {
        format!(
            "{} · {}",
            L("an average day", "в среднем за день"),
            format::count(week.days.into(), ["day", "days"], ["день", "дня", "дней"])
        )
    });
    let head = skin.head(L("When it moves", "Когда идёт обмен"), caption, Some(tabs));
    if week.days == 0 {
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
                    if last == Some((wd, hr)) {
                        let t = snap.one() * 1.5;
                        let ring = Hsla { a: lit, ..ink };
                        snap.rect(window, [x0, y0, x1, y0 + t], [0.; 4], ring);
                        snap.rect(window, [x0, y1 - t, x1, y1], [0.; 4], ring);
                        snap.rect(window, [x0, y0, x0 + t, y1], [0.; 4], ring);
                        snap.rect(window, [x1 - t, y0, x1, y1], [0.; 4], ring);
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
                .text_size(crate::theme::fs(10.5))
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
                        .text_size(crate::theme::fs(10.5))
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
    let busiest = week.busiest().map(|(wd, hr)| {
        format!(
            "{} {} {:02}:00–{:02}:00",
            L("Busiest:", "Чаще всего:"),
            weekday_name(wd),
            hr,
            (hr + 1) % 24
        )
    });
    // The card comes in quickly by the hour and leaves where it was; from hour to hour it moves
    // with the pointer.
    let shown = a.tip.filter(|_| !a.modal).zip(hover.or(a.last));
    let bubble = shown.map(|(v, (wd, hr))| {
        let w = a.bounds.get().size.width.as_f32().max(1.);
        let x = DAY_COL + (hr as f32 + 0.5) * w / 24.;
        // Under the cell in the top rows, over it in the bottom ones: the card stays inside.
        let row_h = GRID_H / 7.;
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
        bubble(skin)
            .left(px(left))
            .top(px(y + nudge))
            .opacity(v)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(format!(
                        "{} {:02}:00–{:02}:00",
                        weekday_name(wd),
                        hr,
                        (hr + 1) % 24
                    )),
            )
            .child(format!(
                "{} {}",
                format::bytes(week.cells[wd][hr] as u64),
                if a.up {
                    L("sent on average", "отдано в среднем")
                } else {
                    L("received on average", "скачано в среднем")
                }
            ))
    });
    skin.panel()
        .child(head)
        .child(
            div()
                .relative()
                .mt(px(4.))
                .child(div().flex().h(px(GRID_H)).child(days).child(grid))
                .child(hours_row)
                .children(bubble),
        )
        .children(busiest.map(|b| {
            div()
                .mt(px(2.))
                .text_size(crate::theme::fs(11.5))
                .text_color(p.text_2)
                .child(b)
        }))
}

// ---- the period and its networks -------------------------------------------------------------

/// Air's and the regular network's parts of the period (without Air, what was sent and what was
/// received), and how the period went: the days with uploads, the average day, the most peers at
/// once. `days`: the period's days that have history.
pub fn split(sum: &Sum, days: u64, unsplit_until: Option<NaiveDate>, skin: &Skin) -> Div {
    let p = &skin.p;
    let intake = sum.intake();
    let sent = sum.up.max(1) as f64;
    let share = |v: u64| format::percent(v as f64 / sent);
    let title = if skin.split {
        L("Air and the regular network", "Эфир и обычная сеть")
    } else {
        L("Sent and received", "Отдано и скачано")
    };
    let head = skin.head(title, None, None);
    if sum.up == 0 && sum.down == 0 {
        return skin.panel().child(head).child(skin.empty(L(
            "Nothing moved in this period.",
            "За этот период ничего не передано.",
        )));
    }
    let down_tone = skin.down(skin.intake);
    let parts = if skin.split {
        vec![
            (skin.air, sum.air.up),
            (skin.intake, intake.up),
            (skin.unsplit, sum.unsplit.up),
        ]
    } else {
        vec![(skin.air, sum.up), (down_tone, sum.down)]
    };
    let bar = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let snap = Snap::new(window);
            let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
            let (y0, y1) = (
                bounds.origin.y.as_f32(),
                bounds.origin.y.as_f32() + bounds.size.height.as_f32(),
            );
            let total: u64 = parts.iter().map(|(_, v)| v).sum();
            if total == 0 {
                return;
            }
            let shown: Vec<(Hsla, u64)> = parts.iter().copied().filter(|(_, v)| *v > 0).collect();
            let mut x = left;
            for (i, (c, v)) in shown.iter().enumerate() {
                let last = i + 1 == shown.len();
                let x1 = if last {
                    left + w
                } else {
                    snap.edge(x + w * (*v as f32 / total as f32))
                };
                let r = |on: bool| if on { 4. } else { 0. };
                snap.rect(
                    window,
                    [
                        x,
                        y0,
                        (x1 - if last { 0. } else { 2. }).max(x + snap.one()),
                        y1,
                    ],
                    [r(i == 0), r(last), r(last), r(i == 0)],
                    *c,
                );
                x = x1;
            }
        },
    )
    .w_full()
    .h(px(10.));
    let row = |color: Hsla, label: &str, value: u64, note: String| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(24.))
            .text_size(crate::theme::fs(12.))
            .child(div().size(px(8.)).rounded(crate::theme::r(2.)).bg(color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .text_color(p.text_2)
                    .child(label.to_owned()),
            )
            .child(
                skin.tnum()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(format::bytes(value)),
            )
            .child(
                skin.tnum()
                    .w(px(44.))
                    .text_right()
                    .text_size(crate::theme::fs(11.5))
                    .text_color(p.text_3)
                    .child(note),
            )
    };
    let days = days.max(1);
    let fact = |label: &str, value: String| {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(22.))
            .text_size(crate::theme::fs(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_color(p.text_2)
                    .child(label.to_owned()),
            )
            .child(
                skin.tnum()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .child(value),
            )
    };
    let facts = div()
        .mt_auto()
        .pt(px(8.))
        .border_t_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .child(fact(
            L("Days with uploads", "Дней с раздачей"),
            format!("{} {} {days}", sum.active, L("of", "из")),
        ))
        .child(fact(
            L("An average day", "В среднем за день"),
            format!(
                "↑ {}   ↓ {}",
                format::bytes(sum.up / days),
                format::bytes(sum.down / days)
            ),
        ))
        .when(sum.peers > 0, |d| {
            d.child(fact(
                L("Most peers at once", "Больше всего пиров сразу"),
                sum.peers.to_string(),
            ))
        });
    if !skin.split {
        return skin
            .panel()
            .child(head)
            .child(div().h(px(4.)))
            .child(bar)
            .child(div().h(px(2.)))
            .child(row(skin.air, L("Sent", "Отдано"), sum.up, String::new()))
            .child(row(
                down_tone,
                L("Received", "Скачано"),
                sum.down,
                String::new(),
            ))
            .child(facts);
    }
    skin.panel()
        .child(head)
        .child(
            div()
                .mt(px(4.))
                .flex()
                .justify_between()
                .text_size(crate::theme::fs(11.))
                .text_color(p.text_3)
                .child(L("of everything sent", "доля в отданном"))
                .child(format!(
                    "{} {}",
                    share(sum.air.up),
                    L("through Air", "через Эфир")
                )),
        )
        .child(bar)
        .child(div().h(px(2.)))
        .child(row(
            skin.air,
            L("Air sent", "Эфир отдал"),
            sum.air.up,
            share(sum.air.up),
        ))
        .child(row(
            skin.intake,
            L("Regular network sent", "Обычная сеть отдала"),
            intake.up,
            share(intake.up),
        ))
        .when(sum.unsplit.up > 0, |d| {
            d.child(row(
                skin.unsplit,
                L("Sent, no split", "Отдано без разбивки"),
                sum.unsplit.up,
                share(sum.unsplit.up),
            ))
        })
        .child(row(
            down_tone,
            L("Regular network received", "Обычная сеть скачала"),
            intake.down + sum.unsplit.down,
            String::new(),
        ))
        .when(sum.air.down > 0, |d| {
            d.child(row(
                skin.down(skin.air),
                L("Air received", "Эфир скачал"),
                sum.air.down,
                String::new(),
            ))
        })
        .children(
            unsplit_until
                .filter(|_| sum.unsplit.up + sum.unsplit.down > 0)
                .map(|date| {
                    div()
                        .mt(px(2.))
                        .text_size(crate::theme::fs(11.))
                        .text_color(p.text_3)
                        .child(format!(
                            "{} {} {}",
                            L("Days before", "Дни до"),
                            short_date(date),
                            L("kept no split.", "хранятся без разбивки.")
                        ))
                }),
        )
        .child(facts)
}

// ---- the torrents ----------------------------------------------------------------------------

fn rank_value(rank: Rank, v: f64) -> String {
    match rank {
        Rank::Uploaded => format::bytes(v as u64),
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

pub fn top(
    torrents: &[Torrent],
    rank: Rank,
    skin: &Skin,
    window: &mut Window,
    cx: &mut Context<StatsView>,
) -> Div {
    let p = &skin.p;
    let ranked = data::top(torrents, rank, 5);
    let max = ranked.first().map_or(1., |(_, v)| *v);
    let on = Rank::ALL.iter().position(|r| *r == rank).unwrap_or(0);
    let tabs = segmented(
        "stats-rank",
        Rank::ALL.iter().map(|r| r.label()).collect(),
        on,
        true,
        skin,
        window,
        cx,
        |this, i, cx| this.set_rank(Rank::ALL[i], cx),
    );
    skin.panel()
        .child(skin.head(L("Top torrents", "Лучшие раздачи"), None, Some(tabs)))
        .when(ranked.is_empty(), |d| {
            d.child(skin.empty(match rank {
                Rank::Seeding => L("Nothing has seeded yet.", "Пока ничего не раздавалось."),
                _ => L("No uploads yet.", "Пока ничего не отдано."),
            }))
        })
        .children(ranked.into_iter().map(|(t, v)| {
            let (dot, _) = p.accent(t.kind);
            let dot = if skin.classic {
                dot
            } else if t.kind == Kind::Air {
                skin.air
            } else {
                skin.intake
            };
            div()
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .min_h(px(22.))
                .text_size(crate::theme::fs(12.))
                .child(div().size(px(7.)).rounded_full().flex_shrink_0().bg(dot))
                .child(div().flex_1().min_w_0().flex().child(long_name(
                    format!("stats-top-{}", t.info_hash),
                    t.name.clone(),
                    p.text,
                )))
                .child(meters::meter((v / max) as f32, 5., skin.accent, p.piece_miss).w(px(96.)))
                .child(
                    skin.tnum()
                        .min_w(px(64.))
                        .text_right()
                        .whitespace_nowrap()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(rank_value(rank, v)),
                )
        }))
}

pub fn groups(
    torrents: &[Torrent],
    by: Group,
    skin: &Skin,
    window: &mut Window,
    cx: &mut Context<StatsView>,
) -> Div {
    let p = &skin.p;
    let rows = data::groups(torrents, by);
    let max = rows.iter().map(|r| r.up).max().unwrap_or(0).max(1);
    let on = Group::ALL.iter().position(|g| *g == by).unwrap_or(0);
    let tabs = segmented(
        "stats-group",
        Group::ALL.iter().map(|g| g.label()).collect(),
        on,
        true,
        skin,
        window,
        cx,
        |this, i, cx| this.set_group(Group::ALL[i], cx),
    );
    let name = |r: &GroupRow| {
        r.name.clone().unwrap_or_else(|| match by {
            Group::Category => L("No category", "Без категории").to_owned(),
            Group::Tracker => L("No tracker (DHT)", "Без трекера (DHT)").to_owned(),
        })
    };
    skin.panel()
        .child(skin.head(
            L("Where it goes", "Куда уходит"),
            Some(L("sent, current torrents", "отдано, текущие раздачи").into()),
            Some(tabs),
        ))
        .when(rows.is_empty(), |d| {
            d.child(skin.empty(L("No torrents yet.", "Раздач пока нет.")))
        })
        .children(rows.iter().take(6).enumerate().map(|(i, r)| {
            div()
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(8.))
                .min_h(px(22.))
                .text_size(crate::theme::fs(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .gap(px(6.))
                        .child(long_name(
                            format!("stats-group-{i}"),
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
                    meters::meter(r.up as f32 / max as f32, 5., skin.accent, p.piece_miss)
                        .w(px(96.)),
                )
                .child(
                    skin.tnum()
                        .min_w(px(64.))
                        .text_right()
                        .whitespace_nowrap()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .child(format::bytes(r.up)),
                )
        }))
        .when(rows.len() > 6, |d| {
            let rest: u64 = rows[6..].iter().map(|r| r.up).sum();
            d.child(
                div()
                    .mt(px(4.))
                    .text_size(crate::theme::fs(11.5))
                    .text_color(p.text_3)
                    .child(format!(
                        "{} {} · {}",
                        L("and", "и ещё"),
                        rows.len() - 6,
                        format::bytes(rest)
                    )),
            )
        })
}
