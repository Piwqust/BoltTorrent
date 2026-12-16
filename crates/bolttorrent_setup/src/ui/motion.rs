//! Motion, only what the concept's table lists, with the app's tokens and curves
//! (crates/bolttorrent_desktop/src/motion.rs, copied: the setup does not depend on the app):
//!
//! | What                         | How                                            | Token           |
//! |------------------------------|------------------------------------------------|-----------------|
//! | the window appears           | nothing of its own (Windows animates it)       |                 |
//! | a step changes               | the new screen fades in, rising 8 px           | PAGE, RISE      |
//! | the progress bar             | catches up with the new value; the % jumps     | MOVE            |
//! | a switch or a tick box       | the knob moves, the colour changes             | TOGGLE          |
//! | hover                        | a button's or a row's background               | HOVER           |
//! | waiting for BoltTorrent to quit | the one spinner                                | SPIN            |
//! | done                         | the tick just stands there                     |                 |
//!
//! Reduced motion (Windows' «Animation effects» off) makes every value jump.

use std::time::{Duration, Instant};

use gpui_kit::{App, ElementId, Window};

const fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

pub const HOVER: Duration = ms(120);
pub const TOGGLE: Duration = ms(160);
pub const MOVE: Duration = ms(190);
pub const PAGE: Duration = ms(200);
pub const SPIN: Duration = ms(900);
pub const RISE: f32 = 8.;

static SLOW_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// `--slow <x>` (films): every duration is `x` times longer.
pub fn set_slow(x: f32) {
    let x = if x.is_finite() { x.clamp(0.1, 50.) } else { 1. };
    SLOW_BITS.store(x.to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn d(dur: Duration) -> Duration {
    let s = f32::from_bits(SLOW_BITS.load(std::sync::atomic::Ordering::Relaxed));
    if s == 1. { dur } else { dur.mul_f32(s) }
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` at `t` in 0..1.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    if t >= 1. {
        return 1.;
    }
    let at = |s: f32, a: f32, b: f32| {
        let u = 1. - s;
        3. * u * u * s * a + 3. * u * s * s * b + s * s * s
    };
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.;
        if at(mid, x1, x2) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at((lo + hi) / 2., y1, y2)
}

/// Things entering: a quick start that settles.
pub fn ease_out(t: f32) -> f32 {
    cubic_bezier(0.32, 0.72, 0., 1., t)
}

/// Things on screen that move.
pub fn ease_in_out(t: f32) -> f32 {
    cubic_bezier(0.645, 0.045, 0.355, 1., t)
}

#[derive(Clone, Copy)]
struct Tween {
    from: f32,
    to: f32,
    at: Instant,
    dur: Duration,
    curve: fn(f32) -> f32,
}

impl Tween {
    fn rest(v: f32) -> Self {
        Tween {
            from: v,
            to: v,
            at: Instant::now(),
            dur: Duration::ZERO,
            curve: ease_out,
        }
    }

    fn now(&self) -> (f32, bool) {
        if self.dur.is_zero() {
            return (self.to, false);
        }
        let t = (self.at.elapsed().as_secs_f32() / self.dur.as_secs_f32()).min(1.);
        (self.from + (self.to - self.from) * (self.curve)(t), t < 1.)
    }
}

/// The value under `id` this frame, on its way to `target` over `dur`; a new target starts from
/// where the value is. Frames are asked for only while it moves; reduced motion jumps.
pub fn tween(
    window: &mut Window,
    cx: &mut App,
    id: impl Into<ElementId>,
    target: f32,
    dur: Duration,
    curve: fn(f32) -> f32,
) -> f32 {
    let still = cx.reduce_motion();
    let state = window.use_keyed_state(id.into(), cx, |_, _| Tween::rest(target));
    let (v, moving, to) = {
        let s = state.read(cx);
        let (v, moving) = s.now();
        (v, moving, s.to)
    };
    if (to - target).abs() > f32::EPSILON {
        state.update(cx, |s, _| {
            *s = Tween {
                from: if still { target } else { v },
                to: target,
                at: Instant::now(),
                dur: if still { Duration::ZERO } else { d(dur) },
                curve,
            }
        });
        if still {
            return target;
        }
        window.request_animation_frame();
        return v;
    }
    if moving && !still {
        window.request_animation_frame();
        return v;
    }
    target
}

/// 0..1 toward `on` (hover, a switch).
pub fn fade(window: &mut Window, cx: &mut App, id: impl Into<ElementId>, on: bool, dur: Duration) -> f32 {
    tween(window, cx, id, if on { 1. } else { 0. }, dur, ease_out)
}

/// How far a new step has come in (0 → 1 over PAGE, eased out), counted from `since`; asks for
/// frames until it is in. `None` since: no entrance (the first screen: Windows shows the window).
pub fn step_in(window: &mut Window, cx: &App, since: Option<Instant>) -> f32 {
    let Some(at) = since else {
        return 1.;
    };
    if cx.reduce_motion() {
        return 1.;
    }
    let t = at.elapsed().as_secs_f32() / d(PAGE).as_secs_f32();
    if t >= 1. {
        return 1.;
    }
    window.request_animation_frame();
    ease_out(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_run_from_zero_to_one_without_turning_back() {
        for f in [ease_out, ease_in_out] {
            assert_eq!(f(0.), 0.);
            assert_eq!(f(1.), 1.);
            let mut last = 0.;
            for i in 1..=50 {
                let v = f(i as f32 / 50.);
                assert!(v + 1e-4 >= last);
                last = v;
            }
        }
        assert!(ease_out(0.2) > 0.4);
        assert!((ease_in_out(0.5) - 0.5).abs() < 0.02);
    }
}
