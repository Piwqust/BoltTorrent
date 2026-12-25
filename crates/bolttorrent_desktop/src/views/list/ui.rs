//! The small controls of the list column, drawn the way ui.tsx and app.css draw them: `.btn`
//! in its variants, `.ibtn`, `.chip`, `.seg`, `.select`, the tag pill.

use crate::theme::KeyStop as _;
use gpui_kit::{
    AnyElement, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Stateful, Styled as _, div, prelude::FluentBuilder as _, px,
};

use crate::{
    motion::{alive, touch::{self, ROUND, Touch as _}},
    theme::{self, Palette, glyph, mix},
    views::{details::ui::seg_face, tablo::anim::{hit_area, pressed}},
};

pub use crate::views::tablo::text_width;

pub use crate::views::tip::tip;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Tint,
    Ghost,
    Quiet,
}

/// The icon of a button, a glyph of the set (`theme::glyph`), if it has one.
#[derive(Clone, Copy)]
pub struct Sign {
    glyph: Option<char>,
    alive: bool,
}

impl Sign {
    /// It moves when the hand comes to the button (`motion::alive`): for the few places that have such a one.
    pub fn alive(g: char) -> Sign {
        Sign { glyph: Some(g), alive: true }
    }

    fn icon(self) -> Option<AnyElement> {
        self.glyph.map(|g| match self.alive {
            true => alive::glyph(g, 16.).into_any_element(),
            false => theme::icon_inherit(g, 16.).into_any_element(),
        })
    }
}

impl From<Option<char>> for Sign {
    fn from(glyph: Option<char>) -> Sign {
        Sign { glyph, alive: false }
    }
}

impl From<char> for Sign {
    fn from(g: char) -> Sign {
        Some(g).into()
    }
}

/// `.btn` (`sm`: `.btn-sm`), with an optional icon before the label.
pub fn button(
    id: impl Into<SharedString>,
    variant: Variant,
    sm: bool,
    g: impl Into<Sign>,
    label: impl Into<SharedString>,
    p: &Palette,
) -> Stateful<Div> {
    let white = gpui_kit::white();
    let black = gpui_kit::black();
    let (bg, fg, hover_bg, hover_fg): (Hsla, Hsla, Hsla, Hsla) = match variant {
        Variant::Primary => (
            p.k,
            p.k_ink,
            mix(p.k, if p.dark { white } else { black }, 0.88),
            p.k_ink,
        ),
        Variant::Tint if p.dark => {
            let fg = p.k_text();
            (p.k.opacity(theme::TINT), fg, p.k.opacity(theme::TINT_HOVER), fg)
        }
        Variant::Tint => {
            let fg = mix(p.k, black, 0.75);
            (mix(p.k, white, 0.13), fg, mix(p.k, white, 0.22), fg)
        }
        Variant::Ghost => (p.raise_2, p.text, p.raise_3, p.text),
        Variant::Quiet => (gpui_kit::transparent_black(), p.text_2, p.raise_2, p.text),
    };
    let id: SharedString = id.into();
    // Without a word: its glyph alone, and the tooltip says the word.
    let label = Some(label.into()).filter(|l: &SharedString| !l.is_empty());
    div()
        .id(id)
        .flex_shrink_0()
        .h(px(if sm { 28. } else { 32. }))
        .px(px(if sm { 12. } else { 16. }))
        .rounded_full()
        .flex()
        .items_center()
        .gap(px(7.))
        .whitespace_nowrap()
        .text_size(theme::fs(if sm { 12. } else { 13. }))
        .line_height(theme::fs(13.))
        .font_weight(if variant == Variant::Primary {
            FontWeight::BOLD
        } else {
            FontWeight::SEMIBOLD
        })
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .key_stop()
        .when(variant == Variant::Ghost, |this| {
            this.border_1().border_color(p.line_2)
        })
        .touch(hover_bg, hover_fg, ROUND)
        .children(g.into().icon())
        .children(label)
}

/// A vector glyph that takes the colour of the text around it.
pub fn icon(g: char, size: f32) -> Div {
    theme::icon_inherit(g, size)
}

/// `.ibtn`: a 30 px round button with a glyph (Tablo's `.t-rb`), filled, no outline. It takes
/// clicks a little past its circle (`hit_area`): 34 × 40, while it looks and lays out as 30.
pub fn icon_button(id: impl Into<SharedString>, g: impl Into<Sign>, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.text.opacity(0.17), p.text);
    let press = pressed(hover_bg, hover_fg);
    let id: SharedString = id.into();
    let group = SharedString::from(format!("{id}-hit"));
    let face = div()
        .id(SharedString::from(format!("{id}-face")))
        .size(theme::ctl(30.))
        .rounded_full()
        .bg(p.raise_3)
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.text_2)
        .group_hover(group.clone(), move |s| s.text_color(hover_fg))
        .child(touch::glow_wide(hover_bg, press, ROUND, 2., 5.))
        .children(g.into().icon());
    hit_area(id, group, 2., 5.).child(face)
}

/// `.chip`: a filter with its count.
///
/// Only the chosen one has a face: five outlines in a row were louder than the list under them.
pub fn chip(
    id: impl Into<SharedString>,
    label: &str,
    n: usize,
    on: bool,
    bad: bool,
    p: &Palette,
) -> Stateful<Div> {
    let num = if bad {
        p.red
    } else if on {
        p.bg.opacity(0.6)
    } else {
        p.text_3
    };
    chip_face(id, on, p)
        .when(!on, |d| d.border_color(gpui_kit::transparent_black()))
        .child(label.to_owned())
        .child(div().text_color(num).child(n.to_string()))
}

/// A button of the switch between rows and a table: its glyph, filled on the chosen one, and its word.
pub fn view_button(id: &'static str, g: char, word: Option<&'static str>, on: bool, p: &Palette) -> Stateful<Div> {
    seg_face(id, on, p)
        .debug_selector(move || id.into())
        .flex_none()
        .gap(px(6.))
        .px(px(if word.is_some() { 10. } else { 6. }))
        .py(px(3.))
        .text_size(theme::fs(12.))
        .children(theme::glyph_key(g).map(|name| theme::svg_icon_inherit_as(name, 16., on)))
        .children(word)
}

/// A chip that is on, without its words.
pub fn chosen_chip(id: impl Into<SharedString>, p: &Palette) -> Stateful<Div> {
    chip_face(id, true, p)
}

/// The chip that holds the filters a narrow header has no room for: «More» and a chevron, with
/// a red dot when the errors are behind it; or the chosen filter with its count when it is one
/// of them.
pub fn more_chip(
    id: impl Into<SharedString>,
    label: &str,
    n: Option<usize>,
    on: bool,
    alert: bool,
    p: &Palette,
) -> Stateful<Div> {
    let num = if on { p.bg.opacity(0.6) } else { p.text_3 };
    chip_face(id, on, p)
        .child(label.to_owned())
        .when_some(n, |d, n| {
            d.child(div().text_color(num).child(n.to_string()))
        })
        .when(alert, |d| {
            d.child(div().size(px(6.)).rounded_full().bg(p.red))
        })
        .child(icon(glyph::CHEVRON_DOWN, 12.))
}

/// The look of a chip, on or off, without its words. A Tab stop: Enter or Space picks it, and
/// who walks with Tab sees it washed.
fn chip_face(id: impl Into<SharedString>, on: bool, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.raise_2, p.text);
    let id: SharedString = id.into();
    div()
        .id(id)
        .tab_index(0)
        .focus_visible(theme::key_wash)
        .key_spot()
        .flex_shrink_0()
        .h(theme::ctl(26.))
        .px(px(10.))
        .rounded(theme::r(13.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(theme::fs(12.))
        .line_height(theme::fs(12.))
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .cursor_pointer()
        .map(|this| {
            if on {
                // A hover style that changes nothing keeps GPUI tracking the pointer over the
                // chosen chip, so it does not come back lit when another one is chosen.
                let (press, ink, face) = (pressed(p.text, p.bg), p.bg, p.text);
                this.bg(face)
                    .text_color(ink)
                    .border_color(face)
                    .hover(move |s| s.text_color(ink))
                    .child(touch::glow(gpui_kit::transparent_black(), press, ROUND))
            } else {
                this.text_color(p.text_2)
                    .border_color(p.line_2)
                    .touch(hover_bg, hover_fg, theme::r(13.))
            }
        })
}

/// A quiet button with only its glyph, 28 px round: `button(Quiet, sm)` when the row has no
/// room for its word (the tooltip says it).
pub fn quiet_icon(id: impl Into<SharedString>, g: impl Into<Sign>, p: &Palette) -> Stateful<Div> {
    quiet_face(id, p).children(g.into().icon())
}

/// The same without its glyph, for an icon that has no key.
pub fn quiet_face(id: impl Into<SharedString>, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.raise_2, p.text);
    let id: SharedString = id.into();
    div()
        .id(id)
        .flex_shrink_0()
        .size(theme::ctl(28.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.text_2)
        .cursor_pointer()
        .key_stop()
        .touch(hover_bg, hover_fg, ROUND)
}

/// `.row-tag`: an outlined tag.
pub fn tag_pill(text: &str, p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .h(px(17.))
        .px(px(6.))
        .rounded(theme::r(5.))
        .border_1()
        .border_color(p.line_2)
        .flex()
        .items_center()
        .whitespace_nowrap()
        .text_size(theme::fs(10.5))
        .line_height(theme::fs(15.))
        .text_color(p.text_2)
        .child(div().min_w_0().truncate().child(text.to_owned()))
}

/// `color-mix(in srgb, a p, b)` the way CSS does it, with premultiplied alpha: a tab colour
/// over a see-through `--raise` stays a tint of that colour.
pub fn mix_over(a: Hsla, b: Hsla, p: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let q = 1.0 - p;
    let alpha = a.a * p + b.a * q;
    if alpha <= 0.0 {
        return gpui_kit::transparent_black();
    }
    let ch = |x: f32, y: f32| (x * a.a * p + y * b.a * q) / alpha;
    Hsla::from(gpui_kit::Rgba {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
        a: alpha,
    })
}
