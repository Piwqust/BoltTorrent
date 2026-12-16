//! The trophies (round 15): every award is a thing of its own, drawn as a Lottie animation by
//! `tools/trophies` and bundled as `assets/trophies/<key>.tgs`. A family of steps is one idea
//! carried further (candle, torch, bowl of fire, sun), made of its tier's metal.
//!
//! A trophy rests on its poster frame. It plays one loop when there is a reason (an unlock, a
//! pick, the pointer resting on it) and comes to rest again; with reduced motion it never moves.
//! One not earned yet is the same thing without its colours; a secret one stays under a cloth.
//!
//! The resting pictures are drawn off the main thread, once for each size, and kept. A playing
//! trophy is drawn as it is shown: 1 to 4 ms a frame, and only while it plays.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui_kit::{
    App, Bounds, Corners, Div, Global, ParentElement as _, Pixels, RenderImage, Styled as _,
    Window, canvas, div, prelude::FluentBuilder as _, px,
};

use super::lottie::{self, Lottie};
use crate::{
    api::{Award, AwardState, Tier},
    motion,
};

// `TROPHIES`: every bundled trophy, `(key, .tgs)`, sorted by key (written by build.rs from
// `assets/trophies/`).
include!(concat!(env!("OUT_DIR"), "/trophy_assets.rs"));

/// The covered trophy that stands for a secret not found yet.
const COVERED: &str = "hidden";
/// How much of a trophy not earned yet shows.
const UNEARNED: f32 = 0.42;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Earned,
    Locked,
    /// A secret not earned yet.
    Hidden,
}

impl Shown {
    pub fn of(s: &AwardState) -> Shown {
        if s.earned() {
            Shown::Earned
        } else if s.secret() {
            Shown::Hidden
        } else {
            Shown::Locked
        }
    }
}

/// Where a playing trophy stands: each place has its own running picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// The big one of the gallery's panel.
    Panel,
    Card(Award),
    Toast(u64),
}

/// How long one loop takes.
pub fn length() -> Duration {
    Duration::from_secs_f32(lottie::FRAMES / lottie::FPS * motion::slow())
}

/// A trophy at rest, `w` px wide and high.
pub fn badge(award: Award, shown: Shown, w: f32) -> Div {
    frame(award, shown, w, None)
}

/// A trophy that plays one loop from `since`; None: at rest.
pub fn playing(award: Award, shown: Shown, w: f32, place: Place, since: Option<Instant>) -> Div {
    frame(award, shown, w, Some((place, since)))
}

fn frame(award: Award, shown: Shown, w: f32, play: Option<(Place, Option<Instant>)>) -> Div {
    let key = key(award, shown);
    let grey = shown != Shown::Earned;
    let picture = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, cx| {
            paint(key, grey, bounds, play, window, cx);
        },
    )
    .size_full();
    div()
        .flex_shrink_0()
        .size(px(w))
        .when(grey, |d| d.opacity(UNEARNED))
        .child(picture)
}

fn key(award: Award, shown: Shown) -> &'static str {
    match shown {
        Shown::Hidden => COVERED,
        Shown::Earned | Shown::Locked => award.rule().key,
    }
}

/// The colour of a tier on a dark or a light panel, for its words and dots
/// (`achievements::tier_color`); `None`: single and secret awards.
pub fn tier_hex(t: Option<Tier>, dark: bool) -> u32 {
    match (t, dark) {
        (None, true) => 0x8b8b93,
        (None, false) => 0x75736c,
        (Some(Tier::Bronze), true) => 0xd99a66,
        (Some(Tier::Bronze), false) => 0xa0602f,
        (Some(Tier::Silver), true) => 0xc9ced6,
        (Some(Tier::Silver), false) => 0x7c838d,
        (Some(Tier::Gold), true) => 0xf2c44f,
        (Some(Tier::Gold), false) => 0xa87708,
        (Some(Tier::Platinum), true) => 0xb9d3f2,
        (Some(Tier::Platinum), false) => 0x5c7ea8,
    }
}

// ---- the shelf ------------------------------------------------------------------------------------

/// Something made off the main thread.
enum Made<T> {
    Asked,
    Ready(Arc<T>),
    /// The file could not be read: nothing is drawn (the tests read every bundled one).
    Failed,
}

impl<T> Made<T> {
    fn from(x: Option<T>) -> Self {
        x.map_or(Made::Failed, |x| Made::Ready(Arc::new(x)))
    }

    fn get(&self) -> Option<Arc<T>> {
        match self {
            Made::Ready(x) => Some(x.clone()),
            Made::Asked | Made::Failed => None,
        }
    }
}

/// The trophies read so far, their resting pictures by size, and the running ones.
#[derive(Default)]
struct Shelf {
    read: HashMap<&'static str, Made<Lottie>>,
    stills: HashMap<(&'static str, u32), Made<RenderImage>>,
    /// The picture each place shows now; the next one takes its room in the sprite atlas.
    moving: HashMap<Place, Arc<RenderImage>>,
}

impl Global for Shelf {}

fn find(key: &str) -> Option<&'static [u8]> {
    TROPHIES
        .binary_search_by(|(k, _)| (*k).cmp(key))
        .ok()
        .map(|i| TROPHIES[i].1)
}

fn image(trophy: &Lottie, t: f32, side: u32) -> Option<RenderImage> {
    let buffer = image::RgbaImage::from_raw(side, side, trophy.frame(t, side)?)?;
    Some(RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// The read trophy, or None while it is being read.
fn trophy(key: &'static str, cx: &mut App) -> Option<Arc<Lottie>> {
    if let Some(made) = cx.default_global::<Shelf>().read.get(key) {
        return made.get();
    }
    cx.default_global::<Shelf>().read.insert(key, Made::Asked);
    cx.spawn(async move |cx| {
        let read = cx
            .background_executor()
            .spawn(async move { find(key).and_then(Lottie::read) })
            .await;
        cx.update(|cx| {
            cx.default_global::<Shelf>()
                .read
                .insert(key, Made::from(read));
            cx.refresh_windows();
        });
    })
    .detach();
    None
}

/// The resting picture, or None while it is being drawn.
fn still(key: &'static str, side: u32, cx: &mut App) -> Option<Arc<RenderImage>> {
    if let Some(made) = cx.default_global::<Shelf>().stills.get(&(key, side)) {
        return made.get();
    }
    let trophy = trophy(key, cx)?;
    cx.default_global::<Shelf>()
        .stills
        .insert((key, side), Made::Asked);
    cx.spawn(async move |cx| {
        let drawn = cx
            .background_executor()
            .spawn(async move { image(&trophy, trophy.poster, side) })
            .await;
        cx.update(|cx| {
            cx.default_global::<Shelf>()
                .stills
                .insert((key, side), Made::from(drawn));
            cx.refresh_windows();
        });
    })
    .detach();
    None
}

fn paint(
    key: &'static str,
    grey: bool,
    bounds: Bounds<Pixels>,
    play: Option<(Place, Option<Instant>)>,
    window: &mut Window,
    cx: &mut App,
) {
    let side = (f32::from(bounds.size.width) * window.scale_factor()).round() as u32;
    if side == 0 {
        return;
    }
    // How far through its loop it is, if it plays.
    let at = play
        .and_then(|(_, since)| since)
        .filter(|_| !cx.reduce_motion())
        .map(|since| since.elapsed().as_secs_f32() / length().as_secs_f32())
        .filter(|k| *k < 1.);
    let mut picture = None;
    if let (Some((place, _)), Some(k)) = (play, at) {
        window.request_animation_frame();
        if let Some(trophy) = trophy(key, cx)
            && let Some(now) = image(&trophy, trophy.poster + k * lottie::FRAMES, side)
        {
            let now = Arc::new(now);
            picture = Some(now.clone());
            if let Some(last) = cx.default_global::<Shelf>().moving.insert(place, now) {
                let _ = window.drop_image(last);
            }
        }
    } else if let Some((place, _)) = play
        && let Some(last) = cx.default_global::<Shelf>().moving.remove(&place)
    {
        let _ = window.drop_image(last);
    }
    let picture = picture.or_else(|| still(key, side, cx));
    if let Some(picture) = picture {
        let _ = window.paint_image(bounds, bounds, Corners::default(), picture, 0, grey);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIERS: [Option<Tier>; 5] = [
        None,
        Some(Tier::Bronze),
        Some(Tier::Silver),
        Some(Tier::Gold),
        Some(Tier::Platinum),
    ];

    #[test]
    fn every_tier_has_its_own_colour() {
        for dark in [true, false] {
            let all: std::collections::HashSet<_> =
                TIERS.iter().map(|t| tier_hex(*t, dark)).collect();
            assert_eq!(all.len(), 5);
        }
    }

    /// Every award has a trophy of its own and there is one for the secrets; nothing else is
    /// bundled. Each is read, and each fills a good part of its square at rest and in the loop.
    #[test]
    fn every_award_has_a_trophy_that_draws() {
        let mut keys: Vec<&str> = Award::all().map(|a| a.rule().key).collect();
        keys.push(COVERED);
        keys.sort_unstable();
        let bundled: Vec<&str> = TROPHIES.iter().map(|(k, _)| *k).collect();
        assert_eq!(bundled, keys);
        const SIDE: u32 = 48;
        for key in keys {
            let t = Lottie::read(find(key).unwrap()).unwrap_or_else(|| panic!("{key}: not read"));
            for at in [t.poster, t.poster + 45., t.poster + 90., t.poster + 135.] {
                let px = t.frame(at, SIDE).unwrap();
                let solid = px.as_chunks::<4>().0.iter().filter(|p| p[3] > 200).count();
                let share = solid as f32 / (SIDE * SIDE) as f32;
                assert!(
                    (0.1..0.9).contains(&share),
                    "{key} at {at}: {share} of the square"
                );
            }
        }
    }

    /// The loop closes: from its last frame to its first one a trophy changes no more than it
    /// does between two frames elsewhere (a flash of lightning is a big step anywhere).
    #[test]
    fn every_loop_closes() {
        const SIDE: u32 = 48;
        let step = |a: &[u8], b: &[u8]| {
            let off: u64 = a
                .iter()
                .zip(b)
                .map(|(a, b)| u64::from(a.abs_diff(*b)))
                .sum();
            off as f32 / a.len() as f32
        };
        let check = |key: &str, tgs: &[u8]| {
            let t = Lottie::read(tgs).unwrap();
            let first = t.frame(0., SIDE).unwrap();
            let (mut last, mut usual) = (first.clone(), 0_f32);
            for i in 1..lottie::FRAMES as u32 {
                let now = t.frame(i as f32, SIDE).unwrap();
                usual = usual.max(step(&last, &now));
                last = now;
            }
            let seam = step(&last, &first);
            assert!(
                seam <= usual * 1.3 + 0.5,
                "{key}: the seam {seam}, elsewhere {usual}"
            );
        };
        // 7380 frames: each trophy on a thread of its own.
        std::thread::scope(|s| {
            for (key, tgs) in TROPHIES {
                s.spawn(move || check(key, tgs));
            }
        });
    }

    /// Pictures for `tools/trophies/compare.py`, which holds them against rlottie's:
    /// `BOLTTORRENT_TROPHY_DUMP=<dir> cargo test -p bolttorrent-desktop dump_trophies -- --ignored`.
    #[test]
    #[ignore = "writes pictures for a comparison by hand"]
    fn dump_trophies() {
        let dir = std::path::PathBuf::from(std::env::var("BOLTTORRENT_TROPHY_DUMP").unwrap());
        let mut slowest = (0., "");
        for (key, tgs) in TROPHIES {
            let t = Lottie::read(tgs).unwrap();
            for at in [0, 37, 74, 111, 148] {
                std::fs::write(
                    dir.join(format!("{key}-{at}.bgra")),
                    t.frame(at as f32, 256).unwrap(),
                )
                .unwrap();
            }
            let began = Instant::now();
            for i in 0..36 {
                let _ = t.frame(i as f32 * 5., 168);
            }
            let ms = began.elapsed().as_secs_f32() * 1000. / 36.;
            println!("{key}: {ms:.2} ms a frame at 168 px");
            if ms > slowest.0 {
                slowest = (ms, key);
            }
        }
        println!("slowest: {} {:.2} ms", slowest.1, slowest.0);
    }
}
