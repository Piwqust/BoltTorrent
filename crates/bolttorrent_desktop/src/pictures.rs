//! Pictures of what is in a torrent, taken from its biggest file: the icon of a program, a frame of a film, a photo,
//! the cover of an album. The icon is read out of the program itself (`exe.rs`), the rest is what the system shows
//! for the file (`system.rs`). A file with no picture of its own has none here: the row shows its kind then.
//!
//! One thread takes them, one after another, and goes when there is nothing to do: a drive that sleeps or a slow
//! coder keeps the next picture waiting, never the window. What comes out is as small as its tile on this screen, and
//! nothing is written to the disk.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};

use gpui_kit::{Hsla, RenderImage, Rgba};
use image::{RgbaImage, imageops};

use crate::api::{ContentHint, Torrent};

mod exe;
mod system;

/// A picture for a tile.
#[derive(Clone)]
pub struct Art {
    pub image: Arc<RenderImage>,
    /// It covers the tile; an icon with air around it stands in the middle of one.
    pub covers: bool,
    /// All its colours mixed: on a tile of the same it would be lost.
    pub tone: Hsla,
}

/// So much of a tile an icon with air around it takes.
pub const INSIDE: f32 = 0.7;
/// The thread waits so long for the next one.
const IDLE: Duration = Duration::from_secs(5);

/// Whether the file of a torrent may have a picture: asking for one costs a look at the disk.
pub fn may_have(t: &Torrent) -> bool {
    use ContentHint::*;
    &*t.ending == "exe" || matches!(t.content, Video | Audio | Image | Book) && system::HAS_ANY
}

struct Job {
    path: PathBuf,
    side: u32,
    answer: async_channel::Sender<Option<Small>>,
}

/// A picture as it comes from the thread.
struct Small {
    image: RgbaImage,
    covers: bool,
}

/// Who takes the pictures.
#[derive(Default)]
pub struct Taker(Option<mpsc::Sender<Job>>);

impl Taker {
    /// The picture of the file at `path` for a tile `side` device pixels wide.
    pub fn take(&mut self, path: PathBuf, side: u32) -> impl Future<Output = Option<Art>> + use<> {
        let (answer, got) = async_channel::bounded(1);
        let job = Job { path, side, answer };
        // The thread may have gone home.
        let job = match &self.0 {
            Some(to) => to.send(job).err().map(|e| e.0),
            None => Some(job),
        };
        if let Some(job) = job {
            let (to, jobs) = mpsc::channel();
            let _ = to.send(job);
            let thread = std::thread::Builder::new().name("pictures".into());
            self.0 = thread.spawn(move || work(&jobs)).is_ok().then_some(to);
        }
        async move {
            let small = got.recv().await.ok()??;
            let tone = tone(&small.image);
            Some(Art { image: Arc::new(render(small.image)), covers: small.covers, tone })
        }
    }
}

fn work(jobs: &mpsc::Receiver<Job>) {
    let _system = system::enter();
    while let Ok(job) = jobs.recv_timeout(IDLE) {
        // The window may have gone, or scrolled far away.
        if job.answer.is_closed() {
            continue;
        }
        let small = of_file(&job.path, job.side.clamp(16, 256));
        let _ = job.answer.send_blocking(small);
    }
}

fn of_file(path: &Path, side: u32) -> Option<Small> {
    if system::far(path) {
        return None;
    }
    let program = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    let whole = if program { exe::icon(path, side)? } else { system::thumbnail(path, side)? };
    lay(&whole, side)
}

/// The colours of `p` mixed, each by how much of it is seen.
fn tone(p: &RgbaImage) -> Hsla {
    let mut sum = [0; 4];
    for px in p.pixels() {
        let [r, g, b, a] = px.0.map(u64::from);
        for (sum, v) in sum.iter_mut().zip([r * a, g * a, b * a, a * 255]) {
            *sum += v;
        }
    }
    let [r, g, b, all] = sum.map(|v| v as f32);
    let part = |v: f32| v / all.max(1.);
    Rgba { r: part(r), g: part(g), b: part(b), a: 1. }.into()
}

/// GPUI wants blue first.
fn render(mut image: RgbaImage) -> RenderImage {
    for p in image.pixels_mut() {
        p.0.swap(0, 2);
    }
    RenderImage::new(vec![image::Frame::new(image)])
}

/// `whole` as it lies on a tile of `side`: what fills its own corners, or nearly, covers the tile; anything else is
/// cut free of the air around it and stands inside.
fn lay(whole: &RgbaImage, side: u32) -> Option<Small> {
    let (x, y, w, h) = drawn(whole)?;
    let part = imageops::crop_imm(whole, x, y, w, h).to_image();
    let solid = part.pixels().filter(|p| p.0[3] > 200).count() as f32 / (w * h) as f32;
    let square = w.min(h) as f32 / w.max(h) as f32 > 0.9;
    // A film is wider than it is high and has no air at all.
    let covers = solid > 0.99 || solid > 0.86 && square;
    let (w2, h2) = if covers {
        (side, side)
    } else {
        let most = (side as f32 * INSIDE).round();
        let k = most / w.max(h) as f32;
        (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1))
    };
    // The middle of what is not square.
    let part = if covers && w != h {
        let s = w.min(h);
        imageops::crop_imm(&part, (w - s) / 2, (h - s) / 2, s, s).to_image()
    } else {
        part
    };
    Some(Small { image: smaller(&part, w2, h2), covers })
}

/// The box of what can be seen of `p`; None for an empty picture.
fn drawn(p: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let (mut l, mut t, mut r, mut b) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, px) in p.enumerate_pixels() {
        if px.0[3] > 12 {
            (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
        }
    }
    (l <= r && t <= b).then(|| (l, t, r - l + 1, b - t + 1))
}

/// Another size of it. Colours are weighed by how much of them is seen: the unseen black around an icon would
/// darken its edge.
fn smaller(p: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    if p.dimensions() == (w, h) {
        return p.clone();
    }
    let mut seen = p.clone();
    for px in seen.pixels_mut() {
        let a = u32::from(px.0[3]);
        for c in &mut px.0[..3] {
            *c = ((u32::from(*c) * a + 127) / 255) as u8;
        }
    }
    let mut out = imageops::resize(&seen, w, h, imageops::FilterType::CatmullRom);
    for px in out.pixels_mut() {
        let [r, g, b, a] = px.0;
        px.0 = [unweighed(r, a), unweighed(g, a), unweighed(b, a), a];
    }
    out
}

/// A colour as it is, out of one weighed by `a`, how much of it is seen.
fn unweighed(c: u8, a: u8) -> u8 {
    let (c, a) = (u32::from(c), u32::from(a));
    (c * 255 + a / 2).checked_div(a).map_or(0, |c| c.min(255) as u8)
}

/// Another torrent of the list that is the same program, of the others that have a picture: a disk image for a Mac
/// has none on any system, and the installer beside it does.
pub fn twin<'a>(t: &Torrent, all: &'a [Torrent]) -> Option<&'a Torrent> {
    if !["dmg", "pkg"].contains(&&*t.ending) {
        return None;
    }
    let name = words(&t.name);
    if name.iter().map(String::len).sum::<usize>() < 4 {
        return None;
    }
    all.iter().find(|x| &*x.ending == "exe" && !crate::views::list::sort::comes(x) && words(&x.name) == name)
}

/// The words of a file's name before its version: "resolume-arena-7-29-0-setup.exe" is resolume, arena.
fn words(name: &str) -> Vec<String> {
    const ANY: [&str; 14] = [
        "setup", "install", "installer", "portable", "win", "windows", "mac", "macos", "osx", "universal", "repack", "by",
        "exe", "dmg",
    ];
    let mut out = Vec::new();
    for w in name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if w.chars().any(|c| c.is_ascii_digit()) {
            break;
        }
        let w = w.to_lowercase();
        if !ANY.contains(&w.as_str()) {
            out.push(w);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::{Kind, StateName}, views::list::sort::tests::torrent};

    fn filled(w: u32, h: u32, of: impl Fn(u32, u32) -> [u8; 4]) -> RgbaImage {
        RgbaImage::from_fn(w, h, |x, y| image::Rgba(of(x, y)))
    }

    #[test]
    fn an_icon_with_air_stands_inside_and_a_photo_covers_the_tile() {
        // A disc in the middle of a lot of nothing.
        let disc = filled(256, 256, |x, y| {
            let (dx, dy) = (x as f32 - 128., y as f32 - 128.);
            [200, 40, 40, if dx * dx + dy * dy < 60. * 60. { 255 } else { 0 }]
        });
        let small = lay(&disc, 48).unwrap();
        assert!(!small.covers);
        assert_eq!(small.image.dimensions(), (34, 34), "the air is cut off");
        // Its edge has its own colour, not a darker one.
        assert!(small.image.pixels().filter(|p| p.0[3] > 20).all(|p| p.0[0] > 180), "no dark fringe");
        let red = tone(&small.image).to_rgb();
        assert!((red.r - 200. / 255.).abs() < 0.02 && (red.g - 40. / 255.).abs() < 0.02, "the air has no say: {red:?}");
        // A rounded square is a tile itself.
        let round = filled(256, 256, |x, y| {
            let far = |v: u32| (40. - (v as f32).min(255. - v as f32)).max(0.);
            [20, 90, 200, if far(x).hypot(far(y)) < 40. { 255 } else { 0 }]
        });
        let small = lay(&round, 48).unwrap();
        assert!(small.covers && small.image.dimensions() == (48, 48));
        // A film: its middle.
        let film = filled(96, 54, |x, _| [if (21..75).contains(&x) { 255 } else { 0 }, 0, 0, 255]);
        let small = lay(&film, 48).unwrap();
        assert!(small.covers && small.image.pixels().all(|p| p.0[0] > 200));
        assert!(lay(&filled(32, 32, |_, _| [9, 9, 9, 0]), 48).is_none(), "nothing to see");
    }

    #[test]
    fn a_disk_image_takes_the_picture_of_its_program() {
        let of = |name: &str, ending: &str| {
            let mut t = torrent(name, Kind::Air, StateName::Seeding);
            t.ending = ending.into();
            t
        };
        let all = [
            of("resolume-arena-7-29-0-anglebird-setup.exe", "exe"),
            of("resolume-avenue-7-29-0.exe", "exe"),
            of("touchdesigner-2025-33550-anglebird-setup.exe", "exe"),
        ];
        let twin_of = |name: &str| twin(&of(name, "dmg"), &all).map(|t| t.name.clone());
        assert_eq!(twin_of("resolume-arena-7.29.0-anglebird.dmg"), Some(all[0].name.clone()));
        assert_eq!(twin_of("touchdesigner-2025-33230-repack-by-anglebird.dmg"), Some(all[2].name.clone()));
        assert_eq!(twin_of("Resolume Arena.dmg"), Some(all[0].name.clone()));
        assert_eq!(twin_of("ableton-live-12.dmg"), None);
        assert_eq!(twin_of("12.dmg"), None, "a name that says nothing");
        assert!(twin(&of("resolume-arena.iso", "iso"), &all).is_none());
    }

    #[test]
    fn a_file_that_is_gone_has_no_picture_and_the_next_one_is_still_taken() {
        let mut taker = Taker::default();
        for _ in 0..2 {
            let got = futures::executor::block_on(taker.take("C:/no/such/file.exe".into(), 48));
            assert!(got.is_none());
        }
    }

    /// What the pictures of real files look like: `BT_PICTURES=<folder>` in the environment, `--ignored`. They are
    /// written beside each other into the folder of the tests.
    #[test]
    #[ignore = "a look at the files of this computer"]
    fn pictures_of_a_folder() {
        let folder = std::env::var("BT_PICTURES").expect("BT_PICTURES names a folder");
        let to = std::env::temp_dir().join("bolttorrent-pictures");
        std::fs::create_dir_all(&to).unwrap();
        let _system = system::enter();
        for file in std::fs::read_dir(folder).unwrap().flatten() {
            let at = std::time::Instant::now();
            let got = of_file(&file.path(), 128);
            let what = got.as_ref().map(|s| (s.image.dimensions(), s.covers));
            println!("{:?}: {what:?} in {:?}", file.file_name(), at.elapsed());
            if let Some(s) = got {
                s.image.save(to.join(format!("{}.png", file.file_name().to_string_lossy()))).unwrap();
            }
        }
    }
}
