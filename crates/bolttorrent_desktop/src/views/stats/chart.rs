//! The main chart: a column a day (a month for long periods), what was sent standing on the
//! line and what was received hanging under it, each in Air's and Intake's colour. The column
//! under the pointer lights up and shows its numbers in a card beside a crosshair.
//!
//! «Спокойно» (round 13): three thin rules (the top, the line between sent and received, the
//! bottom) and the columns alone, with no full-height backing behind them, in both looks.
//!
//! How it moves (`ChartMotion`): another period of the same unit morphs, the days (or months)
//! both periods show sliding and widening into place while the scale eases to the new one; from
//! days to months the plot crossfades. New data glides in. The first time there is anything to
//! show, the columns grow out of the line one after another, and never again: a period switch
//! is the user's, a regrowth would be decoration.

use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    time::{Duration, Instant},
};

use chrono::{Datelike as _, NaiveDate};
use gpui_kit::{
    Bounds, ContentMask, Context, DispatchPhase, Div, FontWeight, Hsla, MouseMoveEvent,
    ParentElement as _, Pixels, Styled as _, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::{format, i18n::L, motion, views::tablo::meters::Snap};

use super::{
    StatsView,
    data::{Bucket, Period, month_name},
    ui::{Skin, bubble, bubble_line},
};

pub const CHART_H: f32 = 196.;
/// The column of the scale's labels on the left.
const GUTTER: f32 = 52.;
const BUBBLE_W: f32 = 244.;
/// The first growth: how far behind the first column the last one starts, as a share of one
/// column's growth.
const STAGGER: f32 = 0.35;

/// Air, Intake and the unsplit rest, in the order they stack from the line. Without a split
/// (`Skin::split`) what was sent stands in Air's place and colour, what was received in
/// Intake's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Column {
    up: [f64; 3],
    down: [f64; 3],
}

impl Column {
    fn of(b: &Bucket, split: bool) -> Self {
        if !split {
            return Column {
                up: [b.sum.up as f64, 0., 0.],
                down: [0., b.sum.down as f64, 0.],
            };
        }
        let intake = b.sum.intake();
        Column {
            up: [b.sum.air.up, intake.up, b.sum.unsplit.up].map(|v| v as f64),
            down: [b.sum.air.down, intake.down, b.sum.unsplit.down].map(|v| v as f64),
        }
    }

    fn lerp(a: &Column, b: &Column, e: f64) -> Column {
        let mix = |x: &[f64; 3], y: &[f64; 3]| std::array::from_fn(|k| x[k] + (y[k] - x[k]) * e);
        Column {
            up: mix(&a.up, &b.up),
            down: mix(&a.down, &b.down),
        }
    }
}

/// A column's place on the time axis: its day, or its month for long periods.
fn key(date: NaiveDate, monthly: bool) -> i64 {
    if monthly {
        i64::from(date.year()) * 12 + i64::from(date.month0())
    } else {
        i64::from(date.num_days_from_ce())
    }
}

/// What the plot spans: the columns from `lo` to `hi` (keys, both included), and the busiest
/// column's sent and received, which set the scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Geo {
    lo: f64,
    hi: f64,
    up: f64,
    down: f64,
}

impl Geo {
    fn of(cols: &BTreeMap<i64, Column>) -> Geo {
        let (Some((&lo, _)), Some((&hi, _))) = (cols.first_key_value(), cols.last_key_value())
        else {
            return Geo::default();
        };
        let most = |f: fn(&Column) -> f64| cols.values().map(f).fold(0., f64::max);
        Geo {
            lo: lo as f64,
            hi: hi as f64,
            up: most(|c| c.up.iter().sum()),
            down: most(|c| c.down.iter().sum()),
        }
    }

    fn lerp(a: Geo, b: Geo, e: f64) -> Geo {
        let mix = |x: f64, y: f64| x + (y - x) * e;
        Geo {
            lo: mix(a.lo, b.lo),
            hi: mix(a.hi, b.hi),
            up: mix(a.up, b.up),
            down: mix(a.down, b.down),
        }
    }

    /// How many columns wide the plot is (fractional while it morphs).
    fn n(self) -> f64 {
        (self.hi - self.lo + 1.).max(1.)
    }

    fn any(self) -> bool {
        self.up + self.down > 0.
    }

    fn same_span(self, other: Geo) -> bool {
        self.lo == other.lo && self.hi == other.hi
    }
}

/// Columns where they stand this frame.
#[derive(Clone, Debug, Default)]
struct Plot {
    geo: Geo,
    cols: Vec<(i64, Column)>,
}

/// How far `since` is into `dur` (stretched by `--slow`), 0..1.
fn progress(since: Instant, dur: Duration) -> f32 {
    let dur = motion::d(dur).as_secs_f32();
    if dur <= 0. {
        1.
    } else {
        (since.elapsed().as_secs_f32() / dur).min(1.)
    }
}

/// The chart's motion between frames, kept by the view: where the plot set off from and where
/// it heads, the other unit's plot while it fades out, the one growth, and the column under the
/// pointer while its highlight and card fade.
pub struct ChartMotion {
    /// Days or months; None until the chart is first drawn.
    monthly: Option<bool>,
    from: Geo,
    to: Geo,
    vals_from: BTreeMap<i64, Column>,
    vals_to: BTreeMap<i64, Column>,
    at: Instant,
    dur: Duration,
    /// Days ↔ months: the old plot as it stood, fading out while the new one fades in.
    leaving: Option<Plot>,
    swapped: Option<Instant>,
    /// When the dates under the columns changed, for their fade.
    relabeled: Option<Instant>,
    /// The first growth: when it started; `grown` once it has (it plays once).
    grow: Option<Instant>,
    grown: bool,
    /// The last column under the pointer, and its card with where it stood.
    hover_key: Option<i64>,
    tip: Option<(Bucket, bool, f32)>,
    /// When the chart was last drawn: back after a while away (the screen was closed), it
    /// shows what is there without replaying what changed meanwhile.
    seen: Option<Instant>,
}

/// Longer than any pause between frames while the chart is on screen (the model ticks every
/// second or so): a gap this long means the chart was not shown.
const AWAY: Duration = Duration::from_secs(5);

impl Default for ChartMotion {
    fn default() -> Self {
        ChartMotion {
            monthly: None,
            from: Geo::default(),
            to: Geo::default(),
            vals_from: BTreeMap::new(),
            vals_to: BTreeMap::new(),
            at: Instant::now(),
            dur: Duration::ZERO,
            leaving: None,
            swapped: None,
            relabeled: None,
            grow: None,
            grown: false,
            hover_key: None,
            tip: None,
            seen: None,
        }
    }
}

/// What to draw this frame.
struct Frame {
    plot: Plot,
    /// The plot's opacity: below 1 while it fades in after a change of unit.
    alpha: f32,
    leaving: Option<(Plot, f32)>,
    /// The first growth, 0..1, while it plays.
    grow: Option<f32>,
    /// The dates' opacity.
    ticks: f32,
    moving: bool,
}

impl ChartMotion {
    /// The plot stands still at `geo`.
    fn rest(&mut self, geo: Geo, cols: BTreeMap<i64, Column>) {
        self.from = geo;
        self.to = geo;
        self.vals_from = cols.clone();
        self.vals_to = cols;
        self.dur = Duration::ZERO;
    }

    fn start_grow(&mut self, still: bool) {
        self.grown = true;
        self.grow = (!still).then(Instant::now);
    }

    /// The plot this frame: the scale and span on their way, each column between where it was
    /// and where it heads. Columns only the old span had stay as they were while they slide
    /// out; the new span's columns slide in as they are.
    fn current(&self) -> Plot {
        let t = progress(self.at, self.dur);
        let e = f64::from(motion::ease_in_out(t));
        let geo = Geo::lerp(self.from, self.to, e);
        if t >= 1. {
            return Plot {
                geo,
                cols: self.vals_to.iter().map(|(k, c)| (*k, *c)).collect(),
            };
        }
        let (lo, hi) = (geo.lo.floor() as i64 - 1, geo.hi.ceil() as i64 + 1);
        let keys: BTreeSet<i64> = self
            .vals_from
            .keys()
            .chain(self.vals_to.keys())
            .copied()
            .filter(|k| (lo..=hi).contains(k))
            .collect();
        let cols = keys
            .into_iter()
            .filter_map(|k| {
                let c = match (self.vals_from.get(&k), self.vals_to.get(&k)) {
                    (Some(a), Some(b)) => Column::lerp(a, b, e),
                    (Some(a), None) => *a,
                    (None, Some(b)) => *b,
                    (None, None) => return None,
                };
                Some((k, c))
            })
            .collect();
        Plot { geo, cols }
    }

    /// Heads for the columns of this frame and says what to draw.
    fn step(&mut self, cols: BTreeMap<i64, Column>, monthly: bool, still: bool) -> Frame {
        let geo = Geo::of(&cols);
        let away = self.seen.is_some_and(|t| t.elapsed() > AWAY);
        self.seen = Some(Instant::now());
        if away && self.monthly.is_some() {
            // Reopened: the chart is simply there, as it is now.
            self.monthly = Some(monthly);
            self.leaving = None;
            self.swapped = None;
            self.relabeled = None;
            self.hover_key = None;
            self.grown |= geo.any();
            self.rest(geo, cols.clone());
        }
        match self.monthly {
            None => {
                self.rest(geo, cols);
                if geo.any() {
                    self.start_grow(still);
                }
            }
            Some(was) if was != monthly => {
                // Days ↔ months: no column maps onto another, so the plots crossfade.
                self.leaving = (!still).then(|| self.current());
                self.swapped = (!still).then(Instant::now);
                self.relabeled = (!still).then(Instant::now);
                self.grow = None;
                self.hover_key = None;
                self.rest(geo, cols);
                if geo.any() {
                    self.grown = true;
                }
            }
            Some(_) if geo != self.to || cols != self.vals_to => {
                if !self.grown && geo.any() {
                    // The first movement ever: the columns grow out of the line.
                    self.rest(geo, cols);
                    self.start_grow(still);
                } else if still {
                    self.rest(geo, cols);
                } else {
                    let shifted = !geo.same_span(self.to);
                    let now = self.current();
                    // From an empty plot the scale is the new one at once, so the columns
                    // grow instead of standing full-height while the scale catches up.
                    self.from = if now.geo.any() {
                        now.geo
                    } else {
                        Geo {
                            up: geo.up,
                            down: geo.down,
                            ..now.geo
                        }
                    };
                    self.vals_from = now.cols.into_iter().collect();
                    self.to = geo;
                    self.vals_to = cols;
                    self.at = Instant::now();
                    // A period switch is the user's: quick. New data only catches up.
                    self.dur = if shifted { motion::MOVE } else { motion::GLIDE };
                    if shifted {
                        self.relabeled = Some(Instant::now());
                    }
                }
            }
            Some(_) => {}
        }
        self.monthly = Some(monthly);

        let plot = self.current();
        let mut moving = progress(self.at, self.dur) < 1.;
        let (alpha, leaving) = match self.swapped {
            Some(at) => {
                let fade_in = progress(at, motion::MOVE);
                let fade_out = progress(at, motion::POP_OUT);
                if fade_in >= 1. {
                    self.swapped = None;
                    self.leaving = None;
                    (1., None)
                } else {
                    moving = true;
                    let leaving = self
                        .leaving
                        .clone()
                        .filter(|_| fade_out < 1.)
                        .map(|p| (p, 1. - motion::ease_out(fade_out)));
                    (motion::ease_out(fade_in), leaving)
                }
            }
            None => (1., None),
        };
        let grow = self.grow.map(|at| progress(at, motion::GLIDE));
        let grow = grow.filter(|t| *t < 1.);
        if grow.is_none() {
            self.grow = None;
        } else {
            moving = true;
        }
        let ticks = self.relabeled.map_or(1., |at| progress(at, motion::MOVE));
        if ticks >= 1. {
            self.relabeled = None;
        } else {
            moving = true;
        }
        Frame {
            plot,
            alpha,
            leaving,
            grow,
            ticks: motion::ease_out(ticks),
            moving,
        }
    }
}

/// How far along the growth of column `i` of `n` is, 0..1, when the whole is at `t`.
pub fn grown(t: f32, i: usize, n: usize) -> f32 {
    let lead = STAGGER * i as f32 / n.max(1) as f32;
    motion::ease_out(((t * (1. + STAGGER)) - lead).clamp(0., 1.))
}

/// Where the line between sent and received stands, as a share of the height from the top:
/// both halves on one scale, so a small download looks small.
fn split_at(max_up: f64, max_down: f64) -> f32 {
    if max_up + max_down <= 0. {
        0.72
    } else {
        (max_up / (max_up + max_down)) as f32
    }
}

/// A column's width in its slot: narrower columns for long spans, changing smoothly while the
/// span morphs.
fn bar_width(slot: f32, n: f32) -> f32 {
    let share = 0.62 + 0.1 * ((n - 40.) / 10.).clamp(0., 1.);
    (slot * share).clamp(1.5, 42.)
}

/// The colours of the marks.
#[derive(Clone, Copy)]
struct Look {
    colors: [Hsla; 3],
    down_colors: [Hsla; 3],
    /// The band behind the column under the pointer.
    band: Hsla,
    /// The three rules: top, the line between sent and received, bottom.
    line: Hsla,
    cross: Hsla,
    radius: f32,
}

struct Scene {
    frame: Frame,
    /// The column under the pointer (its key) and how lit it is, 0..1.
    hover: Option<(i64, f32)>,
    look: Look,
}

fn paint(s: &Scene, bounds: Bounds<Pixels>, window: &mut Window) {
    let snap = Snap::new(window);
    let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
    let (top, h) = (bounds.origin.y.as_f32(), bounds.size.height.as_f32());
    // The scale's rules: the top and the bottom (the line between them is the plot's own).
    snap.rect(
        window,
        [left, top, left + w, top + snap.one()],
        [0.; 4],
        s.look.line,
    );
    snap.rect(
        window,
        [left, top + h - snap.one(), left + w, top + h],
        [0.; 4],
        s.look.line,
    );
    // Columns sliding out of a narrower span are cut at the plot's edges.
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        if let Some((plot, alpha)) = &s.frame.leaving {
            paint_plot(plot, *alpha, None, None, &s.look, snap, bounds, window);
        }
        paint_plot(
            &s.frame.plot,
            s.frame.alpha,
            s.frame.grow,
            s.hover,
            &s.look,
            snap,
            bounds,
            window,
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn paint_plot(
    plot: &Plot,
    alpha: f32,
    grow: Option<f32>,
    hover: Option<(i64, f32)>,
    look: &Look,
    snap: Snap,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) {
    let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
    let (top, h) = (bounds.origin.y.as_f32(), bounds.size.height.as_f32());
    let bottom = top + h;
    let g = plot.geo;
    let mid = snap.edge(top + h * split_at(g.up, g.down));
    let total = g.up + g.down;
    let scale = if total > 0. {
        f64::from(h - 2.) / total
    } else {
        0.
    };
    let n = g.n() as f32;
    let slot = w / n;
    let bar = bar_width(slot, n);
    let x_of = |k: i64| left + ((k as f64 - g.lo) as f32 + 0.5) * slot;
    let lit = hover.map_or(0., |(_, v)| v);
    if let Some((k, v)) = hover {
        let x = snap.edge(x_of(k));
        snap.rect(
            window,
            [x0_of(x, slot), top, x1_of(x, slot), bottom],
            [3.; 4],
            look.band.opacity(0.6 * v * alpha),
        );
        snap.rect(
            window,
            [x, top, x + snap.one(), bottom],
            [0.; 4],
            look.cross.opacity(v * alpha),
        );
    }
    let count = plot.cols.len();
    for (i, (k, col)) in plot.cols.iter().enumerate() {
        let cx = x_of(*k);
        if cx + slot < left || cx - slot > left + w {
            continue;
        }
        let (x0, x1) = (snap.edge(cx - bar / 2.), snap.edge(cx + bar / 2.));
        let e = f64::from(grow.map_or(1., |t| grown(t, i, count)));
        let dim = hover.is_some_and(|(hk, _)| hk != *k);
        let fade = alpha * if dim { 1. - 0.55 * lit } else { 1. };
        let tone = |c: Hsla| c.opacity(fade);
        // Sent: from the line upwards, the last part rounded at the top.
        let top_part = col.up.iter().rposition(|v| *v > 0.);
        let mut y = mid - snap.one();
        for (k, v) in col.up.iter().enumerate() {
            if *v <= 0. {
                continue;
            }
            let tall = ((*v * scale * e) as f32).min(y - top).max(0.);
            let r = if Some(k) == top_part { look.radius } else { 0. };
            snap.rect(
                window,
                [x0, y - tall, x1, y],
                [r, r, 0., 0.],
                tone(look.colors[k]),
            );
            y -= tall;
        }
        // Received: from the line downwards, Intake's first.
        let order = [1, 0, 2];
        let last_part = order.iter().rposition(|&k| col.down[k] > 0.);
        let mut y = mid + snap.one();
        for (j, &k) in order.iter().enumerate() {
            let v = col.down[k];
            if v <= 0. {
                continue;
            }
            let tall = ((v * scale * e) as f32).min(bottom - y).max(0.);
            let r = if Some(j) == last_part {
                look.radius
            } else {
                0.
            };
            snap.rect(
                window,
                [x0, y, x1, y + tall],
                [0., 0., r, r],
                tone(look.down_colors[k]),
            );
            y += tall;
        }
    }
    snap.rect(
        window,
        [left, mid, left + w, mid + snap.one()],
        [0.; 4],
        look.line.opacity(alpha),
    );
}

fn x0_of(x: f32, slot: f32) -> f32 {
    x - slot / 2. + 1.
}

fn x1_of(x: f32, slot: f32) -> f32 {
    x + slot / 2. - 1.
}

/// The name of a column: "Mon, 7 Dec" or "Nov 2026".
pub fn bucket_name(b: &Bucket, monthly: bool) -> String {
    if monthly {
        format!("{} {}", month_name(b.start), b.start.year())
    } else {
        format::day(b.start)
    }
}

/// The label under column `i`: days by date, months by name (with the year in January and
/// on the first column).
fn tick(b: &Bucket, i: usize, monthly: bool, n: usize) -> String {
    if monthly {
        if i == 0 || b.start.month() == 1 {
            format!(
                "{} \u{2019}{:02}",
                month_name(b.start),
                b.start.year() % 100
            )
        } else {
            month_name(b.start).to_owned()
        }
    } else if n <= 7 {
        format::day(b.start)
    } else {
        format!("{} {}", b.start.day(), format::month_short(b.start))
    }
}

pub struct ChartArgs<'a> {
    pub buckets: &'a [Bucket],
    pub period: Period,
    pub monthly: bool,
    pub hover: Option<usize>,
    pub bounds: Rc<Cell<Bounds<Pixels>>>,
    pub modal: bool,
    /// Today is the history's first day: the plot says that its columns come one a day.
    pub first_day: bool,
    /// What the plot says when its period has nothing to show.
    pub quiet: Div,
}

pub fn chart(
    a: ChartArgs,
    state: &mut ChartMotion,
    skin: &Skin,
    window: &mut Window,
    cx: &mut Context<StatsView>,
) -> Div {
    let p = &skin.p;
    let n = a.buckets.len();
    let cols: BTreeMap<i64, Column> = a
        .buckets
        .iter()
        .map(|b| (key(b.start, a.monthly), Column::of(b, skin.split)))
        .collect();
    let has_unsplit = a
        .buckets
        .iter()
        .any(|b| b.sum.unsplit.up + b.sum.unsplit.down > 0);
    let hover = a.hover.filter(|&i| i < n && !a.modal);
    let frame = state.step(cols, a.monthly, cx.reduce_motion());
    if frame.moving {
        window.request_animation_frame();
    }
    let geo = frame.plot.geo;
    let target = state.to;
    let moved = target.any();

    // The highlight fades in and out; between columns it follows the pointer at once.
    let lit = motion::fade(
        window,
        cx,
        "stats-chart-lit",
        hover.is_some(),
        motion::HOVER,
    );
    if let Some(b) = hover.and_then(|i| a.buckets.get(i)) {
        state.hover_key = Some(key(b.start, a.monthly));
    }
    let canvas_w = a.bounds.get().size.width.as_f32().max(1.);
    let x_of = |k: i64| GUTTER + ((k as f64 - geo.lo) as f32 + 0.5) * canvas_w / geo.n() as f32;
    if let Some(b) = hover.and_then(|i| a.buckets.get(i)) {
        let x = x_of(key(b.start, a.monthly));
        state.tip = Some((*b, a.monthly, x));
    }
    let tip = motion::presence(
        window,
        cx,
        "stats-chart-tip",
        hover.is_some(),
        motion::POP_IN,
        motion::POP_OUT,
    );

    let scene = Scene {
        frame,
        hover: state.hover_key.filter(|_| lit > 0.).map(|k| (k, lit)),
        look: Look {
            colors: [skin.air, skin.intake, skin.unsplit],
            down_colors: [skin.air, skin.intake, skin.unsplit].map(|c| skin.down(c)),
            band: if skin.classic { p.line } else { p.raise },
            line: p.line,
            cross: p.text_3,
            radius: if skin.classic { 2. } else { 3. },
        },
    };
    let ticks_alpha = scene.frame.ticks;
    let cell = a.bounds.clone();
    let weak = cx.entity().downgrade();
    let modal = a.modal;
    let graph = canvas(
        move |bounds, _, _| cell.set(bounds),
        move |bounds, (), window, _| {
            paint(&scene, bounds, window);
            // Only the part the scrolled page shows: not what slid under the title bar.
            let visible = bounds.intersect(&window.content_mask().bounds);
            let weak = weak.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                let inside = visible.contains(&e.position) && !modal && n > 0;
                let i = inside.then(|| {
                    let x = (e.position.x - bounds.origin.x).as_f32();
                    ((x / bounds.size.width.as_f32() * n as f32).floor() as usize).min(n - 1)
                });
                let _ = weak.update(cx, |this, cx| this.set_hover(i, cx));
            });
        },
    )
    .flex_1()
    .h_full();

    // The scale: the busiest column's sent at the top, its received at the bottom; the zero
    // follows the line while it moves.
    let split = split_at(geo.up, geo.down);
    let label = |text: String| {
        div()
            .absolute()
            .left_0()
            .w(px(GUTTER - 8.))
            .text_right()
            .text_size(crate::theme::fs(10.5))
            .text_color(p.text_3)
            .whitespace_nowrap()
            .child(text)
    };
    let gutter = div()
        .relative()
        .w(px(GUTTER))
        .h_full()
        .flex_shrink_0()
        .when(moved, |d| {
            d.child(label(format::bytes(target.up as u64)).top(px(-6.)))
                .child(label("0".into()).top(px(CHART_H * split - 7.)))
                .when(target.down > 0. && (1. - split) * CHART_H > 26., |d| {
                    d.child(label(format::bytes(target.down as u64)).bottom(px(-6.)))
                })
        });

    // The dates under the columns, as many as fit.
    let width = if canvas_w > 1. { canvas_w } else { 900. };
    let room = if a.monthly {
        52.
    } else if n <= 7 {
        96.
    } else {
        64.
    };
    let every = ((n as f32 * room / width).ceil() as usize).max(1);
    let ticks = div()
        .flex()
        .h(px(16.))
        .ml(px(GUTTER))
        .opacity(ticks_alpha)
        .children(a.buckets.iter().enumerate().map(|(i, b)| {
            // Count from the last column, so today (this month) always has its label.
            let shown = (n - 1 - i).is_multiple_of(every);
            div().relative().flex_1().h_full().when(shown, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(-40.))
                        .right(px(-40.))
                        .text_center()
                        .text_size(crate::theme::fs(10.5))
                        .whitespace_nowrap()
                        .text_color(if hover == Some(i) { p.text } else { p.text_3 })
                        .child(tick(b, i, a.monthly, n)),
                )
            })
        }));

    // The card comes in quickly beside the crosshair and leaves where it was; from column to
    // column it moves with the pointer, without a fade.
    // The card stands clear of the column it describes: past half the column and a gap.
    let slot = canvas_w / geo.n() as f32;
    let clear = bar_width(slot, geo.n() as f32) / 2. + 10.;
    let bubble = tip.and_then(|v| {
        let (b, monthly, x) = state.tip?;
        let right = x + clear + BUBBLE_W < GUTTER + canvas_w;
        let left = if right {
            x + clear
        } else {
            x - clear - BUBBLE_W
        };
        let nudge = motion::DROP * (1. - v) * if right { -1. } else { 1. };
        Some(
            tooltip(&b, monthly, skin)
                .left(px(left + nudge))
                .top(px(4.))
                .opacity(v),
        )
    });
    if tip.is_none() {
        state.tip = None;
    }
    if lit <= 0. {
        state.hover_key = None;
    }

    let caption = match a.period {
        Period::All if a.monthly => L("by month", "по месяцам"),
        Period::Year => L("by month", "по месяцам"),
        _ => L("by day", "по дням"),
    };
    let legend = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .map(|d| {
            if !skin.split {
                return d
                    .child(skin.key(skin.air, L("Sent", "Отдано")))
                    .child(skin.key(skin.down(skin.intake), L("Received", "Скачано")));
            }
            d.child(skin.key(skin.air, L("Air · VPN seeding", "Эфир · раздача через VPN")))
                .child(skin.key(skin.intake, L("Regular network", "Обычная сеть")))
                .when(has_unsplit, |d| {
                    d.child(skin.key(skin.unsplit, L("No split", "Без разбивки")))
                })
                .child(
                    div()
                        .text_size(crate::theme::fs(11.5))
                        .text_color(p.text_3)
                        .whitespace_nowrap()
                        .child(L(
                            "above the line sent, below received",
                            "над линией отдано, под ней скачано",
                        )),
                )
        });

    // The first day: the plot is the empty frame of the days to come, so it says so where the
    // columns will stand.
    let first_note = (a.first_day && moved && n > 1).then(|| {
        div()
            .absolute()
            .top_0()
            .left(px(GUTTER))
            .right(px((canvas_w / n as f32).max(36.) + 8.))
            .h(px(CHART_H * split))
            .flex()
            .child(skin.empty(L(
                "The history starts today: every day from now on adds a column here, and the figures above compare it with the days before.",
                "История начинается сегодня: каждый следующий день встанет здесь столбиком, а цифры наверху начнут сравнивать его с прошлыми.",
            )))
    });

    skin.panel()
        .flex_shrink_0()
        .gap(px(10.))
        .child(skin.head(
            &format!("{} {caption}", L("Traffic", "Трафик")),
            None,
            Some(legend),
        ))
        .child(
            div()
                .relative()
                .h(px(CHART_H))
                .mt(px(4.))
                .flex()
                .child(gutter)
                .child(graph)
                .children(first_note)
                .when(!moved, |d| {
                    d.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(GUTTER))
                            .right_0()
                            .h(px(CHART_H * 0.72))
                            .flex()
                            .child(a.quiet),
                    )
                })
                .children(bubble),
        )
        .child(ticks)
}

/// The card of a column: its date, what Air and Intake sent, what came in, the ratio, the
/// peak and the peers.
fn tooltip(b: &Bucket, monthly: bool, skin: &Skin) -> Div {
    let p = &skin.p;
    let s = &b.sum;
    let intake = s.intake();
    let mut card = bubble(skin).w(px(BUBBLE_W)).child(
        div()
            .mb(px(2.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text)
            .child(bucket_name(b, monthly)),
    );
    if s.up == 0 && s.down == 0 {
        return card.child(L("Nothing moved", "Ничего не передано"));
    }
    card = card
        .map(|d| {
            if !skin.split {
                return d.child(bubble_line(
                    Some(skin.air),
                    L("Sent", "Отдано"),
                    format::bytes(s.up),
                    skin,
                ));
            }
            d.child(bubble_line(
                Some(skin.air),
                L("Air sent", "Эфир отдал"),
                format::bytes(s.air.up),
                skin,
            ))
            .child(bubble_line(
                Some(skin.intake),
                L("Regular network sent", "Обычная сеть отдала"),
                format::bytes(intake.up),
                skin,
            ))
            .when(s.unsplit.up > 0, |d| {
                d.child(bubble_line(
                    Some(skin.unsplit),
                    L("Sent, no split", "Отдано без разбивки"),
                    format::bytes(s.unsplit.up),
                    skin,
                ))
            })
        })
        .child(bubble_line(
            Some(skin.down(skin.intake)),
            L("Received", "Скачано"),
            format::bytes(s.down),
            skin,
        ))
        .child(div().my(px(2.)).h(px(1.)).bg(p.line))
        .child(bubble_line(
            None,
            L("Ratio", "Рейтинг"),
            s.ratio().map_or_else(|| "∞".into(), format::ratio),
            skin,
        ));
    if let Some(peak) = s.peak {
        let when = if monthly {
            let at = format::local(peak.at_unix).date_naive();
            format!("{} {}", at.day(), format::month_short(at))
        } else {
            format::clock(peak.at_unix, false)
        };
        card = card.child(bubble_line(
            None,
            &format!("{} · {}", L("Peak", "Пик"), skin.of_net(peak.kind, when)),
            format::speed(peak.bytes_per_sec),
            skin,
        ));
    }
    if s.peers > 0 {
        card = card.child(bubble_line(
            None,
            L("Peers at once", "Пиров сразу"),
            s.peers.to_string(),
            skin,
        ));
    }
    if monthly && b.start != b.end {
        card = card.child(
            div()
                .mt(px(2.))
                .text_size(crate::theme::fs(10.5))
                .text_color(p.text_3)
                .child(format!(
                    "{} {} {}",
                    s.active,
                    L("days with uploads of", "дн. с раздачей из"),
                    (b.end - b.start).num_days() + 1
                )),
        );
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_grow_one_after_another_and_all_finish() {
        assert_eq!(grown(0., 0, 10), 0.);
        assert!(grown(0.3, 0, 10) > grown(0.3, 9, 10));
        for i in 0..10 {
            assert_eq!(grown(1., i, 10), 1.);
        }
    }

    #[test]
    fn the_line_splits_the_height_on_one_scale() {
        assert_eq!(split_at(300., 100.), 0.75);
        assert_eq!(split_at(0., 0.), 0.72);
        assert_eq!(split_at(5., 0.), 1.);
    }

    fn col(up: f64, down: f64) -> Column {
        Column {
            up: [up, 0., 0.],
            down: [down, 0., 0.],
        }
    }

    fn days(from: i64, vals: &[f64]) -> BTreeMap<i64, Column> {
        vals.iter()
            .enumerate()
            .map(|(i, v)| (from + i as i64, col(*v, 0.)))
            .collect()
    }

    #[test]
    fn the_first_show_grows_once_and_a_period_switch_morphs() {
        let mut m = ChartMotion::default();
        let f = m.step(days(100, &[1., 4., 2.]), false, false);
        assert!(f.grow.is_some(), "the first show grows");
        assert!(m.grown);
        m.grow = None;
        // A shorter span of the same days: no regrowth, the span and scale morph.
        let f = m.step(days(101, &[4., 2.]), false, false);
        assert!(f.grow.is_none());
        assert_eq!(m.dur, motion::MOVE);
        assert_eq!((m.from.lo, m.to.lo), (100., 101.));
        assert!(f.moving);
        // Columns of the old span stay while they slide out.
        assert!(f.plot.cols.iter().any(|(k, _)| *k == 100));
    }

    #[test]
    fn new_data_glides_and_a_change_of_unit_crossfades() {
        let mut m = ChartMotion::default();
        m.step(days(100, &[1., 2.]), false, true);
        let f = m.step(days(100, &[1., 3.]), false, false);
        assert_eq!(m.dur, motion::GLIDE);
        assert_eq!(m.to.up, 3.);
        assert!(f.moving);
        let f = m.step(days(24_000, &[5.]), true, false);
        assert!(f.leaving.is_some());
        assert!(f.alpha < 1.);
        assert_eq!(
            m.from, m.to,
            "the new unit's plot stands still while it fades in"
        );
    }

    #[test]
    fn a_reopened_chart_stands_as_it_is() {
        let mut m = ChartMotion::default();
        m.step(days(100, &[1., 2.]), false, true);
        m.seen = Instant::now().checked_sub(Duration::from_secs(60));
        let f = m.step(days(101, &[3., 4.]), false, false);
        assert!(!f.moving && f.grow.is_none());
        assert_eq!(f.plot.geo, m.to);
        // On screen again, the next change moves as usual.
        let f = m.step(days(101, &[3., 5.]), false, false);
        assert!(f.moving);
    }

    #[test]
    fn reduced_motion_jumps() {
        let mut m = ChartMotion::default();
        let f = m.step(days(100, &[1., 2.]), false, true);
        assert!(f.grow.is_none() && !f.moving);
        let f = m.step(days(101, &[7.]), false, true);
        assert!(!f.moving);
        assert_eq!(f.plot.geo, m.to);
        let f = m.step(days(24_000, &[5.]), true, true);
        assert!(f.leaving.is_none() && f.alpha == 1.);
    }

    #[test]
    fn an_empty_plot_takes_the_new_scale_at_once() {
        let mut m = ChartMotion::default();
        m.step(days(100, &[0., 0.]), false, true);
        // The first movement grows rather than glides.
        let f = m.step(days(100, &[0., 2.]), false, false);
        assert!(f.grow.is_some());
        m.grow = None;
        // Later movement from an empty span (all zero after a switch) keeps the scale.
        m.step(days(100, &[0., 0.]), false, true);
        m.step(days(100, &[0., 5.]), false, false);
        assert_eq!(m.from.up, 5.);
    }

    #[test]
    fn keys_order_days_and_months() {
        let d = |s: &str| crate::format::parse_ymd(s).unwrap();
        assert_eq!(key(d("2026-12-09"), false) - key(d("2026-12-01"), false), 8);
        assert_eq!(key(d("2026-01-15"), true) - key(d("2025-12-01"), true), 1);
    }

    #[test]
    fn bars_narrow_smoothly_with_long_spans() {
        assert_eq!(bar_width(20., 30.), 20. * 0.62);
        assert!((bar_width(20., 60.) - 20. * 0.72).abs() < 1e-4);
        assert!(bar_width(20., 45.) > bar_width(20., 30.));
        assert_eq!(bar_width(200., 3.), 42.);
    }
}
