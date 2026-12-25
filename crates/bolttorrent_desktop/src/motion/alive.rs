//! Every icon of the set is a little alive (round 46). The owner: «я бы хотел, чтобы, когда я навожу или
//! нажимаю на вот такие очень маленькие иконки, они хоть немного анимировались, чтобы прям чувствовалось»,
//! and that goes for the ones that do nothing too: the tree beside a name, a flag, a clock.
//!
//! An icon moves once when the pointer comes to it, or to the control it stands in, and once more when it
//! is pressed; under the button it is a little smaller. What each does is in one table, [`Gesture::of`]: a
//! tree sways, an eye blinks, the hands of a clock go round, an arrow goes its way. Who draws an icon has
//! nothing to do for it: `theme::icon`, `theme::svg_icon` and the rest are all drawn here ([`icon`]).
//!
//! * In a control that answers the hand (`touch`), or in a thing that says it feels it
//!   ([`super::touch::Touch::feels`]), the icon moves with the whole of it.
//! * Anywhere else it has a small field of its own, [`REACH`] past its sides.
//! * Only the hand starts it: neither a scroll under a resting pointer, nor news, nor the keyboard. With
//!   reduced motion nothing moves.
//!
//! Icons have no ids, so the few that move at the moment are remembered by their place (`TOUCHED`). An icon
//! at rest costs what it did, and asks for no frame.

use std::{cell::RefCell, time::Duration};

use gpui_kit::{
    App, Bounds, Canvas, DispatchPhase, EntityId, Hitbox, HitboxBehavior, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Styled as _, TransformationMatrix, Window,
    WindowId, canvas, point, px, radians, size,
};

use super::{
    d, ease_in_out, ease_out, ms,
    touch::{Hand, hand_of},
};
use crate::theme;

/// The move of an icon that does something: short, the hand waits for it.
const QUICK: Duration = ms(260);
/// Of one that swings and comes to rest.
const SWING: Duration = ms(620);
/// Of one that goes all the way round.
const ROUND: Duration = ms(560);
const BLINK: Duration = ms(240);
/// So far past its sides an icon feels the pointer.
pub const REACH: f32 = 5.;
/// So much smaller it is under the button.
const PUSH: f32 = 0.16;
/// An icon that moved less than this since the last frame is the same one.
const SAME: f32 = 12.;

// ---- what each does ------------------------------------------------------------------------------------

/// The one move of an icon under the pointer. It ends as it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    None,
    /// So far that way, px, and back.
    Go(f32, f32),
    /// So many degrees round, to where it looks the same.
    Turn(f32),
    /// So many degrees to a side, and back.
    Tilt(f32),
    /// So much smaller or bigger, and back.
    Swell(f32),
    /// The other drawing first, then its own: a folder that opens.
    From(&'static str),
    /// It stands on its foot and swings by so many degrees, less and less: a tree in the wind.
    Sway(f32),
    /// It hangs by its top and swings: a bell, a tag, a medal.
    Ring(f32),
    /// To and fro on the spot, px: it says no.
    Shake(f32),
    /// Off the ground by so much, px, and once more, lower.
    Hop(f32),
    /// It shuts and opens again.
    Blink,
    /// Into the ground and up out of it.
    Grow,
    /// Two beats.
    Beat(f32),
    /// Round its upright axis, as a coin.
    Flip,
}

impl Gesture {
    /// What each icon of the set does. A name that is not here swells a little.
    pub fn of(name: &str) -> Gesture {
        use Gesture::*;
        match name {
            // Ways: they go theirs.
            "arrow-up" | "arrow-up-to-line" | "upload" | "circle-arrow-up" | "chevron-up" | "chevrons-up"
            | "file-up" | "circle-chevron-up" | "sort-ascending" | "sunrise" | "folder-input" => Go(0., -2.4),
            "arrow-down" | "arrow-down-to-line" | "download" | "circle-arrow-down" | "chevron-down"
            | "chevrons-down" | "file-down" | "inbox" | "circle-chevron-down" | "save" | "sort-descending" => Go(0., 2.4),
            "play" | "chevron-right" | "arrow-right" | "fast-forward" | "circle-play" | "log-out" | "log-in"
            | "file-input" | "panel-right-close" | "panel-left-open" | "square-terminal" | "arrow-left-right"
            | "toggle-right" | "delete" => Go(2., 0.),
            "chevron-left" | "panel-right" | "panel-right-open" | "panel-left" | "panel-left-close" => Go(-2., 0.),
            "panel-bottom" => Go(0., 1.6),
            "panel-bottom-open" => Go(0., -1.6),
            "external-link" | "send" | "copy" | "rocket" | "files" | "picture-in-picture-2" => Go(1.7, -1.7),
            // Round: where a quarter, a half or a whole turn looks the same.
            "plus" | "x" | "close" | "command" | "circle-plus" | "square-plus" | "circle-x" | "layout-grid"
            | "maximize" | "minimize" | "asterisk" => Turn(90.),
            "refresh-cw" | "arrow-up-down" | "hourglass" | "chevrons-up-down" | "replace" => Turn(180.),
            "settings" => Turn(60.),
            // The hands of a clock go round, and back in time where it is about that.
            "clock" | "disc" | "radar" | "circle-dashed" | "sun" | "at-sign" => Turn(360.),
            "history" | "timer-reset" => Turn(-360.),
            "atom" => Turn(120.),
            "rotate-ccw" | "undo-2" => Tilt(-28.),
            // Tools: a turn of the wrist.
            "search" | "telescope" | "clapperboard" | "pencil" | "square-pen" | "eraser" | "ruler" | "hand"
            | "scan-search" | "text-search" | "folder-search" | "user-search" | "user-pen" | "moon" => Tilt(-13.),
            "gauge" | "wrench" | "magnet" | "feather" | "satellite-dish" | "cable" | "link" | "music"
            | "sun-moon" | "puzzle" | "palette" | "sparkles" => Tilt(13.),
            "pause" | "circle-pause" | "list-filter" | "rows" | "table-2" | "columns-3" | "folder" | "file-check"
            | "file-plus" | "funnel" | "funnel-x" | "circle-stop" | "square" | "handshake" | "layers" | "unplug"
            | "plug" | "archive" => Swell(-0.16),
            "folder-open" => From("folder"),
            // What grows, and what stands in the wind.
            "sprout" | "shoot" => Grow,
            "tree" | "grove" | "forest" | "taiga" | "signpost" => Sway(13.),
            "flag" => Sway(-14.),
            "info" | "circle-question-mark" | "message-circle-question" | "badge-info" => Sway(15.),
            // What hangs.
            "bell" | "bell-ring" => Ring(18.),
            "tag" | "medal" | "timer" | "map-pin" | "pin" | "key-round" | "trophy" => Ring(13.),
            "trash" | "megaphone" | "calendar" | "calendar-days" | "calendar-clock" => Ring(9.),
            // What is wrong, or shut.
            "lock" | "lock-keyhole" | "file-lock" | "ban" | "circle-alert" | "triangle-alert" | "octagon-alert"
            | "shield-x" | "server-off" | "wifi-off" | "user-x" => Shake(1.8),
            // Whoever lives there.
            "users" | "user" | "user-plus" | "contact" | "bot" | "ghost" | "house" | "package" | "package-check"
            | "message-square" | "mail" | "droplet" => Hop(2.6),
            "eye" | "eye-off" | "spy" | "glasses" => Blink,
            "heart-pulse" | "radio-tower" | "rss" | "radio" | "router" | "cpu" => Beat(0.13),
            "globe" | "badge-check" | "circle-check" => Flip,
            // It turns by itself while something is waited for, or it is held.
            "loader" | "loader-circle" | "grip-vertical" => None,
            _ => Swell(0.16),
        }
    }

    pub fn takes(self) -> Duration {
        use Gesture::*;
        match self {
            None | Go(..) | Tilt(_) | Swell(_) | From(_) => QUICK,
            Turn(deg) if deg.abs() <= 90. => QUICK,
            Turn(_) | Grow | Beat(_) | Flip => ROUND,
            Sway(_) | Ring(_) | Shake(_) | Hop(_) => SWING,
            Blink => BLINK,
        }
    }

    /// The drawing at `t` of its way, how far it is moved, turned and scaled.
    fn pose(self, t: f32) -> Pose {
        use std::f32::consts::{PI, TAU};
        // There and back, quicker to go than to come.
        let bump = (PI * ease_out(t).powf(1.4)).sin();
        // `n` times to and fro, less and less.
        let swing = |n: f32| (TAU * n * t).sin() * (1. - t).powf(1.6);
        let rest = Pose::default();
        match self {
            Gesture::None => rest,
            Gesture::Go(x, y) => Pose { go: point(px(x * bump), px(y * bump)), ..rest },
            Gesture::Turn(deg) => Pose { turn: deg * ease_in_out(t), ..rest },
            Gesture::Tilt(deg) => Pose { turn: deg * bump, ..rest },
            Gesture::Swell(by) => Pose { scale: (1. + by * bump, 1. + by * bump), ..rest },
            Gesture::From(other) if t < 0.36 => Pose { other: Some(other), ..rest },
            // It opens with a little lift.
            Gesture::From(_) => Pose { go: point(px(0.), px(-bump)), ..rest },
            Gesture::Sway(deg) => Pose { turn: deg * 1.5 * swing(1.5), about: (0.5, 0.92), ..rest },
            Gesture::Ring(deg) => Pose { turn: deg * 1.5 * swing(2.), about: (0.5, 0.08), ..rest },
            Gesture::Shake(by) => Pose { go: point(px(by * 1.5 * swing(3.)), px(0.)), ..rest },
            Gesture::Hop(high) => {
                // The first hop takes a little over half of the time, the second is a third as high.
                let arc = |u: f32| 4. * u * (1. - u);
                let up = if t < 0.54 { arc(t / 0.54) } else if t < 0.88 { 0.32 * arc((t - 0.54) / 0.34) } else { 0. };
                // It gives a little where it lands.
                let land = |at: f32| 1. - ((t - at).abs() / 0.09).min(1.);
                let give = 0.12 * land(0.54).max(0.4 * land(0.88));
                Pose {
                    go: point(px(0.), px(-high * up)),
                    scale: (1. + give * 0.6, 1. - give),
                    about: (0.5, 0.95),
                    ..rest
                }
            }
            Gesture::Blink => Pose { scale: (1., 1. - 0.9 * (PI * t).sin().powi(2)), ..rest },
            Gesture::Grow => {
                let k = along(t, &[(0., 1.), (0.26, 0.66), (0.66, 1.12), (1., 1.)]);
                Pose { scale: (k, k), about: (0.5, 0.95), ..rest }
            }
            Gesture::Beat(by) => {
                let k = 1. + by * (TAU * t).sin().abs() * if t < 0.5 { 1. } else { 0.7 };
                Pose { scale: (k, k), ..rest }
            }
            Gesture::Flip => Pose { scale: ((PI * ease_in_out(t)).cos().abs().max(0.06), 1.), ..rest },
        }
    }
}

/// The value at `t` on a soft line through `keys`.
fn along(t: f32, keys: &[(f32, f32)]) -> f32 {
    let i = keys.iter().rposition(|k| k.0 <= t).unwrap_or(0).min(keys.len() - 2);
    let ((t0, a), (t1, b)) = (keys[i], keys[i + 1]);
    let u = ((t - t0) / (t1 - t0)).clamp(0., 1.);
    a + (b - a) * u * u * (3. - 2. * u)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    go: Point<Pixels>,
    /// Degrees.
    turn: f32,
    scale: (f32, f32),
    /// The point it turns and grows about, as shares of its box.
    about: (f32, f32),
    other: Option<&'static str>,
}

impl Default for Pose {
    fn default() -> Self {
        Pose { go: point(px(0.), px(0.)), turn: 0., scale: (1., 1.), about: (0.5, 0.5), other: None }
    }
}

impl Pose {
    fn matrix(&self, b: Bounds<Pixels>, scale: f32) -> TransformationMatrix {
        if (self.go, self.turn, self.scale) == (Pose::default().go, 0., (1., 1.)) {
            return TransformationMatrix::unit();
        }
        let foot = b.origin + point(b.size.width * self.about.0, b.size.height * self.about.1);
        TransformationMatrix::unit()
            .translate(foot.scale(scale) + self.go.scale(scale))
            .rotate(radians(self.turn.to_radians()))
            .scale(size(self.scale.0, self.scale.1))
            .translate(foot.scale(-scale))
    }
}

// ---- the icons that move by themselves -------------------------------------------------------------------

/// An icon the pointer came to, known by its place.
struct Touched {
    window: WindowId,
    view: EntityId,
    name: SharedString,
    at: Point<Pixels>,
    hand: Hand,
}

thread_local! {
    static TOUCHED: RefCell<Vec<Touched>> = const { RefCell::new(Vec::new()) };
}

/// Which icon it is.
#[derive(Clone)]
struct Which {
    window: WindowId,
    view: EntityId,
    name: SharedString,
    at: Point<Pixels>,
}

impl Which {
    fn is(&self, t: &Touched) -> bool {
        let near = |a: Pixels, b: Pixels| (a - b).as_f32().abs() < SAME;
        (t.window, t.view) == (self.window, self.view)
            && t.name == self.name
            && near(t.at.x, self.at.x)
            && near(t.at.y, self.at.y)
    }

    /// What `f` does with it, if the pointer came to it.
    fn known<R>(&self, f: impl FnOnce(&mut Touched) -> R) -> Option<R> {
        TOUCHED.with_borrow_mut(|all| all.iter_mut().find(|t| self.is(t)).map(f))
    }

    /// The pointer came: the others are left, and those that came to rest are forgotten.
    fn come(&self, takes: Duration, still: bool) {
        TOUCHED.with_borrow_mut(|all| {
            for t in all.iter_mut().filter(|t| !self.is(t)) {
                t.hand.look(false, still);
            }
            all.retain(|t| self.is(t) || t.hand.since().is_some_and(|s| s < d(SWING)));
            let i = all.iter().position(|t| self.is(t)).unwrap_or_else(|| {
                let Which { window, view, name, at } = self.clone();
                all.push(Touched { window, view, name, at, hand: Hand::new(false) });
                all.len() - 1
            });
            // Left and come back in the middle of its move: it goes on with that one.
            let busy = all[i].hand.since().is_some_and(|s| s < d(takes));
            all[i].hand.come(!busy, still);
        });
    }
}

/// An icon of the set, solid when `filled`, in `color` or else the colour of the text around it.
pub fn icon(name: &str, side: f32, filled: bool, color: Option<Hsla>) -> Canvas<Option<Hitbox>> {
    let side = px(theme::icon_size(side));
    let (path, gesture) = (theme::icon_path(name, filled), Gesture::of(name));
    let name: SharedString = name.to_owned().into();
    canvas(
        move |b: Bounds<Pixels>, window, _| {
            (gesture != Gesture::None).then(|| window.insert_hitbox(b.dilate(px(REACH)), HitboxBehavior::Normal))
        },
        move |b, hit, window, cx| {
            let color = color.unwrap_or_else(|| window.text_style().color);
            let Some(hit) = hit else {
                // The set has every icon it is asked for (a test says so).
                let _ = window.paint_svg(b, path, None, TransformationMatrix::unit(), color, cx);
                return;
            };
            let which = Which {
                window: window.window_handle().window_id(),
                view: window.current_view(),
                name,
                at: b.center(),
            };
            let around = hand_of(window, false);
            let own = which.known(|t| {
                t.at = which.at;
                (t.hand.since(), t.hand.now())
            });
            let with = around.borrow();
            let takes = d(gesture.takes());
            let way = |since: Option<Duration>| {
                since.filter(|s| *s < takes).map(|s| s.as_secs_f32() / takes.as_secs_f32())
            };
            // The one that began last.
            let since = with.since().into_iter().chain(own.and_then(|(s, _)| s)).min();
            let t = way(since).filter(|_| !cx.reduce_motion());
            // The shade of a control asks for its frames by itself.
            let (_, pushed, _) = with.now();
            let (_, pressed, on_way) = own.map_or((0., 0., false), |(_, now)| now);
            drop(with);
            let mut pose = t.map_or_else(Pose::default, |t| gesture.pose(t));
            let push = 1. - PUSH * pushed.max(pressed);
            pose.scale = (pose.scale.0 * push, pose.scale.1 * push);
            let path = pose.other.map_or(path, |other| theme::icon_path(other, filled));
            let _ = window.paint_svg(b, path, None, pose.matrix(b, window.scale_factor()), color, cx);
            if t.is_some() || on_way {
                window.request_animation_frame();
            }
            listen(which, own.is_some(), gesture.takes(), hit, window);
        },
    )
    .size(side)
    .flex_shrink_0()
}

/// Whether the pointer is on it: nothing lies between and nothing is carried.
fn over(hit: &Hitbox, window: &Window, cx: &App) -> bool {
    hit.is_hovered(window) && !cx.has_active_drag()
}

fn listen(which: Which, known: bool, takes: Duration, hit: Hitbox, window: &mut Window) {
    let around = hand_of(window, false);
    let (w, h) = (which.clone(), hit.clone());
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        let over = over(&h, window, cx);
        // Every icon in sight is asked at every move: most of them are far away.
        if !over && TOUCHED.with_borrow(Vec::is_empty) {
            return;
        }
        let was = w.known(|t| t.hand.over()).unwrap_or(false);
        if over == was {
            return;
        }
        let still = cx.reduce_motion();
        if !over {
            w.known(|t| t.hand.look(false, still));
        } else if !still && !around.borrow().holds() {
            w.come(takes, still);
            cx.notify(w.view);
        }
    });
    // The pointer came to it: a press counts from now on.
    if !known {
        return;
    }
    let w = which.clone();
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture
            && e.button == MouseButton::Left
            && over(&hit, window, cx)
            && w.known(|t| t.hand.press(true)) == Some(true)
        {
            w.known(|t| t.hand.look(true, cx.reduce_motion()));
            cx.notify(w.view);
        }
    });
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Capture && which.known(|t| t.hand.press(false)) == Some(true) {
            let still = cx.reduce_motion();
            which.known(|t| {
                let over = t.hand.over();
                t.hand.look(over, still);
                t.hand.again(still);
            });
            cx.notify(which.view);
        }
    });
}

/// How many icons are on the move by themselves.
#[cfg(test)]
pub fn moving() -> Vec<String> {
    TOUCHED.with_borrow(|all| {
        all.iter().filter(|t| t.hand.since().is_some_and(|s| s < d(SWING))).map(|t| t.name.to_string()).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> impl Iterator<Item = &'static str> {
        crate::icons::FILES.iter().filter_map(|(path, _)| {
            let name = path.strip_prefix("icons/")?.strip_suffix(".svg")?;
            (!name.contains('/')).then_some(name)
        })
    }

    #[test]
    fn every_icon_moves_and_ends_where_it_began() {
        for name in names() {
            let g = Gesture::of(name);
            assert_eq!(g == Gesture::None, ["loader", "loader-circle", "grip-vertical"].contains(&name), "{name}");
            for t in [0., 1.] {
                let end = g.pose(t);
                assert!(end.go.x.as_f32().abs() < 0.01 && end.go.y.as_f32().abs() < 0.01, "{name} at {t}");
                assert!((end.scale.0 - 1.).abs() < 0.01 && (end.scale.1 - 1.).abs() < 0.01, "{name} at {t}");
                let looks_the_same = matches!(g, Gesture::Turn(_)) && (end.turn % 60. == 0. || end.turn % 90. == 0.);
                assert!(end.turn.abs() < 0.1 || looks_the_same, "{name} at {t}: {}", end.turn);
                assert!(t == 0. || end.other.is_none(), "{name}");
            }
            if let Gesture::From(other) = g {
                assert!(crate::icons::find(&format!("icons/{other}.svg")).is_some(), "{other}");
            }
        }
    }

    /// Seen, and no more than that: a small sign that jumps about would be in the way.
    #[test]
    fn a_move_is_seen_and_stays_small() {
        for name in names().filter(|n| Gesture::of(n) != Gesture::None) {
            let g = Gesture::of(name);
            let poses: Vec<Pose> = (0..=100).map(|i| g.pose(i as f32 / 100.)).collect();
            let most = |f: &dyn Fn(&Pose) -> f32| poses.iter().map(f).fold(0., f32::max);
            let go = most(&|p| p.go.x.as_f32().abs().max(p.go.y.as_f32().abs()));
            let turn = most(&|p| p.turn.abs());
            let scale = most(&|p| (p.scale.0 - 1.).abs().max((p.scale.1 - 1.).abs()));
            let other = matches!(g, Gesture::From(_));
            assert!(other || go > 0.9 || turn > 7. || scale > 0.1, "{name}: nobody sees it");
            assert!(go < 3., "{name} goes {go} px");
            assert!(matches!(g, Gesture::Turn(_)) || turn < 30., "{name} turns by {turn}");
        }
    }

    /// What the table names is in the set: a name with a slip in it would swell like the rest.
    #[test]
    fn the_table_knows_the_names() {
        let source = include_str!("alive.rs");
        let table = source.split("pub fn of(").nth(1).unwrap().split("pub fn takes").next().unwrap();
        let all: Vec<&str> = names().collect();
        let mut n = 0;
        for name in table.split('"').skip(1).step_by(2) {
            assert!(all.contains(&name), "no icon «{name}»");
            n += 1;
        }
        assert!(n > 100, "{n}");
    }
}
