//! The picture of a torrent at the head of its row: a sheet with the kind of its biggest file, as one knows it
//! from the name ("ISO", "ZIP"). One that is on its way here has the colour of what comes, one that stands is
//! pale, and an error is a sign on red.

use gpui_kit::{Div, FontWeight, ParentElement as _, Styled as _, div, px};

use crate::{
    api::{StateName, Torrent},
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

pub(super) fn picture(t: &Torrent, side: f32, p: &Palette) -> Div {
    let bad = t.state == StateName::Error;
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
        .rounded(theme::r(10.))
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
