//! Tablo's names for the shared motion of `crate::motion`: hover and selection fades that a
//! keyboard move does not play, values that glide to new data, menus that drop from their
//! trigger and leave the way they came; and the feel of a control under the pointer, its
//! pressed shade and its hit area.
//!
//! Like Classic's `anim.rs`, everything eases between frames, starts a new target from where it
//! is, and jumps with reduced motion.

use crate::theme::KeyStop as _;
use std::time::Duration;

use gpui_kit::{
    App, Div, ElementId, Hsla, InteractiveElement as _, Pixels, SharedString, Stateful, Styled,
    Window, div, px,
};

use crate::{motion, theme};

/// Row hover and selection.
pub const FADE: Duration = motion::HOVER;

/// 0..1 toward `on` over [`FADE`]; at once while `still` (the keyboard moved it: keyboard
/// moves never animate).
pub fn fade(
    window: &mut Window,
    cx: &mut App,
    id: impl Into<ElementId>,
    on: bool,
    still: bool,
) -> f32 {
    motion::tween_unless(window, cx, id, if on { 1. } else { 0. }, FADE, still)
}

/// Where a menu or popover under `id` is this frame, 0 gone … 1 in place, or `None` once it
/// has left: it comes in over `POP_IN` and goes over `POP_OUT`. Call it every frame, open or
/// not; reopening in the middle of the exit turns back from where it is.
pub fn pop(window: &mut Window, cx: &mut App, id: impl Into<ElementId>, open: bool) -> Option<f32> {
    motion::presence(window, cx, id, open, motion::POP_IN, motion::POP_OUT)
}

/// A popup at `v`: it fades in dropping a few pixels from its trigger (rising when it opens
/// upward), and leaves the same way.
pub fn popped<E: Styled>(el: E, v: f32, up: bool) -> E {
    motion::drop(el, v, up)
}

/// Whether a menu `h` px tall hung at `y` opens upward: it would run off the bottom of a
/// window `vh` px tall and fits above.
pub fn opens_up(y: Pixels, h: f32, vh: Pixels) -> bool {
    let (y, vh) = (y.as_f32(), vh.as_f32());
    y + h > vh - 4. && y - h >= 4.
}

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

/// A control's hit box: `x` px past its sides and `y` past its top and bottom, with margins
/// that give the room back, so the layout and the look stay as they were. Its face styles
/// itself with `group_hover` / `group_active` on `group`. Keep `x` within half the gap to
/// the neighbours: two hit areas never overlap.
pub fn hit_area(id: SharedString, group: SharedString, x: f32, y: f32) -> Stateful<Div> {
    div()
        .id(id)
        .group(group)
        .flex_shrink_0()
        .px(px(x))
        .py(px(y))
        .mx(px(-x))
        .my(px(-y))
        .cursor_pointer()
        .rounded_full()
        .key_stop()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_menu_opens_upward_only_without_room_below() {
        let vh = gpui_kit::px(820.);
        assert!(!opens_up(gpui_kit::px(300.), 200., vh));
        assert!(opens_up(gpui_kit::px(700.), 200., vh));
        // No room above either: it stays below and the window edge pushes it up.
        assert!(!opens_up(gpui_kit::px(150.), 700., vh));
    }
}
