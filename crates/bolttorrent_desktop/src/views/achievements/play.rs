//! When a trophy shows which of its pictures: the score of a play, apart from who draws them (`art`)
//! and who asks for them (`stage`).
//!
//! A trophy has up to three acts of three seconds. It **enters** out of nothing, it lives in a
//! **calm** loop, and it **plays**: what it does when somebody touches it. It may know several plays; which
//! of them comes is not known before (`another`), and never the one that was there last. The plays and the loop
//! all begin with the picture it rests on and end in it, so they follow one another without a seam.
//! Only one question is left: the big one is touched in the middle of its loop, up to three seconds
//! from the next such picture. It does not make the hand wait and does not cut: it runs the shorter
//! way to that picture, on or back, in three tenths of a second at most (`HURRY`). The loop is a slow
//! sway, so this reads as the trophy gathering itself.

use std::time::{Duration, Instant};

use super::lottie;
use crate::motion;

/// The frames of one act.
pub const ACT: u32 = lottie::FRAMES as u32;
/// The way from the middle of a calm loop to its first picture is run so many times quicker than the
/// loop goes, in no less and no more frames than these.
const HURRY: u32 = 6;
const HURRY_LEAST: u32 = 4;
const HURRY_MOST: u32 = 18;
/// From this frame on a play only settles: touched again, it plays again right after.
const SETTLES: u32 = 110;

/// How long one act takes.
pub fn length() -> Duration {
    Duration::from_secs_f32(lottie::FRAMES / lottie::FPS * motion::slow())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Act {
    Enter,
    /// One of its plays, by its number.
    Play(u8),
    Calm,
}

/// Which of its `count` plays comes now: any of them, but while there are others not the one that was there
/// `last`. `roll`: a number nobody knows.
pub fn another(count: u8, last: Option<u8>, roll: u64) -> u8 {
    let last = last.filter(|l| *l < count && count > 1);
    let free = count.max(1) - u8::from(last.is_some());
    let n = (roll % u64::from(free)) as u8;
    n + u8::from(last.is_some_and(|l| n >= l))
}

/// One picture: a frame of an act.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pose {
    pub act: Act,
    /// 0 to `ACT` - 1.
    pub at: u32,
}

impl Pose {
    /// The picture it stands on at rest.
    pub const REST: Pose = Pose { act: Act::Calm, at: 0 };
}

/// A part of the score. After its act it goes on with calm loops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Leg {
    /// The tick it begins at.
    at: u32,
    act: Act,
    /// The frame of the calm loop it sets off from, and in how many frames it reaches the first
    /// picture of the act. None: it stands on it.
    from: Option<(u32, u32)>,
}

impl Leg {
    fn new(at: u32, act: Act) -> Leg {
        Leg { at, act, from: None }
    }

    /// The tick its act begins at.
    fn begins(&self) -> u32 {
        self.at + self.from.map_or(0, |(_, takes)| takes)
    }

    fn pose(&self, tick: u32) -> Pose {
        let begins = self.begins();
        if let Some((from, takes)) = self.from
            && tick < begins
        {
            // Soft at both ends and never much quicker than on the average.
            let k = tick.saturating_sub(self.at) as f32 / takes as f32;
            let k = k * k * (3. - 2. * k);
            let to = if from > ACT / 2 { ACT } else { 0 } as f32;
            let at = (from as f32 + (to - from as f32) * k).round() as u32;
            // Every other frame, as the loop has them: they are on the big one's tape already.
            return Pose { act: Act::Calm, at: at / 2 * 2 % ACT };
        }
        let into = tick.saturating_sub(begins);
        Pose {
            act: if into < ACT { self.act } else { Act::Calm },
            at: into % ACT,
        }
    }

    /// The first tick after `tick` with the resting picture where it may stop: never on the way into
    /// its act.
    fn rest_after(&self, tick: u32) -> u32 {
        let begins = self.begins();
        begins + (tick.saturating_sub(begins) / ACT + 1) * ACT
    }
}

/// A trophy that plays: since when, what, and up to when. Its ticks are sixtieths of a second. An entrance
/// begins at tick 0; whatever begins with the trophy standing there begins at `ACT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Play {
    /// When it was made: tells it from another play in the same place.
    born: Instant,
    since: Instant,
    /// It has not begun: it stands on its first picture and gets ready (`Play::ready`).
    stands: bool,
    /// When it was called to begin.
    called: Option<Instant>,
    /// The tick it began at.
    first: u32,
    now: Leg,
    then: Option<Leg>,
    /// The tick it comes to rest at; None: it goes on.
    until: Option<u32>,
}

impl Play {
    fn new(since: Instant, act: Act) -> Play {
        let first = if act == Act::Enter { 0 } else { ACT };
        Play {
            born: since,
            since,
            stands: false,
            called: None,
            first,
            now: Leg::new(first, act),
            then: None,
            until: None,
        }
    }

    /// It comes at `since` and stays alive.
    pub fn enter(since: Instant) -> Play {
        Play::new(since, Act::Enter)
    }

    /// It is there already and starts to live.
    pub fn calm(since: Instant) -> Play {
        Play::new(since, Act::Calm)
    }

    /// It is there already and somebody touches it: it does the play `which`.
    pub fn touched(since: Instant, which: u8) -> Play {
        Play::new(since, Act::Play(which))
    }

    /// It stands on its first picture until it is called and that picture is drawn (`wait`).
    pub fn ready(mut self) -> Play {
        self.stands = true;
        self
    }

    pub fn stands(&self) -> bool {
        self.stands
    }

    /// To rest after so many calm loops.
    pub fn loops(mut self, n: u32) -> Play {
        self.until = Some(self.now.rest_after(self.first) + ACT * n);
        self
    }

    pub fn born(&self) -> Instant {
        self.born
    }

    pub fn first(&self) -> u32 {
        self.first
    }

    fn count(&self, now: Instant) -> u32 {
        if self.stands {
            return self.first;
        }
        let k = now.saturating_duration_since(self.since).as_secs_f32() / length().as_secs_f32();
        self.first + (k * lottie::FRAMES) as u32
    }

    /// The tick at `now`; None: it is over. There are 60 a second, so on a faster screen the same
    /// picture is shown more than once.
    pub fn tick(&self, now: Instant) -> Option<u32> {
        let tick = self.count(now);
        self.until.is_none_or(|end| tick < end).then_some(tick)
    }

    /// Which picture a tick shows.
    pub fn pose(&self, tick: u32) -> Pose {
        if self.until.is_some_and(|end| tick >= end) {
            return Pose::REST;
        }
        match &self.then {
            Some(then) if tick >= then.at => then.pose(tick),
            _ => self.now.pose(tick),
        }
    }

    /// One that stands ready begins once it is `called` and its first picture is `drawn`: with a clock
    /// that ran before that it would begin with a jump. A slow computer does not hold it for long.
    /// Gives how long it waited for the picture, when it begins.
    pub fn wait(&mut self, called: bool, drawn: bool, now: Instant) -> Option<Duration> {
        const LONG: Duration = Duration::from_millis(400);
        if !self.stands {
            return None;
        }
        if !called {
            self.called = None;
            return None;
        }
        let waited = now.saturating_duration_since(*self.called.get_or_insert(now));
        if !drawn && waited < LONG {
            return None;
        }
        self.stands = false;
        self.since = self.since.max(now);
        Some(waited)
    }

    /// While there is a reason to play it goes on; without one it goes to the end of the act or the
    /// loop it is in and rests. False: it rests already.
    pub fn go_on(&mut self, reason: bool, now: Instant) -> bool {
        let Some(tick) = self.tick(now) else {
            return false;
        };
        self.turn(tick);
        if reason {
            self.until = None;
        } else if self.until.is_none() {
            // What was to follow is not waited for.
            self.then = None;
            self.until = Some(self.now.rest_after(tick));
        }
        true
    }

    /// The part that has begun is the one of now.
    fn turn(&mut self, tick: u32) {
        if let Some(then) = self.then.take_if(|then| tick >= then.at) {
            self.now = then;
        }
    }

    /// Somebody touches it: it plays, from the first picture and without a cut. In the middle of a play
    /// it goes on with that one; from where that only settles it plays once more right after. `which`: asked
    /// for the play only if one is to come.
    pub fn touch(&mut self, now: Instant, which: impl FnOnce() -> u8) {
        let Some(tick) = self.tick(now) else {
            return;
        };
        self.turn(tick);
        let pose = self.now.pose(tick);
        if tick < self.now.begins() {
            // On its way into a play.
        } else if pose.act == Act::Calm {
            let from = pose.at / 2 * 2;
            let far = from.min(ACT - from);
            let takes = (far / HURRY).clamp(HURRY_LEAST, HURRY_MOST);
            self.now = Leg {
                at: tick,
                act: Act::Play(which()),
                from: (far > 0).then_some((from, takes)),
            };
        } else if pose.at >= SETTLES && self.then.is_none() {
            let at = self.now.rest_after(tick);
            self.then = Some(Leg::new(at, Act::Play(which())));
        }
        self.until = None;
    }

    /// The play it is in the middle of.
    pub fn plays(&self, now: Instant) -> Option<u8> {
        match self.act(self.tick(now).filter(|_| !self.stands)?) {
            Act::Play(which) => Some(which),
            Act::Enter | Act::Calm => None,
        }
    }

    /// The act that is to follow this one at once: its file is read before it begins.
    pub fn follows(&self) -> Option<Act> {
        self.then.map(|then| then.act)
    }

    /// The act it is in or on its way into.
    #[cfg(test)]
    pub fn heads_for(&self, tick: u32) -> Act {
        if tick < self.now.begins() + ACT { self.now.act } else { Act::Calm }
    }

    /// The act on now.
    fn act(&self, tick: u32) -> Act {
        self.pose(tick).act
    }

    /// The tick whose picture `tick` shows where the calm loop goes at thirty frames a second, which are
    /// enough for it. What happens in the other acts has all sixty, and so has the way into a play.
    pub fn eased(&self, tick: u32) -> u32 {
        if self.act(tick) == Act::Calm && tick >= self.now.begins() { tick & !1 } else { tick }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(since: Instant, acts: f32) -> Instant {
        since + length().mul_f32(acts)
    }

    fn pose(act: Act, at: u32) -> Pose {
        Pose { act, at }
    }

    /// An act is cut into its own 60 frames a second. The entrance is followed by the calm loop,
    /// which goes on while there is a reason and then ends where it began.
    #[test]
    fn a_play_enters_lives_and_rests() {
        let since = Instant::now();
        let at = |k: f32| at(since, k);
        let mut play = Play::enter(since);
        assert_eq!(play.tick(at(0.)), Some(0));
        assert_eq!(play.tick(at(0.5)), Some(ACT / 2));
        assert_eq!(play.tick(at(1.5)), Some(ACT + ACT / 2));
        assert_eq!(play.tick(at(9.25)), Some(ACT * 9 + ACT / 4));
        assert_eq!(play.pose(7), pose(Act::Enter, 7));
        assert_eq!(play.pose(ACT * 3 + 7), pose(Act::Calm, 7));
        // Not begun yet: it stands on its first frame.
        let early = Play::enter(since + Duration::from_secs(1));
        assert_eq!(early.tick(since), Some(0));
        // No reason any more: to the end of this loop.
        assert!(play.go_on(false, at(2.25)));
        assert!(play.go_on(false, at(2.5)));
        assert_eq!(play.tick(at(2.99)), Some(ACT * 3 - 2));
        // The reason is back in time, and gone again.
        assert!(play.go_on(true, at(2.75)));
        assert_eq!(play.tick(at(3.5)), Some(ACT * 3 + ACT / 2));
        assert!(play.go_on(false, at(3.5)));
        assert_eq!(play.tick(at(4.)), None);
        assert!(!play.go_on(false, at(4.)));
        // Left while it comes: it comes to the end and rests.
        let mut play = Play::enter(since);
        assert!(play.go_on(false, at(0.3)));
        assert_eq!(play.tick(at(1.)), None);
        assert_eq!(Play::enter(since).loops(1).tick(at(1.99)), Some(ACT * 2 - 2));
        assert_eq!(Play::enter(since).loops(1).tick(at(2.)), None);
        assert_eq!(Play::calm(since).tick(since), Some(ACT));
    }

    /// The pointer comes to a card: the play from its first picture, the calm loop while it stays, and
    /// rest at the end of a loop once it is gone. Gone at once, it still plays to the end.
    #[test]
    fn a_touch_plays_then_lives_then_rests() {
        let since = Instant::now();
        let mut play = Play::touched(since, 1);
        assert_eq!(play.pose(ACT), pose(Act::Play(1), 0));
        assert_eq!(play.pose(ACT * 2 - 1), pose(Act::Play(1), ACT - 1));
        assert_eq!(play.pose(ACT * 2), pose(Act::Calm, 0));
        let mut passing = play;
        assert!(passing.go_on(false, at(since, 0.1)));
        assert_eq!(passing.tick(at(since, 0.99)), Some(ACT * 2 - 2));
        assert_eq!(passing.tick(at(since, 1.001)), None);
        assert_eq!(passing.pose(ACT * 2 + 5), Pose::REST, "over, it stands");
        assert!(play.go_on(true, at(since, 1.4)));
        assert!(play.go_on(false, at(since, 1.5)));
        assert_eq!(play.tick(at(since, 2.001)), None);
    }

    /// Wherever in its loop the big one is, a touch leads into the play in a moment, and
    /// no picture on the way is far from the one before it.
    #[test]
    fn a_touch_in_the_middle_of_the_loop_neither_waits_nor_cuts() {
        let since = Instant::now();
        for into in 0..ACT {
            let mut play = Play::calm(since);
            let then = since + Duration::from_secs_f32((into as f32 + 0.5) / 60.);
            let tick = play.tick(then).unwrap();
            let before = play.pose(tick);
            assert_eq!(before, pose(Act::Calm, into));
            play.touch(then, || 2);
            assert_eq!(play.pose(tick).at, before.at & !1, "it goes on from the picture it is on");
            let begins = (tick..tick + 60).find(|t| play.pose(*t) == pose(Act::Play(2), 0)).expect("it plays");
            assert!(begins - tick <= HURRY_MOST, "{into}: {} frames", begins - tick);
            let mut last = before.at as i32;
            for t in tick..=begins {
                let now = play.pose(t).at as i32;
                let step = (now - last).rem_euclid(ACT as i32);
                let step = step.min(ACT as i32 - step);
                assert!(step <= 10, "{into}: {step} frames at once");
                last = now;
            }
            // Touched on the way it does not begin the way again.
            let mut twice = play;
            twice.touch(then + Duration::from_millis(20), || unreachable!("it is on its way into one"));
            assert_eq!(twice.now, play.now);
        }
    }

    /// Touched again in the middle of a play it goes on; near its end it plays once more, right
    /// after the first and from the first picture.
    #[test]
    fn touched_again_it_plays_again_and_never_from_the_middle() {
        let since = Instant::now();
        let mut play = Play::touched(since, 0);
        play.touch(at(since, 0.3), || unreachable!("one runs"));
        assert_eq!(play.pose(ACT * 2), pose(Act::Calm, 0), "the one that runs is the answer");
        play.go_on(false, at(since, 0.6));
        play.touch(at(since, 0.8), || 1);
        play.touch(at(since, 0.85), || unreachable!("one waits already"));
        assert_eq!((play.plays(at(since, 0.85)), play.follows()), (Some(0), Some(Act::Play(1))));
        assert_eq!(play.pose(ACT * 2 - 1), pose(Act::Play(0), ACT - 1));
        assert_eq!(play.pose(ACT * 2), pose(Act::Play(1), 0));
        assert!(play.go_on(true, at(since, 1.2)));
        assert_eq!(play.plays(at(since, 1.2)), Some(1));
        assert_eq!(play.pose(ACT * 2 + 40), pose(Act::Play(1), 40));
        assert_eq!(play.pose(ACT * 3 + 1), pose(Act::Calm, 1));
        // Gone before the second one began: it is not played to nobody.
        let mut play = Play::touched(since, 0);
        play.touch(at(since, 0.8), || 1);
        play.go_on(false, at(since, 0.9));
        assert_eq!(play.tick(at(since, 1.001)), None);
        // An entrance is not cut short.
        let mut play = Play::enter(since);
        play.touch(at(since, 0.3), || 0);
        assert_eq!(play.pose(ACT - 1), pose(Act::Enter, ACT - 1));
    }

    /// However long a frame takes, nobody begins by himself.
    #[test]
    fn it_waits_to_be_called_and_for_its_first_picture() {
        let since = Instant::now();
        let ms = |n: u64| since + Duration::from_millis(n);
        let mut play = Play::touched(since, 0).ready();
        assert_eq!(play.plays(ms(5)), None, "it only stands ready");
        play.wait(false, true, ms(5));
        assert!(play.stands() && play.tick(ms(5000)) == Some(ACT), "nobody called");
        play.wait(true, false, ms(5000));
        play.wait(true, false, ms(5100));
        assert_eq!(play.tick(ms(5350)), Some(ACT), "its picture is not there");
        let mut slow = play;
        play.wait(true, true, ms(5120));
        assert!(!play.stands());
        assert_eq!((play.tick(ms(5120)), play.tick(ms(5620))), (Some(ACT), Some(ACT + 30)));
        slow.wait(true, false, ms(5401));
        assert_eq!(slow.tick(ms(5901)), Some(ACT + 30), "not for ever");
        // One that is to come later comes then.
        let mut later = Play::enter(ms(1000)).ready();
        later.wait(true, true, since);
        assert_eq!((later.tick(ms(1000)), later.tick(ms(1500))), (Some(0), Some(30)));
    }

    #[test]
    fn the_calm_takes_thirty_frames_a_second() {
        let since = Instant::now();
        let mut play = Play::touched(since, 0);
        assert_eq!(play.eased(ACT + 7), ACT + 7);
        assert_eq!(play.eased(ACT * 2 + 7), ACT * 2 + 6);
        play.go_on(true, at(since, 1.25));
        play.touch(at(since, 1.25), || 0);
        let t = play.tick(at(since, 1.25)).unwrap();
        assert_eq!(play.eased(t + 3), t + 3, "the way into a play has them all");
    }

    /// Which play comes is not known, only that it is not the one that was there last.
    #[test]
    fn another_play_each_time() {
        assert_eq!(another(1, None, 5), 0);
        assert_eq!(another(1, Some(0), 5), 0, "there is only this one");
        assert_eq!(another(2, Some(7), 0), 0, "a number of an older version");
        for count in 2..5 {
            let came = |last: Option<u8>| (0..60).map(|roll| another(count, last, roll)).collect::<std::collections::BTreeSet<_>>();
            assert!(came(None).into_iter().eq(0..count), "the first time it may be any");
            for last in 0..count {
                assert!(came(Some(last)).into_iter().eq((0..count).filter(|n| *n != last)), "after {last} of {count}");
            }
        }
    }
}
