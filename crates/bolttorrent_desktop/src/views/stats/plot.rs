//! The plot of the chart: its columns, their days, and all that answers the pointer. The page
//! (`stats::chart`) only leaves room for it and says what stands there; it is drawn here, by a view
//! that lies over the page, as the trophies are (`stats::stage`). So the pointer walking along the
//! days draws the plot again and nothing else: before, every day it came to drew the whole page.
//!
//! Under the pointer a column lights up and the others step back, and a card tells its numbers. The
//! light and the card run after the pointer and are with it in about a tenth of a second, so a quick
//! hand sees them glide and never waits for them. A day with more to tell has a taller card, and that grows
//! and shrinks on the same way (round 46: «увеличивается по высоте, нет никакой анимации»). A press and a pull along the days adds them up; the
//! sum stays until the next press, or Esc.

use std::{
    cell::RefCell,
    cmp::Reverse,
    rc::Rc,
    time::{Duration, Instant},
};

use chrono::Timelike as _;
use gpui_kit::{
    AnyElement, AvailableSpace, Bounds, ContentMask, Context, CursorStyle, DispatchPhase, Div, Entity,
    FontWeight, Hitbox, HitboxBehavior, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement as _, PathBuilder, Pixels, Point, Render, ShapedLine, Styled as _,
    TextAlign, TextRun, Window, canvas, div, point, prelude::FluentBuilder as _, px, size,
};

use crate::{
    api::{Award, AwardState},
    format,
    i18n::{L, Lf},
    model::AppModel,
    motion,
    prefs::Flow,
    theme::{self, Words as _, mix},
    views::{
        achievements::{copy, flat},
        tablo::meters::Snap,
    },
};

use super::{
    chart::{CHART_H, bucket_name, tick},
    data::{Bucket, Records, Sum, Unit, month_name},
    scale::Scale,
    ui::{Skin, bubble_line, em, shell, told_in},
};

/// Under the columns: the marks of their days, then the days' names.
const LANE: f32 = 16.;
const NAMES: f32 = 16.;
/// All of it.
pub const PLOT_H: f32 = CHART_H + LANE + 4. + NAMES;
/// The width of a column's card, in heights of its letters.
const CARD_W: f32 = 21.2;
/// Its two hairlines.
const EDGES: f32 = 2.;
/// The first growth: how far behind the first column the last one starts, as a share of one
/// column's growth.
const STAGGER: f32 = 0.35;
/// What runs after the pointer has nine tenths of its way behind it after 2.3 of these.
const RUN: Duration = Duration::from_millis(36);
/// The card's lower edge runs a little behind the rest: a part that opens is seen opening.
const OPEN: Duration = Duration::from_millis(48);
/// The lights come as quickly and go a little slower.
const LIGHT: Duration = Duration::from_millis(34);
const DARK: Duration = Duration::from_millis(52);
/// How far the other columns step back.
const BACK: f32 = 0.4;

/// The column of the scale's labels on the left.
pub fn gutter_w() -> f32 {
    em(10.5, 5.2).as_f32() + 8.
}

/// Air, Intake and the unsplit rest, in the order they stack from the line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Column {
    pub up: [f64; 3],
    pub down: [f64; 3],
}

impl Column {
    /// `split`: the networks are told apart. Without it what was sent stands in Air's place and
    /// colour, what was received in Intake's. What was received stands on the line like what
    /// was sent when it is all the chart tells of.
    pub fn of(b: &Bucket, split: bool, flow: Flow) -> Self {
        let (up, down) = if split {
            let intake = b.sum.intake();
            (
                [b.sum.air.up, intake.up, b.sum.unsplit.up].map(|v| v as f64),
                [b.sum.air.down, intake.down, b.sum.unsplit.down].map(|v| v as f64),
            )
        } else {
            ([b.sum.up as f64, 0., 0.], [0., b.sum.down as f64, 0.])
        };
        match flow {
            Flow::All => Column { up, down },
            Flow::Up => Column { up, down: [0.; 3] },
            Flow::Down => Column {
                up: down,
                down: [0.; 3],
            },
        }
    }

    pub fn whole(&self) -> (f64, f64) {
        (self.up.iter().sum(), self.down.iter().sum())
    }
}

/// What happened on the days of a column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    /// The awards earned on them.
    pub awards: Vec<Award>,
    /// It is the best hour, day or month of all.
    pub best: bool,
}

/// The marks of each column.
pub fn marks(buckets: &[Bucket], unit: Unit, records: &Records, list: &[AwardState]) -> Vec<Marks> {
    let mut out = vec![Marks::default(); buckets.len()];
    let first = buckets.first().map(|b| b.start);
    let mut earned: Vec<&AwardState> = list.iter().filter(|s| s.earned()).collect();
    // The newest and the rarest first, as the card of the awards has them.
    earned.sort_by_key(|s| (Reverse(s.earned_unix), Reverse(s.tier)));
    for s in earned {
        let at = format::local(s.earned_unix.unwrap_or_default());
        let (date, hour) = (at.date_naive(), at.hour());
        if first.is_none_or(|first| date < first) {
            continue;
        }
        let of = |b: &Bucket| (b.start..=b.end).contains(&date) && b.hour.is_none_or(|h| h == hour);
        if let Some(i) = buckets.iter().position(of) {
            out[i].awards.push(s.award);
        }
    }
    let best = match unit {
        Unit::Hour => (records.hour).map(|b| (b.date, Some(b.hour))),
        Unit::Day => records.day.map(|b| (b.date, None)),
        Unit::Month => records.month.map(|b| (b.date, None)),
    };
    if let Some((date, hour)) = best {
        let of = |b: &Bucket| (b.start..=b.end).contains(&date) && b.hour.map(|h| h as usize) == hour;
        if let Some(i) = buckets.iter().position(of) {
            out[i].best = true;
        }
    }
    out
}

/// All that the plot draws from, as the page last told it.
pub struct Sheet {
    pub buckets: Vec<Bucket>,
    pub cols: Vec<Column>,
    pub marks: Vec<Marks>,
    pub scale: Scale,
    /// The columns that are over and moved nothing: a stub says "nothing", where a gap would
    /// look like a day that was not drawn.
    pub quiet: Vec<bool>,
    pub unit: Unit,
    pub flow: Flow,
    /// The networks are told apart.
    pub split: bool,
    /// The whole period, for the share of a column in it.
    pub sum: Sum,
    /// How many hours of today have passed: the ones after it are to come.
    pub clock: f64,
    /// Something lies over the page.
    pub modal: bool,
    pub skin: Skin,
}

impl Sheet {
    fn any(&self) -> bool {
        self.scale.up.top + self.scale.down.top > 0.
    }

    /// The same chart with newer numbers, or another one.
    fn like(&self, o: &Sheet) -> bool {
        let of = |s: &Sheet| (s.unit, s.flow, s.buckets.len(), s.buckets.first().map(|b| b.start));
        of(self) == of(o)
    }
}

/// The room the page left for the plot, and what of the page shows there.
#[derive(Clone)]
struct Laid {
    sheet: Rc<Sheet>,
    at: Bounds<Pixels>,
    sight: Bounds<Pixels>,
}

/// Columns side by side, the first and the last of them.
type Span = (usize, usize);

/// What the tests ask it.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub hover: Option<usize>,
    pub sum: Option<Span>,
    pub told: Option<Span>,
}

pub struct Plot {
    model: Entity<AppModel>,
    laid: Rc<RefCell<Option<Laid>>>,
    /// The sheet drawn last.
    sheet: Option<Rc<Sheet>>,
    hover: Option<usize>,
    /// Where the button went down, and whether it was pulled to another column since.
    press: Option<(usize, bool)>,
    /// The columns added up, from the one it began at to the one it came to.
    range: Option<Span>,

    // How it stands this frame, on its way to what is asked for.
    last: Option<Instant>,
    /// The first growth: when it started; `grown` once it has (it plays once).
    grow: Option<Instant>,
    grown: bool,
    /// How lit each column is, and how far the others have stepped back.
    light: Vec<f32>,
    lit: f32,
    /// The band's edges and the card's left one, as shares of the columns' width.
    band: [f32; 2],
    card: f32,
    /// The card stands right of its column.
    right: bool,
    /// How far the card is there again after it changed sides: it goes out on the one and comes up on the
    /// other. On its way across it would lie over the columns, and a part of the way was one jump.
    seen: f32,
    /// What the card tells, kept while it goes.
    told: Option<Span>,
    /// How tall the card is, and how tall what it tells makes it (`Plot::need`).
    tall: f32,
    need: Option<Need>,
}

/// The height of the card that tells of `told`, as long as the sheet and the size of the letters are these.
#[derive(Clone)]
struct Need {
    told: Span,
    sheet: Rc<Sheet>,
    letters: Pixels,
    tall: f32,
}

/// A step of `at` toward `to` after `dt`: quick at first, and there once it is within `near`.
fn run(at: f32, to: f32, dt: f32, takes: Duration, near: f32) -> f32 {
    let left = (at - to) * (-dt / motion::d(takes).as_secs_f32()).exp();
    if left.abs() < near { to } else { to + left }
}

/// How far along the growth of column `i` of `n` is, 0..1, when the whole is at `t`.
fn grown(t: f32, i: usize, n: usize) -> f32 {
    let lead = STAGGER * i as f32 / n.max(1) as f32;
    motion::ease_out(((t * (1. + STAGGER)) - lead).clamp(0., 1.))
}

/// A column's width in its slot: narrower gaps for long spans.
fn bar_width(slot: f32, n: f32) -> f32 {
    let share = 0.62 + 0.1 * ((n - 40.) / 10.).clamp(0., 1.);
    (slot * share).clamp(1.5, 42.)
}

fn sorted((a, b): Span) -> Span {
    (a.min(b), a.max(b))
}

/// One frame, laid out and ready to be painted.
struct Cast {
    sheet: Rc<Sheet>,
    /// The columns, and the lane of the marks with them: what answers the pointer.
    bars: Bounds<Pixels>,
    sight: Bounds<Pixels>,
    hit: Hitbox,
    grow: Option<f32>,
    light: Vec<f32>,
    lit: f32,
    band: [f32; 2],
    /// The labels, each with its place; the marks; then the card over the columns.
    words: Vec<(ShapedLine, Point<Pixels>)>,
    marks: Option<AnyElement>,
    card: Option<AnyElement>,
    /// The mark under the pointer opens an award.
    opens: bool,
}

impl Plot {
    pub fn new(model: Entity<AppModel>) -> Self {
        Self {
            model,
            laid: Rc::default(),
            sheet: None,
            hover: None,
            press: None,
            range: None,
            last: None,
            grow: None,
            grown: false,
            light: Vec::new(),
            lit: 0.,
            band: [0.; 2],
            card: 0.,
            right: true,
            seen: 1.,
            told: None,
            tall: 0.,
            need: None,
        }
    }

    /// The room for the plot on the page.
    pub fn slot(&self, sheet: Sheet) -> Div {
        let (laid, sheet) = (self.laid.clone(), Rc::new(sheet));
        div().w_full().h(px(PLOT_H)).flex_shrink_0().child(
            canvas(
                move |at, window, _| {
                    let sight = window.content_mask().bounds;
                    *laid.borrow_mut() = Some(Laid { sheet, at, sight });
                },
                |_, (), _, _| {},
            )
            .size_full(),
        )
    }

    pub fn point(&mut self, hover: Option<usize>, cx: &mut Context<Self>) {
        if self.hover != hover {
            self.hover = hover;
            cx.notify();
        }
    }

    /// Takes the sum away; false: there is none.
    pub fn clear(&mut self, cx: &mut Context<Self>) -> bool {
        self.press = None;
        let had = self.range.take().is_some();
        if had {
            cx.notify();
        }
        had
    }

    /// The width of the columns together, as it was laid out last.
    pub fn width(&self) -> f32 {
        let laid = self.laid.borrow();
        laid.as_ref().map_or(900., |l| (l.at.size.width.as_f32() - gutter_w()).max(1.))
    }

    #[cfg(test)]
    pub fn moves(&self) -> bool {
        self.last.is_some()
    }

    #[cfg(test)]
    pub fn state(&self) -> State {
        State {
            hover: self.hover,
            sum: self.range.map(sorted),
            told: self.told,
        }
    }

    #[cfg(test)]
    pub fn side(&self) -> (bool, f32) {
        (self.right, self.seen)
    }

    /// The card's height, and the one it goes to.
    #[cfg(test)]
    pub fn height(&self) -> (f32, f32) {
        (self.tall, self.need.as_ref().map_or(0., |n| n.tall))
    }

    /// The pointer went to column `at`: over the plot, or pulling from it.
    fn moved(&mut self, over: bool, at: usize, held: bool, cx: &mut Context<Self>) {
        if !held {
            self.press = None;
        }
        if let Some((from, pulled)) = self.press {
            if at != from || pulled {
                self.press = Some((from, true));
                if self.range != Some((from, at)) {
                    self.range = Some((from, at));
                    cx.notify();
                }
            }
            return;
        }
        self.point(over.then_some(at), cx);
    }

    /// The button came up: a press without a pull puts the sum away, and on a mark opens its award.
    fn released(&mut self, mark: Option<Award>, cx: &mut Context<Self>) {
        let Some((_, false)) = self.press.take() else {
            return;
        };
        if !self.clear(cx)
            && let Some(a) = mark
        {
            self.model.update(cx, |m, cx| m.open_achievements(true, Some(a), cx));
        }
    }

    /// How far the first growth is this frame, 0..1; None when it does not play.
    fn growth(&mut self, any: bool, still: bool) -> Option<f32> {
        if any && !self.grown {
            self.grown = true;
            self.grow = (!still).then(Instant::now);
        }
        let t = self.grow?.elapsed().div_duration_f32(motion::d(motion::GLIDE));
        if t >= 1. {
            self.grow = None;
        }
        (t < 1.).then_some(t)
    }

    /// How tall the card that tells of `told` wants to be. It is laid out for that once, not in each frame.
    fn need(&mut self, sheet: &Rc<Sheet>, told: Span, card_w: f32, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let letters = theme::fs(11.5);
        if let Some(n) = &self.need
            && (n.told, n.letters) == (told, letters)
            && Rc::ptr_eq(&n.sheet, sheet)
        {
            return n.tall;
        }
        let room = size(AvailableSpace::Definite(px(card_w - EDGES)), AvailableSpace::MinContent);
        let lines = card(sheet, told).w(px(card_w - EDGES)).into_any_element().layout_as_root(room, window, cx);
        let tall = lines.height.as_f32() + EDGES;
        self.need = Some(Need { told, sheet: sheet.clone(), letters, tall });
        tall
    }

    /// Brings the card's lower edge toward `to`. True: it is not there yet.
    fn open(&mut self, to: f32, dt: f32, fresh: bool, still: bool) -> bool {
        self.tall = if fresh || still { to } else { run(self.tall, to, dt, OPEN, 0.3) };
        self.tall != to
    }

    /// Brings all that moves one frame further. True: it is not there yet.
    fn step(&mut self, sheet: &Sheet, card_w: f32, w: f32, now: Instant, dt: f32, still: bool) -> bool {
        let n = sheet.buckets.len();
        let on = (self.range.map(sorted)).or(self.hover.map(|i| (i, i))).filter(|_| !sheet.modal && n > 0);
        let on = on.map(|(a, b)| (a.min(n - 1), b.min(n - 1)));
        self.light.resize(n, 0.);
        let slot = 1. / n.max(1) as f32;
        let edges = |(a, b): Span| [a as f32 * slot, (b + 1) as f32 * slot];
        let fresh = self.lit <= 0.02;
        if let Some(on) = on {
            self.told = Some(on);
            let to = edges(on);
            // The card stands clear of the columns it describes, past the last of them and a gap; it
            // changes sides only where it has no room, so it does not hop there and back.
            let clear = (bar_width(slot * w, n as f32) / 2. + 10.) / w;
            let half = slot / 2.;
            let (right, left) = (to[1] - half + clear, to[0] + half - clear - card_w / w);
            let fits = |right: bool| if right { right_fits(on, slot, clear, card_w / w) } else { left >= 0. };
            if fresh {
                (self.right, self.seen) = (true, 1.);
            }
            let turns = !fits(self.right) && fits(!self.right);
            if turns {
                self.right = !self.right;
                self.seen = if fresh || still { 1. } else { 0. };
            }
            if self.seen < 1. {
                self.seen = run(self.seen, 1., dt, LIGHT, 0.01);
            }
            let card = if fits(self.right) {
                if self.right { right } else { left }
            } else {
                // Many columns: it lies over the last of them.
                (to[1] - card_w / w).clamp(0., (1. - card_w / w).max(0.))
            };
            if fresh || still {
                (self.band, self.card) = (to, card);
            } else {
                let near = 0.3 / w;
                self.band = [0, 1].map(|i| run(self.band[i], to[i], dt, RUN, near));
                self.card = if turns { card } else { run(self.card, card, dt, RUN, near) };
                // However quick the hand, the card stays off the column it tells of.
                let (over, past) = if self.right { (clear * 0.8, 3. * slot) } else { (3. * slot, clear * 0.8) };
                self.card = self.card.clamp(card - over, card + past);
            }
            self.last = Some(now);
            let there = self.band == to && self.card == card && self.seen == 1.;
            return !self.shine(Some(on), dt, still) || !there;
        }
        self.last = Some(now);
        !self.shine(None, dt, still)
    }

    /// The lights go toward `on`. True: they are there.
    fn shine(&mut self, on: Option<Span>, dt: f32, still: bool) -> bool {
        let go = |at: f32, on: bool| {
            let to = if on { 1. } else { 0. };
            if still { to } else { run(at, to, dt, if on { LIGHT } else { DARK }, 0.01) }
        };
        let within = |i: usize| on.is_some_and(|(a, b)| (a..=b).contains(&i));
        let mut there = true;
        for (i, light) in self.light.iter_mut().enumerate() {
            *light = go(*light, within(i));
            there &= *light == if within(i) { 1. } else { 0. };
        }
        self.lit = go(self.lit, on.is_some());
        there && self.lit == if on.is_some() { 1. } else { 0. }
    }

    fn cast(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Cast> {
        let Laid { sheet, at, sight } = self.laid.borrow().clone()?;
        if self.sheet.as_ref().is_some_and(|last| !last.like(&sheet)) {
            // Another chart stands in its place: what was pointed at is gone with the old one.
            (self.hover, self.range, self.press, self.told) = (None, None, None, None);
            (self.lit, self.light) = (0., Vec::new());
        }
        self.sheet = Some(sheet.clone());
        if !sight.intersects(&at) {
            return None;
        }
        let gutter = gutter_w();
        let bars = Bounds::new(
            point(at.origin.x + px(gutter), at.origin.y),
            size((at.size.width - px(gutter)).max(px(1.)), px(CHART_H)),
        );
        let w = bars.size.width.as_f32();
        let still = cx.reduce_motion();
        let grow = self.growth(sheet.any(), still);
        let card_w = em(11.5, CARD_W).as_f32();
        let now = Instant::now();
        // After a rest the first step is one of a usual frame.
        let dt = self.last.map_or(1. / 120., |last| (now - last).as_secs_f32()).min(0.05);
        let (fresh, side) = (self.lit <= 0.02, self.right);
        let mut moving = self.step(&sheet, card_w, w, now, dt, still);
        if let Some(told) = self.told {
            let need = self.need(&sheet, told, card_w, window, cx);
            moving |= self.open(need, dt, fresh || self.right != side, still);
        }
        if moving || grow.is_some() {
            window.request_animation_frame();
        } else {
            self.last = None;
        }
        if self.lit <= 0. {
            self.told = None;
        }

        let words = self.words(&sheet, at.origin, gutter, w, window);
        let mut marks = self.marks(&sheet, gutter, w).map(|d| d.into_any_element());
        let mask = ContentMask { bounds: sight };
        let room = size(AvailableSpace::Definite(at.size.width), AvailableSpace::Definite(at.size.height));
        let card = self.told.map(|told| {
            let shown = self.lit * self.seen;
            let nudge = motion::DROP * (1. - shown) * if self.right { -1. } else { 1. };
            let left = gutter + self.card * w + nudge;
            let skin = &sheet.skin;
            // The box has the height of this moment; what it tells is whole from the first, and what has no
            // room yet comes into sight as the box opens.
            let card = shell(skin)
                .left(px(left))
                .top(px(4.))
                .w(px(card_w))
                .h(px(self.tall))
                .opacity(shown)
                .child(div().size_full().overflow_hidden().child(card(&sheet, told).w(px(card_w - EDGES))));
            // An element of its own size, so that what is in it knows where it stands.
            div().relative().size_full().child(card).into_any_element()
        });
        let (hit, card) = window.with_content_mask(Some(mask), |window| {
            if let Some(marks) = &mut marks {
                marks.prepaint_as_root(at.origin, room, window, cx);
            }
            let over = Bounds::new(bars.origin, size(bars.size.width, px(CHART_H + LANE)));
            let hit = window.insert_hitbox(over, HitboxBehavior::Normal);
            let card = card.map(|mut card| {
                card.prepaint_as_root(at.origin, room, window, cx);
                card
            });
            (hit, card)
        });
        let on_lane = (window.mouse_position().y - bars.bottom()).as_f32() > 0.;
        let opens = on_lane && sheet.unit != Unit::Month && self.range.is_none()
            && self.hover.is_some_and(|i| sheet.marks.get(i).is_some_and(|m| !m.awards.is_empty()));
        Some(Cast {
            sheet,
            bars,
            sight,
            hit,
            grow,
            light: self.light.clone(),
            lit: self.lit,
            band: self.band,
            words,
            marks,
            card,
            opens,
        })
    }

    /// The scale at the left and the names of the days. Written straight on the page: as boxes they
    /// would be laid out anew in every frame of a scroll and of a walk along the days.
    fn words(
        &self,
        s: &Sheet,
        origin: Point<Pixels>,
        gutter: f32,
        w: f32,
        window: &Window,
    ) -> Vec<(ShapedLine, Point<Pixels>)> {
        let p = &s.skin.p;
        let n = s.buckets.len();
        let half = theme::fs(13.).as_f32() / 2.;
        let shape = |text: String, color: Hsla| {
            let run = TextRun {
                len: text.len(),
                font: theme::font_of(theme::font_text()),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window.text_system().shape_line(text.into(), theme::fs(10.5), &[run], None)
        };
        let place = |x: f32, y: f32| origin + point(px(x), px(y));
        let label = |text: String, y: f32| {
            let line = shape(text, p.text_3);
            let x = gutter - 8. - line.width().as_f32();
            (line, place(x, y - half))
        };
        let size = |v: f64| format::bytes(v as u64);
        let (scale, line) = (&s.scale, s.scale.line());
        let alone = s.flow != Flow::All;
        let mut said: Vec<(String, f32)> = Vec::new();
        if s.any() {
            said.push(("0".into(), line));
            let (up, down) = (scale.up, scale.down);
            if up.top > 0. && line > 2. * half {
                said.push((if alone { size(up.top) } else { format!("↑ {}", size(up.top)) }, 0.));
                if up.cut() {
                    said.push((size(up.knee), line - scale.over(up.knee)));
                } else if alone {
                    said.push((size(up.top / 2.), CHART_H / 2.));
                }
            }
            if down.top > 0. && CHART_H - line > 2. * half {
                said.push((format!("↓ {}", size(down.top)), CHART_H));
                if down.cut() {
                    said.push((size(down.knee), line + scale.under(down.knee)));
                }
            }
        }
        // Of two that would touch the one said first stays: the line, then the ends.
        let mut kept: Vec<(String, f32)> = Vec::new();
        for (text, y) in said {
            if kept.iter().all(|(_, at)| (at - y).abs() >= 2. * half - 1.) {
                kept.push((text, y));
            }
        }

        // The dates under the columns, as many as fit.
        let room = theme::fs(match s.unit {
            Unit::Hour => 46.,
            Unit::Month => 52.,
            Unit::Day if n <= 7 => 96. * format::day_wide(),
            Unit::Day => 64. * format::day_wide(),
        })
        .as_f32();
        let mut every = ((n as f32 * room / w).ceil() as usize).max(1);
        if s.unit == Unit::Hour {
            // Even steps of the clock.
            every = [1, 2, 3, 4, 6, 12].into_iter().find(|e| *e >= every).unwrap_or(12);
        }
        let slot = w / n.max(1) as f32;
        let names = s.buckets.iter().enumerate().filter(|(i, _)| {
            // Days and months count from the last column, so today always has its label.
            if s.unit == Unit::Hour { i.is_multiple_of(every) } else { (n - 1 - i).is_multiple_of(every) }
        });
        let light = |i: usize| self.light.get(i).copied().unwrap_or(0.);
        let names = names.map(|(i, b)| {
            // The last one ends with the chart where its column is narrower than its words.
            let last = i + 1 == n && slot < em(10.5, 4.5).as_f32();
            let middle = gutter + (i as f32 + 0.5) * slot;
            let line = shape(tick(b, i, s.unit, n), mix(p.text, p.text_3, light(i)));
            let wide = line.width().as_f32();
            let x = if last { gutter + w - wide } else { middle - wide / 2. };
            (line, place(x, CHART_H + LANE + 4.))
        });
        kept.into_iter().map(|(text, y)| label(text, y)).chain(names).collect()
    }

    /// What happened on the days, under their columns.
    fn marks(&self, s: &Sheet, gutter: f32, w: f32) -> Option<Div> {
        let p = &s.skin.p;
        let slot = w / s.buckets.len().max(1) as f32;
        let light = |i: usize| self.light.get(i).copied().unwrap_or(0.);
        // An icon where there is the room for one, else a dot.
        // Nearly every month has an award: there the card tells of them, and only the best has a mark.
        let awards = s.unit != Unit::Month;
        let marks = s.marks.iter().enumerate().filter(|(_, m)| m.best || awards && !m.awards.is_empty());
        let mut marks = marks.peekable();
        marks.peek()?;
        let marks = marks.map(|(i, m)| {
            let x = gutter + i as f32 * slot;
            let both = m.best && awards && !m.awards.is_empty() && slot >= 32.;
            let award = both || !m.best;
            let quiet = mix(p.text, p.text_3, light(i));
            let mark = |icon: &str, color: Hsla| {
                if slot >= 14. {
                    theme::svg_icon_as(icon, 12., color, true)
                } else {
                    div().size(px(4.)).rounded_full().bg(color)
                }
            };
            div()
                .absolute()
                .top(px(CHART_H + 3.))
                .left(px(x))
                .w(px(slot))
                .h(px(LANE - 2.))
                .middle()
                .gap(px(3.))
                .when(m.best, |d| d.child(mark("star", s.skin.accent)))
                .when(award, |d| d.child(mark("trophy", quiet)))
        });
        Some(div().relative().size_full().children(marks))
    }
}

/// Whether a card right of the last column of `on` ends within the plot; all as shares of its width.
fn right_fits(on: Span, slot: f32, clear: f32, card: f32) -> bool {
    (on.1 as f32 + 0.5) * slot + clear + card <= 1.
}

impl Cast {
    /// The column under `x`; one of the ends beside the plot.
    fn column(bars: Bounds<Pixels>, n: usize, x: Pixels) -> usize {
        let share = (x - bars.origin.x).as_f32() / bars.size.width.as_f32();
        ((share * n as f32).floor().max(0.) as usize).min(n.saturating_sub(1))
    }

    fn paint(mut self, plot: &Entity<Plot>, window: &mut Window, cx: &mut gpui_kit::App) {
        let mask = ContentMask { bounds: self.sight };
        window.with_content_mask(Some(mask), |window| {
            self.bars(window);
            let height = theme::fs(13.);
            for (line, at) in &self.words {
                let _ = line.paint(*at, height, TextAlign::Left, None, window, cx);
            }
            if let Some(marks) = &mut self.marks {
                marks.paint(window, cx);
            }
            if let Some(card) = &mut self.card {
                card.paint(window, cx);
            }
        });
        if self.opens {
            window.set_cursor_style(CursorStyle::PointingHand, &self.hit);
        }
        let (bars, n, modal) = (self.bars, self.sheet.buckets.len(), self.sheet.modal);
        if n == 0 {
            return;
        }
        let (view, hit) = (plot.downgrade(), self.hit.clone());
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                let over = hit.is_hovered(window) && !modal;
                let held = e.pressed_button == Some(MouseButton::Left);
                let at = Cast::column(bars, n, e.position.x);
                let _ = view.update(cx, |plot, cx| plot.moved(over, at, held, cx));
            }
        });
        let view = plot.downgrade();
        window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                let _ = view.update(cx, |plot, cx| plot.point(None, cx));
            }
        });
        let (view, hit) = (plot.downgrade(), self.hit.clone());
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hit.is_hovered(window) && !modal {
                let at = Cast::column(bars, n, e.position.x);
                let _ = view.update(cx, |plot, _| plot.press = Some((at, false)));
            }
        });
        let (view, sheet) = (plot.downgrade(), self.sheet.clone());
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
                let marks = sheet.marks.get(Cast::column(bars, n, e.position.x));
                let lane = e.position.y > bars.bottom() && sheet.unit != Unit::Month;
                let mark = marks.filter(|_| lane).and_then(|m| m.awards.first());
                let mark = mark.copied();
                let _ = view.update(cx, |plot, cx| plot.released(mark, cx));
            }
        });
    }

    fn bars(&self, window: &mut Window) {
        let s = &*self.sheet;
        let (skin, p) = (&s.skin, &s.skin.p);
        let snap = Snap::new(window);
        let (left, w) = (self.bars.origin.x.as_f32(), self.bars.size.width.as_f32());
        let (top, h) = (self.bars.origin.y.as_f32(), CHART_H);
        let bottom = top + h;
        let alone = s.flow != Flow::All;
        let rule = |window: &mut Window, y: f32| {
            snap.rect(window, [left, y, left + w, y + snap.one()], [0.; 4], p.line);
        };
        rule(window, top);
        rule(window, bottom - snap.one());
        if alone && s.any() && !s.scale.cut() {
            rule(window, snap.edge(top + h / 2.));
        }
        // One direction's line is the bottom rule itself.
        let mid = snap.edge(top + s.scale.line()).min(bottom - snap.one());
        let count = s.cols.len();
        let slot = w / count.max(1) as f32;
        let bar = bar_width(slot, count as f32);
        let ground = if skin.classic { if p.dark { p.bg_2 } else { p.surface } } else { p.bg_2 };
        let band = if skin.classic { p.line } else { p.raise };
        let band = band.opacity(band.a * 0.7 * self.lit);
        if self.lit > 0. {
            let [a, b] = self.band.map(|x| left + x * w);
            snap.rect(window, [a + 1., top, b - 1., bottom], [3.; 4], band);
        }
        let down_colors = [skin.air, skin.intake, skin.unsplit].map(|c| skin.down(c));
        let colors = if s.flow == Flow::Down {
            [skin.down(skin.air), skin.ink(Flow::Down), skin.unsplit]
        } else {
            [skin.air, skin.intake, skin.unsplit]
        };
        let stub = p.text_3.opacity(p.text_3.a * 0.45);
        let radius = if skin.classic { 2. } else { 3. };
        for (i, col) in s.cols.iter().enumerate() {
            let cx = left + (i as f32 + 0.5) * slot;
            let (x0, x1) = (snap.edge(cx - bar / 2.), snap.edge(cx + bar / 2.));
            let e = self.grow.map_or(1., |t| grown(t, i, count));
            let light = self.light.get(i).copied().unwrap_or(0.);
            let fade = 1. - BACK * self.lit * (1. - light);
            let tone = |c: Hsla| c.opacity(c.a * fade);
            if s.quiet.get(i) == Some(&true) {
                snap.rect(window, [x0, mid - 2., x1, mid], [1., 1., 0., 0.], tone(stub));
            }
            // Sent: from the line upwards, the last part rounded at the top. Each part ends where
            // all up to it does, so a cut column has its parts in their places too.
            let (from, last) = (mid - snap.one(), col.up.iter().rposition(|v| *v > 0.));
            let (mut sum, mut y) = (0., from);
            for (k, v) in col.up.iter().enumerate().filter(|(_, v)| **v > 0.) {
                sum += v;
                let to = (from - s.scale.over(sum) * e).max(top);
                let r = if Some(k) == last { radius } else { 0. };
                snap.rect(window, [x0, to, x1, y], [r, r, 0., 0.], tone(colors[k]));
                y = to;
            }
            // Received: from the line downwards, Intake's first.
            let order = [1, 0, 2];
            let from = mid + snap.one();
            let last = order.iter().rposition(|&k| col.down[k] > 0.);
            let (mut sum, mut y) = (0., from);
            for (j, &k) in order.iter().enumerate().filter(|(_, k)| col.down[**k] > 0.) {
                sum += col.down[k];
                let to = (from + s.scale.under(sum) * e).min(bottom);
                let r = if Some(j) == last { radius } else { 0. };
                snap.rect(window, [x0, y, x1, to], [0., 0., r, r], tone(down_colors[k]));
                y = to;
            }
            // The cut: a slanted gap of the ground's colour right past the common scale.
            let (up, down) = col.whole();
            let ground = flat(band.opacity(band.a * light), ground);
            if up > s.scale.up.knee && e >= 1. {
                gap(window, [x0, x1], mid - s.scale.over(s.scale.up.knee) - 7., ground);
            }
            if down > s.scale.down.knee && e >= 1. {
                gap(window, [x0, x1], mid + s.scale.under(s.scale.down.knee) + 7., ground);
            }
        }
        rule(window, mid);
    }
}

/// A slanted strip over a column, its middle at `y`.
fn gap(window: &mut Window, [x0, x1]: [f32; 2], y: f32, color: Hsla) {
    let (rise, thick) = (((x1 - x0) * 0.09).clamp(1., 3.5), 2.);
    let (x0, x1) = (x0 - 1., x1 + 1.);
    let mut path = PathBuilder::fill();
    path.move_to(point(px(x0), px(y + rise - thick)));
    path.line_to(point(px(x1), px(y - rise - thick)));
    path.line_to(point(px(x1), px(y - rise + thick)));
    path.line_to(point(px(x0), px(y + rise + thick)));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

// ---- the card -----------------------------------------------------------------------------------

/// "16–20 Dec", "09:00–14:00", "Mar – May 2026": the columns added up.
fn span_name(s: &Sheet, a: &Bucket, b: &Bucket) -> String {
    match s.unit {
        Unit::Hour => {
            let (from, to) = (a.hour.unwrap_or(0), b.hour.unwrap_or(0));
            format!("{from:02}:00–{:02}:00", (to + 1) % 24)
        }
        Unit::Month => {
            let name = |b: &Bucket| format::month_year(month_name(b.start), b.start);
            format!("{} – {}", name(a), name(b))
        }
        Unit::Day => format::days(a.start, b.end),
    }
}

fn columns(unit: Unit, n: u64) -> String {
    match unit {
        Unit::Hour => format::count(n, ["hour", "hours"], ["час", "часа", "часов"]),
        Unit::Day => format::count(n, ["day", "days"], ["день", "дня", "дней"]),
        Unit::Month => format::count(n, ["month", "months"], ["месяц", "месяца", "месяцев"]),
    }
}

/// The card of a column, or of several added up: its name and what moved in it, by network where
/// they are told apart. Everything adds the ratio, the peak and the peers; one direction its share
/// of the period; several their average; and what happened on those days at the end. Without its ground: that
/// is `shell`, and its height is on the way from the last card's to this one's.
fn card(a: &Sheet, (from, to): Span) -> Div {
    let (skin, p) = (&a.skin, &a.skin.p);
    let of = &a.buckets[from..=to];
    let (Some(first), Some(last)) = (of.first(), of.last()) else {
        return div();
    };
    let many = of.len() as u64;
    let s = of.iter().skip(1).fold(first.sum, |sum, b| sum.and(&b.sum));
    let name = if many == 1 { bucket_name(first, a.unit) } else { span_name(a, first, last) };
    let card = told_in(skin).child(
        div()
            .mb(px(2.))
            .flex()
            .gap(px(8.))
            .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(name))
            .when(many > 1, |d| d.child(columns(a.unit, many))),
    );
    if first.hour.is_some_and(|h| f64::from(h) > a.clock) {
        return card.child(L("Still to come", "Ещё впереди"));
    }
    let marks = &a.marks[from.min(a.marks.len())..(to + 1).min(a.marks.len())];
    let moved = a.flow.of(s.up, s.down);
    if moved == 0 {
        return happened(card.child(match a.flow {
            Flow::All => L("Nothing moved", "Ничего не передано"),
            Flow::Up => L("Nothing sent", "Ничего не отдано"),
            Flow::Down => L("Nothing received", "Ничего не скачано"),
        }), marks, a);
    }
    let intake = s.intake();
    let line = |color: Hsla, label: &str, v: u64| bubble_line(Some(color), label, format::bytes(v), skin);
    let rule = || div().my(px(2.)).h(px(1.)).bg(p.line);
    let sent = |d: Div| {
        if !a.split {
            return d.child(line(skin.air, L("Sent", "Отдано"), s.up));
        }
        d.child(line(skin.air, L("Air sent", "Эфир отдал"), s.air.up))
            .child(line(skin.intake, L("Regular network sent", "Обычная сеть отдала"), intake.up))
            .when(s.unsplit.up > 0, |d| {
                d.child(line(skin.unsplit, L("Sent, no split", "Отдано без разбивки"), s.unsplit.up))
            })
    };
    let average = |d: Div| {
        d.when(many > 1, |d| {
            let label = match a.unit {
                Unit::Hour => L("An average hour", "В среднем за час"),
                Unit::Day => L("An average day", "В среднем за день"),
                Unit::Month => L("An average month", "В среднем за месяц"),
            };
            let v = if a.flow == Flow::All { s.up } else { moved };
            let v = format::bytes(v / many);
            d.child(bubble_line(None, label, if a.flow == Flow::All { format!("↑ {v}") } else { v }, skin))
        })
    };
    if a.flow != Flow::All {
        let total = a.flow.of(a.sum.up, a.sum.down).max(moved);
        let card = if a.flow == Flow::Up {
            sent(card)
        } else {
            card.child(line(skin.ink(Flow::Down), L("Received", "Скачано"), s.down))
        };
        let card = card.child(rule()).child(bubble_line(
            None,
            match a.unit {
                Unit::Hour => L("Of the whole day", "От всего дня"),
                _ => L("Of the whole period", "От всего периода"),
            },
            format::percent(moved as f64 / total as f64),
            skin,
        ));
        return happened(average(card), marks, a);
    }
    let mut card = sent(card)
        .child(line(skin.down(skin.intake), L("Received", "Скачано"), s.down))
        .child(rule())
        .child(bubble_line(
            None,
            L("Ratio", "Рейтинг"),
            s.ratio().map_or_else(|| "∞".into(), format::ratio),
            skin,
        ));
    card = average(card);
    let several = a.unit == Unit::Month || many > 1;
    if let Some(peak) = s.peak {
        let when = if several {
            format::day_month(format::local(peak.at_unix).date_naive())
        } else {
            format::clock(peak.at_unix, false)
        };
        card = card.child(bubble_line(
            None,
            &Lf!("Peak · {when}", "Пик · {when}", when = skin.of_net(peak.kind, when)),
            format::speed(peak.bytes_per_sec),
            skin,
        ));
    }
    if s.peers > 0 {
        card = card.child(bubble_line(None, L("Peers at once", "Пиров сразу"), s.peers.to_string(), skin));
    }
    let days = (last.end - first.start).num_days() + 1;
    if several && a.unit != Unit::Hour && days > 1 {
        card = card.child(
            div()
                .mt(px(2.))
                .text_size(theme::fs(10.5))
                .text_color(p.text_3)
                .child(Lf!(
                    "{n} days with uploads of {of}",
                    "{n} дн. с раздачей из {of}",
                    n = s.active,
                    of = days,
                )),
        );
    }
    happened(card, marks, a)
}

/// What the marks of the days mean, in words.
fn happened(card: Div, marks: &[Marks], a: &Sheet) -> Div {
    /// More awards than this are counted.
    const NAMED: usize = 3;
    let p = &a.skin.p;
    let awards: Vec<Award> = marks.iter().flat_map(|m| m.awards.iter().copied()).collect();
    let best = marks.iter().any(|m| m.best);
    if !best && awards.is_empty() {
        return card;
    }
    let row = |icon: &str, color: Hsla, text: String| {
        div()
            .row(6.)
            .ml(px(-2.))
            .child(theme::svg_icon_as(icon, 12., color, true))
            .child(div().rest().truncate().text_color(p.text).child(text))
    };
    let named = if awards.len() > NAMED { NAMED - 1 } else { NAMED };
    card.child(div().my(px(2.)).h(px(1.)).bg(p.line))
        .when(best, |d| {
            let said = match a.unit {
                Unit::Hour => L("The best hour so far", "Лучший час за всё время"),
                Unit::Month => L("The best month so far", "Лучший месяц за всё время"),
                Unit::Day => L("The best day so far", "Лучший день за всё время"),
            };
            d.child(row("star", a.skin.accent, said.to_owned()))
        })
        .children(awards.iter().take(named).map(|x| row("trophy", p.text_2, copy::text(*x).0.to_owned())))
        .when(awards.len() > named, |d| {
            let n = awards.len() - named;
            d.child(row("trophy", p.text_2, Lf!("and {n} more", "и ещё {n}")))
        })
}

impl Render for Plot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("plot");
        let (this, painted) = (cx.entity(), cx.entity());
        canvas(
            move |_, window, cx| this.update(cx, |this, cx| this.cast(window, cx)),
            move |_, cast, window, cx| {
                if let Some(cast) = cast {
                    cast.paint(&painted, window, cx);
                }
            },
        )
        .cover()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bolttorrent_core::UpDown;

    #[test]
    fn columns_grow_one_after_another_and_all_finish() {
        assert_eq!(grown(0., 0, 10), 0.);
        assert!(grown(0.3, 0, 10) > grown(0.3, 9, 10));
        for i in 0..10 {
            assert_eq!(grown(1., i, 10), 1.);
        }
    }

    #[test]
    fn bars_narrow_smoothly_with_long_spans() {
        assert_eq!(bar_width(20., 30.), 20. * 0.62);
        assert!((bar_width(20., 60.) - 20. * 0.72).abs() < 1e-4);
        assert!(bar_width(20., 45.) > bar_width(20., 30.));
        assert_eq!(bar_width(200., 3.), 42.);
    }

    /// One direction alone has nothing of the other in the plot.
    #[test]
    fn one_direction_stands_alone() {
        let day = crate::format::parse_ymd("2026-12-18").unwrap();
        let b = Bucket {
            start: day,
            end: day,
            hour: None,
            sum: Sum {
                up: 100,
                down: 40,
                air: UpDown { up: 60, down: 0 },
                ..Sum::default()
            },
        };
        assert_eq!(Column::of(&b, true, Flow::All).whole(), (100., 40.));
        for split in [true, false] {
            assert_eq!(Column::of(&b, split, Flow::Up).whole(), (100., 0.));
            assert_eq!(Column::of(&b, split, Flow::Down).whole(), (40., 0.));
        }
        assert_eq!(Column::of(&b, true, Flow::Up).up, [60., 40., 0.]);
    }

    /// A part that opens is seen opening, and does not keep anybody waiting.
    #[test]
    fn the_card_opens_in_a_moment() {
        for rate in [60., 144., 240.] {
            let (mut at, mut t) = (180_f32, 0.);
            while t < 0.15 {
                let next = run(at, 220., 1. / rate, OPEN, 0.3);
                assert!(next - at < 14., "{rate} a second: {} px at once", next - at);
                at = next;
                t += 1. / rate;
            }
            assert!(at > 217., "{rate} a second: {at}");
        }
    }

    /// The card is with the pointer in a tenth of a second, whatever the screen's rate, and never
    /// runs past it.
    #[test]
    fn it_follows_the_hand() {
        for rate in [60., 144., 240.] {
            let (mut at, mut t) = (0_f32, 0.);
            while t < 0.1 {
                let next = run(at, 1., 1. / rate, RUN, 0.001);
                assert!(next > at && next <= 1.);
                at = next;
                t += 1. / rate;
            }
            assert!(at > 0.9, "{rate} a second: {at}");
        }
        assert_eq!(run(0.9995, 1., 0.004, RUN, 0.001), 1., "it comes to rest");
    }
}
