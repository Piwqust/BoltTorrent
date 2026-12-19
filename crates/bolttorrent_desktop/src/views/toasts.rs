//! Toasts: short notes that slide in at the bottom, over the status bar, with an optional button
//! and a close button. Tablo has them at the right (left of its details column), Classic at the
//! left over the filter sidebar (`classic::toast_room`). A note that goes away by itself shows
//! its time left as a thin bar running out. They live in the model (`AppModel::toast`), which
//! also removes them when their time is up.
//!
//! How they move: a toast rises in from the bottom edge by its own height (`TOAST_IN`), in step
//! with the ones above it making room, so it never slides under them; one that goes fades out
//! sinking a little toward the edge (`TOAST_OUT`), and the ones above it slide down into its
//! place (`MOVE`, in and out). The stack is laid out by hand from each toast's measured height,
//! so the moves are offsets and nothing jumps.

use crate::theme::KeyStop as _;
use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use gpui_kit::{
    AsyncApp, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Task, WeakEntity, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::{
    model::{AppModel, Toast, ToastTone},
    prefs::Look,
    motion::{self, Presence},
    theme::{self, Palette, glyph, size},
    views::{dialogs::icon_button, tablo::meters},
};

/// The room between two toasts.
const GAP: f32 = 8.;
/// A toast's width (Classic's may be narrower, as its sidebar).
pub(crate) const TOAST_W: f32 = 380.;
/// A toast narrower than this puts its button (and an unlock's badges) on a line of its own.
const NARROW: f32 = 300.;

/// Where the stack stands: the side of the window it keeps to, its offset from that side and
/// from the bottom, and the toasts' width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub left: bool,
    pub x: f32,
    pub bottom: f32,
    pub w: f32,
}

impl Spot {
    pub(crate) fn left(x: f32, bottom: f32, w: f32) -> Self {
        Spot {
            left: true,
            x,
            bottom,
            w,
        }
    }

    fn right(x: f32, bottom: f32) -> Self {
        Spot {
            left: false,
            x,
            bottom,
            w: TOAST_W,
        }
    }
}
/// How far a toast on its way out sinks toward the edge.
const NUDGE: f32 = motion::RISE;

/// A toast on screen: in the model still, or on its way out.
struct Entry {
    toast: Toast,
    presence: Presence,
    live: bool,
    /// Where its bottom edge goes in the stack (above the stack's foot), and where it was
    /// last drawn.
    target: f32,
    bottom: f32,
}

pub struct ToastsView {
    model: Entity<AppModel>,
    /// The toasts on screen in the model's order, the leaving ones where they were.
    shown: Vec<Entry>,
    /// Each toast's height as last laid out.
    heights: Rc<RefCell<HashMap<u64, f32>>>,
    /// Low-rate timer for the TTL bar and remaining power countdown seconds.
    bar_tick: Option<Task<()>>,
    tick_interval: Duration,
}

impl ToastsView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            shown: Vec::new(),
            heights: Rc::new(RefCell::new(HashMap::new())),
            bar_tick: None,
            tick_interval: Duration::ZERO,
        }
    }

    fn sync_bar_tick(&mut self, interval: Duration, cx: &mut Context<Self>) {
        if self.tick_interval == interval {
            return;
        }
        self.tick_interval = interval;
        if interval.is_zero() {
            self.bar_tick = None;
            return;
        }
        self.bar_tick = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(interval)
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        }));
    }

    /// Takes in the model's list: new toasts join at the end, gone ones start leaving.
    fn merge(&mut self, toasts: &[Toast]) {
        for e in &mut self.shown {
            e.live = false;
        }
        for t in toasts {
            match self.shown.iter_mut().find(|e| e.toast.id == t.id) {
                Some(e) => {
                    e.toast = t.clone();
                    e.live = true;
                }
                None => self.shown.push(Entry {
                    toast: t.clone(),
                    presence: Presence::default(),
                    live: true,
                    target: 0.,
                    bottom: 0.,
                }),
            }
        }
    }
}

/// One toast: its line, its button and close, and the bar of its time left. A leaving one
/// takes no pointer at all.
fn card(
    t: &Toast,
    live: bool,
    w: f32,
    p: &Palette,
    cx: &mut Context<ToastsView>,
) -> Stateful<gpui_kit::Div> {
    let color = match t.tone {
        ToastTone::Error => p.red,
        ToastTone::Ok => p.k,
        ToastTone::Info => p.text_2,
    };
    let id = t.id;
    let (raise_3, press) = (
        p.raise_3,
        crate::views::dialogs::press_shade(p.raise_2, p.raise_3, p),
    );
    let left = (t.ttl > 0).then(|| {
        let spent = t.born.elapsed().as_secs_f32() / t.ttl as f32;
        (1. - spent).clamp(0., 1.)
    });
    let action = t.action.as_ref().map(|a| {
        div()
            .id(SharedString::from(format!("toast-{id}-action")))
            .flex_shrink_0()
            .h(px(28.))
            .px(px(12.))
            .rounded_full()
            .flex()
            .items_center()
            .border_1()
            .border_color(p.line_2)
            .text_size(theme::fs(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(a.label.clone())
            .when(live, |d| {
                d.cursor_pointer().key_stop()
                    .hover(move |s| s.bg(raise_3))
                    .active(move |s| s.bg(press))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.update(cx, |m, cx| m.run_toast_action(id, cx));
                    }))
            })
    });
    let narrow = w < NARROW;
    let mut line = div().flex().gap(px(10.));
    line = if narrow {
        line.items_start()
    } else {
        line.items_center()
    };
    // Beside several lines of a narrow toast the dot stands at the first.
    let dot = match t.icon {
        Some(icon) => theme::svg_icon_as(icon, 16., color, true)
            .when(narrow, |d| d.mt(theme::fs(2.))),
        None => div()
            .flex_shrink_0()
            .size(px(7.))
            .rounded_full()
            .bg(color)
            .when(narrow, |d| d.mt(theme::fs(7.))),
    };
    // The words start past the dot (or the icon): so do the button and the bar under them.
    let words = if t.icon.is_some() { 26. } else { 17. };
    let mut under = None;
    line = if t.awards.is_empty() {
        let action = if narrow {
            under = action.map(|a| div().pl(px(words)).flex().child(a));
            None
        } else {
            action
        };
        line.child(dot)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(if t.tone == ToastTone::Error {
                        p.red
                    } else {
                        p.text
                    })
                    .child(t.message()),
            )
            .children(action)
    } else {
        // An unlock: its badges, what it is, and its button under the words.
        let action = action.map(IntoElement::into_any_element);
        line.child(crate::views::achievements::toast_line(t, narrow, p, action))
    };
    // 26 px to the eye; the target takes the toast's right padding and the room above and
    // below it (32 px).
    let close = icon_button(
        SharedString::from(format!("toast-{id}-close")),
        theme::icon_inherit(glyph::CANCEL, 12.),
        26.,
        32.,
        13.,
        p.text_3,
        p.text,
        p,
    );
    // Hiding the only Cancel control would leave a pending shutdown invisible.
    if t.power.is_none() {
        line = line.child(if live {
            close.on_click(cx.listener(move |this, _, _, cx| {
                this.model.update(cx, |m, cx| m.dismiss(id, cx));
            }))
        } else {
            close
        });
    }
    div()
        .id(SharedString::from(format!("toast-{id}")))
        .debug_selector(|| "toast".to_owned())
        .w(px(w))
        .flex()
        .flex_col()
        .gap(px(8.))
        .pl(px(14.))
        .pr(px(8.))
        .py(px(10.))
        .rounded(theme::r(14.))
        .border_1()
        .border_color(p.line_2)
        .bg(p.menu)
        .shadow(p.shadow())
        .text_size(theme::fs(12.5))
        .child(line)
        .children(under)
        .when_some(left, |d, l| {
            d.child(
                div()
                    // In line with the words: past the dot, or under the badges.
                    .pl(px(if narrow && !t.awards.is_empty() { 0. } else { words }))
                    .pr(px(if t.power.is_some() { 6. } else { 34. }))
                    .child(meters::meter(l, 3., p.text_3, p.piece_miss).w_full()),
            )
        })
}

/// Where the stack stands. Tablo: bottom right, left of the details column when it is docked
/// on the right (its foot holds Pause, the folder and «⋯»), as wide as the layout makes it; the
/// statistics show no details: the corner then. Classic: bottom left over the filter sidebar
/// (`classic::toast_room`).
fn corner(m: &AppModel, window: &Window, cx: &gpui_kit::App) -> Spot {
    use crate::layout::{InspectorDock, LIST_MIN};
    let vp = window.viewport_size();
    let (vw, vh) = (vp.width.as_f32(), vp.height.as_f32());
    let plain = Spot::right(16., size::status_bar() + 12.);
    match m.look() {
        Look::Classic => crate::views::classic::toast_room(
            &m.prefs.layout.classic,
            m.pane_folded,
            crate::views::popout::is_open(cx, crate::layout::Panel::Details),
            m.stats_open,
            vh,
        ),
        Look::Tablo if m.stats_open => plain,
        Look::Tablo => {
            let tl = &m.prefs.layout.tablo;
            // As `AppView::tablo_main` shows it.
            let side = match m.view {
                crate::model::ViewMode::Rows => tl.inspector == InspectorDock::Right,
                crate::model::ViewMode::Table => {
                    m.side_open && tl.inspector != InspectorDock::Left
                }
            };
            if side {
                // The main area's padding, the column, the gap to the list, and a little air.
                Spot::right(12. + tl.inspector_width(vw, LIST_MIN) + 12. + 4., plain.bottom)
            } else {
                plain
            }
        }
    }
}

impl Render for ToastsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("toasts");
        let p = theme::colors(cx);
        let toasts = self.model.read(cx).toasts.clone();
        let still = cx.reduce_motion();
        self.merge(&toasts);

        // Where each live toast goes: stacked up from the foot in the model's order, the
        // newest lowest. One not measured yet takes no room (it is drawn unseen for a frame).
        let heights = self.heights.borrow().clone();
        let mut acc = 0.;
        let mut targets: HashMap<u64, f32> = HashMap::new();
        for t in toasts.iter().rev() {
            targets.insert(t.id, acc);
            if let Some(h) = heights.get(&t.id) {
                acc += h + GAP;
            }
        }

        let mut ticking = false;
        let mut leaving = Vec::new();
        let mut live = Vec::new();
        let mut keep = Vec::with_capacity(self.shown.len());
        for mut e in std::mem::take(&mut self.shown) {
            let id = e.toast.id;
            let measured = heights.contains_key(&id);
            if e.live && !measured {
                // First frame: laid out unseen, so the next one knows its height.
                live.push((e.toast.clone(), 0., 0., false));
                keep.push(e);
                continue;
            }
            let Some(v) = e
                .presence
                .tick(e.live, motion::TOAST_IN, motion::TOAST_OUT, window, cx)
            else {
                self.heights.borrow_mut().remove(&id);
                continue;
            };
            if e.live {
                let target = targets.get(&id).copied().unwrap_or(0.);
                // Making room for a newcomer goes with its entrance; closing a gap is a move
                // on screen.
                let (dur, curve): (_, fn(f32) -> f32) = if target > e.target {
                    (motion::TOAST_IN, motion::ease_out)
                } else {
                    (motion::MOVE, motion::ease_in_out)
                };
                e.target = target;
                e.bottom = motion::tween_with(
                    window,
                    cx,
                    SharedString::from(format!("toast-y-{id}")),
                    target,
                    dur,
                    curve,
                );
                ticking |=
                    e.toast.ttl > 0 && e.toast.born.elapsed().as_secs() < u64::from(e.toast.ttl);
                // In from the edge by its own height: the room the others are making for it.
                let travel = heights.get(&id).copied().unwrap_or(0.) + GAP;
                live.push((e.toast.clone(), e.bottom - travel * (1. - v), v, true));
            } else {
                leaving.push((e.toast.clone(), e.bottom - NUDGE * (1. - v), v, false));
            }
            keep.push(e);
        }
        self.shown = keep;
        let tick = if ticking && !still {
            Duration::from_millis(60)
        } else if ticking && toasts.iter().any(|t| t.power.is_some()) {
            Duration::from_secs(1)
        } else {
            Duration::ZERO
        };
        self.sync_bar_tick(tick, cx);

        // Just over the status bar, above everything but clear of the details (their buttons
        // sit at the bottom). The leaving ones are drawn first, so the others slide over them.
        let spot = corner(self.model.read(cx), window, cx);
        let side = move |d: gpui_kit::Div| if spot.left { d.left_0() } else { d.right_0() };
        let mut stack = div().absolute().bottom(px(spot.bottom));
        stack = if spot.left {
            stack.left(px(spot.x))
        } else {
            stack.right(px(spot.x))
        };
        // Under two or more toasts, a plate of the window's colour from the lowest to the top
        // of the highest: the gaps between them show it, not the panel's text cut in strips.
        // It comes in with the newest toast, as that one fades in.
        let (mut low, mut high, mut alpha) = (f32::MAX, f32::MIN, 1f32);
        for (t, bottom, v, on) in &live {
            if let (true, Some(h)) = (*on, heights.get(&t.id)) {
                low = low.min(bottom.max(0.));
                high = high.max(bottom + h);
                alpha = alpha.min(*v);
            }
        }
        if live.iter().filter(|(_, _, _, on)| *on).count() > 1 && high > low {
            stack = stack.child(
                side(div().absolute())
                    .bottom(px(low))
                    .w(px(spot.w))
                    .h(px(high - low))
                    .rounded(theme::r(14.))
                    .bg(p.bg)
                    .opacity(alpha),
            );
        }
        for (t, bottom, v, on) in leaving.into_iter().chain(live) {
            let id = t.id;
            let heights = self.heights.clone();
            let measure = canvas(
                move |b, window, _| {
                    let h = b.size.height.as_f32();
                    let mut m = heights.borrow_mut();
                    if m.get(&id).is_none_or(|old| (old - h).abs() > 0.5) {
                        m.insert(id, h);
                        window.request_animation_frame();
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            let c = card(&t, on && v > 0., spot.w, &p, cx)
                .when(on && v > 0., |d| d.occlude())
                .absolute();
            let c = if spot.left { c.left_0() } else { c.right_0() };
            stack = stack.child(
                c.bottom(px(bottom))
                    .opacity(v)
                    .child(measure),
            );
        }
        stack
    }
}
