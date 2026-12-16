//! Classic's names for the shared motion of `crate::motion`: a row's hover, a progress bar, the
//! sidebar's highlight, the sort arrow, content that swaps in place. Each tween eases toward its
//! target between frames, starts a new target from where it is, and jumps with reduced motion.
//!
//! What Classic does not animate, on purpose: the selection of rows (a hundred times a day, and
//! by the keys), the size of the sidebar, the pane and the columns (GPUI would lay the table out
//! again every frame; the content fades in instead), the tabs' highlight.

use std::time::Duration;

use gpui_kit::{Animation, AnimationExt as _, App, ElementId, IntoElement, Styled, Window};

use crate::motion;

/// Row hover.
pub const FADE: Duration = motion::HOVER;
/// The sidebar highlight and other things that move on screen.
pub const SLIDE: Duration = motion::MOVE;

/// Something already on screen moving to `target` (the sidebar's highlight, the sort arrow
/// turning): in and out over `SLIDE`.
pub fn slide(window: &mut Window, cx: &mut App, id: impl Into<ElementId>, target: f32) -> f32 {
    motion::tween_with(window, cx, id, target, SLIDE, motion::ease_in_out)
}

/// 0..1 toward `on`: hover fades.
pub fn fade(
    window: &mut Window,
    cx: &mut App,
    id: impl Into<ElementId>,
    on: bool,
    dur: Duration,
) -> f32 {
    motion::fade(window, cx, id, on, dur)
}

/// Fades in once, without moving: content that swaps in place (a pane tab, the pane or the
/// sidebar shown again). A new `id` plays it again; reduced motion shows it at once.
pub fn fade_in<E: Styled + IntoElement + 'static>(
    el: E,
    id: impl Into<ElementId>,
    dur: Duration,
) -> impl IntoElement {
    el.with_animation(
        id,
        Animation::new(motion::d(dur)).with_easing(motion::ease_out),
        |this, v| this.opacity(v),
    )
}
