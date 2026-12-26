//! The window of awards. On the left all of them: the nearest on top, then the paths (each a line
//! that fills up from step to step), those that are one of a kind, and the secrets with their
//! hints; «Earned» has them by the day, «Ahead» by how near they are. On the right the picked one,
//! large (`detail`).
//!
//! The trophies are not drawn here: the window leaves room for them, and `stage`, a view over it,
//! plays them there. So the window is made again when something in it changes, not for each frame of
//! a trophy.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, StyleRefinement, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use super::{
    accent,
    art::{self, Place, Shown},
    copy, detail, flat,
    paths::{self, Path},
    stage::{Dress, Stage},
    status_line, tier_color,
};
use crate::{
    api::{Award, AwardState, Tier},
    i18n::{L, Lf},
    model::AppModel,
    motion,
    prefs::Look,
    theme::{self, KeyStop as _, Palette, Words as _},
    views::{
        after::After as _,
        dialogs::{self, DialogFocus, Frame, dialog},
        popup::RightMenu as _,
        right,
        stats::shelf::{Ahead, Now, Shelf},
        tablo::meters::{self, Snap},
    },
};

/// The trophies' sizes, px: a card's, and a step's of a path at most.
const CARD_TROPHY: f32 = 136.;
const STEP_TROPHY: f32 = 126.;
/// Between the cards and the tiles, and between them and the panel.
const GAP: f32 = 12.;
/// A card is at least this wide: its trophy with air round it and a name in two lines.
const CARD_MIN: f32 = 176.;
/// Two paths of four steps share a line where a step has this much.
const STEP_MIN: f32 = 112.;
/// Inside a tile, left and right.
const TILE_PAD: f32 = 12.;
/// The panel's padding.
pub const PANEL_PAD: f32 = 18.;
/// The gallery's pictures are kept this long after it closes: opened again soon, it is at once
/// as it was.
const KEEP: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Filter {
    #[default]
    All,
    Earned,
    Ahead,
}

/// How the gallery fills a window: nearly all of it, the panel with the picked award about a
/// quarter, the rest for as many cards in a row as stand in it without being cramped.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    width: f32,
    pub panel: f32,
    /// The picked trophy.
    pub trophy: f32,
    /// The list of the awards.
    list: f32,
    cols: f32,
    card: f32,
}

impl Room {
    fn of(vw: f32, vh: f32) -> Room {
        let width = (vw - 2. * dialogs::DIALOG_EDGE).min(1640.);
        let panel = (width * 0.28).clamp(260., 400.).floor();
        // As wide as the panel lets it be, and the words under it stay in sight.
        let trophy = (panel - 2. * PANEL_PAD).min((vh - 375.) * 0.6).clamp(180., 300.);
        let list = width - CARD_EDGES - panel - LIST_SIDE;
        let cols = ((list + GAP) / (CARD_MIN + GAP)).floor().max(2.);
        Room {
            width,
            panel,
            trophy: trophy.floor(),
            list,
            cols,
            card: ((list - GAP * (cols - 1.)) / cols).floor(),
        }
    }

    /// The width of a tile with `n` of the `all` steps of a line of `tiles` tiles.
    fn tile(&self, n: usize, all: usize, tiles: usize) -> f32 {
        ((self.list - GAP * (tiles as f32 - 1.)) * n as f32 / all as f32).floor()
    }
}

/// The width of a step in a tile `w` wide, and of its trophy.
fn step(w: f32, n: usize) -> (f32, f32) {
    let cell = (w - 2. * (TILE_PAD + 1.)) / n.max(1) as f32;
    (cell, (cell - 8.).min(STEP_TROPHY).floor())
}

/// The dialog's own padding and hairlines, left and right.
const CARD_EDGES: f32 = 2. * (24. + 1.);
/// Beside the list: the gap to the panel and the room for the list's scroll bar.
const LIST_SIDE: f32 = 16. + 10.;

pub struct AchievementsView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    presence: dialogs::Shown<()>,
    picked: Option<Award>,
    /// When the reader last picked another award: its words fade in from then.
    picked_at: Option<Instant>,
    filter: Filter,
    scroll: ScrollHandle,
    detail_scroll: ScrollHandle,
    /// Opened at this one: its line comes into view once the list is there.
    bring: Option<Award>,
    /// What the model said last: open or not, at which award, and the list.
    told: (bool, Option<Award>, Vec<AwardState>),
    /// It is in the window, coming or going too.
    drawn: bool,
    /// Where the trophies play (`over`).
    stage: Entity<Stage>,
    /// How many times the window was made.
    #[cfg(test)]
    pub made: usize,
}

impl AchievementsView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        // The model speaks several times a second, nearly always of something else.
        cx.observe(&model, |this: &mut Self, model, cx| {
            let m = model.read(cx);
            let open = m.dialogs.achievements_open;
            let now = (open, m.dialogs.achievements_focus, if open { m.awards() } else { Vec::new() });
            if this.told != now {
                this.told = now;
                cx.notify();
            }
        })
        .detach();
        let stage = cx.new(|cx| Stage::new(model.clone(), art::Room::Gallery, cx));
        Self {
            model,
            focus: DialogFocus::new(cx),
            presence: dialogs::Shown::default(),
            picked: None,
            picked_at: None,
            filter: Filter::All,
            scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            bring: None,
            told: Default::default(),
            drawn: false,
            stage,
            #[cfg(test)]
            made: 0,
        }
    }

    /// The window as the main one hangs it up, and its trophies over it: made once for each change of
    /// its own, and taken as it was while a trophy moves.
    pub fn layers(this: &Entity<Self>, cx: &App) -> [AnyElement; 2] {
        let whole = StyleRefinement::default().absolute().top_0().left_0().size_full();
        [
            this.clone().cached(whole).into_any_element(),
            this.read(cx).stage.clone().into_any_element(),
        ]
    }

    /// A window of the automatic checks, never in front.
    pub fn off_screen(&self, cx: &mut Context<Self>) {
        self.stage.update(cx, |s, _| s.offscreen = true);
    }

    #[cfg(test)]
    pub fn stage(&self) -> Entity<Stage> {
        self.stage.clone()
    }

    /// Out of the window: its pictures go a while later, unless it is opened again.
    fn leave(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.drawn) {
            return;
        }
        self.stage.update(cx, |s, _| s.clear());
        cx.after_time(KEEP, move |this, cx| {
            if !this.drawn {
                art::put_away(art::Room::Gallery, cx);
            }
        }).detach();
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model
            .update(cx, |m, cx| m.open_achievements(false, None, cx));
    }

    /// The reader picks an award (a card or a step of a path): it comes with its scene.
    pub fn pick(&mut self, a: Award, cx: &mut Context<Self>) {
        if self.picked != Some(a) {
            self.picked = Some(a);
            self.picked_at = Some(Instant::now());
            self.stage.update(cx, |s, cx| s.enter(a, Instant::now(), cx));
            self.detail_scroll
                .set_offset(gpui_kit::point(px(0.), px(0.)));
            cx.notify();
        }
    }

    /// How far the panel of the picked award has faded in: a short fade after a pick, none
    /// when the gallery opens (the dialog comes in as a whole).
    fn detail_fade(&mut self, window: &mut Window, cx: &App) -> f32 {
        let Some(at) = self.picked_at else {
            return 1.;
        };
        let k = at.elapsed().as_secs_f32() / motion::d(motion::HOVER).as_secs_f32();
        if k >= 1. || cx.reduce_motion() {
            self.picked_at = None;
            return 1.;
        }
        window.request_animation_frame();
        motion::ease_out(k)
    }
}

/// Where the gallery opens: the badge asked for, else the newest earned, else the closest.
fn first_pick(list: &[AwardState]) -> Option<Award> {
    list.iter()
        .filter(|s| s.earned())
        .max_by_key(|s| s.earned_unix)
        .or_else(|| {
            list.iter()
                .filter(|s| !copy::hidden(s))
                .max_by(|a, b| a.fraction().total_cmp(&b.fraction()))
        })
        .map(|s| s.award)
}

/// What stands on a line of the list, so that the line of an award can be found.
type Line = (AnyElement, Vec<Award>);

/// The colours of what answers the pointer in the list.
#[derive(Clone, Copy)]
struct Ground {
    tile: gpui_kit::Hsla,
    on: gpui_kit::Hsla,
    press: gpui_kit::Hsla,
    radius: f32,
}

/// All that the parts of the list are drawn from.
struct Parts<'a> {
    p: &'a Palette,
    room: Room,
    ground: Ground,
    picked: Option<Award>,
    /// How far each of the next ones has come.
    ahead: &'a [Ahead<'a>],
    stage: Entity<Stage>,
}

/// How a trophy stands: the next of its path in its colours as high as it has come, the later
/// ones without them.
pub fn dress(s: &AwardState, ahead: &[Ahead]) -> Dress {
    match Shown::of(s) {
        Shown::Locked => (ahead.iter())
            .find(|a| a.state.award == s.award && a.level() > 0.)
            .map_or(Dress::Locked, |a| Dress::Rising(a.level())),
        shown => shown.into(),
    }
}

impl Parts<'_> {
    /// What a press picks and the pointer wakes, whatever is inside.
    fn spot(&self, id: String, s: &AwardState, place: Place, cx: &mut Context<AchievementsView>) -> Stateful<Div> {
        let (a, g) = (s.award, self.ground);
        let picked = self.picked == Some(a);
        let radius = theme::r(g.radius);
        let light = (!picked).then(|| self.stage.read(cx).slots.ground(place, radius));
        let stage = self.stage.clone();
        div()
            .id(SharedString::from(id.clone()))
            .debug_selector(move || id)
            .relative()
            .rounded(radius)
            .cursor_pointer()
            .key_stop()
            .map(|d| if picked { d.bg(g.on) } else { d.active(move |d| d.bg(g.press)) })
            // Under the pointer it lights up on the stage, with the trophies.
            .children(light)
            .on_hover(move |over, _, cx| stage.update(cx, |s, cx| s.hover(place, *over, cx)))
            .on_click(cx.listener(move |this, _, _, cx| this.pick(a, cx)))
            .right_menu({
                let s = s.clone();
                right::by(cx, |v| &v.model, move |m, _| right::award(&s, m))
            })
    }

    fn trophy(&self, s: &AwardState, place: Place, w: f32, cx: &App) -> Div {
        self.stage.read(cx).slots.slot(place, s.award, dress(s, self.ahead), w)
    }

    fn tile(&self) -> Div {
        div()
            .col()
            .min_w_0()
            .rounded(theme::r(self.ground.radius))
            .bg(self.ground.tile)
            .border_1()
            .border_color(self.p.line)
    }

    /// A tile's title, and what stands at the end of its line.
    fn head(&self, title: &str, value: Option<String>, of: String) -> Div {
        let p = self.p;
        div()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap_x(px(8.))
            .px(px(TILE_PAD + 2.))
            .pt(px(10.))
            .text(12.5, 17.)
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(title.to_owned()))
            .children(value.map(|v| div().text_color(p.text_2).child(v)))
            .child(div().flex_1())
            .child(div().text(12., 17.).text_color(p.text_3).whitespace_nowrap().child(of))
    }

    /// The name of a trophy, and a line under it, in a cell `w` wide. Its width is given all the way
    /// down: in boxes that stretch, every text is measured again and again.
    fn words(&self, name: &'static str, dim: bool, foot: Option<(String, bool)>, w: f32) -> Div {
        let p = self.p;
        div()
            .w(px(w))
            .px(px(3.))
            .col()
            .gap(px(1.))
            .text_center()
            .child(
                div()
                    .text(12.5, 16.)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if dim { p.text_3 } else { p.text })
                    .child(name),
            )
            .children(foot.map(|(text, strong)| {
                div()
                    .text(11.5, 15.)
                    .text_color(if strong { p.text } else { p.text_3 })
                    .child(text)
            }))
    }

    /// The nearest three, side by side: what to go for next.
    fn nearest(&self, cx: &mut Context<AchievementsView>) -> Option<Line> {
        let p = self.p;
        let n = if self.room.list < 700. { 2 } else { 3 };
        let near: Vec<&Ahead> = self.ahead.iter().filter(|a| a.level() > 0.).take(n).collect();
        // One alone would be a strip of air.
        if near.len() < 2 {
            return None;
        }
        let w = (self.room.list - GAP * (near.len() as f32 - 1.)) / near.len() as f32;
        let row = div().flex().gap(px(GAP)).children(near.iter().map(|a| {
            let s = a.state;
            let place = Place::Near(s.award);
            let w = w.floor();
            self.tile().w(px(w)).child(
                self.spot(format!("ach-near-{}", s.award.rule().key), s, place, cx)
                    .flex_1()
                    .row(12.)
                    .px(px(12.))
                    .py(px(10.))
                    .child(self.trophy(s, place, 72., cx))
                    .child(
                        div()
                            .w(px(w - 2. - 24. - 72. - 12.))
                            .col()
                            .gap(px(5.))
                            .child(
                                div()
                                    .text(13., 17.)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(copy::name(s)),
                            )
                            .child(meters::meter(a.level(), 4., accent(p), p.piece_miss).w_full())
                            .child(div().text(12., 16.).text_color(p.text_2).child(copy::left(s, a.value))),
                    ),
            )
        }));
        let head = div()
            .px(px(2.))
            .pb(px(8.))
            .text(12.5, 17.)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text)
            .child(L("Nearest", "Ближе всего"));
        // Not found by an award: each stands on its path too, and that is where it is looked for.
        Some((div().col().child(head).child(row).into_any_element(), Vec::new()))
    }

    /// One path, `w` wide.
    fn path(&self, path: &Path, w: f32, cx: &mut Context<AchievementsView>) -> Div {
        let p = self.p;
        let n = path.steps.len();
        let (cell, trophy) = step(w, n);
        let next = path.next();
        let of = Lf!("{got} of {all}", "{got} из {all}", got = path.earned(), all = n);
        let standing = copy::standing(path.steps[0]);
        let row = div().flex().px(px(TILE_PAD)).children(path.steps.iter().enumerate().map(|(i, s)| {
            let place = Place::Card(s.award);
            let foot = match s.earned_unix {
                Some(at) => Some((copy::earned_on(at), false)),
                None if next == Some(i) => {
                    let value = self.ahead.iter().find(|a| a.state.award == s.award).map_or(s.value, |a| a.value);
                    Some((copy::left(s, value), true))
                }
                None => None,
            };
            self.spot(format!("ach-{}", s.award.rule().key), s, place, cx)
                .w(px(cell))
                .flex_shrink_0()
                .col()
                .items_center()
                .gap(px(6.))
                .pt(px(6.))
                .pb(px(10.))
                .child(self.trophy(s, place, trophy, cx))
                // The line of the path goes through here (`track`).
                .child(div().h(px(TRACK_H)))
                .child(self.words(copy::name(s), !s.earned() && next != Some(i), foot, cell))
        }));
        let y = 6. + trophy + 6. + TRACK_H / 2.;
        self.tile()
            .w(px(w))
            .child(self.head(paths::title(path.metric), Some(standing), of))
            .child(
                div()
                    .relative()
                    .child(row)
                    .child(track(path, p).absolute().left(px(TILE_PAD)).right(px(TILE_PAD)).top(px(y - TRACK_H / 2.)).h(px(TRACK_H))),
            )
    }

    /// Cells side by side with no path between them: they share the line evenly.
    fn cells(&self, list: &[&AwardState], cx: &mut Context<AchievementsView>) -> Vec<AnyElement> {
        // As many on a line as stand well there, and no line much shorter than another.
        let most = ((self.room.list - 2. * TILE_PAD) / 118.).floor().max(3.) as usize;
        let lines = list.len().div_ceil(most).max(1);
        let each = list.len().div_ceil(lines).max(1);
        let trophy = step(self.room.list, each).1;
        (list.chunks(each))
            .map(|line| {
                let (cell, _) = step(self.room.list, line.len());
                div()
                    .flex()
                    .px(px(TILE_PAD))
                    .children(line.iter().map(|s| {
                        let place = Place::Card(s.award);
                        let foot = s.earned_unix.map(|at| (copy::earned_on(at), false));
                        self.spot(format!("ach-{}", s.award.rule().key), s, place, cx)
                            .w(px(cell))
                            .flex_shrink_0()
                            .col()
                            .items_center()
                            .gap(px(6.))
                            .pt(px(6.))
                            .pb(px(10.))
                            .child(self.trophy(s, place, trophy, cx))
                            .child(self.words(copy::name(s), !s.earned(), foot, cell))
                    }))
                    .into_any_element()
            })
            .collect()
    }

    fn singles(&self, list: &[&AwardState], cx: &mut Context<AchievementsView>) -> Option<Line> {
        let got = list.iter().filter(|s| s.earned()).count();
        let of = Lf!("{got} of {all}", "{got} из {all}", all = list.len());
        let tile = self
            .tile()
            .w_full()
            .child(self.head(L("One of a kind", "Единственные в своём роде"), None, of))
            .children(self.cells(list, cx));
        (!list.is_empty()).then(|| (tile.into_any_element(), list.iter().map(|s| s.award).collect()))
    }

    /// The secrets: those found, and under them the hints to the others.
    fn secrets(&self, list: &[&AwardState], cx: &mut Context<AchievementsView>) -> Option<Line> {
        let p = self.p;
        let (found, hidden): (Vec<&AwardState>, Vec<&AwardState>) = list.iter().partition(|s| s.earned());
        let of = Lf!("{got} of {all}", "{got} из {all}", got = found.len(), all = list.len());
        let cols = ((self.room.list - 2. * TILE_PAD) / 210.).floor().max(2.);
        let w = ((self.room.list - 2. * TILE_PAD - 2.) / cols).floor();
        let hints = div().flex().flex_wrap().px(px(TILE_PAD)).pt(px(4.)).pb(px(8.)).children(hidden.iter().map(|s| {
            let place = Place::Card(s.award);
            self.spot(format!("ach-{}", s.award.rule().key), s, place, cx)
                .w(px(w))
                .row(8.)
                .px(px(6.))
                .py(px(4.))
                .child(self.trophy(s, place, 44., cx))
                .child(div().w(px(w - 12. - 8. - 44.)).text(12., 16.).text_color(p.text_2).child(copy::rule_text(s)))
        }));
        let tile = self
            .tile()
            .w_full()
            .child(self.head(L("Secrets", "Секретные"), None, of))
            .children(self.cells(&found, cx).into_iter().filter(|_| !found.is_empty()))
            .when(!hidden.is_empty(), |d| d.child(hints));
        (!list.is_empty()).then(|| (tile.into_any_element(), list.iter().map(|s| s.award).collect()))
    }

    /// Everything, in its order.
    fn all(&self, list: &[AwardState], cx: &mut Context<AchievementsView>) -> Vec<Line> {
        let sorted = paths::sort(list);
        let sizes: Vec<usize> = sorted.paths.iter().map(|p| p.steps.len()).collect();
        let twice = step(self.room.tile(4, 8, 2), 4).0 >= STEP_MIN;
        let mut lines: Vec<Line> = self.nearest(cx).into_iter().collect();
        for line in paths::pack(&sizes, twice) {
            let all = line.iter().map(|i| sizes[*i]).sum();
            let tiles: Vec<Div> = (line.iter())
                .map(|i| self.path(&sorted.paths[*i], self.room.tile(sizes[*i], all, line.len()), cx))
                .collect();
            let has = line.iter().flat_map(|i| sorted.paths[*i].steps.iter().map(|s| s.award)).collect();
            lines.push((div().flex().gap(px(GAP)).children(tiles).into_any_element(), has));
        }
        lines.extend(self.singles(&sorted.single, cx));
        lines.extend(self.secrets(&sorted.secret, cx));
        lines
    }

    /// The cards of one of the two lists, one after another.
    fn cards(&self, list: &[&AwardState], cx: &mut Context<AchievementsView>) -> Vec<Line> {
        let p = self.p;
        let card_w = self.room.card;
        let cards = div().flex().flex_wrap().gap(px(GAP)).children(list.iter().map(|s| {
            let place = Place::Card(s.award);
            self.tile().w(px(card_w)).child(
                self.spot(format!("ach-{}", s.award.rule().key), s, place, cx)
                    .flex_1()
                    .col()
                    .items_center()
                    .px(px(10.))
                    .py(px(12.))
                    .child(self.trophy(s, place, CARD_TROPHY, cx))
                    .child(
                        div()
                            .mt(px(6.))
                            .mb(px(4.))
                            .h(theme::fs(34.))
                            .w_full()
                            .middle()
                            .text_center()
                            .text(13., 17.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if s.earned() { p.text } else { p.text_2 })
                            .child(div().w_full().child(copy::name(s))),
                    )
                    // As high with a bar as without one: the cards of a row are even.
                    .child(
                        div()
                            .w_full()
                            // A hint in Russian and big text takes two lines.
                            .h(theme::fs(28.))
                            .child(status_line(s, card_w - 56., p)),
                    ),
            )
        }));
        vec![(cards.into_any_element(), Vec::new())]
    }
}

/// The height of the path's line with its marks.
const TRACK_H: f32 = 12.;

/// The line of a path: a mark at each step, in its metal once it is reached, and the way between
/// them. What is being walked now is the one thing in the accent.
fn track(path: &Path, p: &Palette) -> gpui_kit::Canvas<()> {
    let n = path.steps.len();
    let (next, p) = (path.next(), *p);
    let steps: Vec<(f32, gpui_kit::Hsla)> = (path.steps.iter().enumerate())
        .map(|(i, s)| (path.way(i), s.tier.map_or(p.text_2, |t| tier_color(t, &p))))
        .collect();
    canvas(
        |_, _, _| {},
        move |at, (), window, _| {
            const DOT: f32 = 4.5;
            const LINE: f32 = 2.;
            let snap = Snap::new(window);
            let (left, w) = (at.origin.x.as_f32(), at.size.width.as_f32());
            let mid = snap.edge(at.origin.y.as_f32() + at.size.height.as_f32() / 2. - LINE / 2.) + LINE / 2.;
            let center = |i: usize| left + (i as f32 + 0.5) * w / n as f32;
            for (i, (way, color)) in steps.iter().enumerate() {
                let x = center(i);
                // From the mark before, with air round both; to the first one from the tile's edge.
                let from = if i == 0 { x - w / n as f32 * 0.5 + 2. } else { center(i - 1) + DOT + 5. };
                let to = x - DOT - 5.;
                let walked = from + (to - from) * way;
                let rule = |window: &mut Window, a: f32, b: f32, c| {
                    if b - a >= 1. {
                        snap.rect(window, [a, mid - LINE / 2., b, mid + LINE / 2.], [LINE / 2.; 4], c);
                    }
                };
                if i > 0 || next == Some(0) {
                    rule(window, from, to, p.line_2);
                    let now = if next == Some(i) { accent(&p) } else { p.text_3 };
                    rule(window, from, walked, now);
                }
                let dot = |window: &mut Window, r: f32, c| {
                    snap.rect(window, [x - r, mid - r, x + r, mid + r], [r; 4], c);
                };
                if *way >= 1. {
                    dot(window, DOT, *color);
                } else {
                    dot(window, DOT, if next == Some(i) { p.text_2 } else { p.text_3.opacity(p.text_3.a * 0.5) });
                    dot(window, DOT - 1.5, flat(p.raise, p.surface));
                }
            }
        },
    )
}

fn seg(id: &'static str, label: String, on: bool, p: &Palette) -> Stateful<Div> {
    let hover = p.text;
    let press = p.raise_3.opacity(0.6);
    div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .flex()
        .items_center()
        .px(px(10.))
        .py(px(3.))
        .rounded(theme::r(if p.look == Look::Classic { 4. } else { 6. }))
        .text(12., 18.)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .key_stop()
        .map(|this| {
            if on {
                let this = this.text_color(p.text);
                if p.dark {
                    this.bg(p.raise_3)
                } else {
                    this.bg(gpui_kit::white()).shadow(p.shadow_sm())
                }
            } else {
                this.text_color(p.text_2)
                    .hover(move |s| s.text_color(hover))
                    .active(move |s| s.text_color(hover).bg(press))
            }
        })
        .child(label)
}

/// Every award once: the four tiers and the ones without a tier (firsts, skills, secrets), so the
/// counts add up to the header's. Short of room, they wrap.
fn medals(list: &[AwardState], p: &Palette) -> Div {
    let kinds = [
        Some(Tier::Bronze),
        Some(Tier::Silver),
        Some(Tier::Gold),
        Some(Tier::Platinum),
        None,
    ];
    div()
        .min_w_0()
        .flex()
        .flex_wrap()
        .justify_end()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(4.))
        .children(kinds.map(|t| {
            let all = list.iter().filter(|s| s.tier == t).count();
            let got = list.iter().filter(|s| s.tier == t && s.earned()).count();
            let (name, dot) = match t {
                Some(t) => (copy::tier_name(t), tier_color(t, p)),
                None => (L("Special", "Особые"), p.text_3),
            };
            div()
                .row(6.)
                .whitespace_nowrap()
                .text_size(theme::fs(12.))
                .text_color(p.text_2)
                .child(div().size(px(9.)).rounded_full().bg(dot))
                .child(format!("{name} {got}/{all}"))
        }))
}

impl Render for AchievementsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("awards");
        #[cfg(test)]
        {
            self.made += 1;
        }
        let p = theme::colors(cx);
        let (open, asked) = {
            let m = self.model.read(cx);
            (m.dialogs.achievements_open, m.dialogs.achievements_focus)
        };
        let opened = self.focus.sync(open, window, cx);
        let Some(at) = self.presence.tick_open(open, window, cx) else {
            self.leave(cx);
            return div().into_any_element();
        };
        self.drawn = true;
        let (list, now) = {
            let m = self.model.read(cx);
            (m.awards(), Now::of(m))
        };
        if opened {
            self.picked = asked;
            self.picked_at = None;
            self.filter = Filter::All;
            self.bring = asked;
            self.stage.update(cx, |s, _| s.clear());
            for scroll in [&self.scroll, &self.detail_scroll] {
                scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
            }
        }
        // The list may come after the gallery opened (--open achievements at start).
        let lost = self.picked.is_none_or(|a| !list.iter().any(|s| s.award == a));
        if lost {
            self.picked = first_pick(&list);
        }
        if let Some(a) = self.picked.filter(|_| opened || lost) {
            // The trophy it opens at comes when the dialog has.
            let comes = Instant::now() + motion::d(motion::DIALOG_IN);
            self.stage.update(cx, |s, cx| s.enter(a, comes, cx));
        }
        {
            let slots = &self.stage.read(cx).slots;
            slots.clear();
            slots.fade(at.v);
        }
        let classic = p.look == Look::Classic;
        let tile = flat(p.raise, p.surface);
        let hover = flat(p.raise_2, p.surface);
        let earned = list.iter().filter(|s| s.earned()).count();
        let total = list.len();

        // The bar over the list: the filter, and the medals by tier.
        let counts = [
            (Filter::All, "ach-f-all", L("All", "Все"), total),
            (Filter::Earned, "ach-f-earned", L("Earned", "Получено"), earned),
            (Filter::Ahead, "ach-f-ahead", L("Ahead", "Впереди"), total - earned),
        ];
        let mut segs = div()
            .flex()
            .flex_shrink_0()
            .gap(px(2.))
            .p(px(3.))
            .rounded(theme::r(if classic { 6. } else { 8. }))
            .bg(p.raise_2);
        for (f, id, label, n) in counts {
            segs = segs.child(
                seg(id, format!("{label} {n}"), self.filter == f, &p).on_click(cx.listener(
                    move |this, _, _, cx| {
                        if this.filter != f {
                            this.filter = f;
                            // Another list: it starts at its top, not where the last one was.
                            this.scroll.set_offset(gpui_kit::point(px(0.), px(0.)));
                        }
                        cx.notify();
                    },
                )),
            );
        }
        let bar = div()
            .row(12.)
            .pb(px(10.))
            .font_features(theme::tnum())
            .child(segs)
            .child(div().flex_1())
            .child(medals(&list, &p));

        let vh = f32::from(crate::chrome::room(window).height);
        let vw = f32::from(crate::chrome::room(window).width);
        let room = Room::of(vw, vh);
        let shelf = Shelf::of(&list, now);
        let parts = Parts {
            p: &p,
            room,
            // Picked: a filled ground, a step brighter than under the pointer.
            ground: Ground {
                tile,
                on: flat(p.raise_3, p.surface),
                press: dialogs::press_shade(tile, hover, &p),
                radius: if classic { 6. } else { 12. },
            },
            picked: self.picked,
            ahead: &shelf.ahead,
            stage: self.stage.clone(),
        };
        let lines = match self.filter {
            Filter::All => parts.all(&list, cx),
            Filter::Earned => {
                let mut got: Vec<&AwardState> = list.iter().filter(|s| s.earned()).collect();
                got.sort_by_key(|s| (std::cmp::Reverse(s.earned_unix), std::cmp::Reverse(s.tier)));
                parts.cards(&got, cx)
            }
            Filter::Ahead => parts.cards(&nearest_first(&list, &shelf), cx),
        };
        if let Some(a) = self.bring.filter(|_| !list.is_empty()) {
            self.bring = None;
            if let Some(i) = lines.iter().position(|(_, has)| has.contains(&a)) {
                self.scroll.scroll_to_top_of_item(i);
            }
        }
        let grid = div()
            .id("ach-grid")
            .track_scroll(&self.scroll)
            .key_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .pr(px(10.))
            .font_features(theme::tnum())
            .col()
            .gap(px(GAP))
            .children(lines.into_iter().map(|(line, _)| div().w(px(room.list)).flex_shrink_0().child(line)));

        let fade = self.detail_fade(window, cx);
        let detail = (self.picked)
            .and_then(|a| list.iter().find(|s| s.award == a))
            .map(|s| {
                let of = detail::Of { s, list: &list, ahead: &shelf.ahead, room, fade };
                detail::panel(&of, &self.model, &self.stage, &self.detail_scroll, &p, cx)
            });

        // As tall as the window leaves, whatever the header takes at the text size in use: the
        // body asks for all of it and gives way to the card's height (`body_scrolls`), so the
        // list scrolls and the dialog never scrolls around it.
        let body_h = (vh - dialogs::dialog_top() - dialogs::DIALOG_EDGE).max(240.);
        let body = div()
            .h(px(body_h))
            .flex_shrink(1.)
            .min_h_0()
            .px(px(24.))
            .pt(px(8.))
            .pb(px(8.))
            .col()
            .child(bar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(16.))
                    .pb(px(12.))
                    .child(
                        div()
                            .relative()
                            .rest()
                            .min_h_0()
                            .col()
                            .child(grid)
                            .children(dialogs::scroll_thumb(&self.scroll, p.line_2)),
                    )
                    .children(detail),
            );
        dialog(
            Frame {
                id: "achievements",
                width: room.width,
                title: L("Awards", "Награды").into(),
                sub: Some(copy::counter(earned, total).into()),
                body: body.into_any_element(),
                footer: None,
                at,
                body_scrolls: true,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| this.close(window, cx)),
        )
    }
}

/// Those not earned yet: the next step of each path by how near it is, then the steps after them,
/// and the secrets.
fn nearest_first<'a>(list: &'a [AwardState], shelf: &Shelf<'a>) -> Vec<&'a AwardState> {
    let mut out: Vec<&AwardState> = shelf.ahead.iter().map(|a| a.state).collect();
    let mut later: Vec<&AwardState> = (list.iter())
        .filter(|s| !s.earned() && !out.iter().any(|o| o.award == s.award))
        .collect();
    later.sort_by(|a, b| copy::hidden(a).cmp(&copy::hidden(b)).then(b.fraction().total_cmp(&a.fraction())));
    out.extend(later);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(award: Award, value: u64, earned: Option<u64>) -> AwardState {
        let r = award.rule();
        AwardState {
            award,
            group: r.group,
            tier: r.tier,
            unit: r.metric.unit(),
            value,
            target: r.target,
            earned_unix: earned,
            past: false,
            seen: false,
        }
    }

    #[test]
    fn the_gallery_opens_at_the_newest_or_the_closest() {
        let near = state(Award::Streak30, 23, None);
        let far = state(Award::Up10T, 0, None);
        let secret = state(Award::Lightspeed, Award::Lightspeed.rule().target - 1, None);
        assert_eq!(
            first_pick(&[far.clone(), near.clone(), secret]),
            Some(Award::Streak30)
        );
        let got = state(Award::Feeds, 2, Some(3));
        assert_eq!(first_pick(&[far, near, got]), Some(Award::Feeds));
    }

    /// The trophies are the point: half as big again as before round 25 on the cards and in the
    /// panel, never cramped, and the parts add up to the window.
    #[test]
    fn the_gallery_fills_the_window() {
        for (vw, vh, cols) in [
            (960., 640., 3.),
            (1300., 820., 4.),
            (1600., 900., 5.),
            (1920., 1080., 6.),
            (3840., 2000., 6.),
        ] {
            let r = Room::of(vw, vh);
            assert_eq!(r.cols, cols, "{vw}×{vh}: {r:?}");
            assert!(r.card >= CARD_MIN, "{r:?}");
            assert!(r.trophy <= r.panel - 2. * PANEL_PAD, "{r:?}");
            let used = r.cols * r.card + (r.cols - 1.) * GAP + LIST_SIDE + r.panel + CARD_EDGES;
            assert!(used <= r.width && r.width - used < r.cols, "{used} of {r:?}");
            assert!(r.width <= vw - 2. * dialogs::DIALOG_EDGE);
            // The six steps of the longest path are never crumbs, and two tiles fill the line.
            assert!(step(r.tile(6, 6, 1), 6).1 >= 80., "{r:?}");
            let two = r.tile(4, 6, 2) + r.tile(2, 6, 2) + GAP;
            assert!(two <= r.list && r.list - two < 3., "{two} of {r:?}");
        }
        assert!(Room::of(1300., 820.).trophy >= 1.5 * 176.);
        const { assert!(CARD_TROPHY >= 1.5 * 84. && CARD_MIN >= CARD_TROPHY + 2. * 11.) };
        // On the owner's window a step is as big as a card's trophy was, or nearly.
        assert!(step(Room::of(1430., 766.).tile(6, 6, 1), 6).1 >= 120.);
    }

    #[test]
    fn ahead_has_them_all_the_nearest_first() {
        let list = [
            state(Award::Copies100, 9_000, None),
            state(Award::Copies1000, 9_000, None),
            state(Award::Streak30, 29, None),
            state(Award::Whale, 0, None),
            state(Award::Feeds, 2, Some(5)),
        ];
        let now = Now { streak: 29, air: 0 };
        let order: Vec<Award> = nearest_first(&list, &Shelf::of(&list, now)).iter().map(|s| s.award).collect();
        assert_eq!(order, [Award::Streak30, Award::Copies100, Award::Copies1000, Award::Whale]);
    }
}
