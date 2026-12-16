//! The map of pieces we have, in Tablo's bars: the torrent's pieces laid out like a page, lines
//! of solid runs where pieces are here over the track of the missing ones, and the count under
//! it.

use gpui_kit::{AnyElement, Hsla, IntoElement, ParentElement as _, Styled as _, div, px};

use crate::{
    api::Haves,
    i18n::{L, Lang, lang},
    theme::Palette,
    views::tablo::meters::{self, BarStyle},
};

use super::ui::note;

/// Lines of the map, cells a line, the height of a line and the air between lines.
const LINES: usize = 5;
const CELLS: usize = 120;
const LINE_H: f32 = 8.;
const GAP: f32 = 5.;

/// How many pieces are present.
pub fn present(h: &Haves) -> u32 {
    (0..h.pieces).filter(|&i| h.has(i)).count() as u32
}

/// The map (in the ink colour; `_k` stays for a tab colour if one comes back), or the note
/// that it comes after the check.
pub fn piece_map(haves: Option<&Haves>, failed: bool, _k: Hsla, p: &Palette) -> AnyElement {
    if failed && haves.is_none() {
        return note(
            L(
                "The piece map appears once the files are checked.",
                "Карта кусков появится после проверки файлов.",
            ),
            p,
        )
        .mt_0()
        .into_any_element();
    }
    let n = CELLS * LINES;
    let cells = haves.map_or_else(|| vec![0.; n], |h| meters::cells_of(h, n));
    let map = meters::piece_bar(
        cells,
        BarStyle {
            lines: LINES,
            line_h: LINE_H,
            gap: GAP,
            ..BarStyle::line(LINE_H, p.text, p.piece_miss)
        },
    )
    .w_full();
    let mut col = div().w_full().child(map);
    if let Some(h) = haves {
        let (n, all) = (present(h), h.pieces);
        let pct = if all > 0 {
            (n as f64 / all as f64) * 100.
        } else {
            0.
        };
        col = col.child(
            div()
                .mt(px(10.))
                .text_size(crate::theme::fs(12.))
                .text_color(p.text_3)
                .font_features(crate::theme::tnum())
                .child(match lang() {
                    Lang::En => format!("{pct:.1}% · {n} of {all} pieces present"),
                    Lang::Ru => format!(
                        "{}\u{a0}% · {n} из {all} {}",
                        format!("{pct:.1}").replace('.', ","),
                        // "из" wants the genitive: из 1 куска, из 21 куска, из 333 кусков.
                        if all % 10 == 1 && all % 100 != 11 {
                            "куска"
                        } else {
                            "кусков"
                        }
                    ),
                }),
        );
    }
    col.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn present_counts_the_bits() {
        // 1110_0101 1 → pieces 0..3, 5, 7..9
        let h = Haves {
            bits: vec![0b1110_0101, 0b1000_0000],
            pieces: 9,
        };
        assert_eq!(present(&h), 6);
        let none = Haves {
            bits: vec![0],
            pieces: 4,
        };
        assert_eq!(present(&none), 0);
    }
}
