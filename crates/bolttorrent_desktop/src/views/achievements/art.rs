//! The trophies (round 15): every award is a thing of its own, drawn as a Lottie animation by
//! `tools/trophies` and bundled as `assets/trophies/<key>.tgs`. A family of steps is one idea
//! carried further (candle, torch, bowl of fire, sun), made of its tier's metal.
//!
//! It is drawn in up to three acts, three seconds each: how it comes (`<key>_in.tgs`), a calm loop in
//! which it lives after that (`<key>.tgs`), and what it does when it is touched (`<key>_play.tgs`,
//! round 44; `_play2`, `_play3`, … where it knows more than one thing to do, round 46). `play` says which of
//! them is on when, `stage` who plays and why. A trophy at rest
//! stands on the first frame of the calm loop, the very picture its entrance ends with and its play
//! begins and ends with; with reduced motion it never moves. One not earned yet is the same thing
//! without its colours; a secret one stays under its cloth.
//!
//! All of it is drawn off the main thread: the resting pictures once for each size, the frames of a
//! playing trophy a few ahead of their time. A big one takes 3 to 9 ms a frame, and only while it
//! plays. The gallery's pictures are put away a while after it closes.

use std::{collections::HashMap, sync::Arc, time::Instant};

use gpui_kit::{
    App, Bounds, Corners, Div, EntityId, Global, ParentElement as _, Pixels, RenderImage, Styled as _,
    Window, canvas, div, prelude::FluentBuilder as _, px,
};

use super::{
    lottie::Lottie,
    play::{ACT, Act, Play, Pose},
};
use crate::api::{Award, AwardState, Tier};

// `TROPHIES`: every bundled trophy, `(key, .tgs)`, sorted by key (written by build.rs from
// `assets/trophies/`).
include!(concat!(env!("OUT_DIR"), "/trophy_assets.rs"));

/// The covered trophy that stands for a secret not found yet.
const COVERED: &str = "hidden";
/// How much of a trophy not earned yet shows; the cloth over a secret keeps its colour.
const UNEARNED: f32 = 0.42;
const VEILED: f32 = 0.62;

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
    /// A step of a family, under the big one.
    Step(Award),
    /// One of the nearest, over the paths.
    Near(Award),
    Toast(u64),
    /// The card over the cup in the status bar.
    Cup,
    /// The big one of Statistics, by the page it is on (two windows may show the page), and one
    /// in the row beside it.
    Latest(EntityId),
    Shelf(Award),
}

impl Place {
    fn room(self) -> Room {
        match self {
            Place::Panel | Place::Card(_) | Place::Step(_) | Place::Near(_) => Room::Gallery,
            Place::Latest(_) | Place::Shelf(_) => Room::Stats,
            Place::Toast(_) | Place::Cup => Room::Anywhere,
        }
    }

    /// One at a time and big: its own frame is its resting picture.
    fn alone(self) -> bool {
        matches!(self, Place::Panel | Place::Latest(_))
    }

    /// It lives for as long as its page is open: its calm loop is drawn once and kept (`Tape`).
    /// A frame takes ten times less to unpack than to draw, a loop 180 px wide about 7 MB.
    fn stays(self) -> bool {
        matches!(self, Place::Latest(_))
    }
}

/// Whose pictures they are: a room that nobody is in any more puts its own away (`put_away`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Room {
    Gallery,
    Stats,
    /// Those of the toasts and of the cup: a few, and kept.
    Anywhere,
}

/// A play at one of its ticks: what a place shows now, and what comes after it.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    play: Play,
    tick: u32,
    /// The calm loop goes at thirty frames a second (`Play::eased`).
    eased: bool,
}

impl Frame {
    /// None: the play is over.
    pub fn of(play: &Play, now: Instant) -> Option<Frame> {
        Some(Frame {
            play: *play,
            tick: play.tick(now)?,
            eased: false,
        })
    }

    pub fn eased(play: &Play, now: Instant) -> Option<Frame> {
        Some(Frame {
            play: *play,
            tick: play.eased(play.tick(now)?),
            eased: true,
        })
    }

    pub fn tick(&self) -> u32 {
        self.tick
    }

    fn pose(&self) -> Pose {
        self.play.pose(self.tick)
    }

    #[cfg(test)]
    pub fn act(&self) -> Act {
        self.pose().act
    }

    /// The ticks to be drawn by now: this one and a few after it.
    fn soon(&self) -> impl Iterator<Item = u32> {
        let (play, eased) = (self.play, self.eased);
        (self.tick..=self.tick + AHEAD).filter(move |t| !eased || play.eased(*t) == *t)
    }
}

/// How many things it can do when it is touched.
pub fn plays(award: Award, shown: Shown) -> u8 {
    let key = key(award, shown);
    (0..).take_while(|n| !file(key, Act::Play(*n)).is_empty()).count() as u8
}

/// A trophy at rest, `w` px wide and high.
pub fn badge(award: Award, shown: Shown, w: f32) -> Div {
    let (key, look) = (key(award, shown), Look::of(shown));
    layer(key, look, w, None, true)
}

/// A trophy at a frame of its `Play`; None: at rest.
pub fn playing(award: Award, shown: Shown, w: f32, place: Place, frame: Option<Frame>) -> Div {
    let (key, look) = (key(award, shown), Look::of(shown));
    layer(key, look, w, Some((place, frame)), true)
}

/// `playing`, for one who asks for the frames himself (`stage`).
pub fn still_or(award: Award, shown: Shown, w: f32, place: Place, frame: Option<Frame>) -> Div {
    let (key, look) = (key(award, shown), Look::of(shown));
    layer(key, look, w, Some((place, frame)), false)
}

/// A trophy on its way: in its colours as high as it has come (`level`, 0 to 1), the rest of it
/// in the shade. The very top stays there until it is earned. As with `still_or`, the frames are
/// asked for by the caller.
pub fn rising(award: Award, level: f32, w: f32, place: Place, frame: Option<Frame>) -> Div {
    let key = key(award, Shown::Earned);
    // A trophy fills its square but for a narrow edge.
    let lit = (w * (EDGE + (1. - 2. * EDGE) * level.clamp(0., NEARLY))).round();
    let lit = if level > 0. { lit } else { 0. };
    let part = |look: Look| layer(key, look, w, Some((place, frame)), false).absolute().left_0();
    div()
        .relative()
        .flex_shrink_0()
        .size(px(w))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(w - lit))
                .overflow_hidden()
                .child(part(Look::SHADE).top_0()),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(px(lit))
                .overflow_hidden()
                .child(part(Look::of(Shown::Earned)).bottom_0()),
        )
}

/// The empty edge round a trophy, as a share of its square, and how high one not earned yet may
/// come at most.
const EDGE: f32 = 0.08;
const NEARLY: f32 = 0.8;

/// How a picture is laid on the page.
#[derive(Clone, Copy)]
struct Look {
    grey: bool,
    seen: f32,
}

impl Look {
    /// The part of a trophy on its way that is not reached yet: its own colours, far from the
    /// light.
    const SHADE: Look = Look {
        grey: false,
        seen: 0.3,
    };

    fn of(shown: Shown) -> Look {
        let (grey, seen) = match shown {
            Shown::Earned => (false, 1.),
            Shown::Locked => (true, UNEARNED),
            Shown::Hidden => (false, VEILED),
        };
        Look { grey, seen }
    }
}

/// `asks`: a frame of a play asks for the next one.
fn layer(
    key: &'static str,
    look: Look,
    w: f32,
    play: Option<(Place, Option<Frame>)>,
    asks: bool,
) -> Div {
    let picture = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, cx| {
            if asks && !cx.reduce_motion() && play.is_some_and(|(_, frame)| frame.is_some()) && near(bounds, window) {
                window.request_animation_frame();
            }
            paint(key, look.grey, bounds, play, window, cx);
        },
    )
    .size_full();
    div()
        .flex_shrink_0()
        .size(px(w))
        .when(look.seen < 1., |d| d.opacity(look.seen))
        .child(picture)
}

/// The trophy that stands there: all the secrets share one.
pub fn key(award: Award, shown: Shown) -> &'static str {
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

/// How many frames ahead of the one shown are drawn: a big one takes up to 10 ms, and they are
/// drawn side by side.
const AHEAD: u32 = 4;

/// The resting pictures by size, the running trophies, and the files read for those.
#[derive(Default)]
struct Shelf {
    stills: HashMap<Still, Made<RenderImage>>,
    running: HashMap<Place, Running>,
    read: HashMap<&'static str, Made<Lottie>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Still {
    key: &'static str,
    side: u32,
    /// Whoever it was made for.
    room: Room,
}

/// A trophy that plays in one place.
struct Running {
    key: &'static str,
    side: u32,
    /// The play it shows: when it was made.
    born: Option<Instant>,
    /// The frame shown now; it stays until a later one is there, so the place is never empty.
    shown: Option<Drawn>,
    /// Frames drawn ahead of their time, and those being drawn.
    ready: Vec<Drawn>,
    asked: Vec<(u32, Pose)>,
    /// Nothing else would draw the window again when a frame comes.
    waits: bool,
    /// The files it draws from now.
    files: Vec<&'static str>,
    /// The frames of the calm loop drawn so far (`Place::stays`).
    tape: Tape,
}

impl Running {
    fn new(key: &'static str, side: u32, born: Option<Instant>) -> Running {
        Running {
            key,
            side,
            born,
            shown: None,
            ready: Vec::new(),
            asked: Vec::new(),
            waits: false,
            files: Vec::new(),
            tape: Tape::default(),
        }
    }
}

/// A calm loop, each frame of it folded small and laid after the last one. Every other frame: the
/// loop goes at thirty a second.
#[derive(Default)]
struct Tape {
    bytes: Vec<u8>,
    /// Where a frame is, by its number in the loop.
    at: HashMap<u32, std::ops::Range<usize>>,
}

impl Tape {
    /// It grows by this much: a loop is 3 to 7 MB, and doubling would waste as much again.
    const STEP: usize = 1 << 20;

    fn keeps(pose: Pose) -> bool {
        pose.act == Act::Calm && pose.at.is_multiple_of(2)
    }

    fn add(&mut self, frame: u32, packed: &[u8]) {
        if self.at.contains_key(&frame) {
            return;
        }
        if self.bytes.capacity() - self.bytes.len() < packed.len() {
            self.bytes.reserve_exact(packed.len().max(Self::STEP));
        }
        let from = self.bytes.len();
        self.bytes.extend_from_slice(packed);
        self.at.insert(frame, from..self.bytes.len());
    }

    fn frame(&self, pose: Pose) -> Option<Vec<u8>> {
        let at = self.at.get(&pose.at).filter(|_| pose.act == Act::Calm)?;
        Some(self.bytes[at.clone()].to_vec())
    }

    fn full(&self) -> bool {
        self.at.len() == ACT as usize / 2
    }
}

fn fold(picture: &RenderImage) -> Option<Vec<u8>> {
    use std::io::Write as _;
    let mut out = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    out.write_all(picture.as_bytes(0)?).ok()?;
    out.finish().ok()
}

fn unfold(packed: &[u8], side: u32) -> Option<RenderImage> {
    use std::io::Read as _;
    let mut bytes = Vec::with_capacity(side as usize * side as usize * 4);
    flate2::read::DeflateDecoder::new(packed).read_to_end(&mut bytes).ok()?;
    render(bytes, side)
}

#[derive(Clone)]
struct Drawn {
    tick: u32,
    pose: Pose,
    picture: Arc<RenderImage>,
}

impl Global for Shelf {}

impl Shelf {
    /// Lets go of the files nothing plays from.
    fn tidy(&mut self) {
        let playing: Vec<&str> = self.running.values().flat_map(|r| r.files.iter().copied()).collect();
        self.read.retain(|k, _| playing.contains(k));
    }
}

fn find(name: &str) -> Option<&'static (&'static str, &'static [u8])> {
    let i = TROPHIES.binary_search_by(|(k, _)| (*k).cmp(name)).ok()?;
    Some(&TROPHIES[i])
}

/// The file with an act of a trophy; empty: it has none.
fn file(key: &'static str, act: Act) -> &'static str {
    let named = |end: &str| find(&format!("{key}{end}")).map_or("", |(name, _)| *name);
    match act {
        Act::Enter => named("_in"),
        Act::Play(0) => named("_play"),
        Act::Play(n) => named(&format!("_play{}", n + 1)),
        Act::Calm => key,
    }
}

#[cfg(not(test))]
fn read(name: &str) -> Option<Arc<Lottie>> {
    find(name).and_then(|(_, tgs)| Lottie::read(tgs)).map(Arc::new)
}

/// The windows of the tests come and go by the thousand, each with a shelf of its own: a file is read for the first of
/// them, and stays.
#[cfg(test)]
fn read(name: &str) -> Option<Arc<Lottie>> {
    static READ: parking_lot::Mutex<Option<HashMap<&'static str, Arc<Lottie>>>> = parking_lot::Mutex::new(None);
    let (name, tgs) = find(name)?;
    if let Some(known) = READ.lock().get_or_insert_default().get(name) {
        return Some(known.clone());
    }
    let read = Arc::new(Lottie::read(tgs)?);
    READ.lock().get_or_insert_default().insert(name, read.clone());
    Some(read)
}

fn image(trophy: &Lottie, t: f32, side: u32) -> Option<RenderImage> {
    render(trophy.frame(t, side)?, side)
}

fn render(bytes: Vec<u8>, side: u32) -> Option<RenderImage> {
    let buffer = image::RgbaImage::from_raw(side, side, bytes)?;
    Some(RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// The resting picture, or None while it is being drawn. The file is read for it and let go:
/// all of them at once would take more memory than their pictures.
fn still(still: Still, cx: &mut App) -> Option<Arc<RenderImage>> {
    if let Some(made) = cx.default_global::<Shelf>().stills.get(&still) {
        return made.get();
    }
    let shelf = cx.default_global::<Shelf>();
    shelf.stills.insert(still, Made::Asked);
    cx.spawn(async move |cx| {
        let drawn = cx
            .background_executor()
            .spawn(async move {
                let trophy = read(still.key)?;
                image(&trophy, trophy.poster, still.side)
            })
            .await;
        cx.update(|cx| {
            let shelf = cx.default_global::<Shelf>();
            shelf.stills.insert(still, Made::from(drawn));
            cx.refresh_windows();
        });
    })
    .detach();
    None
}

/// A file of a trophy that plays, or None while it is being read. Kept while it plays.
fn trophy(name: &'static str, cx: &mut App) -> Option<Arc<Lottie>> {
    let shelf = cx.default_global::<Shelf>();
    if let Some(made) = shelf.read.get(name) {
        return made.get();
    }
    shelf.tidy();
    shelf.read.insert(name, Made::Asked);
    cx.spawn(async move |cx| {
        let made = cx
            .background_executor()
            .spawn(async move { read(name) })
            .await;
        cx.update(|cx| {
            cx.default_global::<Shelf>()
                .read
                .insert(name, made.map_or(Made::Failed, Made::Ready));
            cx.refresh_windows();
        });
    })
    .detach();
    None
}

/// Takes what a place was playing away, from the sprite atlas too.
fn forget(place: Place, mut window: Option<&mut Window>, cx: &mut App) {
    if let Some(last) = cx.default_global::<Shelf>().running.remove(&place) {
        for drawn in last.shown.into_iter().chain(last.ready) {
            cx.drop_image(drawn.picture, window.as_deref_mut());
        }
    }
}

/// Whether the first picture of a play is drawn, so that its clock may start.
pub fn begun(place: Place, play: &Play, cx: &App) -> bool {
    let first = play.first();
    (cx.try_global::<Shelf>())
        .and_then(|shelf| shelf.running.get(&place))
        .filter(|r| r.born == Some(play.born()))
        .is_some_and(|r| r.shown.iter().chain(&r.ready).any(|d| d.tick >= first))
}

/// The picture a place shows at a frame of its play (None: at rest): that frame, or the last
/// one before it that is drawn already. None: not one is yet. The frames are drawn off the main
/// thread, a few ahead of their time.
fn run(
    place: Place,
    key: &'static str,
    side: u32,
    frame: Option<Frame>,
    mut window: Option<&mut Window>,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let running = &mut cx.default_global::<Shelf>().running;
    let mut late = Vec::new();
    let known = running.get_mut(&place).filter(|r| (r.key, r.side) == (key, side));
    let stays = known.is_some_and(|r| {
        let Some(f) = frame else {
            return true;
        };
        if r.born != Some(f.play.born()) {
            let first = f.play.first();
            if f.play.pose(first).act == Act::Enter {
                // It comes out of nothing.
                return false;
            }
            // Another play of what stands there: the picture it stands on is the one before the first.
            late.append(&mut r.ready);
            r.asked.clear();
            r.born = Some(f.play.born());
            r.shown.iter_mut().for_each(|d| d.tick = first - 1);
        }
        // It was touched since: what was drawn for later is not what comes now.
        let now = |t: u32, pose: Pose| f.play.pose(t) == pose;
        late.extend(r.ready.extract_if(.., |d| !now(d.tick, d.pose)));
        r.asked.retain(|(t, pose)| now(*t, *pose));
        true
    });
    for drawn in late {
        cx.drop_image(drawn.picture, window.as_deref_mut());
    }
    if !stays {
        forget(place, window.as_deref_mut(), cx);
        let fresh = Running::new(key, side, frame.map(|f| f.play.born()));
        cx.default_global::<Shelf>().running.insert(place, fresh);
    }

    // Which frames are wanted: those of the play, or the one it rests on, after all the others.
    let r = cx.default_global::<Shelf>().running.get_mut(&place)?;
    let rests = |d: &&Drawn| d.pose == Pose::REST;
    let tick = frame.map_or_else(
        || {
            let here = r.shown.iter().filter(rests).chain(r.ready.iter().filter(rests)).map(|d| d.tick).max();
            here.unwrap_or_else(|| r.shown.as_ref().map_or(ACT, |d| d.tick + ACT))
        },
        |f| f.tick,
    );
    let wanted: Vec<(u32, Pose)> = match frame {
        Some(f) => f.soon().map(|t| (t, f.play.pose(t))).collect(),
        None => vec![(tick, Pose::REST)],
    };
    // The act that is on and those that follow are read as it begins: no wait between them. A calm loop that
    // is on its tape whole needs no file.
    let mut acts: Vec<Act> = wanted.iter().map(|(_, pose)| pose.act).collect();
    if let Some(f) = frame {
        acts.push(Act::Calm);
        acts.extend(f.play.follows());
    }
    acts.sort_unstable();
    acts.dedup();
    acts.retain(|a| *a != Act::Calm || !r.tape.full());
    r.files = acts.iter().map(|a| file(key, *a)).collect();
    let files: Vec<(Act, Option<Arc<Lottie>>)> =
        acts.into_iter().map(|a| (a, trophy(file(key, a), cx))).collect();

    let r = cx.default_global::<Shelf>().running.get_mut(&place)?;
    r.waits = frame.is_none() || r.shown.is_none();
    // What is wanted and neither here nor on its way.
    let mut draw = Vec::new();
    for (t, pose) in wanted {
        let here = |d: &Drawn| (d.tick, d.pose) == (t, pose);
        if r.shown.iter().chain(&r.ready).any(here) || r.asked.contains(&(t, pose)) {
            continue;
        }
        let file = files.iter().find(|(a, _)| *a == pose.act).and_then(|(_, f)| f.clone());
        let kept = r.tape.frame(pose);
        if file.is_some() || kept.is_some() {
            r.asked.push((t, pose));
            draw.push(((t, pose), file, kept));
        }
    }

    // The newest frame that is due.
    let due = (r.ready.iter())
        .filter(|d| d.tick <= tick)
        .max_by_key(|d| d.tick)
        .cloned();
    let mut gone = Vec::new();
    if let Some(due) = due {
        gone.extend(r.ready.extract_if(.., |d| d.tick <= due.tick).filter(|d| d.tick != due.tick));
        if r.shown.as_ref().is_none_or(|now| now.tick < due.tick) {
            gone.extend(r.shown.replace(due));
        }
    }
    let picture = r.shown.as_ref().map(|d| d.picture.clone());
    for drawn in gone {
        cx.drop_image(drawn.picture, window.as_deref_mut());
    }
    for (at, file, kept) in draw {
        draw_ahead(place, (file, kept), key, side, at, cx);
    }
    picture
}

/// `from`: the file the frame is in, and the frame itself where it was drawn before.
fn draw_ahead(
    place: Place,
    from: (Option<Arc<Lottie>>, Option<Vec<u8>>),
    key: &'static str,
    side: u32,
    (tick, pose): (u32, Pose),
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        let (file, kept) = from;
        let keep = place.stays() && Tape::keeps(pose) && kept.is_none();
        let drawn = cx
            .background_executor()
            .spawn(async move {
                let again = kept.and_then(|kept| unfold(&kept, side));
                let draw = || file.and_then(|f| image(&f, f.poster + pose.at as f32, side));
                again.or_else(draw).map(Arc::new)
            })
            .await;
        let first = drawn.clone().filter(|_| keep);
        cx.update(|cx| {
            let running = &mut cx.default_global::<Shelf>().running;
            // Nobody waits for it any more: another trophy is there, or this one began again.
            let Some(r) = running
                .get_mut(&place)
                .filter(|r| (r.key, r.side) == (key, side) && r.asked.contains(&(tick, pose)))
            else {
                return;
            };
            r.asked.retain(|asked| *asked != (tick, pose));
            r.ready.extend(drawn.map(|picture| Drawn { tick, pose, picture }));
            if r.waits {
                cx.refresh_windows();
            }
        });
        // Shown first, folded after.
        let Some(first) = first else {
            return;
        };
        let packed = cx
            .background_executor()
            .spawn(async move { fold(&first) })
            .await;
        cx.update(|cx| {
            let shelf = cx.default_global::<Shelf>();
            let r = shelf.running.get_mut(&place).filter(|r| (r.key, r.side) == (key, side));
            if let Some((r, packed)) = r.zip(packed) {
                r.tape.add(pose.at, &packed);
            }
        });
    })
    .detach();
}

/// What to show now. `play`: the place and the frame of its play, None at rest.
///
/// It comes to rest without a gap: until the resting picture is made (the toast and the panel
/// start playing before they have ever rested) the place goes on with its own frames. And it
/// comes out of nothing: before the first frame of an entrance is drawn there is no picture.
fn picture(
    key: &'static str,
    side: u32,
    play: Option<(Place, Option<Frame>)>,
    mut window: Option<&mut Window>,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    let rest = Still {
        key,
        side,
        room: play.map_or(Room::Anywhere, |(place, _)| place.room()),
    };
    match play {
        Some((place, Some(f))) if f.pose().act == Act::Enter => run(place, key, side, Some(f), window, cx),
        // The panel's is big and there is one at a time: its own frame is its resting picture.
        // Before the first one is drawn, the card's stands in for it. So is that of Statistics.
        Some((place, frame)) if place.alone() => {
            run(place, key, side, frame, window, cx).or_else(|| {
                let stills = &cx.default_global::<Shelf>().stills;
                (stills.iter())
                    .filter(|(s, _)| s.key == key)
                    .max_by_key(|(s, _)| s.side)
                    .and_then(|(_, made)| made.get())
            })
        }
        Some((place, Some(f))) => run(place, key, side, Some(f), window, cx).or_else(|| still(rest, cx)),
        Some((place, None)) => {
            let picture = still(rest, cx);
            if picture.is_some() {
                forget(place, window.take(), cx);
                return picture;
            }
            let played = (cx.default_global::<Shelf>().running.get(&place))
                .is_some_and(|r| (r.key, r.side) == (key, side));
            played.then(|| run(place, key, side, None, window, cx))?
        }
        None => still(rest, cx),
    }
}

/// Has the resting picture of a trophy made before it comes into sight.
pub fn prepare(award: Award, shown: Shown, w: f32, place: Place, scale: f32, cx: &mut App) {
    let side = (w * scale).round() as u32;
    if side > 0 && !place.alone() {
        still(Still { key: key(award, shown), side, room: place.room() }, cx);
    }
}

/// Nobody is in the room any more: its pictures leave the memory and the sprite atlas. Small
/// ones made for a toast stay.
pub fn put_away(room: Room, cx: &mut App) {
    let shelf = cx.default_global::<Shelf>();
    let places: Vec<Place> = (shelf.running.keys().copied())
        .filter(|p| p.room() == room)
        .collect();
    let stills: Vec<Made<RenderImage>> = (shelf.stills)
        .extract_if(|s, _| s.room == room)
        .map(|(_, made)| made)
        .collect();
    for place in places {
        forget(place, None, cx);
    }
    for picture in stills.iter().filter_map(Made::get) {
        cx.drop_image(picture, None);
    }
    cx.default_global::<Shelf>().tidy();
}

/// The files read and kept now.
#[cfg(test)]
pub fn read_now(cx: &mut App) -> Vec<&'static str> {
    cx.default_global::<Shelf>().read.keys().copied().collect()
}

/// How many pictures and running trophies a room holds.
#[cfg(test)]
pub fn held(room: Room, cx: &mut App) -> usize {
    let shelf = cx.default_global::<Shelf>();
    shelf.stills.keys().filter(|s| s.room == room).count()
        + shelf.running.keys().filter(|p| p.room() == room).count()
}

/// The place of a picture `side` device pixels wide, moved by less than one so that each of its
/// pixels falls on one of the screen: between them it would be blurred (125 %, 150 %).
fn whole_pixels(bounds: Bounds<Pixels>, side: u32, scale: f32) -> Bounds<Pixels> {
    let whole = |x: Pixels| px((f32::from(x) * scale).round() / scale);
    let w = px(side as f32 / scale);
    Bounds::new(
        gpui_kit::point(whole(bounds.origin.x), whole(bounds.origin.y)),
        gpui_kit::size(w, w),
    )
}

/// In sight, or one screen away from it.
pub fn near(bounds: Bounds<Pixels>, window: &Window) -> bool {
    let sight = window.content_mask().bounds;
    sight.dilate(sight.size.height).intersects(&bounds)
}

fn paint(
    key: &'static str,
    grey: bool,
    bounds: Bounds<Pixels>,
    play: Option<(Place, Option<Frame>)>,
    window: &mut Window,
    cx: &mut App,
) {
    let scale = window.scale_factor();
    let side = (f32::from(bounds.size.width) * scale).round() as u32;
    if side == 0 {
        return;
    }
    // A card far down the gallery waits for its picture until the list comes near it.
    if !near(bounds, window) {
        return;
    }
    let play = play.map(|(place, frame)| (place, frame.filter(|_| !cx.reduce_motion())));
    if let Some(picture) = picture(key, side, play, Some(window), cx) {
        let bounds = whole_pixels(bounds, side, scale);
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

    /// Every award has a trophy of its own and there is one for the secrets, each in two acts, and in a
    /// third where it plays; nothing else is bundled. Each is read, and each fills a good part of its square at rest and
    /// in the loop.
    #[test]
    fn every_award_has_a_trophy_that_draws() {
        let mut keys: Vec<&str> = Award::all().map(|a| a.rule().key).collect();
        keys.push(COVERED);
        keys.sort_unstable();
        let (comes, rest): (Vec<&str>, Vec<&str>) =
            (TROPHIES.iter().map(|(k, _)| *k)).partition(|k| k.ends_with("_in"));
        let (plays, bundled): (Vec<&str>, Vec<&str>) = rest.into_iter().partition(|k| played(k).is_some());
        assert_eq!(bundled, keys);
        assert_eq!(comes.len(), keys.len());
        for key in &keys {
            assert!(comes.contains(&file(key, Act::Enter)), "{key}: how does it come?");
        }
        for play in plays {
            let (key, which) = played(play).unwrap();
            assert!(keys.contains(&key), "{play}: whose is it?");
            // The numbers go up by one from the first, or nobody would ever see it.
            assert!((0..=which).all(|n| !file(key, Act::Play(n)).is_empty()), "{play}: one before it is missing");
            assert_eq!(file(key, Act::Play(which)), play);
        }
        for key in keys {
            let t = read(key).unwrap_or_else(|| panic!("{key}: not read"));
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

    /// Whose play a file is, and which of its plays.
    fn played(name: &'static str) -> Option<(&'static str, u8)> {
        let (key, n) = name.rsplit_once("_play")?;
        Some((key, if n.is_empty() { 0 } else { n.parse::<u8>().ok()?.checked_sub(1)? }))
    }

    /// How far two pictures are apart, 0 to 255 for each byte; the colour of what nobody sees
    /// does not count.
    fn step(a: &[u8], b: &[u8]) -> f32 {
        let seen = |p: &[u8; 4], i: usize| {
            if i == 3 { u32::from(p[3]) } else { u32::from(p[i]) * u32::from(p[3]) / 255 }
        };
        let off: u64 = (a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0))
            .flat_map(|(a, b)| (0..4).map(move |i| u64::from(seen(a, i).abs_diff(seen(b, i)))))
            .sum();
        off as f32 / a.len() as f32
    }

    /// A trophy comes to rest without a jump: the calm loop, from the resting frame round to it,
    /// ends on the very same picture, and neither its last step nor the seam of the file is bigger
    /// than a step elsewhere. An entrance comes out of nothing and runs into the calm loop.
    #[test]
    fn every_loop_ends_where_it_rests() {
        let round = |key: &str, t: &Lottie| {
            let count = ACT as usize;
            let at = |i: usize| t.frame(t.poster + i as f32, SIDE).unwrap();
            let rest = at(0);
            assert!(at(count) == rest, "{key}: the loop ends on another picture");
            let mut last = rest;
            let steps: Vec<f32> = (1..=count)
                .map(|i| {
                    let now = at(i);
                    step(&std::mem::replace(&mut last, now), &last)
                })
                .collect();
            let seams = [count - 1, count - 1 - t.poster as usize];
            let usual = (0..count)
                .filter(|i| !seams.contains(i))
                .fold(0_f32, |m, i| m.max(steps[i]));
            for seam in seams {
                let seam = steps[seam];
                assert!(
                    seam <= usual * 1.3 + 0.5,
                    "{key}: the seam {seam}, elsewhere {usual}"
                );
            }
        };
        let comes = |key: &str, t: &Lottie| {
            let calm = read(key).unwrap();
            let nothing = t.frame(0., SIDE).unwrap();
            let seen = nothing.as_chunks::<4>().0.iter().filter(|p| p[3] > 60).count();
            assert!(seen < 60, "{key}: {seen} pixels are there before it comes");
            // At the same pace too: its last frame is the one the loop has before its first.
            let end = |t: &Lottie| t.frame(t.poster + ACT as f32 - 1., SIDE).unwrap();
            let off = step(&end(t), &end(&calm));
            assert!(off < 1., "{key}: the entrance ends {off} beside the calm loop");
        };
        // Touched: from the picture it rests on, at the pace it has there, and back into the loop; and
        // something is to be seen in between.
        let plays = |key: &str, t: &Lottie| {
            let calm = read(key).unwrap();
            let at = |t: &Lottie, i: u32| t.frame(t.poster + i as f32, SIDE).unwrap();
            let rest = at(&calm, 0);
            let first = step(&at(t, 0), &rest);
            assert!(first < 1., "{key}: it begins {first} beside the picture it rests on");
            let (last, end) = (at(t, ACT - 1), at(&calm, ACT - 1));
            assert!(step(&last, &end) < 1., "{key}: it ends {} beside the loop", step(&last, &end));
            let most = (1..18).map(|i| step(&at(t, i * 10), &rest)).fold(0_f32, f32::max);
            assert!(most > 2., "{key}: nothing happens in it, {most}");
        };
        // 180 frames of each: every trophy on a thread of its own.
        std::thread::scope(|s| {
            for (name, tgs) in TROPHIES {
                s.spawn(move || {
                    let t = Lottie::read(tgs).unwrap();
                    match (name.strip_suffix("_in"), played(name)) {
                        (Some(key), _) => comes(key, &t),
                        (_, Some((key, _))) => plays(key, &t),
                        _ => round(name, &t),
                    }
                });
            }
        });
    }

    /// What a place shows, as bytes; every frame asked for is drawn before the next call.
    fn shown(
        play: (Place, Option<Frame>),
        key: &'static str,
        cx: &mut gpui_kit::TestAppContext,
    ) -> Option<Vec<u8>> {
        let now = cx.update(|cx| picture(key, SIDE, Some(play), None, cx));
        cx.run_until_parked();
        now.map(|p| p.as_bytes(0).unwrap().to_vec())
    }

    const SIDE: u32 = 40;

    /// The big one of a page of Statistics.
    fn latest() -> Place {
        Place::Latest(EntityId::from(7))
    }

    /// `play` at one of its ticks, whatever the clock says.
    fn at(play: Play, tick: u32) -> Option<Frame> {
        Some(Frame { play, tick, eased: false })
    }

    /// A picture as it is in the files.
    fn drawn(key: &'static str, pose: Pose) -> Option<Vec<u8>> {
        let t = read(file(key, pose.act)).unwrap();
        t.frame(t.poster + pose.at as f32, SIDE)
    }

    /// The blink of 2.3.0: the toast and the panel begin to play before they have ever rested,
    /// so when it was over nobody had drawn the resting picture yet and the place stood empty for
    /// a frame or two. Now a place that has shown something is never empty: not where the
    /// entrance hands over to the calm loop, not at the end, not when it starts again.
    #[gpui_kit::test]
    fn a_play_goes_on_without_a_gap(cx: &mut gpui_kit::TestAppContext) {
        for (place, key) in [
            (Place::Panel, "ratio_5"),
            (latest(), "ratio_5"),
            (Place::Toast(7), "ratio_5"),
            (Place::Card(Award::Hush), "hush"),
        ] {
            let play = Play::enter(Instant::now());
            // The file is read, then the first frames are drawn; from then on it is never empty.
            let first = (0..4).find_map(|_| shown((place, at(play, 0)), key, cx));
            assert_eq!(first, drawn(key, play.pose(0)), "{place:?}");
            assert!(cx.update(|cx| begun(place, &play, cx)));
            for near in [5, ACT, ACT * 2] {
                shown((place, at(play, near - 5)), key, cx);
                for tick in near - 4..near + 8 {
                    // Drawn ahead, every frame is there in its time.
                    let now = shown((place, at(play, tick)), key, cx);
                    assert!(now == drawn(key, play.pose(tick)), "{place:?} at {tick}");
                }
            }
            // The loop is over: the resting picture, and the same one ever after.
            shown((place, None), key, cx);
            for _ in 0..3 {
                let now = shown((place, None), key, cx);
                assert!(now == drawn(key, Pose::REST), "{place:?}: not the resting one");
            }
            // It lives again.
            let play = Play::calm(Instant::now());
            for tick in ACT..ACT + 8 {
                let now = shown((place, at(play, tick)), key, cx);
                assert!(now.is_some(), "{place:?}: gone at {tick}");
                assert!(tick < ACT + 2 || now == drawn(key, play.pose(tick)), "{place:?} again at {tick}");
            }
            shown((place, None), key, cx);
        }
        // Only the big ones keep a picture of their own at rest.
        let left: std::collections::HashSet<Place> = cx.update(|cx| {
            let running = &cx.default_global::<Shelf>().running;
            running.keys().copied().collect()
        });
        assert_eq!(left, [Place::Panel, latest()].into());
    }

    /// A trophy that knows two things to do when it is touched, whichever does.
    fn playful() -> &'static str {
        TROPHIES.iter().find_map(|(name, _)| name.strip_suffix("_play2")).expect("one with two plays")
    }

    /// A card is touched: from the picture that stands there straight into the play, into the loop, and
    /// to rest; touched again it begins from the first picture again. The place is never empty.
    #[gpui_kit::test]
    fn a_touch_goes_from_rest_into_the_play_and_back(cx: &mut gpui_kit::TestAppContext) {
        let key = playful();
        let place = Place::Card(Award::Hush);
        let rest = (0..3).find_map(|_| shown((place, None), key, cx));
        assert!(rest == drawn(key, Pose::REST));
        for again in 0..2 {
            let mut play = Play::touched(Instant::now(), again);
            // It stands there until its first picture is drawn: that is what its clock waits for.
            let mut waits = 0;
            while !cx.update(|cx| begun(place, &play, cx)) {
                assert!(shown((place, at(play, ACT)), key, cx).is_some(), "again {again}: an empty place");
                waits += 1;
                assert!(waits < 6);
            }
            play.go_on(false, Instant::now());
            for tick in (ACT..ACT + 12).chain(ACT * 2 - 8..ACT * 2) {
                let now = shown((place, at(play, tick)), key, cx);
                assert!(now.is_some(), "again {again}: gone at {tick}");
                // After a jump of the test's own the frames are drawn first.
                let jumped = tick == ACT * 2 - 8 || tick == ACT;
                assert!(jumped || now == drawn(key, play.pose(tick)), "again {again} at {tick}");
            }
            shown((place, None), key, cx);
            assert!(shown((place, None), key, cx) == drawn(key, Pose::REST));
        }
    }

    /// The big one is touched in the middle of its loop: what was drawn ahead for the loop is not
    /// shown any more, and no moment is without a picture.
    #[gpui_kit::test]
    fn a_touch_in_the_loop_changes_what_comes_next(cx: &mut gpui_kit::TestAppContext) {
        let key = playful();
        for place in [Place::Panel, latest(), Place::Card(Award::Hush)] {
            let since = Instant::now();
            let mut play = Play::calm(since);
            for _ in 0..3 {
                shown((place, at(play, ACT + 60)), key, cx);
            }
            let then = since + std::time::Duration::from_secs_f32(60.5 / 60.);
            play.touch(then, || 1);
            let begins = (ACT + 60..).find(|t| play.pose(*t).act == Act::Play(1)).unwrap();
            for tick in ACT + 61..begins + 6 {
                let now = shown((place, at(play, tick)), key, cx);
                assert!(now.is_some(), "{place:?}: gone at {tick}");
                assert!(tick < ACT + 63 || now == drawn(key, play.pose(tick)), "{place:?} at {tick}");
            }
        }
    }

    /// Touched while a play settles, another one is to follow: its file is read before it begins, and it follows
    /// without a gap.
    #[gpui_kit::test]
    fn one_play_follows_another(cx: &mut gpui_kit::TestAppContext) {
        let (key, place) = (playful(), Place::Card(Award::Hush));
        let since = Instant::now();
        let mut play = Play::touched(since, 1);
        for _ in 0..3 {
            shown((place, at(play, ACT + 120)), key, cx);
        }
        let one = |cx: &mut gpui_kit::TestAppContext| cx.update(|cx| read_now(cx).contains(&file(key, Act::Play(0))));
        assert!(!one(cx), "nobody asked for it yet");
        play.touch(since + super::super::play::length().mul_f32(0.68), || 0);
        shown((place, at(play, ACT + 124)), key, cx);
        assert!(one(cx), "it is read long before it is on");
        for tick in ACT * 2 - 5..ACT * 2 + 8 {
            let now = shown((place, at(play, tick)), key, cx);
            assert!(tick < ACT * 2 - 3 || now == drawn(key, play.pose(tick)), "at {tick}");
        }
        assert_eq!(play.pose(ACT * 2 + 7), Pose { act: Act::Play(0), at: 7 });
    }

    /// The large one of Statistics lives on: from its second loop on its frames are unpacked,
    /// not drawn, and are the same to the last byte. Nobody else keeps them, and they go with
    /// the room.
    #[gpui_kit::test]
    fn a_long_life_is_drawn_once(cx: &mut gpui_kit::TestAppContext) {
        let key = "hush";
        let play = Play::calm(Instant::now());
        // As the stage asks: the loop goes at thirty frames a second.
        let calm = |tick: u32| Some(Frame { play, tick, eased: true });
        let kept = |place: Place, cx: &mut gpui_kit::TestAppContext| {
            cx.update(|cx| {
                let r = &cx.default_global::<Shelf>().running[&place];
                (r.tape.at.len(), r.tape.bytes.len())
            })
        };
        for place in [latest(), Place::Panel] {
            for tick in (ACT..=ACT * 2).step_by(2) {
                shown((place, calm(tick)), key, cx);
            }
        }
        let (count, bytes) = kept(latest(), cx);
        assert_eq!(count, ACT as usize / 2);
        assert!(bytes < count * (SIDE * SIDE * 4) as usize * 2 / 3, "{bytes}");
        assert_eq!(kept(Place::Panel, cx).0, 0);
        for tick in (ACT * 2 + 2..ACT * 2 + 14).step_by(2) {
            let now = shown((latest(), calm(tick)), key, cx);
            assert!(now == drawn(key, play.pose(tick)), "at {tick}");
        }
        // On its tape whole it needs no file any more.
        cx.update(|cx| {
            forget(Place::Panel, None, cx);
            cx.default_global::<Shelf>().tidy();
            assert_eq!(read_now(cx), Vec::<&str>::new());
        });
        cx.update(|cx| {
            put_away(Room::Stats, cx);
            assert_eq!(held(Room::Stats, cx), 0);
        });
    }

    /// It comes out of nothing: no resting picture shows for a moment before the entrance.
    #[gpui_kit::test]
    fn an_entrance_shows_nothing_first(cx: &mut gpui_kit::TestAppContext) {
        let key = "ratio_5";
        let rest = (0..3).find_map(|_| shown((Place::Card(Award::Ratio5), None), key, cx));
        assert!(rest == drawn(key, Pose::REST));
        for place in [Place::Panel, Place::Toast(3)] {
            let frame = at(Play::enter(Instant::now()), 0);
            let now = cx.update(|cx| picture(key, SIDE, Some((place, frame)), None, cx));
            assert!(now.is_none(), "{place:?}");
        }
    }

    #[test]
    fn a_picture_lies_on_whole_pixels() {
        for scale in [1., 1.25, 1.5, 1.75, 2.] {
            for w in [38., 48., 58., 96., 136., 277.] {
                let at = Bounds::new(gpui_kit::point(px(10.3), px(77.77)), gpui_kit::size(px(w), px(w)));
                let side = (w * scale).round();
                let b = whole_pixels(at, side as u32, scale);
                let on = |x: Pixels| (f32::from(x) * scale - (f32::from(x) * scale).round()).abs() < 1e-3;
                assert!(on(b.origin.x) && on(b.origin.y), "{scale} {w}");
                assert!((f32::from(b.size.width) * scale - side).abs() < 1e-3);
                assert!((f32::from(b.origin.x) - 10.3).abs() <= 0.5 / scale + 1e-3);
            }
        }
    }

    /// A slow computer: frames come late. The last one drawn stays until then, also at the end.
    #[gpui_kit::test]
    fn late_frames_leave_no_hole(cx: &mut gpui_kit::TestAppContext) {
        let (place, key) = (Place::Panel, "hush");
        let play = Play::calm(Instant::now());
        let now = |tick: Option<u32>, cx: &mut gpui_kit::TestAppContext| {
            let frame = tick.and_then(|t| at(play, t));
            let picture = cx.update(|cx| picture(key, SIDE, Some((place, frame)), None, cx));
            picture.map(|p| p.as_bytes(0).unwrap().to_vec())
        };
        let calm = |i: u32| drawn(key, Pose { act: Act::Calm, at: i });
        while now(Some(ACT), cx).is_none() {
            cx.run_until_parked();
        }
        // Nothing is drawn between these: each shows the newest frame there is.
        assert!(now(Some(ACT + 3), cx) == calm(3), "drawn ahead");
        assert!(now(Some(ACT + 40), cx) == calm(4), "the newest before it");
        assert!(now(Some(ACT + 90), cx) == calm(4));
        assert!(now(None, cx) == calm(4), "over, and the resting one is not drawn yet");
        cx.run_until_parked();
        assert!(now(None, cx) == calm(0));
        // Another award in the same place never shows the one before it.
        let other = cx.update(|cx| picture("phoenix", SIDE, Some((place, at(play, ACT))), None, cx));
        assert!(other.is_none());
    }

    /// A closed gallery leaves nothing behind; what a toast shows stays.
    #[gpui_kit::test]
    fn the_gallery_is_put_away(cx: &mut gpui_kit::TestAppContext) {
        let play = Play::enter(Instant::now());
        let places = [
            (Place::Panel, at(play, 5)),
            (Place::Card(Award::Hush), None),
            (Place::Step(Award::Hush), None),
            (Place::Toast(1), at(play, 5)),
        ];
        for _ in 0..3 {
            for play in places {
                shown(play, "hush", cx);
            }
        }
        cx.update(|cx| put_away(Room::Gallery, cx));
        cx.update(|cx| {
            let shelf = cx.default_global::<Shelf>();
            assert!(shelf.stills.keys().all(|s| s.room != Room::Gallery));
            assert!(shelf.running.keys().eq([&Place::Toast(1)]));
            // Both its acts are kept as long as it plays.
            let read: std::collections::HashSet<_> = shelf.read.keys().copied().collect();
            assert_eq!(read, ["hush", "hush_in"].into());
        });
        // Opened again it is drawn again.
        shown(places[1], "hush", cx);
        assert!(shown(places[1], "hush", cx).is_some());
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
            for at in [0, 37, 74, 111, 148, 179] {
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
