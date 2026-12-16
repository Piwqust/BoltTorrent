//! Tablo's instruments, painted on canvases as solid shapes: piece bars whose present pieces
//! merge into runs, copy segments, meters, day columns and the queue's blocks.
//!
//! Every edge lands on a whole device pixel ([`Snap`]), so at 125 % a 6 px bar is a crisp
//! 7 or 8 device pixels instead of a soft, smeared one; only the rounded ends are antialiased.
//!
//! New pieces do not flash: they arrive all the time while a torrent downloads, and the
//! flashes kept every downloading row blinking (the owner, 2026-12-11).

use gpui_kit::{
    Bounds, Canvas, Corners, Hsla, Pixels, Styled as _, Window, canvas, fill, point, px,
};

// ---- device pixels ----------------------------------------------------------------------------

/// `len` logical px rounded to whole device pixels at `scale`, at least two of them, so a
/// column and its gap always fit.
pub fn whole_px(len: f32, scale: f32) -> f32 {
    (len * scale).round().max(2.) / scale
}

/// Puts the edges of what one canvas paints on whole device pixels.
#[derive(Clone, Copy, Debug)]
pub struct Snap {
    s: f32,
}

impl Snap {
    pub fn new(window: &Window) -> Self {
        Snap {
            s: window.scale_factor().max(0.5),
        }
    }

    /// The device-pixel edge nearest to `v` (logical px).
    pub fn edge(self, v: f32) -> f32 {
        (v * self.s).round() / self.s
    }

    /// One device pixel, in logical px.
    pub fn one(self) -> f32 {
        1. / self.s
    }

    /// Paints the box `x0..x1 × y0..y1` (window coordinates) with its edges on device pixels,
    /// never thinner than one; `r` rounds its corners (top left, top right, bottom right,
    /// bottom left), each at most half the box.
    pub fn rect(self, window: &mut Window, [x0, y0, x1, y1]: [f32; 4], r: [f32; 4], c: Hsla) {
        if c.a <= 0.001 {
            return;
        }
        let (x0, y0) = (self.edge(x0), self.edge(y0));
        let x1 = self.edge(x1).max(x0 + self.one());
        let y1 = self.edge(y1).max(y0 + self.one());
        let half = (x1 - x0).min(y1 - y0) / 2.;
        let k = |v: f32| px(v.clamp(0., half));
        window.paint_quad(
            fill(
                Bounds::from_corners(point(px(x0), px(y0)), point(px(x1), px(y1))),
                c,
            )
            .corner_radii(Corners {
                top_left: k(r[0]),
                top_right: k(r[1]),
                bottom_right: k(r[2]),
                bottom_left: k(r[3]),
            }),
        );
    }
}

/// The corners of a run inside a rounded track: rounded only where it meets the track's ends.
fn ends(left: bool, right: bool, r: f32) -> [f32; 4] {
    let (l, rr) = (if left { r } else { 0. }, if right { r } else { 0. });
    [l, rr, rr, l]
}

// ---- piece cells -------------------------------------------------------------------------------

/// What a bar shows per cell, 0..1: how much of the cell's pieces we have.
pub fn cells_of(haves: &crate::api::Haves, n: usize) -> Vec<f32> {
    let pieces = haves.pieces as usize;
    if pieces == 0 || n == 0 {
        return vec![0.; n];
    }
    (0..n)
        .map(|i| {
            let a = i * pieces / n;
            let b = ((i + 1) * pieces / n).max(a + 1).min(pieces);
            let have = (a..b).filter(|&p| haves.has(p as u32)).count();
            have as f32 / (b - a) as f32
        })
        .collect()
}

/// Cells for a torrent whose map is not loaded: the share `frac` lit from the left.
pub fn cells_from_left(frac: f32, n: usize) -> Vec<f32> {
    let lit = frac.clamp(0., 1.) * n as f32;
    (0..n).map(|i| (lit - i as f32).clamp(0., 1.)).collect()
}

/// Neighbours that are equal, merged: `(start, end, value)` with `end` exclusive.
pub fn runs<T: Copy + PartialEq>(cells: &[T]) -> Vec<(usize, usize, T)> {
    let mut out: Vec<(usize, usize, T)> = Vec::new();
    for (i, &v) in cells.iter().enumerate() {
        match out.last_mut() {
            Some(run) if run.2 == v => run.1 = i + 1,
            _ => out.push((i, i + 1, v)),
        }
    }
    out
}

// ---- piece bars ------------------------------------------------------------------------------

/// How a piece bar looks.
#[derive(Clone, Copy, Debug)]
pub struct BarStyle {
    /// Lines the cells wrap into, top to bottom, like a page (the inspector, the details).
    pub lines: usize,
    /// Height of a line and the air between two.
    pub line_h: f32,
    pub gap: f32,
    pub on: Hsla,
    pub miss: Hsla,
}

impl BarStyle {
    /// One line `h` high.
    pub fn line(h: f32, on: Hsla, miss: Hsla) -> Self {
        BarStyle {
            lines: 1,
            line_h: h,
            gap: 0.,
            on,
            miss,
        }
    }

    pub fn height(&self) -> f32 {
        let n = self.lines.max(1) as f32;
        n * self.line_h + (n - 1.) * self.gap
    }
}

/// The radius of a track `h` high: round ends, but no rounder than 3 px.
fn track_r(h: f32) -> f32 {
    (h / 2.).min(3.)
}

/// A bar of the pieces we have: `cells` (0..1 each, see [`cells_of`]) left to right, wrapped
/// into `st.lines` lines. Present cells merge into solid runs over the track of missing ones;
/// cells partly here make a dimmer run. The width comes from the layout.
pub fn piece_bar(cells: Vec<f32>, st: BarStyle) -> Canvas<()> {
    let n = cells.len();
    // The colour of every cell; `None` leaves the track showing.
    let colors: Vec<Option<Hsla>> = cells
        .iter()
        .map(|&share| {
            if share <= 0. {
                None
            } else if share < 0.5 {
                // Some of the cell's pieces are here: a dimmer run, so a torrent that fetches
                // pieces all over still shows how far it got.
                Some(st.on.opacity(st.on.a * 0.42))
            } else {
                Some(st.on)
            }
        })
        .collect();
    let height = st.height();
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let snap = Snap::new(window);
            let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
            let lines = st.lines.max(1);
            let r = track_r(st.line_h);
            for k in 0..lines {
                let (a, b) = (k * n / lines, (k + 1) * n / lines);
                let m = (b - a).max(1) as f32;
                let y0 = bounds.origin.y.as_f32() + k as f32 * (st.line_h + st.gap);
                let y1 = y0 + st.line_h;
                snap.rect(window, [left, y0, left + w, y1], [r; 4], st.miss);
                let x = |i: usize| left + i as f32 * w / m;
                for (i0, i1, c) in runs(&colors[a..b]) {
                    let Some(c) = c else { continue };
                    let round = ends(i0 == 0, i1 == b - a, r);
                    snap.rect(window, [x(i0), y0, x(i1), y1], round, c);
                }
            }
        },
    )
    .h(px(height))
    .flex_shrink_0()
}

// ---- segments, meters and copies ---------------------------------------------------------------

/// Segments side by side, `gap` apart, each a rounded track `h` high lit from the left by its
/// share in `fracs`. The width comes from the layout.
pub fn segments(fracs: Vec<f32>, gap: f32, h: f32, on: Hsla, miss: Hsla) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let snap = Snap::new(window);
            let n = fracs.len().max(1) as f32;
            let (left, y0) = (bounds.origin.x.as_f32(), bounds.origin.y.as_f32());
            let seg = (bounds.size.width.as_f32() - gap * (n - 1.)) / n;
            let r = track_r(h);
            for (k, f) in fracs.iter().enumerate() {
                let x0 = left + k as f32 * (seg + gap);
                let x1 = x0 + seg;
                snap.rect(window, [x0, y0, x1, y0 + h], [r; 4], miss);
                let f = f.clamp(0., 1.);
                if f > 0. {
                    let full = f >= 0.999;
                    let end = if full { x1 } else { x0 + seg * f };
                    snap.rect(window, [x0, y0, end, y0 + h], ends(true, full, r), on);
                }
            }
        },
    )
    .h(px(h))
    .flex_shrink_0()
}

/// One track lit from the left by `frac`.
pub fn meter(frac: f32, h: f32, on: Hsla, miss: Hsla) -> Canvas<()> {
    segments(vec![frac], 0., h, on, miss)
}

/// Copies given away as `groups` segments, one per full copy, the last lit by its share
/// (Air rows, the mini window).
pub fn copies(copies: f32, groups: usize, gap: f32, h: f32, on: Hsla, miss: Hsla) -> Canvas<()> {
    let fracs = (0..groups)
        .map(|k| (copies - k as f32).clamp(0., 1.))
        .collect();
    segments(fracs, gap, h, on, miss)
}

// ---- milestones («Вехи») -----------------------------------------------------------------------

/// The copy milestones of the scale, from none.
pub const MILES: [u32; 11] = [0, 1, 2, 5, 10, 20, 50, 100, 200, 500, 1000];

/// The seven bounds of the six steps that show `c` copies: 0…50 until 50 copies are passed,
/// then the six steps that end at the next milestone, so the scale never fills up for good
/// (past 1000 it stays on its last six).
pub fn mile_bounds(c: f64) -> [u32; 7] {
    let next = MILES
        .iter()
        .position(|&m| f64::from(m) > c)
        .unwrap_or(MILES.len() - 1);
    let start = next.max(6) - 6;
    std::array::from_fn(|i| MILES[start + i])
}

/// The next milestone past `c` copies; None past the last.
pub fn next_mile(c: f64) -> Option<u32> {
    MILES.iter().copied().find(|&m| f64::from(m) > c)
}

/// How far each step of `bounds` is lit by `c` copies.
pub fn mile_fracs(c: f64, bounds: &[u32; 7]) -> [f32; 6] {
    std::array::from_fn(|k| {
        let (a, b) = (f64::from(bounds[k]), f64::from(bounds[k + 1]));
        ((c - a) / (b - a)).clamp(0., 1.) as f32
    })
}

/// The six steps of the scale, `gap` apart and `h` high: a step passed in `past` (a softer
/// ink), the one being filled in `on`.
pub fn miles(c: f32, gap: f32, h: f32, on: Hsla, past: Hsla, miss: Hsla) -> Canvas<()> {
    let fracs = mile_fracs(f64::from(c), &mile_bounds(f64::from(c)));
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let snap = Snap::new(window);
            let n = fracs.len() as f32;
            let (left, y0) = (bounds.origin.x.as_f32(), bounds.origin.y.as_f32());
            let seg = (bounds.size.width.as_f32() - gap * (n - 1.)) / n;
            let r = track_r(h);
            for (k, &f) in fracs.iter().enumerate() {
                let x0 = left + k as f32 * (seg + gap);
                let x1 = x0 + seg;
                snap.rect(window, [x0, y0, x1, y0 + h], [r; 4], miss);
                if f > 0. {
                    let full = f >= 0.999;
                    let end = if full { x1 } else { x0 + seg * f };
                    let c = if full { past } else { on };
                    snap.rect(window, [x0, y0, end, y0 + h], ends(true, full, r), c);
                }
            }
        },
    )
    .h(px(h))
    .flex_shrink_0()
}

/// The softer ink of the steps already passed.
pub fn ink_soft(p: &crate::theme::Palette) -> Hsla {
    p.text.opacity(if p.dark { 0.30 } else { 0.34 })
}

// ---- columns -----------------------------------------------------------------------------------

/// Where column `i` of `n` stands in a box from `left`, `w` wide: whole device pixels, all of
/// them the same width, `gap` device pixels apart, the set centred in the box.
pub fn column_x(snap: Snap, left: f32, w: f32, i: usize, n: usize, gap: f32) -> (f32, f32) {
    let s = 1. / snap.one();
    let pitch = ((w * s) / n.max(1) as f32).floor().max(gap + 1.);
    let start = (left * s).round() + ((w * s - pitch * n as f32) / 2.).floor().max(0.);
    let x0 = start + i as f32 * pitch;
    (x0 / s, (x0 + pitch - gap) / s)
}

/// Where cell `i` of `n` spans in a box from `left`, `len` long: each edge on the device pixel
/// nearest to its share of the box (so a long row fills the box exactly, its cells differing
/// by a pixel at most), `gap` device pixels cut off its far end.
pub fn span(snap: Snap, left: f32, len: f32, i: usize, n: usize, gap: f32) -> (f32, f32) {
    let n = n.max(1) as f32;
    let x0 = snap.edge(left + i as f32 * len / n);
    let x1 = snap.edge(left + (i as f32 + 1.) * len / n) - gap * snap.one();
    (x0, x1.max(x0 + snap.one()))
}

/// Solid columns standing on the bottom, `heights` 0..1 each; any value above zero is at least
/// two pixels high. `hot` is drawn at full strength, the rest a little softer, and every column
/// has a faint ghost of its full height behind it. The size comes from the layout.
pub fn columns(heights: Vec<f32>, hot: Option<usize>, on: Hsla, ghost: Hsla) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let snap = Snap::new(window);
            let n = heights.len();
            let (left, w) = (bounds.origin.x.as_f32(), bounds.size.width.as_f32());
            let top = bounds.origin.y.as_f32();
            let h = bounds.size.height.as_f32();
            let bottom = top + h;
            for (i, v) in heights.iter().enumerate() {
                let (x0, x1) = column_x(snap, left, w, i, n, 2.);
                let r = ((x1 - x0) / 2.).min(1.5);
                snap.rect(window, [x0, top, x1, bottom], [r, r, 0., 0.], ghost);
                if *v > 0. {
                    let tall = (v.clamp(0., 1.) * h).max(2.);
                    let c = if Some(i) == hot {
                        on
                    } else {
                        on.opacity(on.a * 0.62)
                    };
                    snap.rect(window, [x0, bottom - tall, x1, bottom], [r, r, 0., 0.], c);
                }
            }
        },
    )
    .flex_shrink_0()
}

/// The queue: `n` upright bars, the first `hot` solid (downloading), up to `on` half lit
/// (waiting their turn), the rest empty.
pub fn blocks(n: usize, on: usize, hot: usize, solid: Hsla, rest: Hsla) -> Canvas<()> {
    const W: f32 = 10.;
    const H: f32 = 18.;
    const GAP: f32 = 4.;
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let snap = Snap::new(window);
            let o = bounds.origin;
            for i in 0..n {
                let c = if i < hot {
                    solid
                } else if i < on {
                    solid.opacity(solid.a * 0.4)
                } else {
                    rest
                };
                let x0 = o.x.as_f32() + i as f32 * (W + GAP);
                let y0 = o.y.as_f32();
                snap.rect(window, [x0, y0, x0 + W, y0 + H], [3.; 4], c);
            }
        },
    )
    .w(px((n as f32 * (W + GAP) - GAP).max(0.)))
    .h(px(H))
    .flex_shrink_0()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Haves;

    #[test]
    fn the_milestone_scale_moves_on_past_fifty() {
        assert_eq!(mile_bounds(0.), [0, 1, 2, 5, 10, 20, 50]);
        assert_eq!(mile_bounds(49.9), [0, 1, 2, 5, 10, 20, 50]);
        assert_eq!(mile_bounds(50.), [1, 2, 5, 10, 20, 50, 100]);
        assert_eq!(mile_bounds(5000.), [10, 20, 50, 100, 200, 500, 1000]);
        assert_eq!(next_mile(3.4), Some(5));
        assert_eq!(next_mile(1000.), None);
        let f = mile_fracs(3.5, &mile_bounds(3.5));
        assert_eq!(f[..2], [1., 1.]);
        assert!((f[2] - 0.5).abs() < 1e-6);
        assert_eq!(f[3..], [0., 0., 0.]);
    }

    #[test]
    fn lengths_snap_to_whole_device_pixels() {
        // 6.3 px at 125 % would be 7.875 device px: the columns take 8.
        assert!((whole_px(6.3, 1.25) * 1.25 - 8.).abs() < 1e-4);
        assert!((whole_px(7., 1.) - 7.).abs() < 1e-4);
        // Never under two pixels, so a column and a gap always fit.
        assert!((whole_px(0.5, 1.) - 2.).abs() < 1e-4);
    }

    #[test]
    fn cells_average_their_pieces() {
        // Pieces 0..8 of 8: the first four present.
        let h = Haves {
            bits: vec![0xf0],
            pieces: 8,
        };
        assert_eq!(cells_of(&h, 4), vec![1., 1., 0., 0.]);
        assert_eq!(cells_of(&h, 2), vec![1., 0.]);
        // More cells than pieces: every cell still maps to a piece.
        let c = cells_of(&h, 16);
        assert_eq!(c.len(), 16);
        assert!(c[..8].iter().all(|&v| v == 1.));
    }

    #[test]
    fn cells_from_the_left_split_the_last_one() {
        assert_eq!(cells_from_left(0.5, 4), vec![1., 1., 0., 0.]);
        let c = cells_from_left(0.3, 10);
        assert_eq!(c[2], 1.);
        assert!(c[3] < 0.01);
    }

    #[test]
    fn neighbouring_pieces_merge_into_runs() {
        let have = [1, 1, 0, 0, 0, 1, 2, 2, 1];
        assert_eq!(
            runs(&have),
            vec![(0, 2, 1), (2, 5, 0), (5, 6, 1), (6, 8, 2), (8, 9, 1)]
        );
        assert_eq!(runs::<u8>(&[]), vec![]);
        assert_eq!(runs(&[7; 5]), vec![(0, 5, 7)]);
    }

    #[test]
    fn a_whole_map_is_one_run() {
        let h = Haves {
            bits: vec![0xff, 0xff],
            pieces: 16,
        };
        let cells = cells_of(&h, 40);
        let lit: Vec<bool> = cells.iter().map(|&c| c >= 0.5).collect();
        assert_eq!(runs(&lit), vec![(0, 40, true)]);
    }

    #[test]
    fn columns_are_equal_and_on_whole_pixels() {
        let snap = Snap { s: 1.25 };
        let widths: Vec<f32> = (0..24)
            .map(|i| {
                let (a, b) = column_x(snap, 10.3, 141.6, i, 24, 2.);
                // Both edges on device pixels.
                assert!(((a * 1.25) - (a * 1.25).round()).abs() < 1e-3);
                assert!(((b * 1.25) - (b * 1.25).round()).abs() < 1e-3);
                b - a
            })
            .collect();
        assert!(widths.iter().all(|w| (w - widths[0]).abs() < 1e-4));
        // The last one still ends inside the box.
        let (_, end) = column_x(snap, 10.3, 141.6, 23, 24, 2.);
        assert!(end <= 10.3 + 141.6 + 1e-3);
    }

    #[test]
    fn spans_fill_the_box_on_whole_pixels() {
        let snap = Snap { s: 1.25 };
        let (first, _) = span(snap, 27.2, 1116., 0, 53, 4.);
        let (_, last) = span(snap, 27.2, 1116., 52, 53, 4.);
        // The row starts and ends at the box's edges (less the gap at the far end).
        assert!((first - snap.edge(27.2)).abs() < 1e-4);
        assert!((last - (snap.edge(27.2 + 1116.) - 4. / 1.25)).abs() < 1e-4);
        for i in 0..53 {
            let (a, b) = span(snap, 27.2, 1116., i, 53, 4.);
            assert!(((a * 1.25) - (a * 1.25).round()).abs() < 1e-3);
            assert!(((b * 1.25) - (b * 1.25).round()).abs() < 1e-3);
            assert!(b > a);
        }
    }

    #[test]
    fn run_corners_round_only_at_the_track_ends() {
        assert_eq!(ends(true, false, 3.), [3., 0., 0., 3.]);
        assert_eq!(ends(false, true, 3.), [0., 3., 3., 0.]);
        assert_eq!(ends(false, false, 3.), [0.; 4]);
    }
}
