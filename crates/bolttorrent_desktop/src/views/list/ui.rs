//! The small controls of the list column, drawn the way ui.tsx and app.css draw them: `.btn`
//! in its variants, `.ibtn`, `.chip`, `.seg`, `.select`, the state and tag pills.

use crate::theme::KeyStop as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    AnyView, App, Div, FontWeight, Hsla, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    present::Tone,
    theme::{self, Palette, glyph, mix},
    views::tablo::anim::{hit_area, pressed},
};

pub use crate::views::tablo::text_width;

/// A tooltip with one line of text (the `title` of the React buttons).
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text: SharedString = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Tint,
    Ghost,
    Quiet,
}

/// `.btn` (`sm`: `.btn-sm`), with an optional icon before the label.
pub fn button(
    id: impl Into<SharedString>,
    variant: Variant,
    sm: bool,
    g: Option<char>,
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
        Variant::Tint if p.dark => (p.k.opacity(0.15), p.k, p.k.opacity(0.24), p.k),
        Variant::Tint => {
            let fg = mix(p.k, black, 0.75);
            (mix(p.k, white, 0.13), fg, mix(p.k, white, 0.22), fg)
        }
        Variant::Ghost => (p.raise_2, p.text, p.raise_3, p.text),
        Variant::Quiet => (gpui_kit::transparent_black(), p.text_2, p.raise_2, p.text),
    };
    let id: SharedString = id.into();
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
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .active(move |s| s.bg(pressed(hover_bg, hover_fg)).text_color(hover_fg))
        .when_some(g, |this, g| this.child(icon(g, 16.)))
        .child(label.into())
}

/// A vector glyph that takes the colour of the text around it.
pub fn icon(g: char, size: f32) -> Div {
    theme::icon_inherit(g, size)
}

/// `.ibtn`: a 30 px round button with a glyph and a hairline (Tablo's `.t-rb`). It takes
/// clicks a little past its circle (`hit_area`): 34 × 40, while it looks and lays out as 30.
pub fn icon_button(id: impl Into<SharedString>, g: char, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.raise_2, p.text);
    let press = pressed(hover_bg, hover_fg);
    let id: SharedString = id.into();
    let group = SharedString::from(format!("{id}-hit"));
    let face = div()
        .id(SharedString::from(format!("{id}-face")))
        .size(px(30.))
        .rounded_full()
        .border_1()
        .border_color(p.line_2)
        .bg(p.bg_2)
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.text_2)
        .group_hover(group.clone(), move |s| s.bg(hover_bg).text_color(hover_fg))
        .group_active(group.clone(), move |s| s.bg(press).text_color(hover_fg))
        .child(icon(g, 16.));
    hit_area(id, group, 2., 5.).child(face)
}

/// `.chip`: a filter with its count.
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
        .child(label.to_owned())
        .child(div().text_color(num).child(n.to_string()))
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
/// the keyboard's focus shows as a 2 px ring.
fn chip_face(id: impl Into<SharedString>, on: bool, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.raise_2, p.text);
    let ring = theme::focus_ring_on(p, p.bg);
    let id: SharedString = id.into();
    div()
        .id(id)
        .tab_index(0)
        .focus_visible(move |s| s.shadow(ring))
        .key_spot()
        .flex_shrink_0()
        .h(px(26.))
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
                    .hover(move |s| s.bg(face).text_color(ink))
                    .active(move |s| s.bg(press).border_color(press))
            } else {
                let press = pressed(hover_bg, hover_fg);
                this.text_color(p.text_2)
                    .border_color(p.line_2)
                    .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                    .active(move |s| s.bg(press).text_color(hover_fg))
            }
        })
}

/// A quiet button with only its glyph, 28 px round: `button(Quiet, sm)` when the row has no
/// room for its word (the tooltip says it).
pub fn quiet_icon(id: impl Into<SharedString>, g: char, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.raise_2, p.text);
    let id: SharedString = id.into();
    div()
        .id(id)
        .flex_shrink_0()
        .size(px(28.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.text_2)
        .cursor_pointer()
        .key_stop()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .active(move |s| s.bg(pressed(hover_bg, hover_fg)).text_color(hover_fg))
        .child(icon(g, 16.))
}

/// One button of `.seg.seg-sm`; an empty `label` leaves the glyph alone.
pub fn seg_button(
    id: impl Into<SharedString>,
    g: char,
    label: &str,
    on: bool,
    p: &Palette,
) -> Stateful<Div> {
    let hover_fg = p.text;
    let id: SharedString = id.into();
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(3.))
        .rounded(theme::r(6.))
        .text_size(theme::fs(12.))
        .line_height(theme::fs(18.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .key_stop()
        .map(|this| {
            if on {
                // Hover and press change nothing on the chosen one; they keep GPUI tracking the
                // pointer over it, so it does not come back lit when another one is chosen.
                let this = this
                    .text_color(p.text)
                    .hover(move |s| s.text_color(hover_fg))
                    .active(move |s| s.text_color(hover_fg));
                if p.dark {
                    this.bg(p.raise_3).shadow(vec![small_shadow(0.2)])
                } else {
                    this.bg(gpui_kit::white()).shadow(vec![small_shadow(0.12)])
                }
            } else {
                // The chosen one's surface, faintly, while the pointer presses.
                let press = p.raise_2;
                this.text_color(p.text_2)
                    .hover(move |s| s.text_color(hover_fg))
                    .active(move |s| s.bg(press).text_color(hover_fg))
            }
        })
        // The chosen view's glyph is filled.
        .child(theme::icon_inherit_as(g, 16., on))
        .when(!label.is_empty(), |d| d.child(label.to_owned()))
}

/// `0 1px 2px rgba(0,0,0,a)`.
pub fn small_shadow(a: f32) -> gpui_kit::BoxShadow {
    gpui_kit::BoxShadow {
        color: gpui_kit::black().opacity(a),
        offset: gpui_kit::point(px(0.), px(1.)),
        blur_radius: px(2.),
        spread_radius: px(0.),
        inset: false,
    }
}

/// `.select` inside `.sortsel`: the chosen label and a chevron; `width` fits the longest
/// choice, as a native select does.
pub fn select_box(
    id: impl Into<SharedString>,
    label: &str,
    width: f32,
    open: bool,
    p: &Palette,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let (hover_line, press) = (p.line_2, pressed(p.bg_2, p.text));
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(width))
        .h(px(28.))
        .pl(px(10.))
        .pr(px(8.))
        .rounded(theme::r(9.))
        .border_1()
        .border_color(if open { p.k } else { p.line })
        .bg(p.bg_2)
        .when(!open, |s| s.hover(move |s| s.border_color(hover_line)))
        .active(move |s| s.bg(press))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .text_size(theme::fs(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text)
        .cursor_pointer()
        .key_stop()
        .child(div().min_w_0().truncate().child(label.to_owned()))
        .child(icon(glyph::CHEVRON_DOWN, 12.).text_color(p.text_2))
}

/// The text colour of a tone (`.st-*`).
pub fn tone_text(p: &Palette, t: Tone) -> Hsla {
    match t {
        Tone::Green => p.green,
        Tone::Blue => p.blue_text,
        Tone::Gray => p.text_2,
        Tone::Red => p.red,
    }
}

/// The colour of a tone's bar (`--c` of `.row-*`, `.pb-*`).
pub fn tone_bar(p: &Palette, t: Tone) -> Hsla {
    match t {
        Tone::Green => p.green,
        Tone::Blue => p.blue,
        Tone::Gray => p.gray,
        Tone::Red => p.red,
    }
}

/// `.row-st`: the state word as a small pill.
pub fn state_pill(text: &str, t: Tone, p: &Palette) -> Div {
    let fg = match t {
        Tone::Red => p.red,
        _ => p.text_2,
    };
    let line = match t {
        Tone::Red => p.red.opacity(0.5),
        _ => p.line_2,
    };
    pill(text, line, fg).font_weight(FontWeight::MEDIUM)
}

/// `.row-tag` (`cat`: `.row-cat`): an outlined tag; the category a shade brighter.
pub fn tag_pill(text: &str, cat: bool, p: &Palette) -> Div {
    pill(text, p.line_2, if cat { p.text } else { p.text_2 })
}

fn pill(text: &str, line: Hsla, fg: Hsla) -> Div {
    div()
        .flex_shrink_0()
        .h(px(17.))
        .px(px(6.))
        .rounded(theme::r(5.))
        .border_1()
        .border_color(line)
        .flex()
        .items_center()
        .whitespace_nowrap()
        .text_size(theme::fs(10.5))
        .line_height(theme::fs(15.))
        .text_color(fg)
        .child(text.to_owned())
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
