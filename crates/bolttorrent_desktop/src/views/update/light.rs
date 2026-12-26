//! The light that wipes the old version away (`super::wipe`): a broad, soft band that rises through the window, from mint
//! through lime and lemon to gold. The window is seen through it as through thick glass: it blurs, parts before the band and
//! closes behind it, and is another one there. GPUI has no shaders of our own, so all this is painted here for each frame,
//! by several threads, into one picture of half the window's size: nothing in it is sharp. What is costly, the noise, is
//! asked for on a grid and drawn between its points.

/// How far the band reaches before its middle and behind it, in heights of the window.
const AHEAD: f32 = 0.78;
const BEHIND: f32 = 0.92;
/// Its middle is this uneven, up and down.
const UNEVEN: f32 = 0.17;
/// How far the glass bends what is behind it.
const LENS: f32 = 0.36;

/// A picture: rows from the top, blue first.
pub struct Picture {
    pub px: Vec<u8>,
    pub w: usize,
    pub h: usize,
}

/// A window behind glass: as it is, blurred, and blurred so that no word can be read.
pub struct Glass([Picture; 3]);

type Rgb = [f32; 3];
/// From the front to the tail. On paper it goes out in gold; in the dark thin gold would be mud, and it goes out as it
/// came, in green and in the blue of the sea.
const DAY: [(f32, Rgb); 8] = [
    (0.00, [60., 200., 220.]),
    (0.15, [40., 226., 168.]),
    (0.30, [118., 238., 66.]),
    (0.45, [198., 246., 0.]),
    (0.58, [240., 246., 22.]),
    (0.74, [255., 214., 30.]),
    (0.88, [255., 170., 62.]),
    (1.00, [255., 138., 120.]),
];
const NIGHT: [(f32, Rgb); 8] = [
    (0.00, [0., 104., 196.]),
    (0.14, [0., 176., 176.]),
    (0.29, [52., 226., 96.]),
    (0.43, [178., 244., 0.]),
    (0.56, [242., 250., 40.]),
    (0.70, [196., 244., 0.]),
    (0.85, [40., 214., 104.]),
    (1.00, [0., 140., 186.]),
];

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Softer at both ends than `smooth`.
fn soft(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * x * (x * (6. * x - 15.) + 10.)
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    smooth((x - a) / (b - a))
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

fn blend(a: Rgb, b: Rgb, k: f32) -> Rgb {
    [mix(a[0], b[0], k), mix(a[1], b[1], k), mix(a[2], b[2], k)]
}

fn byte(v: f32) -> u8 {
    (v + 0.5).clamp(0., 255.) as u8
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    ((h ^ (h >> 15)) >> 8) as f32 / 16_777_215.
}

/// Smooth noise, -1 to 1.
fn noise(x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (soft(x - x0), soft(y - y0));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let row = |iy| mix(hash(ix, iy), hash(ix + 1, iy), fx);
    mix(row(iy), row(iy + 1), fy) * 2. - 1.
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(2).clamp(1, 8)
}

/// Fills `rows` of `len` things each, by several threads: `fill` is told which row it has.
fn by_rows<T: Send>(rows: &mut [T], len: usize, fill: impl Fn(usize, &mut [T]) + Sync) {
    let many = (rows.len() / len.max(1)).div_ceil(threads()).max(1);
    std::thread::scope(|s| {
        for (n, part) in rows.chunks_mut(many * len).enumerate() {
            let fill = &fill;
            s.spawn(move || {
                for (i, row) in part.chunks_mut(len).enumerate() {
                    fill(n * many + i, row);
                }
            });
        }
    });
}

// Only Windows leaves a window to take a picture of.
#[cfg_attr(not(windows), allow(dead_code))]
impl Picture {
    /// `w` by `h`, each pixel the middle of those that lie under it.
    pub fn less(&self, w: usize, h: usize) -> Picture {
        let (w, h) = (w.min(self.w).max(1), h.min(self.h).max(1));
        let mut px = vec![0; w * h * 4];
        by_rows(&mut px, w * 4, |y, line| {
            let rows = y * self.h / h..((y + 1) * self.h / h).max(y * self.h / h + 1);
            for (x, to) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let cols = x * self.w / w..((x + 1) * self.w / w).max(x * self.w / w + 1);
                let mut sum = [0_u32; 4];
                for row in rows.clone() {
                    for from in self.px[(row * self.w + cols.start) * 4..(row * self.w + cols.end) * 4].as_chunks::<4>().0 {
                        (0..4).for_each(|n| sum[n] += u32::from(from[n]));
                    }
                }
                let many = (rows.len() * cols.len()) as u32;
                *to = sum.map(|v| (v / many) as u8);
            }
        });
        Picture { px, w, h }
    }

    /// Lying on its side: a row of it is a column of this one.
    fn turned(&self) -> Picture {
        let mut px = vec![0; self.px.len()];
        by_rows(&mut px, self.h * 4, |x, line| {
            for (y, to) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let at = (y * self.w + x) * 4;
                to.copy_from_slice(&self.px[at..at + 4]);
            }
        });
        Picture { px, w: self.h, h: self.w }
    }

    /// Each row blurred: the middle of `2 * by + 1` pixels, three times over, which is as good as round.
    fn smeared(&self, by: usize) -> Picture {
        let mut px = self.px.clone();
        let w = self.w;
        by_rows(&mut px, w * 4, |_, line| {
            let mut was = line.to_vec();
            for _ in 0..3 {
                for n in 0..4 {
                    let at = |i: isize| u32::from(was[i.clamp(0, w as isize - 1) as usize * 4 + n]);
                    let by = by as isize;
                    let mut sum: u32 = (-by..=by).map(at).sum();
                    for x in 0..w as isize {
                        line[x as usize * 4 + n] = (sum / (2 * by as u32 + 1)) as u8;
                        sum = sum + at(x + by + 1) - at(x - by);
                    }
                }
                was.copy_from_slice(line);
            }
        });
        Picture { px, w, h: self.h }
    }

    fn blurred(&self, by: usize) -> Picture {
        self.smeared(by).turned().smeared(by).turned()
    }

    /// What it shows at a place between its pixels.
    fn seen(&self, x: f32, y: f32) -> Rgb {
        let (x, y) = (x.clamp(0., self.w as f32 - 1.001), y.clamp(0., self.h as f32 - 1.001));
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let i = (iy * self.w + ix) * 4;
        let (up, down) = (&self.px[i..i + 8], &self.px[i + self.w * 4..i + self.w * 4 + 8]);
        let c = |n: usize| {
            let row = |r: &[u8]| mix(f32::from(r[n]), f32::from(r[n + 4]), fx);
            mix(row(up), row(down), fy)
        };
        [c(2), c(1), c(0)]
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Glass {
    /// `of` a window, `w` by `h`: as big as the light will be painted.
    pub fn of(of: &Picture, w: usize, h: usize) -> Option<Self> {
        if of.w < 2 || of.h < 2 || of.px.len() != of.w * of.h * 4 {
            return None;
        }
        let clear = of.less(w.max(2), h.max(2));
        let by = |share: f32| ((clear.h as f32 * share) as usize).max(1);
        let (some, much) = (clear.blurred(by(0.0036)), clear.blurred(by(0.013)));
        Some(Self([clear, some, much]))
    }

    /// `blur`: 0 as it is, 2 the most. The place in parts of its height.
    fn seen(&self, x: f32, y: f32, blur: f32) -> Rgb {
        let (x, y) = (x * self.0[0].h as f32 - 0.5, y * self.0[0].h as f32 - 0.5);
        let blur = blur.clamp(0., 1.999);
        let at = blur as usize;
        blend(self.0[at].seen(x, y), self.0[at + 1].seen(x, y), blur - at as f32)
    }
}

/// The light at a place: how far its middle runs ahead there, how its colours are drawn, and how the glass leans.
#[derive(Clone, Copy, Default)]
struct Point {
    ahead: f32,
    hue: f32,
    lean: f32,
}

/// Points of the grid from the foot of the window to its top, and threads of the silk to one height of it.
const FINE: usize = 48;
const THREADS: usize = 720;

/// The light at one moment.
pub struct Light {
    /// Of the whole way, 0 to 1.
    t: f32,
    /// Where its middle stands, in heights from the foot of the window.
    middle: f32,
    /// The grid: so many points in a row and in a column.
    grid: (usize, usize),
    of: Vec<Point>,
    silk: Vec<f32>,
}

impl Light {
    /// When `t` of its time has gone (0 to 1), in a window `wide` times as wide as it is high.
    pub fn at(t: f32, wide: f32) -> Self {
        let k = 0.38 * t + 0.62 * smooth(t);
        let from = -AHEAD * 0.93 - UNEVEN * 0.4;
        let middle = from + (1. + BEHIND * 0.93 + UNEVEN * 0.4 - from) * k;
        let time = t * 1.6;
        let silk = (0..(wide * THREADS as f32) as usize + 3)
            .map(|i| {
                let x = i as f32 / THREADS as f32;
                noise(x * 7. + 2., time * 0.9) * 0.22 + noise(x * 38. + 5., time * 1.4) * 0.36 + noise(x * 140., time * 2.) * 0.42
            })
            .collect();
        let grid = ((FINE as f32 * wide).ceil() as usize + 2, FINE + 2);
        let mut of = vec![Point::default(); grid.0 * grid.1];
        for (i, p) in of.iter_mut().enumerate() {
            let (x, up) = ((i % grid.0) as f32 / FINE as f32, 1. - (i / grid.0) as f32 / FINE as f32);
            // It rises in the middle first, and leans as it goes.
            let dome = 1. - (2. * x / wide - 1.).powi(2);
            let sway = noise(x * 0.85 + 3.1, time * 0.8) * 0.7 + noise(x * 1.9 + 7.7, time * 1.1 + up * 0.6) * 0.3;
            *p = Point {
                ahead: UNEVEN * (0.45 * (dome - 0.6) + 0.75 * sway),
                hue: noise(x * 0.9 + 11.3, up * 0.9 - time * 0.9) * 0.7 + noise(x * 2.1 + 1.9, up * 1.8 - time * 1.3) * 0.3,
                lean: noise(x * 2.3 + 5.7, up * 2.6 - time * 1.2),
            };
        }
        Self { t, middle, grid, of, silk }
    }

    /// At a place in heights of the window, from its left upper corner.
    fn point(&self, x: f32, y: f32) -> Point {
        let (x, y) = (x * FINE as f32, y * FINE as f32);
        let (i, j) = ((x as usize).min(self.grid.0 - 2), (y as usize).min(self.grid.1 - 2));
        let (fx, fy) = (x - i as f32, y - j as f32);
        let at = j * self.grid.0 + i;
        let (up, down) = (&self.of[at..at + 2], &self.of[at + self.grid.0..at + self.grid.0 + 2]);
        let of = |f: fn(&Point) -> f32| mix(mix(f(&up[0]), f(&up[1]), fx), mix(f(&down[0]), f(&down[1]), fx), fy);
        Point { ahead: of(|p| p.ahead), hue: of(|p| p.hue), lean: of(|p| p.lean) }
    }

    /// The thread of the silk so many heights of the window from its left edge.
    fn thread(&self, x: f32) -> f32 {
        let x = x * THREADS as f32;
        let i = (x as usize).min(self.silk.len() - 2);
        mix(self.silk[i], self.silk[i + 1], (x - i as f32).min(1.))
    }

    /// Above this part of the window's height the old one stands, under it the new one. The light hides both there.
    pub fn seam(&self) -> f32 {
        (1. - self.middle).clamp(0., 1.)
    }

    /// The light, `w` by `h`, with the window behind its glass; blue first, as GPUI wants it. `old`: the window that is
    /// wiped away, else its bare `ground`; `new`: the one that comes, where there is a picture of it.
    pub fn paint(&self, w: usize, h: usize, old: Option<&Glass>, new: Option<&Glass>, ground: [u8; 3], night: bool) -> Vec<u8> {
        let mut out = vec![0; w * h * 4];
        if w < 2 || h < 2 {
            return out;
        }
        let high = h as f32;
        let ground = ground.map(f32::from);
        // All of the window goes soft for as long as the light is in it.
        let hush = step(0.02, 0.26, self.t) * (1. - step(0.72, 0.98, self.t));
        let ramp: Vec<Rgb> = (0..512).map(|i| hue(if night { &NIGHT } else { &DAY }, i as f32 / 511.)).collect();
        by_rows(&mut out, w * 4, |y, line| {
            let (down, up) = ((y as f32 + 0.5) / high, 1. - (y as f32 + 0.5) / high);
            for (x, px) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let across = (x as f32 + 0.5) / high;
                let p = self.point(across, down);
                // How far behind the middle of the light this place is; before it, less than 0.
                let s = self.middle + p.ahead - up;
                let near = |by: f32| {
                    let k = (1. - (s / by).powi(2)).max(0.);
                    k * k
                };
                let d = if s < 0. { -s / AHEAD } else { s / BEHIND };
                let light = 1. - soft((d - 0.06) / 0.94);
                // The window behind the glass.
                let blur = hush * 0.75 + near(0.62) * 1.5;
                let glass = step(0., 0.45, blur);
                let lens = near(0.60);
                let sx = across + p.lean * lens * 0.016;
                let sy = down - s * lens * LENS;
                let turned = step(-0.045, 0.045, s);
                let was = || old.map_or(ground, |g| g.seen(sx, sy, blur));
                let (page, page_a) = match new {
                    Some(new) if turned >= 1. => (new.seen(sx, sy, blur), glass),
                    Some(new) if turned > 0. => (blend(was(), new.seen(sx, sy, blur), turned), 1.),
                    Some(_) => (was(), glass),
                    None => (was(), if old.is_some() { glass * (1. - turned) } else { 1. - turned }),
                };
                // Its colour, with the sheen of silk drawn the way it goes.
                let silk = self.thread(across);
                let at = 0.47 + s * 0.50 + p.hue * 0.21 + (self.t - 0.5) * 0.10 + silk * 0.014;
                let mut c = ramp[(at.clamp(0., 1.) * 511.) as usize];
                let sheen = 1. + silk * 0.070;
                c = blend(c.map(|v| v * sheen), [252., 255., 206.], near(0.26) * 0.30);
                let light = light * if night { 1. } else { 0.96 };
                let all = light + page_a * (1. - light);
                if all < 0.002 {
                    continue;
                }
                // Less than a shade of grain: a gradient this wide would show its steps.
                let grain = (hash(x as i32, y as i32) - 0.5) * 1.6;
                let c = [0, 1, 2].map(|n| (c[n] * light + page[n] * page_a * (1. - light)) / all + grain);
                *px = [byte(c[2]), byte(c[1]), byte(c[0]), byte(all * 255.)];
            }
        });
        out
    }
}

fn hue(of: &[(f32, Rgb)], at: f32) -> Rgb {
    let i = of.iter().rposition(|s| s.0 <= at).unwrap_or(0).min(of.len() - 2);
    let ((a, from), (b, to)) = (of[i], of[i + 1]);
    // Mixed in linear light, or the middle between two hues is dull.
    let k = (at - a) / (b - a);
    std::array::from_fn(|n| mix(from[n].powf(2.2), to[n].powf(2.2), k).powf(1. / 2.2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(w: usize, h: usize, of: [u8; 3]) -> Glass {
        Glass::of(&Picture { px: [of[0], of[1], of[2], 255].repeat(w * h), w, h }, w / 2, h / 2).unwrap()
    }

    /// Blue, green, red and how much it hides, at a place.
    fn at(px: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
        px[(y * w + x) * 4..][..4].try_into().unwrap()
    }

    #[test]
    fn it_begins_with_the_old_window_and_ends_with_the_new_one() {
        let (old, new) = (plain(320, 200, [90, 0, 0]), plain(320, 200, [0, 0, 90]));
        let (w, h) = (160, 100);
        for night in [true, false] {
            let paint = |t| Light::at(t, 1.6).paint(w, h, Some(&old), Some(&new), [0; 3], night);
            for (t, seam) in [(0., 1.), (1., 0.)] {
                assert_eq!(Light::at(t, 1.6).seam(), seam);
                let most = paint(t).as_chunks::<4>().0.iter().map(|p| p[3]).max().unwrap();
                assert!(most < 12, "nothing jumps when it comes or goes: {most}");
            }
            // On its way: the old one above, the new one below, and no hole where one ends and the other begins.
            let half = paint(0.5);
            let seam = (Light::at(0.5, 1.6).seam() * h as f32) as usize;
            for x in [2, w / 2, w - 3] {
                for y in seam.saturating_sub(12)..(seam + 12).min(h) {
                    assert!(at(&half, w, x, y)[3] > 250, "{x} {y}");
                }
            }
        }
    }

    #[test]
    fn without_a_picture_of_the_new_window_it_is_seen_as_it_is() {
        let px = Light::at(0.93, 1.6).paint(160, 100, None, None, [30; 3], true);
        assert!(at(&px, 160, 80, 97)[3] < 12, "the light has left the foot of the window");
        let px = Light::at(0.05, 1.6).paint(160, 100, None, None, [30, 31, 32], true);
        let [b, g, r, a] = at(&px, 160, 80, 2);
        assert_eq!(a, 255);
        assert!(b.abs_diff(32) < 3 && g.abs_diff(31) < 3 && r.abs_diff(30) < 3, "the ground: {r} {g} {b}");
    }

    /// Painted in whole points it is a little wider than the window, or a little narrower.
    #[test]
    fn a_picture_wider_than_the_window_has_a_thread_for_its_last_point() {
        let light = Light::at(0.4, 1.6);
        assert!(light.thread(1.6).is_finite());
        assert_eq!(light.thread(1.7), light.thread(9.), "the last one goes on");
        assert_eq!(light.paint(170, 100, None, None, [0; 3], true).len(), 170 * 100 * 4);
    }

    #[test]
    fn a_blur_keeps_what_is_even() {
        let p = Picture { px: [10, 200, 30, 255].repeat(40 * 25), w: 40, h: 25 };
        assert!(p.blurred(3).px.as_chunks::<4>().0.iter().all(|c| *c == [10, 200, 30, 255]));
        let less = p.less(13, 9);
        assert_eq!((less.w, less.h, less.px.len()), (13, 9, 13 * 9 * 4));
        assert!(less.px.as_chunks::<4>().0.iter().all(|c| *c == [10, 200, 30, 255]));
    }
}
