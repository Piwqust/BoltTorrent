//! How wide the columns of Tablo's table are (`table.rs` draws them): each as wide as what it
//! shows, the name with room for the longest one, and what a wide window has left over shared
//! out. Plain arithmetic, tested without a window.

use crate::layout::{Column, ListTable};

/// The name keeps at least this much, whatever else has to go.
const NAME_LEAST: f32 = 200.;
/// Below this (or the longest name, if it is shorter) columns step aside for the name.
const NAME_EASY: f32 = 360.;

/// A column asking for its room.
#[derive(Clone, Copy, Debug)]
pub struct Want {
    pub col: Column,
    /// As wide as its heading and the widest thing it shows.
    pub base: f32,
    /// How much more does it good (a longer bar, a wider chart).
    pub more: f32,
    /// The width set by hand.
    pub set: Option<f32>,
}

/// The room of the name: for the longest one, and what a row's buttons after it take.
#[derive(Clone, Copy, Debug)]
pub struct Name {
    pub need: f32,
    pub tools: f32,
    /// How much bigger the text is than the design's.
    pub grow: f32,
}

impl Want {
    /// The width it keeps in a table short of room: one widened by hand goes back to its own.
    fn floor(&self) -> f32 {
        self.set.map_or(self.base, |w| w.min(self.base))
    }
}

/// The columns a table has room for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fitted {
    pub name: f32,
    /// What the name does not give up to a column widened by hand.
    pub easy: f32,
    pub cols: Vec<(Column, f32)>,
    /// Those that had to step aside.
    pub out: Vec<Column>,
}

impl Fitted {
    /// Where the column at `i` begins, from the table's left edge.
    pub fn left_of(&self, i: usize) -> f32 {
        self.name + self.cols[..i].iter().map(|c| c.1).sum::<f32>()
    }
}

/// The columns of a table `width` px wide.
///
/// Short of room, whole columns go in the order of `ListTable::DROP` (then from the right) until
/// the name is easy to read. With room to spare the name gets all it needs, with its buttons; then
/// the bars and the chart grow; then all the columns and the name move apart alike, so that a wide
/// window has no hole in the middle of its rows. Once a width was set by hand nothing grows by
/// itself: the rest is the name's, and an edge being dragged stays under the pointer.
pub fn fit(wants: &[Want], width: f32, name: Name) -> Fitted {
    let mut keep: Vec<Want> = wants.to_vec();
    let mut out = Vec::new();
    let least = NAME_LEAST * name.grow;
    let easy = name.need.clamp(least, NAME_EASY * name.grow);
    let floors = |keep: &[Want]| keep.iter().map(Want::floor).sum::<f32>();
    while width > 0. && !keep.is_empty() && width - floors(&keep) < easy {
        let next = ListTable::DROP
            .iter()
            .find_map(|c| keep.iter().position(|w| w.col == *c));
        // The state, the progress and the speeds let the name shrink to its least first.
        if next.is_none() && width - floors(&keep) >= least {
            break;
        }
        out.push(keep.remove(next.unwrap_or(keep.len() - 1)).col);
    }
    let mut cols: Vec<(Column, f32)> = keep.iter().map(|w| (w.col, w.floor())).collect();
    let mut rest = width - floors(&keep) - easy;
    // What was widened by hand gets as much of it as there is.
    let extra: f32 = keep.iter().map(|w| w.set.unwrap_or(0.) - w.floor()).filter(|x| *x > 0.).sum();
    if extra > 0. {
        let part = (rest.max(0.) / extra).min(1.);
        for (c, w) in cols.iter_mut().zip(&keep) {
            c.1 += (w.set.unwrap_or(0.) - w.floor()).max(0.) * part;
        }
    }
    if keep.iter().all(|w| w.set.is_none()) {
        rest -= name.need - easy + name.tools;
        let more: f32 = keep.iter().map(|w| w.more).sum();
        if rest > 0. && more > 0. {
            let part = (rest / more).min(1.);
            for (c, w) in cols.iter_mut().zip(&keep) {
                c.1 += w.more * part;
            }
            rest -= more * part;
        }
        if rest > 0. {
            let each = rest / (cols.len() + 1) as f32;
            for c in &mut cols {
                c.1 += each;
            }
        }
    }
    // Whole pixels: the figures of a column stay crisp, and the rounding goes to the name.
    for c in &mut cols {
        c.1 = c.1.floor();
    }
    Fitted {
        name: (width - cols.iter().map(|c| c.1).sum::<f32>()).max(0.),
        easy,
        cols,
        out,
    }
}

/// `name` cut in the middle to fit `room`, both its ends in sight: three files of one release
/// differ in their last letters. None when it fits as it is.
pub fn cut_middle(name: &str, room: f32, mut width: impl FnMut(&str) -> f32) -> Option<String> {
    if width(name) <= room {
        return None;
    }
    let chars: Vec<char> = name.chars().collect();
    let cut = |k: usize| -> String {
        let head = (k * 3).div_ceil(5);
        let tail = chars.len() - (k - head);
        let head: String = chars[..head].iter().collect();
        // A letter's accent does not stand alone.
        let tail: String = chars[tail..]
            .iter()
            .skip_while(|c| c.is_whitespace() || ('\u{300}'..'\u{370}').contains(*c))
            .collect();
        format!("{}…{tail}", head.trim_end())
    };
    // The most letters that fit: the width grows with them.
    let (mut low, mut high) = (1, chars.len().saturating_sub(1).max(1));
    while low < high {
        let k = (low + high).div_ceil(2);
        if width(&cut(k)) <= room {
            low = k;
        } else {
            high = k - 1;
        }
    }
    Some(cut(low))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn want(col: Column, base: f32) -> Want {
        let more = if col == Column::Progress { 60. } else { 0. };
        Want { col, base, more, set: None }
    }

    fn all() -> Vec<Want> {
        [
            (Column::Category, 90.),
            (Column::Status, 110.),
            (Column::Progress, 130.),
            (Column::Down, 80.),
            (Column::Up, 80.),
            (Column::Day, 112.),
            (Column::Peers, 50.),
            (Column::Size, 72.),
            (Column::Uploaded, 72.),
            (Column::Tracker, 110.),
            (Column::Added, 70.),
        ]
        .map(|(c, w)| want(c, w))
        .to_vec()
    }

    fn need(need: f32) -> Name {
        Name { need, tools: 0., grow: 1. }
    }

    fn sum(f: &Fitted) -> f32 {
        f.name + f.cols.iter().map(|c| c.1).sum::<f32>()
    }

    #[test]
    fn a_wide_table_shares_its_room_and_fills_it() {
        let f = fit(&all(), 1900., need(320.));
        assert!(f.out.is_empty());
        assert!((sum(&f) - 1900.).abs() < 0.01);
        let w = |c| f.cols.iter().find(|x| x.0 == c).unwrap().1;
        // The bar is longer, and every column got its part of the rest, the name no more than
        // the others.
        assert!(w(Column::Progress) >= 130. + 60.);
        assert!(w(Column::Peers) > 50. && f.name < 320. + 80., "{f:?}");
    }

    #[test]
    fn a_narrow_table_lets_whole_columns_go_in_their_order() {
        // 976 for the columns and 360 for the name.
        assert!(fit(&all(), 1336., need(900.)).out.is_empty());
        assert_eq!(fit(&all(), 1335., need(900.)).out, [Column::Tracker]);
        // A list of short names keeps its columns longer.
        assert!(fit(&all(), 1176., need(200.)).out.is_empty());
        let f = fit(&all(), 700., need(900.));
        assert!((sum(&f) - 700.).abs() < 0.01 && f.name >= NAME_LEAST);
        // The state, the progress and the speeds stay.
        for c in [Column::Status, Column::Progress, Column::Down, Column::Up] {
            assert!(f.cols.iter().any(|x| x.0 == c), "{c:?} {f:?}");
        }
        let f = fit(&all(), 530., need(900.));
        assert_eq!(f.cols.len(), 3, "from the right at the very last: {f:?}");
        // Not measured yet: all of them.
        assert_eq!(fit(&all(), 0., need(300.)).cols.len(), 11);
    }

    #[test]
    fn a_width_set_by_hand_is_kept_and_the_name_takes_the_rest() {
        let mut v = all();
        v[8].set = Some(150.);
        let f = fit(&v, 1900., need(320.));
        let w = |f: &Fitted, c| f.cols.iter().find(|x| x.0 == c).unwrap().1;
        assert_eq!(w(&f, Column::Uploaded), 150.);
        assert_eq!(w(&f, Column::Progress), 130.);
        assert_eq!(f.name, 1900. - 976. - 78.);
        // The column after it begins where it ends.
        assert_eq!(f.left_of(9) - f.left_of(8), 150.);
        // Short of room it gives back what it took before a column has to go.
        let f = fit(&v, 1336. + 20., need(900.));
        assert!(f.out.is_empty());
        assert_eq!(w(&f, Column::Uploaded), 92.);
        assert_eq!(f.name, NAME_EASY);
    }

    #[test]
    fn a_long_name_keeps_both_its_ends() {
        let per_letter = |s: &str| s.chars().count() as f32 * 10.;
        assert_eq!(cut_middle("short.iso", 90., per_letter), None);
        let a = cut_middle("field-recorder-7-29-0-installer-setup.exe", 250., per_letter).unwrap();
        let b = cut_middle("field-recorder-7-29-0-installer.exe", 250., per_letter).unwrap();
        assert_eq!(a, "field-recorder-…setup.exe");
        assert_ne!(a, b);
        assert!(per_letter(&a) <= 250. && per_letter(&b) <= 250.);
        // No room at all: a letter and the dots, never a panic.
        assert_eq!(cut_middle("абв", 1., per_letter).unwrap(), "а…");
        // No space is left hanging at the cut, nor an accent.
        let c = cut_middle("Photo archive и\u{306}о", 90., per_letter).unwrap();
        assert!(!c.contains(" …") && !c.contains("… ") && !c.contains("…\u{306}"), "{c}");
    }
}
