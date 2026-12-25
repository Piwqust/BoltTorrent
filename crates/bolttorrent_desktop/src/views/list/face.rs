//! The picture of a torrent at the head of its row: what its biggest file looks like (`crate::pictures`), else a
//! sheet with the kind of that file, as one knows it from the name ("ISO", "ZIP"). One that is on its way here has the
//! colour of what comes, one that stands is pale, and an error is a sign on red.

use gpui_kit::{
    BorderStyle, Bounds, Corners, Div, FontWeight, Hsla, ParentElement as _, Pixels, Styled as _, canvas, div, outline,
    point, prelude::FluentBuilder as _, px, size,
};

use crate::{
    api::{StateName, Torrent},
    pictures::Art,
    present::content_glyph,
    theme::{self, Palette, TINT, Words as _},
};

use super::{facts::stands, row::still_icon, sort::comes};

/// The side of the picture in a row `row_h` high.
pub(super) fn side(row_h: f32) -> f32 {
    ((row_h * 0.69 / 2.).round() * 2.).clamp(28., 44.)
}

/// The most letters a sheet has room for.
const LETTERS: usize = 4;

pub(super) fn picture(t: &Torrent, side: f32, art: Option<&Art>, p: &Palette) -> Div {
    let bad = t.state == StateName::Error;
    if let Some(art) = art.filter(|_| !bad && !comes(t)) {
        return shown(art, side, 1., stands(t), p);
    }
    let (ground, ink) = match (bad, stands(t), comes(t)) {
        (true, ..) => (p.red.opacity(TINT), p.red),
        (_, true, _) => (p.text.opacity(0.045), p.text_3.opacity(0.8)),
        (_, _, true) => (p.down().opacity(0.13), p.down_text()),
        _ => (p.text.opacity(0.075), p.text_2),
    };
    let tile = div()
        .flex_shrink_0()
        .size(px(side))
        .middle()
        .rounded(theme::r(ROUND))
        .bg(ground)
        .border_1()
        .border_color(if bad { p.red.opacity(0.12) } else { p.text.opacity(0.06) });
    match letters(&t.ending).filter(|_| !bad) {
        Some(kind) => {
            let size = if side < 36. { 9.5 } else { 10.5 };
            tile.text(size, 12.).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(kind)
        }
        None => {
            let icon = if bad { "triangle-alert" } else { theme::glyph_key(content_glyph(t.content)).unwrap_or("file") };
            tile.child(still_icon(icon, bad, if side < 36. { 16. } else { 20. }, ink))
        }
    }
}

/// The corners of a tile.
const ROUND: f32 = 10.;

/// So much larger the picture of a row under the pointer is.
const NEARER: f32 = 0.08;

/// The picture of a row that is lit by `lit`, over the one in the list: a little nearer in the same tile, on the
/// row's `ground`. None where the row has only a sheet.
pub(super) fn nearer(t: &Torrent, side: f32, art: Option<&Art>, lit: f32, ground: Hsla, p: &Palette) -> Option<Div> {
    let art = art.filter(|_| t.state != StateName::Error && !comes(t) && !stands(t))?;
    let tile = div().size(px(side)).rounded(theme::r(ROUND)).bg(ground);
    Some(tile.child(shown(art, side, 1. + NEARER * lit, false, p)))
}

/// `art` on a tile, `zoom` times as large as it is; grey and faint where the torrent stands.
fn shown(art: &Art, side: f32, zoom: f32, pale: bool, p: &Palette) -> Div {
    let (image, covers) = (art.image.clone(), art.covers);
    let (ground, edge) = (p.text.opacity(0.075), p.text.opacity(0.08));
    let tile = div().flex_shrink_0().size(px(side)).when(pale, |d| d.opacity(0.55));
    tile.rounded(theme::r(ROUND)).when(!covers, |d| d.bg(ground)).child(
        canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, (), window, _| {
                let scale = window.scale_factor();
                let whole = |v: f32| px((v * scale).round() / scale);
                let drawn = image.size(0);
                let (w, h) = (drawn.width.0 as f32 / scale, drawn.height.0 as f32 / scale);
                // Each of its pixels on one of the screen's.
                let (x, y) = (b.center().x.as_f32() - w / 2., b.center().y.as_f32() - h / 2.);
                let at = Bounds::new(point(whole(x), whole(y)), size(px(w), px(h)));
                let near = at.dilate(px(w * (zoom - 1.) / 2.));
                let round = Corners::all(theme::r(ROUND));
                // What covers its tile is cut to it, however near it comes.
                let (seen, corners) = if covers { (at, round) } else { (near, Corners::default()) };
                let _ = window.paint_image(seen, near, corners, image, 0, pale);
                let tile = if covers { at } else { b };
                window.paint_quad(outline(tile, edge, BorderStyle::Solid).corner_radii(round));
            },
        )
        .size_full(),
    )
}

/// "ISO": an ending that says what the file is, as it stands on the sheet.
fn letters(ending: &str) -> Option<String> {
    let known = (2..=LETTERS).contains(&ending.len()) && ending.bytes().all(|b| b.is_ascii_alphanumeric());
    // The end of "Part 2026.12" is no kind of a file.
    (known && ending.bytes().any(|b| b.is_ascii_alphabetic())).then(|| ending.to_ascii_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_has_the_letters_of_a_short_ending() {
        for (ending, on) in [("iso", Some("ISO")), ("7z", Some("7Z")), ("FLAC", Some("FLAC")), ("appimage", None), ("12", None), ("", None), ("ф", None)] {
            assert_eq!(letters(ending).as_deref(), on, "{ending}");
        }
    }

    #[test]
    fn the_picture_follows_the_row() {
        assert_eq!([side(55.), side(47.), side(63.), side(30.)], [38., 32., 44., 28.]);
    }
}
