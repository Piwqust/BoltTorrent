//! Where trophies play: the card of Statistics (`stats::badge`) and the window of awards. What they
//! stand on only leaves room for them and says who stands there; they are painted here, by a small
//! view that lies over it and takes no pointer. So a frame of a trophy draws the trophies in sight,
//! and the page with its calendar, hours and charts, or the window with its sixty awards, is taken
//! as it was.
//!
//! The rules are the same in both: a trophy plays while there is a reason and rests at the end of
//! its loop; frames are drawn off the window's thread; the pictures leave the memory a while
//! after nobody looks.
//!
//! * The pointer comes to one: it **plays** (`play`), at once, and then lives while the pointer stays.
//!   One only passed over does not. What it needs for that is read and drawn in the moment
//!   the pointer has to rest on it, and its clock starts with its first picture, so it begins
//!   without a jump. A trophy that has no act of its own for it just lives. One that knows several things
//!   to do does another one each time, wherever it stands (`Did`): what comes is a surprise. Pointed at again
//!   before it has come to rest it plays again, from any place of its loop.
//! * What it stands on lights up under the pointer (`Slots::ground`), here and not there: a hover
//!   that the page itself drew would lay all of it out again, several milliseconds for each card passed.
//! * The large one comes with its scene when it is new here: in Statistics when it is first seen after
//!   it was earned, in the window of awards when it is picked. Then it lives while it is in sight, in
//!   the window in front, with nothing over it and somebody there; and waits while another one
//!   plays under the pointer. Pointed at or pressed, it plays too.

use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::RandomState},
    hash::BuildHasher as _,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    AnyElement, App, AsyncApp, AvailableSpace, Bounds, ContentMask, Context, Entity, Global, Hsla, IntoElement,
    ParentElement as _, Pixels, Point, Render, Styled as _, WeakEntity, Window, WindowId, canvas, div, fill, px,
    size,
};

use super::{
    art::{self, Frame, Place, Room, Shown},
    play::{self, ACT, Play},
};
use crate::{
    api::Award,
    model::AppModel,
    motion,
    theme::{self, Words as _},
    views::after::After as _,
};

/// How much of the large one has to be in sight before it plays.
const ENOUGH: f32 = 0.6;
/// The pointer rests on a trophy this long before it wakes: one passed over stays still.
const REST: Duration = Duration::from_millis(70);
/// The pointer has not moved for this long: nobody is there to look, and the large one rests.
const ALONE: Duration = Duration::from_secs(60);
/// The page is drawn once a second at least: not drawn for longer, it was closed.
const AWAY: Duration = Duration::from_secs(5);
/// The pictures are kept this long after the page was last drawn.
const KEEP: Duration = Duration::from_secs(60);
/// The arrival counts as seen from here on, in frames: it has stood up by then. Scrolled away
/// before that, it comes again.
const MET: u32 = 100;
const _: () = assert!(MET < ACT);

/// How a trophy stands in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dress {
    Earned,
    /// Not earned yet, without its colours.
    Locked,
    /// Not earned yet, and how far it has come.
    Rising(f32),
    /// Under its cloth, for the secrets.
    Covered,
}

impl Dress {
    fn shown(self) -> Shown {
        match self {
            Dress::Earned | Dress::Rising(_) => Shown::Earned,
            Dress::Locked => Shown::Locked,
            Dress::Covered => Shown::Hidden,
        }
    }
}

impl From<Shown> for Dress {
    fn from(shown: Shown) -> Dress {
        match shown {
            Shown::Earned => Dress::Earned,
            Shown::Locked => Dress::Locked,
            Shown::Hidden => Dress::Covered,
        }
    }
}

/// A place for a trophy as the page laid it out: where it is, and what of the page shows there.
#[derive(Clone, Copy, Debug)]
struct Slot {
    place: Place,
    award: Award,
    dress: Dress,
    at: Bounds<Pixels>,
    sight: Bounds<Pixels>,
}

impl Slot {
    /// The share of it that is in sight.
    fn seen(&self) -> f32 {
        let area = |b: Bounds<Pixels>| f32::from(b.size.width) * f32::from(b.size.height);
        let whole = area(self.at);
        if whole <= 0. || !self.sight.intersects(&self.at) {
            return 0.;
        }
        area(self.sight.intersect(&self.at)) / whole
    }
}

/// What lights up under the pointer: the card or the cell a trophy stands on.
#[derive(Clone, Copy, Debug)]
struct Ground {
    place: Place,
    at: Bounds<Pixels>,
    sight: Bounds<Pixels>,
    radius: Pixels,
}

#[derive(Default)]
struct Laid {
    slots: Vec<Slot>,
    grounds: Vec<Ground>,
    /// How far what they stand in has faded out, 0 to 1.
    gone: f32,
}

/// The places of the last layout, written by the page and read here, and how far all of it has
/// faded in.
#[derive(Clone, Default)]
pub struct Slots(Rc<RefCell<Laid>>);

impl Slots {
    /// The page is laid out anew.
    pub fn clear(&self) {
        let mut laid = self.0.borrow_mut();
        laid.slots.clear();
        laid.grounds.clear();
    }

    /// The window they stand in comes or goes: they fade with it.
    pub fn fade(&self, seen: f32) {
        self.0.borrow_mut().gone = 1. - seen;
    }

    /// Covers what a trophy stands on: that lights up while the pointer is over `place`.
    pub fn ground(&self, place: Place, radius: Pixels) -> impl IntoElement + use<> {
        let laid = self.0.clone();
        canvas(
            move |at, window, _| {
                let sight = window.content_mask().bounds;
                laid.borrow_mut().grounds.push(Ground { place, at, sight, radius });
            },
            |_, (), _, _| {},
        )
        .cover()
    }

    /// Room for a trophy, `w` px wide and high.
    pub fn slot(&self, place: Place, award: Award, dress: Dress, w: f32) -> gpui_kit::Div {
        let slots = self.0.clone();
        div().flex_shrink_0().size(px(w)).child(
            canvas(
                move |at, window, _| {
                    let sight = window.content_mask().bounds;
                    slots.borrow_mut().slots.push(Slot {
                        place,
                        award,
                        dress,
                        at,
                        sight,
                    });
                },
                |_, _, _, _| {},
            )
            .size_full(),
        )
    }
}

/// What each trophy did last when it was touched, wherever it stood.
#[derive(Default)]
struct Did(HashMap<&'static str, u8>);

impl Global for Did {}

/// What a trophy does now that it is touched: none of its plays twice in a row. None: it has none.
fn another(award: Award, shown: Shown, cx: &mut App) -> Option<u8> {
    let count = art::plays(award, shown);
    let did = cx.default_global::<Did>().0.get(art::key(award, shown)).copied();
    (count > 0).then(|| play::another(count, did, RandomState::new().hash_one(count)))
}

pub struct Stage {
    model: Entity<AppModel>,
    pub slots: Slots,
    room: Room,
    /// The place of the large one: its own in each window.
    pub large: Place,
    plays: HashMap<Place, (Award, Play)>,
    /// The trophy under the pointer, and the one it has rested on for `REST`.
    hovered: Option<Place>,
    awake: Option<Place>,
    /// How lit the grounds are that are not dark, and when that was.
    lit: HashMap<Place, f32>,
    lit_at: Instant,
    /// Where the pointer was last, and since when.
    pointer: (Point<Pixels>, Instant),
    /// When the page was drawn last: after a while without it somebody has just opened it.
    last: Option<Instant>,
    /// The frames painted last; a new one is asked for when a play has another, of the window it is
    /// in: one that is gone (`mini::let_go`) sends none any more.
    painted: HashMap<Place, u32>,
    asked: Option<WindowId>,
    /// Drawn since the clock last looked, and whether the clock runs (`keep`).
    drawn: bool,
    kept: bool,
    /// A window of the automatic checks is never in front: it plays all the same.
    pub offscreen: bool,
}

impl Stage {
    /// `room`: Statistics', or the window of awards'.
    pub fn new(model: Entity<AppModel>, room: Room, cx: &mut Context<Self>) -> Self {
        Self {
            model,
            slots: Slots::default(),
            room,
            large: if room == Room::Gallery { Place::Panel } else { Place::Latest(cx.entity_id()) },
            plays: HashMap::new(),
            hovered: None,
            awake: None,
            lit: HashMap::new(),
            lit_at: Instant::now(),
            pointer: (Point::default(), Instant::now()),
            last: None,
            painted: HashMap::new(),
            asked: None,
            drawn: false,
            kept: false,
            offscreen: false,
        }
    }

    /// The pointer came over a trophy or left it.
    pub fn hover(&mut self, place: Place, over: bool, cx: &mut Context<Self>) {
        if !over {
            if self.hovered == Some(place) {
                self.hovered = None;
                self.awake = None;
                cx.notify();
            }
            return;
        }
        // It gets ready while the pointer rests: the next frame asks for its first pictures.
        self.hovered = Some(place);
        self.awake = None;
        cx.notify();
        cx.after_time(REST, move |this, cx| {
            if this.hovered == Some(place) {
                this.awake = Some(place);
                this.touch(place, cx);
                cx.notify();
            }
        }).detach();
    }

    /// A trophy is pointed at, or the large one pressed: it plays.
    pub fn touch(&mut self, place: Place, cx: &mut Context<Self>) {
        let dress = self.slots.0.borrow().slots.iter().find(|s| s.place == place).map(|s| (s.award, s.dress));
        let Some((award, dress)) = dress else {
            return;
        };
        if cx.reduce_motion() {
            return;
        }
        let Some(which) = another(award, dress.shown(), cx) else {
            return;
        };
        let now = Instant::now();
        match self.plays.get_mut(&place) {
            Some((_, play)) if play.tick(now).is_some() => play.touch(now, || which),
            _ => {
                self.plays.insert(place, (award, Play::touched(now, which).ready()));
            }
        }
        self.pointer.1 = now;
        cx.notify();
    }

    /// The large one is another award: it comes with its scene at `since`.
    pub fn enter(&mut self, award: Award, since: Instant, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            self.plays.clear();
            return;
        }
        self.plays.insert(self.large, (award, Play::enter(since).ready()));
        self.pointer.1 = Instant::now();
        cx.notify();
    }

    /// Everybody goes home: what they stood on is gone.
    pub fn clear(&mut self) {
        self.slots.clear();
        self.plays.clear();
        self.lit.clear();
        (self.hovered, self.awake) = (None, None);
    }

    /// Tells everyone what to do now: who begins, who goes on, who comes to rest.
    /// True: the large one is about to come, so its place is empty until then.
    fn direct(&mut self, slots: &[Slot], now: Instant, window: &Window, cx: &mut Context<Self>) -> bool {
        let at = window.mouse_position();
        let opened = self.last.replace(now).is_none_or(|last| now - last > AWAY);
        if at != self.pointer.0 || opened {
            self.pointer = (at, now);
        }
        let mut coming = false;
        let still = cx.reduce_motion();
        let gallery = self.room == Room::Gallery;
        let (front, met) = {
            let m = self.model.read(cx);
            let front = (window.is_window_active() || self.offscreen) && !m.win.locked;
            (front && (gallery || !m.modal_open()), m.prefs.stats.award.clone())
        };
        let there = now.saturating_duration_since(self.pointer.1) < ALONE;
        let row = self.awake.is_some_and(|p| p != self.large);
        self.plays.retain(|place, (award, _)| {
            (slots.iter()).any(|s| (s.place, s.award) == (*place, *award) && s.seen() > 0.)
        });
        self.wait(now, cx);
        for s in slots.iter().filter(|s| s.seen() > 0.) {
            let large = s.place == self.large;
            let news = !gallery
                && large
                && s.dress == Dress::Earned
                && met.as_deref() != Some(s.award.rule().key);
            let over = self.hovered == Some(s.place);
            let reason = front
                && !still
                && (there || news)
                && if large { s.seen() >= ENOUGH && (news || over || !row) } else { over };
            let known = self.plays.get_mut(&s.place);
            // Passed over before it began: it never moves.
            let begun = known.as_ref().is_some_and(|(_, play)| large || over || !play.stands());
            let on = begun && known.is_some_and(|(_, play)| play.go_on(reason, now));
            if !on {
                self.plays.remove(&s.place);
                if reason {
                    let play = if news {
                        // The scene waits until the chart over it has grown.
                        Play::enter(now + motion::d(motion::GLIDE))
                    } else if large {
                        Play::calm(now)
                    } else {
                        // Chosen already here: its first pictures are drawn while the pointer rests.
                        let which = another(s.award, s.dress.shown(), cx);
                        which.map_or_else(|| Play::calm(now), |which| Play::touched(now, which))
                    };
                    self.plays.insert(s.place, (s.award, play.ready()));
                }
            }
            if let Some(which) = self.plays.get(&s.place).and_then(|(_, play)| play.plays(now)) {
                cx.default_global::<Did>().0.insert(art::key(s.award, s.dress.shown()), which);
            }
            let tick = self.frame(s.place, now).map(|f| f.tick());
            if news && front {
                coming = !still && tick.is_none();
                if s.seen() >= ENOUGH && (still || tick.is_some_and(|t| t >= MET)) {
                    self.meet(s.award, cx);
                }
            }
        }
        coming
    }

    /// Who has not begun has his clock held: until the pointer has rested on him, and until his first
    /// picture is there.
    fn wait(&mut self, now: Instant, cx: &gpui_kit::App) {
        for (place, (_, play)) in &mut self.plays {
            if play.stands() {
                let called = *place == self.large || self.awake == Some(*place);
                if let Some(waited) = play.wait(called, art::begun(*place, play, cx), now) {
                    crate::prof::note("play waits", waited);
                }
            }
        }
    }

    /// What `place` shows.
    fn frame(&self, place: Place, now: Instant) -> Option<Frame> {
        self.plays.get(&place).and_then(|(_, play)| Frame::eased(play, now))
    }

    #[cfg(test)]
    pub fn playing(&self) -> Vec<(Place, u32)> {
        let now = Instant::now();
        self.plays.keys().filter_map(|p| Some((*p, self.frame(*p, now)?.tick()))).collect()
    }

    /// The frames that are in the window.
    #[cfg(test)]
    pub fn painted(&self) -> Vec<(Place, u32)> {
        self.painted.iter().map(|(place, tick)| (*place, *tick)).collect()
    }

    /// What the large one does or is about to.
    #[cfg(test)]
    pub fn next_act(&self) -> Option<super::play::Act> {
        let (_, play) = self.plays.get(&self.large)?;
        Some(play.heads_for(play.tick(Instant::now())?))
    }

    /// What somebody who only got ready is going to do.
    #[cfg(test)]
    pub fn ready_with(&self, place: Place) -> Option<super::play::Act> {
        let (_, play) = self.plays.get(&place).filter(|(_, play)| play.stands())?;
        Some(play.heads_for(play.first()))
    }

    /// Who moves now, and in which act: not those who only got ready.
    #[cfg(test)]
    pub fn acts(&self) -> Vec<(Place, super::play::Act)> {
        let now = Instant::now();
        (self.plays.iter())
            .filter(|(_, (_, play))| !play.stands())
            .filter_map(|(place, _)| Some((*place, self.frame(*place, now)?.act())))
            .collect()
    }

    /// Its arrival was seen: from now on it is simply there, also after a restart.
    fn meet(&self, award: Award, cx: &mut Context<Self>) {
        let model = self.model.clone();
        cx.defer(move |cx| {
            let key = award.rule().key.to_owned();
            model.update(cx, |m, cx| m.edit_stats(|s| s.award = Some(key), cx));
        });
    }

    /// The grounds that are lit this frame, each with its colour.
    fn light(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> Vec<(Ground, Hsla)> {
        let grounds = self.slots.0.borrow().grounds.clone();
        // After a rest the first step is one of a usual frame.
        let dt = if self.lit.is_empty() { 0.008 } else { (now - self.lit_at).as_secs_f32() };
        self.lit_at = now;
        let step = if cx.reduce_motion() { 1. } else { dt / motion::d(motion::HOVER).as_secs_f32() };
        let color = theme::colors(cx).raise_2;
        let mut moving = false;
        let mut out = Vec::new();
        for g in grounds {
            let on = self.hovered == Some(g.place);
            let was = self.lit.get(&g.place).copied().unwrap_or(0.);
            let v = if on { (was + step).min(1.) } else { (was - step).max(0.) };
            moving |= v != if on { 1. } else { 0. };
            if v > 0. {
                self.lit.insert(g.place, v);
                out.push((g, color.opacity(color.a * v)));
            } else {
                self.lit.remove(&g.place);
            }
        }
        if moving {
            window.request_animation_frame();
        }
        out
    }

    /// The trophies in sight, laid out where the page has left room for them.
    fn cast(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Cast {
        let slots = self.slots.0.borrow().slots.clone();
        // One moment for the whole frame: no loop ends between here and the painting.
        let now = Instant::now();
        let coming = self.direct(&slots, now, window, cx);
        let faded = 1. - self.slots.0.borrow().gone;
        let lit = self.light(now, window, cx);
        self.painted.clear();
        // Those a screen away are drawn before they come into sight.
        let sight = Bounds::new(Point::default(), crate::chrome::room(window));
        let sight = sight.dilate(sight.size.height);
        for s in slots.iter().filter(|s| s.seen() <= 0. && sight.intersects(&s.at)) {
            art::prepare(s.award, s.dress.shown(), s.at.size.width.into(), s.place, window.scale_factor(), cx);
        }
        let mut out = Vec::new();
        for s in slots.iter().filter(|s| s.seen() > 0. && !(coming && s.place == self.large)) {
            let frame = self.frame(s.place, now);
            self.painted.extend(frame.map(|f| (s.place, f.tick())));
            let w = f32::from(s.at.size.width);
            let trophy = match s.dress {
                Dress::Rising(level) => art::rising(s.award, level, w, s.place, frame),
                dress => art::still_or(s.award, dress.shown(), w, s.place, frame),
            };
            let trophy = if faded < 1. { div().size_full().opacity(faded).child(trophy) } else { trophy };
            let mask = ContentMask { bounds: s.sight };
            let mut trophy = trophy.into_any_element();
            window.with_content_mask(Some(mask), |window| {
                let room = size(
                    AvailableSpace::Definite(s.at.size.width),
                    AvailableSpace::Definite(s.at.size.height),
                );
                trophy.prepaint_as_root(s.at.origin, room, window, cx);
            });
            out.push((mask, trophy));
        }
        let here = window.window_handle().window_id();
        if !self.painted.is_empty() && self.asked.replace(here) != Some(here) {
            again(cx.weak_entity(), window);
        }
        self.drawn = true;
        self.keep(cx);
        (lit, out)
    }

    /// Puts the pictures away once the page has not been drawn for a while: another tab, the
    /// tray, a window closed.
    fn keep(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.kept, true) {
            return;
        }
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let room = this.read_with(cx, |this, _| this.room).unwrap_or(Room::Stats);
            loop {
                cx.background_executor().timer(KEEP).await;
                let left = this.update(cx, |this, _| {
                    let left = !std::mem::take(&mut this.drawn);
                    if left {
                        this.kept = false;
                        this.plays.clear();
                    }
                    left
                });
                if left.unwrap_or(true) {
                    cx.update(|cx| art::put_away(room, cx));
                    break;
                }
            }
        })
        .detach();
    }
}

/// What a frame of the stage paints: the lit grounds, and the trophies over them.
type Cast = (Vec<(Ground, Hsla)>, Vec<(ContentMask<Pixels>, AnyElement)>);

/// Draws the stage again as soon as somebody on it has another frame (`Stage::frame`), not as
/// often as the screen could.
fn again(stage: WeakEntity<Stage>, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        let due = stage.update(cx, |this, cx| {
            let now = Instant::now();
            this.wait(now, cx);
            let due = (this.painted.iter()).any(|(place, t)| this.frame(*place, now).map(|f| f.tick()) != Some(*t));
            if due {
                this.asked = None;
                cx.notify();
            }
            due
        });
        if let Ok(false) = due {
            again(stage, window);
        }
    });
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("stage");
        let this = cx.entity();
        canvas(
            move |_, window, cx| this.update(cx, |this, cx| this.cast(window, cx)),
            |_, (lit, cast): Cast, window, cx| {
                for (g, color) in lit {
                    window.with_content_mask(Some(ContentMask { bounds: g.sight }), |window| {
                        window.paint_quad(fill(g.at, color).corner_radii(g.radius));
                    });
                }
                for (mask, mut trophy) in cast {
                    window.with_content_mask(Some(mask), |window| trophy.paint(window, cx));
                }
            },
        )
        .cover()
    }
}
