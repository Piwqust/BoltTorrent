//! How a thing answers the hand: one small kit for the whole window (round 44).
//!
//! * [`Touch::touch`]: a control's shade under the pointer, deeper under a press, and its ink there, in
//!   place of `.hover(|s| s.bg(…).text_color(…)).active(…)`. The control has an id, and the call comes
//!   before its other children (the shade lies under them):
//!
//!   ```ignore
//!   div().id("save").rounded(theme::r(8.)).touch(p.raise_2, p.text, theme::r(8.))
//!       .child(touch::icon("save", 16.)).child(L("Save", "Сохранить"))
//!   ```
//!
//!   [`glow`] is the shade alone, for a control that is put together otherwise.
//! * [`Touch::feels`]: the same without a shade, for a thing that does nothing: only its icons move.
//! * An icon in any of them moves once when the pointer comes, and once more after a press (`super::alive`).
//! * [`plate`] and [`member`]: the ground of the chosen one among several (Rows or Table). The plate is
//!   the first child of the group, a `member` the first child of every button in it, and the plate
//!   slides from one to the other under their words.
//!
//! The buttons of `list/ui.rs`, `details/ui.rs` and `settings/ui`, their switches and segments have it
//! all in them: who uses those has nothing to do.
//!
//! The rules: the first frame under the hand is lit already ([`HEAD`]); it comes in 100 ms and goes in
//! 160; an icon moves once and ends as it began; nothing moves that the hand did not touch, and with reduced motion nothing moves at all. The state lives with the element, so
//! a frame is asked for only while something is on its way, and only the view around it is drawn anew.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    App, BorderStyle, Bounds, BoxShadow, Canvas, Corners, DispatchPhase, Edges, ElementId, Hitbox,
    HitboxBehavior, Hsla, InteractiveElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, SharedString, Styled as _, Window, canvas,
    point, px, quad, size,
};

use super::{Tween, ease_out, ms};
use crate::theme::{self, Words as _};

/// The shade of a control coming under the pointer, and leaving it.
pub const LIT: Duration = ms(100);
pub const UNLIT: Duration = ms(160);
/// A press going in, and coming back.
pub const PRESS: Duration = ms(50);
pub const RELEASE: Duration = ms(140);
/// How far on its way the shade is in the first frame it is seen in: the hand gets its answer at
/// once, not one frame later.
pub const HEAD: Duration = ms(14);
/// What is wider and higher than this is a card.
const CARD: (Pixels, Pixels) = (px(190.), px(44.));
/// The corners of what is round at its ends, however high.
pub const ROUND: Pixels = px(999.);

// ---- the shade --------------------------------------------------------------------------------------

/// What one control knows of the hand.
pub(crate) struct Hand {
    over: bool,
    down: bool,
    lit: Tween,
    pushed: Tween,
    /// When the pointer came, or let go of the button: an icon's move goes from there.
    came: Option<Instant>,
    /// It is a card rather than a button: the icons in it have moves of their own besides.
    card: bool,
}

impl Hand {
    /// A control that appears under a resting pointer is lit already, and its icon stands.
    pub(crate) fn new(over: bool) -> Self {
        let v = if over { 1. } else { 0. };
        Hand { over, down: false, lit: Tween::rest(v), pushed: Tween::rest(0.), came: None, card: false }
    }

    /// The pointer is over it now, or not.
    pub(crate) fn look(&mut self, over: bool, still: bool) {
        if self.over != over {
            self.over = over;
            let (to, dur) = if over { (1., LIT) } else { (0., UNLIT) };
            self.lit.retarget(to, dur, ease_out, still);
            if over {
                self.lit.ahead(HEAD);
                self.came = (!still).then(Instant::now);
            }
        }
        let to = if self.down && over { 1. } else { 0. };
        if self.pushed.to != to {
            let dur = if to > 0. { PRESS } else { RELEASE };
            self.pushed.retarget(to, dur, ease_out, still);
        }
    }

    /// How lit it is, how pressed, and whether either still moves.
    pub(crate) fn now(&self) -> (f32, f32, bool) {
        let ((lit, a), (pushed, b)) = (self.lit.now(), self.pushed.now());
        (lit, pushed, a || b)
    }

    pub(crate) fn press(&mut self, down: bool) -> bool {
        std::mem::replace(&mut self.down, down) != down
    }

    pub(super) fn over(&self) -> bool {
        self.over
    }

    /// The icons in it move with it, and not by themselves.
    pub(super) fn holds(&self) -> bool {
        self.over && !self.card
    }

    /// How long ago the move of its icons began.
    pub(super) fn since(&self) -> Option<Duration> {
        self.came.map(|at| at.elapsed())
    }

    /// The pointer came; its icons move from the beginning if `anew`.
    pub(super) fn come(&mut self, anew: bool, still: bool) {
        let was = self.came;
        self.look(true, still);
        if !anew {
            self.came = was;
        }
    }

    /// The button is let go: its icons move once more.
    pub(super) fn again(&mut self, still: bool) {
        self.came = (self.over && !still).then(Instant::now);
    }
}

pub(super) type Shared = Rc<RefCell<Hand>>;

/// The state of the control being painted: the glow and the icons in it share it by the id around
/// them.
pub(super) fn hand_of(window: &mut Window, over: bool) -> Shared {
    hand_at("touch-hand".into(), window, over)
}

fn hand_at(key: SharedString, window: &mut Window, over: bool) -> Shared {
    window.with_global_id(ElementId::Name(key), |id, window| {
        window.with_element_state::<Shared, _>(id, |was, _| {
            let hand = was.unwrap_or_else(|| Rc::new(RefCell::new(Hand::new(over))));
            (hand.clone(), hand)
        })
    })
}

/// What a control wears to answer the hand.
pub trait Touch: InteractiveElement + ParentElement + Sized {
    /// `hover` under it and `ink` on it while the pointer is there, the same pushed in under a press, in
    /// corners of `r`. Before the control's other children: the shade lies under them.
    fn touch(self, hover: Hsla, ink: Hsla, r: Pixels) -> Self {
        self.hover(move |s| s.text_color(ink)).child(glow(hover, pressed(hover, ink), r))
    }

    /// It has no shade and does nothing, but its icons move when the pointer comes to any part of it.
    fn feels(self) -> Self {
        let none = gpui_kit::transparent_black();
        self.child(glow(none, none, px(0.)))
    }
}

impl<E: InteractiveElement + ParentElement> Touch for E {}

/// The pressed shade of a control whose hover background is `hover` over text `fg`: the hover
/// shade one step deeper, so press reads as the same surface pushed in. A see-through shade
/// grows stronger; a solid one leans toward the text.
pub fn pressed(hover: Hsla, fg: Hsla) -> Hsla {
    if hover.a < 0.999 {
        Hsla {
            a: (hover.a * 1.7).clamp(0.06, 1.),
            ..hover
        }
    } else {
        theme::mix(hover, fg, 0.88)
    }
}

/// `hover` under the pointer, `press` under its button, in corners of `r`.
pub fn glow(hover: Hsla, press: Hsla, r: Pixels) -> Canvas<Hitbox> {
    glow_wide(hover, press, r, 0., 0.)
}

/// [`glow`] of something that has no id of its own: `key` is the glow's.
pub fn glow_at(key: impl Into<SharedString>, hover: Hsla, press: Hsla, r: Pixels) -> Canvas<Hitbox> {
    shade(key.into(), hover, press, r, 0., 0.)
}

/// [`glow`] of a face whose control takes the pointer `x` px past its sides and `y` past its top and
/// bottom (`tablo::anim::hit_area`).
pub fn glow_wide(hover: Hsla, press: Hsla, r: Pixels, x: f32, y: f32) -> Canvas<Hitbox> {
    shade("touch-hand".into(), hover, press, r, x, y)
}

fn shade(key: SharedString, hover: Hsla, press: Hsla, r: Pixels, x: f32, y: f32) -> Canvas<Hitbox> {
    canvas(
        move |b: Bounds<Pixels>, window, _| {
            let reach = Edges { top: px(y), bottom: px(y), left: px(x), right: px(x) };
            window.insert_hitbox(b.extend(reach), HitboxBehavior::Normal)
        },
        move |b, hit, window, cx| {
            let over = hit.is_hovered(window) && !cx.has_active_drag();
            let hand = hand_at(key.clone(), window, over);
            hand.borrow_mut().card = b.size.width > CARD.0 && b.size.height > CARD.1;
            hand.borrow_mut().look(over, cx.reduce_motion());
            let (lit, pushed, moving) = hand.borrow().now();
            if lit > 0.002 && hover.a > 0. {
                let c = if pushed > 0.002 { between(hover, press, pushed) } else { hover };
                window.paint_quad(quad(
                    b,
                    Corners::all(r.min(b.size.height / 2.).min(b.size.width / 2.)),
                    c.opacity(lit),
                    Edges::default(),
                    gpui_kit::transparent_black(),
                    BorderStyle::default(),
                ));
            }
            if moving {
                window.request_animation_frame();
            }
            listen(hand, hit, window);
        },
    )
    .cover()
}

/// The view is drawn anew when the pointer comes, goes, presses or lets go, and at no other move.
fn listen(hand: Shared, hit: Hitbox, window: &mut Window) {
    let view = window.current_view();
    let (h, b) = (hand.clone(), hit.clone());
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && h.borrow().over != (b.is_hovered(window) && !cx.has_active_drag())
        {
            cx.notify(view);
        }
    });
    let h = hand.clone();
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && e.button == MouseButton::Left
            && hit.is_hovered(window)
            && h.borrow_mut().press(true)
        {
            cx.notify(view);
        }
    });
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture && hand.borrow_mut().press(false) {
            hand.borrow_mut().again(cx.reduce_motion());
            cx.notify(view);
        }
    });
}

/// From `a` to `b` at `v`, their see-through shades too.
fn between(a: Hsla, b: Hsla, v: f32) -> Hsla {
    if a.a <= 0.001 {
        return b.opacity(v);
    }
    theme::mix(b, a, v)
}

// ---- the icons ---------------------------------------------------------------------------------------

/// An icon of the set in the colour of the text around it (`super::alive`).
pub fn icon(name: &str, size: f32) -> Canvas<Option<Hitbox>> {
    icon_as(name, size, false)
}

/// [`icon`], solid when `filled`.
pub fn icon_as(name: &str, side: f32, filled: bool) -> Canvas<Option<Hitbox>> {
    super::alive::icon(name, side, filled, None)
}

/// The icon of a glyph constant (`theme::glyph`).
pub fn glyph(g: char, size: f32) -> gpui_kit::Div {
    theme::icon_inherit(g, size)
}

// ---- the plate under the chosen one --------------------------------------------------------------------

/// The group whose buttons are being laid out: where it is, whose it is (its first button's), and
/// where its chosen one stands on what ground.
struct Group {
    frame: Bounds<Pixels>,
    told: Rc<RefCell<Told>>,
}

#[derive(Default)]
pub struct Told {
    key: Option<SharedString>,
    chosen: Option<(Bounds<Pixels>, Ground)>,
}

thread_local! {
    static GROUP: RefCell<Option<Group>> = const { RefCell::new(None) };
}

/// The ground of the chosen button: its colour, its shadow, its corners.
#[derive(Clone)]
pub struct Ground {
    pub color: Hsla,
    pub shadow: Vec<BoxShadow>,
    pub r: Pixels,
}

impl Ground {
    fn paint(&self, b: Bounds<Pixels>, window: &mut Window) {
        let r = Corners::all(self.r.min(b.size.height / 2.));
        window.paint_drop_shadows(b, r, &self.shadow);
        window.paint_quad(quad(
            b,
            r,
            self.color,
            Edges::default(),
            gpui_kit::transparent_black(),
            BorderStyle::default(),
        ));
    }
}

/// Where the plate is on its way: the left edge and the width inside the group.
struct Slide {
    from: (f32, f32),
    to: (f32, f32),
    group_w: f32,
    way: Tween,
}

/// The first child of a group of choices: the ground of the chosen one, which slides when another is
/// chosen. A group that changes its own width sets it down at once.
pub fn plate() -> Canvas<Rc<RefCell<Told>>> {
    canvas(
        |frame, _, _| {
            let told = Rc::new(RefCell::default());
            GROUP.set(Some(Group { frame, told: told.clone() }));
            told
        },
        |frame, told, window, cx| {
            let Told { key: Some(key), chosen: Some((b, ground)) } = told.take() else { return };
            let to = ((b.left() - frame.left()).as_f32(), b.size.width.as_f32());
            let group_w = frame.size.width.as_f32();
            let still = cx.reduce_motion();
            let key = ElementId::Name(format!("{key}-plate").into());
            let ((x, w), moving) = window.with_global_id(key, |id, window| {
                window.with_element_state::<Slide, _>(id, |was, _| {
                    let mut s = was.unwrap_or(Slide { from: to, to, group_w, way: Tween::rest(1.) });
                    if s.to != to {
                        let (v, _) = s.way.now();
                        let here = along(s.from, s.to, v);
                        (s.from, s.to) = (here, to);
                        s.way = Tween::rest(0.);
                        s.way.retarget(1., super::TOGGLE, ease_out, still || s.group_w != group_w);
                        s.way.ahead(HEAD);
                    }
                    s.group_w = group_w;
                    let (v, moving) = s.way.now();
                    ((along(s.from, s.to, v), moving), s)
                })
            });
            let at = Bounds::new(point(frame.left() + px(x), b.top()), size(px(w), b.size.height));
            ground.paint(at, window);
            if moving {
                window.request_animation_frame();
            }
        },
    )
    .cover()
}

fn along(a: (f32, f32), b: (f32, f32), v: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v)
}

/// The first child of every button of a group, `id` the button's own: the chosen one, which has a
/// ground, tells the group's [`plate`] where to stand. In a group without a plate it is the ground itself.
pub fn member(id: impl Into<SharedString>, ground: Option<Ground>) -> Canvas<Option<Ground>> {
    let id: SharedString = id.into();
    canvas(
        move |b: Bounds<Pixels>, _, _| {
            GROUP.with_borrow(|g| {
                let Some(g) = g.as_ref().filter(|g| g.frame.contains(&b.center())) else {
                    return ground;
                };
                let mut told = g.told.borrow_mut();
                told.key.get_or_insert(id);
                if let Some(ground) = ground {
                    told.chosen = Some((b, ground));
                }
                None
            })
        },
        |b, mine, window, _| {
            if let Some(ground) = mine {
                ground.paint(b, window);
            }
        },
    )
    .cover()
}

/// Whether nothing here may move now: for a view that keeps a [`Hand`] of its own.
pub(crate) fn still(cx: &App) -> bool {
    cx.reduce_motion()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_frame_under_the_hand_is_lit_and_reduced_motion_jumps() {
        let mut h = Hand::new(false);
        h.look(true, false);
        let (lit, _, moving) = h.now();
        assert!(lit > 0.2 && lit < 0.9 && moving, "{lit}");
        assert!(h.since().is_some(), "its icon moves");
        let mut h = Hand::new(false);
        h.look(true, true);
        assert_eq!(h.now(), (1., 0., false));
        assert!(h.since().is_none());
        // What appears under a resting pointer does not greet it.
        let mut h = Hand::new(true);
        h.look(true, false);
        assert_eq!((h.now(), h.since()), ((1., 0., false), None));
        // Let go of after a press, its icons move once more.
        h.press(true);
        assert!(h.press(false));
        h.again(false);
        assert!(h.since().is_some());
        // Left while it was held down, it has nobody to answer.
        h.look(false, false);
        h.again(false);
        assert!(h.since().is_none());
    }

    #[test]
    fn a_press_is_a_step_past_the_hover() {
        let veil = gpui_kit::hsla(0., 0., 1., 0.063);
        let p = pressed(veil, gpui_kit::white());
        assert!(p.a > veil.a && p.a < 0.15, "{}", p.a);
        let solid = gpui_kit::hsla(0.3, 0.8, 0.7, 1.);
        let p = pressed(solid, gpui_kit::black());
        assert!(p.l < solid.l && p.a == 1.);
    }

    #[test]
    fn a_press_counts_only_over_the_control() {
        let mut h = Hand::new(true);
        assert!(h.press(true) && !h.press(true));
        h.look(true, true);
        assert_eq!(h.now().1, 1.);
        h.look(false, true);
        assert_eq!(h.now().1, 0., "dragged off it");
    }
}
