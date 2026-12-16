//! The logo of BoltTorrent: the T of the name is a bolt seen from the side, its head over a lightning
//! for the shank.
//!
//! * [`name`] is the whole logo, for a title bar: the letters in the text colour, the bolt in the
//!   accent of the theme that is on.
//! * [`sign`] is the bolt alone, where the name has no room.
//! * [`tile`] is the program's icon: the bolt on a lemon tile, the same in every theme, as on the
//!   taskbar.
//!
//! The drawings are written by `tools/brand/make.py`; change them there, not here.

use gpui_kit::{Div, Hsla, ParentElement as _, Styled as _, Svg, div, px, rgb, svg};

use crate::theme;

/// The colour of the brand: the icon, the installer, the covers. Inside the window the theme's
/// accent takes its place.
pub const LEMON: u32 = 0xe4f21a;
/// What is drawn on the lemon.
pub const INK: u32 = 0x0a0a0b;

/// `(asset path, SVG)`, served by `icons::Assets`.
pub const FILES: &[(&str, &[u8])] = &[
    ("brand/name.svg", include_bytes!("../assets/brand/name.svg")),
    ("brand/name-sign.svg", include_bytes!("../assets/brand/name-sign.svg")),
    ("brand/sign.svg", include_bytes!("../assets/brand/sign.svg")),
    ("brand/tile-sign.svg", include_bytes!("../assets/brand/tile-sign.svg")),
];

/// The box of `name.svg` in heights of a capital letter: its width, and its height with the margin.
const NAME_W: f32 = 7.6038;
const NAME_H: f32 = 1.06;

/// How wide [`name`] is, px.
pub fn name_width(cap: f32) -> f32 {
    (theme::fs(cap).as_f32() * NAME_W).round()
}

/// The name with the bolt for its T; `cap` is the height of a capital letter, in the user's text size.
pub fn name(cap: f32, text: Hsla, accent: Hsla) -> Div {
    let (w, h) = (name_width(cap), theme::fs(cap).as_f32() * NAME_H);
    let part = move |path: &'static str, color: Hsla| {
        svg().absolute().top_0().left_0().w(px(w)).h(px(h)).path(path).text_color(color)
    };
    div()
        .relative()
        .flex_shrink_0()
        .w(px(w))
        .h(px(h))
        .child(part("brand/name.svg", text))
        .child(part("brand/name-sign.svg", accent))
}

/// The bolt alone, in one colour.
pub fn sign(size: f32, color: Hsla) -> Svg {
    svg().flex_shrink_0().size(px(size)).path("brand/sign.svg").text_color(color)
}

/// The program's icon.
pub fn tile(size: f32) -> Div {
    div()
        .flex_shrink_0()
        .size(px(size))
        .rounded(px(size * 0.225))
        .bg(rgb(LEMON))
        .child(svg().size(px(size)).path("brand/tile-sign.svg").text_color(rgb(INK)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_box(path: &str) -> (f32, f32) {
        let svg = FILES.iter().find(|(p, _)| *p == path).unwrap().1;
        let svg = std::str::from_utf8(svg).unwrap();
        let b = svg.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap();
        let v: Vec<f32> = b.split(' ').map(|n| n.parse().unwrap()).collect();
        (v[2] / 100., v[3] / 100.)
    }

    #[test]
    fn the_names_box_is_the_one_of_its_drawings() {
        for path in ["brand/name.svg", "brand/name-sign.svg"] {
            let (w, h) = view_box(path);
            assert!((w - NAME_W).abs() < 0.001, "{path}: {w}");
            assert!((h - NAME_H).abs() < 0.001, "{path}: {h}");
        }
    }

    #[test]
    fn the_window_serves_every_drawing() {
        use gpui_kit::AssetSource as _;
        for (path, bytes) in FILES {
            let got = crate::icons::Assets.load(path).unwrap().unwrap();
            assert_eq!(got.as_ref(), *bytes, "{path}");
        }
    }
}
