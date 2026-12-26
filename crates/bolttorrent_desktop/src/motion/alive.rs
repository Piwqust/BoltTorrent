//! Icons that do what they mean, once, when the hand comes to them (round 50). The owner on micro-animations: «чтобы
//! они были прям приятные, не резкие, минималистичные», and not one after another: «все вот эти иконки я бы не ставил…
//! достаточно в какие-то определённые места их оставить».
//!
//! So an icon stands still everywhere, but in a few places: the marks of the milestones (a tree sways), the tabs of
//! the title and its two tools, the ways to something new above the list, the foot of the details. Such a place asks
//! for [`icon`] by itself; who draws with `theme::icon` and the rest gets a drawing that never moves.
//!
//! How one moves is in one table, [`ALIVE`], and holds to these rules:
//!
//! * One part moves against the others, and the rest stands as its frame: the needle of the gauge, the check on the
//!   sheet, the crown on its trunk. An icon that is shaken as a whole says nothing.
//! * It moves by two or three pixels, slows down and speeds up softly, comes back a little past its place, as a thing
//!   with some spring in it does, and ends as it began. (One or two pixels were too few to be seen: «можно даже чуть
//!   поактивней», the owner, 2026-12-26.)
//! * A hand that only passes by starts nothing ([`DWELL`]), and a move that began goes to its end: nothing is cut off,
//!   nothing begins anew in the middle.
//! * The trees are different: they answer a passing hand too, as if it had brushed them. Each coming is a gust from the
//!   side of the hand and a breath after it; gusts add up, and the trees of a wood take each one after another.
//! * Only the hand starts it: no scroll under a resting pointer, no news, no keyboard. With reduced motion all stand.
//!
//! To see them side by side and large: `moves_for_a_page` below and `docs\internal\round50-icons\make.py`.

use std::{borrow::Cow, cell::RefCell, f32::consts::PI, rc::Rc, time::Instant};

use gpui_kit::{
    Bounds, Canvas, Div, ElementId, Hsla, InteractiveElement as _, ParentElement as _, Pixels, SharedString, Stateful,
    Styled as _, TransformationMatrix, Window, canvas, div, point, px, radians, size,
};

use super::{
    slow,
    touch::{Hand, Touch as _, hand_of},
};
use crate::theme;

/// So long the hand has to stay for an icon to move, ms.
const DWELL: f32 = 60.;
/// So long a gust presses on a tree, and so long all the trees of a wood are in motion after it.
const GUST: f32 = 380.;
const WIND: f32 = 2520.;
/// The wind breathes: after so many ms it comes again, so much weaker, and finds the tree swinging the same way.
const AGAIN: (f32, f32) = (1040., 0.35);
/// A gust is under way when the hand comes: the answer is seen sooner.
const HEAD: f32 = 50.;
/// A stem gives less the further it leans: gusts that add up come no nearer than this, in steady winds.
const STIFF: f32 = 1.3;
/// The wind goes through a wood at so many ms for a unit of the grid.
const PACE: f32 = 13.;
/// The rings of a signal follow each other by so many ms.
const BEHIND: f32 = 210.;
/// No more gusts at a time.
const GUSTS: usize = 3;
/// Once in so many gusts a leaf falls, and at the first.
const LEAVES: u32 = 2;
/// What changes its shape is drawn anew so often, ms.
const FRAME: f32 = 16.;

// ---- what an icon is made of ----------------------------------------------------------------------------

/// The way of a number: it is so much at so many ms, and goes softly from one to the next.
type Way = &'static [(f32, f32)];

#[derive(Clone, Copy)]
enum Drawing {
    None,
    /// A file of its own.
    Is(&'static str),
    /// It changes its shape: the file at so many ms.
    Bends(fn(f32) -> String),
}

/// A thing that stands on a stem and leans in the wind.
#[derive(Clone, Copy)]
struct Stem {
    /// So many degrees under a steady gust.
    by: f32,
    /// How long a swing takes, ms, and how soon it tires.
    beat: f32,
    damp: f32,
    /// It follows so many ms after its foot.
    late: f32,
}

/// Where a leaf lets go: the middle of the crown and so far from it to the side the wind goes, and how far it drifts.
#[derive(Clone, Copy)]
struct Leaf {
    from: (f32, f32),
    out: f32,
    drift: f32,
}

/// A part of an icon, in the line drawing and in the solid one. Places and lengths are in the grid of the set, 24 wide.
#[derive(Clone, Copy)]
struct Part {
    line: Drawing,
    solid: Drawing,
    /// It turns and grows about this point.
    about: (f32, f32),
    turn: Way,
    right: Way,
    down: Way,
    wide: Way,
    high: Way,
    ink: Way,
    /// So many ms after the others.
    after: f32,
    stem: Option<Stem>,
    leaf: Option<Leaf>,
}

const fn part(line: &'static str, solid: &'static str) -> Part {
    Part {
        line: Drawing::Is(line),
        solid: Drawing::Is(solid),
        about: (12., 12.),
        turn: &[],
        right: &[],
        down: &[],
        wide: &[],
        high: &[],
        ink: &[],
        after: 0.,
        stem: None,
        leaf: None,
    }
}

impl Part {
    const fn bends(line: fn(f32) -> String, solid: Drawing) -> Part {
        Part { line: Drawing::Bends(line), solid, ..part("", "") }
    }

    const fn about(self, x: f32, y: f32) -> Part {
        Part { about: (x, y), ..self }
    }

    const fn turns(self, turn: Way) -> Part {
        Part { turn, ..self }
    }

    const fn right(self, right: Way) -> Part {
        Part { right, ..self }
    }

    const fn down(self, down: Way) -> Part {
        Part { down, ..self }
    }

    const fn high(self, high: Way) -> Part {
        Part { high, ..self }
    }

    const fn ink(self, ink: Way) -> Part {
        Part { ink, ..self }
    }

    const fn after(self, after: f32) -> Part {
        Part { after, ..self }
    }

    const fn grows(self, by: Way) -> Part {
        Part { wide: by, high: by, ..self }
    }

    /// A ring of a signal that leaves this point: it goes out and is gone, and the next one comes from within. The outer
    /// ring goes [`BEHIND`] the inner one, so there is always one of the two to be seen.
    const fn ring(self, x: f32, y: f32) -> Part {
        self.about(x, y).grows(&[(0., 1.), (260., 1.24), (261., 0.72), (680., 1.)]).ink(&[(0., 1.), (260., 0.), (261., 0.), (680., 1.)])
    }

    /// It leans in the wind by `by` degrees about its foot.
    const fn leans(self, x: f32, foot: f32, by: f32, beat: f32, damp: f32, late: f32) -> Part {
        Part { stem: Some(Stem { by, beat, damp, late }), ..self.about(x, foot) }
    }
}

struct Alive {
    name: &'static str,
    /// From its first move to its rest, ms.
    takes: f32,
    parts: &'static [Part],
}

impl Alive {
    fn wind(&self) -> bool {
        self.parts.iter().any(|p| p.stem.is_some())
    }
}

// A file of the set holds one drawing; these make the files of its parts: a line, a shape with a line round it, a shape.
macro_rules! file {
    ($a:literal, $d:literal, $z:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><path "#,
            $a, r#" d=""#, $d, r#""/>"#, $z, "</svg>"
        )
    };
}
macro_rules! line {
    ($d:literal) => {
        file!(r#"fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2""#, $d, "")
    };
}
macro_rules! thick {
    ($d:literal) => {
        file!(r#"fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2.4""#, $d, "")
    };
}
macro_rules! full {
    ($d:literal) => {
        file!(r#"fill="currentColor" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2""#, $d, "")
    };
}
macro_rules! shape {
    ($d:literal) => {
        file!(r#"fill="currentColor" fill-rule="evenodd""#, $d, "")
    };
}

const SHEET: &str = line!("M14 2.5H7a2 2 0 0 0-2 2v15a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-12ZM14 2.5V6a1.5 1.5 0 0 0 1.5 1.5H19");
const TRAY: &str = line!("m2.5 12.5l3-7.5h13l3 7.5v5a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2Z");
/// It is drawn where it lies and carried from there.
const LEAF: Part = part(file!(r#"fill="currentColor""#, "M10.5 12a1.5 1.15 0 1 0 3 0a1.5 1.15 0 1 0-3 0Z", ""), "");
const QUARTER: Way = &[(0., 0.), (520., 96.), (790., 90.)];
const LOOK_UP: Way = &[(0., 0.), (400., -13.), (620., -13.), (1020., 2.), (1280., 0.)];
const FLAP: Way = &[(0., 1.), (300., 0.66), (400., 0.66), (740., 1.06), (960., 1.)];
const SQUEEZE: Way = &[(0., 1.), (240., 0.75), (560., 1.05), (780., 1.)];
const NOD: Way = &[(0., 0.), (230., -2.7), (560., 0.6), (800., 0.)];
const NEEDLE: Way = &[(0., 0.), (400., 54.), (540., 54.), (980., -9.), (1260., 0.)];

const fn leaf(of: Part, from: (f32, f32), out: f32, drift: f32) -> Part {
    Part { solid: of.line, leaf: Some(Leaf { from, out, drift }), ..of }
}

static ALIVE: &[Alive] = &[
    // The milestones, from the first copy to the ten thousandth, and the flag of those between.
    Alive {
        name: "shoot",
        takes: WIND,
        parts: &[
            part(line!("M9 21V14.5"), thick!("M9 21V14.5")).leans(9., 21., 7.6, 960., 0.22, 0.),
            part(
                line!("M9 14.5C9 8.6 13 4.5 20.5 4.5C20.5 10.6 16.4 14.5 9 14.5Z"),
                full!("M9 14.5C9 8.6 13 4.5 20.5 4.5C20.5 10.6 16.4 14.5 9 14.5Z"),
            )
            .leans(9., 14.5, 27., 960., 0.22, 40.),
            part(line!("M9 18.4C6.6 18.4 4.4 17.2 3.5 14.6"), thick!("M9 18.4C6.6 18.4 4.4 17.2 3.5 14.6"))
                .leans(9., 18.4, 24., 820., 0.22, 130.),
        ],
    },
    Alive {
        name: "tree",
        takes: WIND,
        parts: &[
            part(line!("M12 21.2V9.4M12 14.6L14.8 12"), thick!("M12 21.2V10.2")).leans(12., 21.2, 18., 1080., 0.22, 0.),
            part(line!("M12 2.8a6.4 6.4 0 1 1 0 12.8a6.4 6.4 0 1 1 0-12.8Z"), full!("M12 2.8a6.4 6.4 0 1 1 0 12.8a6.4 6.4 0 1 1 0-12.8Z"))
                .leans(12., 21.2, 25.5, 1080., 0.22, 60.),
            leaf(LEAF, (12., 11.6), 7., 2.6),
        ],
    },
    Alive {
        name: "grove",
        takes: WIND,
        parts: &[
            part(line!("M8 21.2V8.6"), thick!("M8 21.2V8.6")).leans(8., 21.2, 15.5, 1080., 0.22, 0.),
            part(line!("M8 2.8a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z"), full!("M8 2.8a5 5 0 1 1 0 10a5 5 0 1 1 0-10Z"))
                .leans(8., 21.2, 22., 1080., 0.22, 60.),
            part(line!("M18.6 21.2V13.6"), thick!("M18.6 21.2V13.6")).leans(18.6, 21.2, 15., 900., 0.22, 0.),
            part(line!("M18.6 9.8a3.2 3.2 0 1 1 0 6.4a3.2 3.2 0 1 1 0-6.4Z"), full!("M18.6 9.8a3.2 3.2 0 1 1 0 6.4a3.2 3.2 0 1 1 0-6.4Z"))
                .leans(18.6, 21.2, 21., 900., 0.22, 60.),
            leaf(LEAF, (8., 10.6), 4.6, 0.7),
        ],
    },
    Alive {
        name: "forest",
        takes: WIND,
        parts: &[
            part(line!("M8.6 21.2V16.2"), thick!("M8.6 21.2V16.2")).leans(8.6, 21.2, 14.4, 1000., 0.25, 0.),
            part(line!("M8.6 2.8L13.2 9.6H11.6L15 16.2H2.2L5.6 9.6H4Z"), full!("M8.6 2.8L13.2 9.6H11.6L15 16.2H2.2L5.6 9.6H4Z"))
                .leans(8.6, 21.2, 18., 1000., 0.25, 20.),
            part(line!("M18.6 21.2V16.2"), thick!("M18.6 21.2V16.2")).leans(18.6, 21.2, 13.2, 860., 0.25, 0.),
            part(line!("M17.4 8.8L22 16.2H18.6"), full!("M17.4 8.8L22 16.2H18.4L16 11.4Z")).leans(18.6, 21.2, 16.4, 860., 0.25, 20.),
        ],
    },
    Alive {
        name: "taiga",
        takes: WIND,
        parts: &[
            part(line!("M5 20V16.4"), thick!("M5 20V16.4")).leans(5., 20., 12.8, 860., 0.25, 0.),
            part(line!("M5.4 8.6L2 16.4H7L8.2 13.2Z"), full!("M5.4 8.6L2 16.4H7L8.2 13.2Z")).leans(5., 20., 15.4, 860., 0.25, 20.),
            part(line!("M12 21.2V16.4"), thick!("M12 21.2V16.4")).leans(12., 21.2, 13.6, 1000., 0.25, 0.),
            part(line!("M12 2.8L17 16.4H7Z"), full!("M12 2.8L17 16.4H7Z")).leans(12., 21.2, 17., 1000., 0.25, 20.),
            part(line!("M19 20V16.4"), thick!("M19 20V16.4")).leans(19., 20., 12.8, 860., 0.25, 0.),
            part(line!("M18.6 8.6L22 16.4H17L15.8 13.2Z"), full!("M18.6 8.6L22 16.4H17L15.8 13.2Z")).leans(19., 20., 15.4, 860., 0.25, 20.),
        ],
    },
    Alive {
        name: "flag",
        takes: 2100.,
        parts: &[
            part(line!("M5 21.5v-18"), line!("M5 21.5v-18")),
            Part::bends(|t| cloth(t, false), Drawing::Bends(|t| cloth(t, true))),
        ],
    },
    // The title: the tabs, the speed, the settings, the other computer.
    Alive {
        name: "radio-tower",
        takes: 900.,
        parts: &[
            part(
                line!("m7.5 21.5l4.5-12l4.5 12m-7.5-4h6m-1.75-10a1.25 1.25 0 1 1-2.5 0a1.25 1.25 0 1 1 2.5 0"),
                file!(
                    r#"fill="currentColor" stroke="currentColor" stroke-linejoin="round" stroke-width="1.75""#,
                    "M12 7.5L6.9 21.5h2.9l2.2-3.2l2.2 3.2h2.9Z",
                    r#"<circle cx="12" cy="7.5" r="2.3" fill="currentColor"/>"#
                ),
            ),
            part(line!("M8.54 5.5a4 4 0 0 0 0 4m6.92-4a4 4 0 0 1 0 4"), thick!("M7.9 5.2a4.6 4.6 0 0 0 0 4.6m8.2-4.6a4.6 4.6 0 0 1 0 4.6"))
                .ring(12., 7.5),
            part(
                line!("M5.5 3.75a7.5 7.5 0 0 0 0 7.5m13-7.5a7.5 7.5 0 0 1 0 7.5"),
                thick!("M4.6 3.2a8.6 8.6 0 0 0 0 8.6m14.8-8.6a8.6 8.6 0 0 1 0 8.6"),
            )
            .ring(12., 7.5)
            .after(BEHIND),
        ],
    },
    // Something falls into the tray, and its edge gives.
    Alive {
        name: "inbox",
        takes: 1000.,
        parts: &[
            part(TRAY, TRAY),
            Part { solid: Drawing::None, ..part(line!("M2.5 12.5h5L9 15h6l1.5-2.5h5"), "").down(&[(150., 0.), (400., 2.2), (720., -0.5), (980., 0.)]) },
            Part {
                line: Drawing::None,
                ..part("", full!("M2.5 12.5h5L9 15h6l1.5-2.5h5v5a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2Z"))
                    .about(12., 20.5)
                    .high(&[(150., 1.), (400., 0.76), (720., 1.05), (980., 1.)])
            },
            part(line!("M10 8.6h4"), line!("M10 8.6h4"))
                .down(&[(0., -1.6), (380., 3.6)])
                .ink(&[(0., 0.), (130., 1.), (260., 1.), (400., 0.)]),
        ],
    },
    // A live chart: one column gives, its neighbours take. They end inside the line they stand on.
    Alive {
        name: "chart-column",
        takes: 1120.,
        parts: &[
            part(line!("M2.5 20.5h19"), shape!("m2.4 19.51l-.32.08l-.33.25l-.18.32l-.07.4l.08.32l.21.32l.29.2l.4.1h19.04l.4-.09l.29-.21l.21-.32l.08-.32l-.06-.4l-.2-.33l-.32-.24l-.4-.09Z")),
            part(line!("M4.5 19.5v-6A1.5 1.5 0 0 1 6 12h3.5v7.5"), shape!("M5.6 11.04l-.64.19l-.37.21l-.3.24l-.45.56l-.24.56l-.1.72l.02 4.32l.08.09l.16.07l4.32-.02l.15-.14l.02-.16l-.02-6.48l-.11-.16L8 11Z"))
                .about(12., 19.)
                .high(&[(0., 1.), (300., 1.3), (700., 0.94), (960., 1.)]),
            part(line!("M9.5 19.5V5.5A1.5 1.5 0 0 1 11 4h2a1.5 1.5 0 0 1 1.5 1.5v14"), shape!("m10.64 3.03l-.27.17l-.39.64l-.15.48l-.08.64l.02 12.88l.15.14l.08.02l4.08-.02l.15-.14l.02-.16V5.12l-.08-.8l-.15-.48l-.16-.32l-.23-.32l-.19-.15l-.56-.05Z"))
                .about(12., 19.)
                .high(&[(0., 1.), (300., 0.84), (700., 1.04), (960., 1.)])
                .after(70.),
            part(line!("M14.5 19.5v-11H18a1.5 1.5 0 0 1 1.5 1.5v9.5"), shape!("m15.92 7.52l-.15.16l-.02.08l.02 10.08l.15.14l.08.02l4.32-.02l.16-.14l.02-.16V10l-.05-.48l-.14-.48l-.27-.48l-.28-.33l-.48-.37l-.48-.22l-.4-.1l-.4-.04Z"))
                .about(12., 19.)
                .high(&[(0., 1.), (300., 1.15), (700., 0.96), (960., 1.)])
                .after(140.),
        ],
    },
    // The heads go their ways, and the shaft reaches after them.
    Alive {
        name: "arrow-up-down",
        takes: 900.,
        parts: &[
            part(line!("M12 3v18"), file!(r#"fill="none" stroke="currentColor" stroke-width="3.04""#, "M12 6v12", ""))
                .high(&[(0., 1.), (270., 1.23), (620., 0.94), (880., 1.)]),
            part(line!("M6.5 8.5L12 3l5.5 5.5"), full!("M12 3L6.5 8.5h11Z")).down(&[(0., 0.), (270., -2.1), (620., 0.5), (880., 0.)]),
            part(line!("M6.5 15.5L12 21l5.5-5.5"), full!("M12 21l-5.5-5.5h11Z")).down(&[(0., 0.), (270., 2.1), (620., -0.5), (880., 0.)]),
        ],
    },
    Alive {
        name: "gauge",
        takes: 1280.,
        parts: &[
            Part {
                solid: Drawing::Bends(face),
                ..part(line!("M4.5 19a9 9 0 1 1 15 0M13 14a1 1 0 1 1-2 0a1 1 0 1 1 2 0"), "")
            },
            Part { solid: Drawing::None, ..part(line!("m12 14l3.5-3.5"), "").about(12., 14.).turns(NEEDLE) },
        ],
    },
    // It rocks as if it had just come down.
    Alive {
        name: "feather",
        takes: 1500.,
        parts: &[part(
            line!("M9.4 14.6c-1.48-2.97-.18-6.13 2.23-8.17s5.2-2.23 8.17-2.23c0 2.97-.19 5.76-1.86 7.8l-3.16-.56l.93 2.79c-2.04 1.67-4.08 1.85-6.31.37M3.83 20.17L16.45 7.55"),
            shape!("m17.36 3.28l-1.2.13l-1.2.24l-1.12.35l-1.08.48l-1 .6l-.8.61l-.64.59l-.74.84l-.67.96l-.35.64l-.42 1.04l-.22.8l-.13 1.04l-.01.72l.12.96l.29 1.04l-.01.08l-5.14 5.16l-.16.31l-.05.37l.12.4l.25.3l.32.18l.32.05l.32-.06l.28-.15l5.08-5.06l.08-.02l1.2.49l.64.15l.56.07l.56.01l.56-.05l.64-.14l.56-.19l.56-.25l.64-.37l.8-.58l.26-.3l.11-.32v-.32l-.38-1.2l.01-.12L18 13l.4-.11l.32-.27l.4-.54l.59-1.04l.47-1.2l.24-.96l.2-1.12l.1-1.04l.07-2.64l-.09-.32l-.17-.24l-.21-.17l-.32-.13l-1.76.01Zm-1.24 3.6l.28-.07l.24.02l.24.11l.18.18l.11.24l.03.24l-.06.24l-.16.24l-6.73 6.72l-.25.14l-.24.04l-.24-.05l-.24-.14l-.18-.23l-.07-.24l.03-.32l.14-.25l6.64-6.65Z"),
        )
        .about(3.83, 20.17)
        .turns(&[(0., 0.), (330., -9.), (760., 4.6), (1140., -1.6), (1480., 0.)])],
    },
    // Eight teeth: two of them further on it looks as it did.
    Alive {
        name: "settings",
        takes: 1020.,
        parts: &[
            part(
                line!("m18.99 10.26l2.51.39v2.7l-2.51.39a7.2 7.2 0 0 1-.82 1.97l1.51 2.05l-1.92 1.92l-2.05-1.51a7.2 7.2 0 0 1-1.97.82l-.39 2.51h-2.7l-.39-2.51a7.2 7.2 0 0 1-1.97-.82l-2.05 1.51l-1.92-1.92l1.51-2.05a7.2 7.2 0 0 1-.82-1.97l-2.51-.39v-2.7l2.51-.39a7.2 7.2 0 0 1 .82-1.97L4.32 6.24l1.92-1.92l2.05 1.51a7.2 7.2 0 0 1 1.97-.82l.39-2.51h2.7l.39 2.51a7.2 7.2 0 0 1 1.97.82l2.05-1.51l1.92 1.92l-1.51 2.05a7.2 7.2 0 0 1 .82 1.97"),
                shape!("m10.48 1.52l-.4.16l-.18.16l-.16.24l-.09.32l-.27 1.76l-.06.08l-.92.39l-1.68-1.18l-.4-.13l-.32.03l-.23.09l-.22.16l-2.03 2.05l-.15.27l-.04.24l.08.48L4.63 8.4l-.43.96l-1.96.33l-.32.15l-.29.32l-.13.48l.01 2.8l.05.24l.12.24l.16.18l.24.16l.32.09l1.76.27l.08.06l.39.92l-1.18 1.68l-.13.4l.03.32l.09.23l.16.22l2.05 2.03l.27.15l.24.04l.48-.08l1.76-1.22l.96.43l.33 1.96l.15.32l.32.29l.48.13l2.8-.01l.24-.05l.24-.12l.18-.16l.16-.24l.09-.32l.27-1.76l.06-.08l.92-.39l1.68 1.18l.4.13l.32-.03l.23-.09l.22-.16l2.03-2.05l.15-.27l.04-.24l-.08-.48l-1.22-1.76l.43-.96l1.96-.33l.32-.15l.29-.32l.13-.48l-.01-2.8l-.05-.24l-.12-.24l-.16-.18l-.24-.16l-.32-.09l-1.76-.27l-.08-.06l-.39-.92l1.18-1.68l.13-.4l-.03-.32l-.09-.23l-.16-.22l-2.05-2.03l-.27-.15l-.24-.04l-.48.08l-1.76 1.22l-.96-.41l-.33-1.98l-.15-.32l-.32-.29l-.48-.13Zm1.05 7.52l.63-.03l.56.08l.64.24l.43.27l.45.41l.34.47l.26.56l.12.48l.03.64l-.08.56l-.24.64l-.27.43l-.41.45l-.47.34l-.56.26l-.48.12l-.64.03l-.56-.08l-.64-.24l-.43-.27l-.45-.41l-.34-.47l-.26-.56l-.12-.48l-.03-.64l.1-.64l.22-.56l.27-.43l.41-.45l.47-.34l.56-.26Z"),
            )
            .turns(&[(0., 0.), (720., 97.), (1000., 90.)]),
            Part { solid: Drawing::None, ..part(line!("M15 12a3 3 0 1 1-6 0a3 3 0 1 1 6 0"), "") },
        ],
    },
    Alive {
        name: "satellite-dish",
        takes: 900.,
        parts: &[
            part(line!("M3.5 7.5a7.5 7.5 0 0 0 10 10ZM8.5 12.5l3-3m-4 8.5v3.5m-3 0h6"), ""),
            part(line!("M11.5 5.5a4 4 0 0 1 4 4"), "").ring(11.5, 9.5),
            part(line!("M11.5 2A7.5 7.5 0 0 1 19 9.5"), "").ring(11.5, 9.5).after(BEHIND),
        ],
    },
    // Above the list: something new.
    Alive { name: "plus", takes: 800., parts: &[part(line!("M12 5v14m-7-7h14"), line!("M12 5v14m-7-7h14")).turns(QUARTER)] },
    Alive { name: "file-plus", takes: 800., parts: &[part(SHEET, ""), part(line!("M12 11.5v6m-3-3h6"), "").about(12., 14.5).turns(QUARTER)] },
    // It looks up, and draws its lens out.
    Alive {
        name: "telescope",
        takes: 1300.,
        parts: &[
            part(line!("m12 14l-5.5 7.5M12 14l5.5 7.5M13.5 12a1.5 1.5 0 1 1-3 0a1.5 1.5 0 1 1 3 0"), ""),
            part(line!("m13.09 5.34l-7.6 3.81a1 1 0 0 0-.45 1.34l.89 1.79a1 1 0 0 0 1.34.44l7.61-3.8"), "").turns(LOOK_UP),
            part(line!("m13.54 4l2.23-1.12a1 1 0 0 1 1.34.45l1.79 3.58a1 1 0 0 1-.44 1.34l-2.24 1.12a1 1 0 0 1-1.34-.45l-1.79-3.58A1 1 0 0 1 13.54 4"), "")
                .turns(LOOK_UP)
                .right(&[(200., 0.), (500., 1.3), (640., 1.3), (1020., 0.)])
                .down(&[(200., 0.), (500., -1.05), (640., -1.05), (1020., 0.)]),
        ],
    },
    Alive {
        name: "rss",
        takes: 900.,
        parts: &[
            part(line!("M6.375 18.5a.875.875 0 1 1-1.75 0a.875.875 0 1 1 1.75 0"), ""),
            part(line!("M5.5 11a7.5 7.5 0 0 1 7.5 7.5"), "").ring(5.5, 18.5),
            part(line!("M5.5 4.5a14 14 0 0 1 14 14"), "").ring(5.5, 18.5).after(BEHIND),
        ],
    },
    // The foot of the details.
    Alive {
        name: "folder-open",
        takes: 980.,
        parts: &[
            part(line!("M5 20a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h4l2 2h6a2 2 0 0 1 2 2v2.5"), ""),
            part(line!("m5 20l2.18-7.42a1.5 1.5 0 0 1 1.44-1.08H19.5a1.5 1.5 0 0 1 1.43 1.92l-1.51 5.14A2 2 0 0 1 17.5 20Z"), "").about(12., 20.).high(FLAP),
        ],
    },
    // The check is written once more, and stamped.
    Alive {
        name: "file-check",
        takes: 940.,
        parts: &[
            part(SHEET, ""),
            Part::bends(check, Drawing::None)
                .about(12., 15.)
                .ink(&[(0., 1.), (130., 0.), (131., 1.)])
                .grows(&[(430., 1.), (640., 1.16), (920., 1.)]),
        ],
    },
    Alive {
        name: "play",
        takes: 800.,
        parts: &[part(
                shape!("m7.44 3.59l-.4.1l-.48.21l-.48.33l-.24.22l-.34.43l-.22.4l-.23.72l-.05.56l.01 11.12l.08.48l.26.72l.32.48l.4.4l.25.19l.56.29l.48.16l.8.06l.64-.1l.72-.31l9.2-5.53l.62-.52l.48-.72l.21-.64l.07-.8l-.08-.56l-.25-.64l-.25-.42l-.32-.36l-.48-.38l-9.4-5.64l-.52-.2l-.56-.09Z"),
                shape!("m7.44 3.59l-.4.1l-.48.21l-.48.33l-.24.22l-.34.43l-.22.4l-.23.72l-.05.56l.01 11.12l.08.48l.26.72l.32.48l.4.4l.25.19l.56.29l.48.16l.8.06l.64-.1l.72-.31l9.2-5.53l.62-.52l.48-.72l.21-.64l.07-.8l-.08-.56l-.25-.64l-.25-.42l-.32-.36l-.48-.38l-9.4-5.64l-.52-.2l-.56-.09Z"),
            )
            .right(&[(0., 0.), (240., 2.5), (560., -0.6), (780., 0.)])],
    },
    Alive {
        name: "pause",
        takes: 880.,
        parts: &[
            part(
                shape!("m6.64 3.03l-.32.06l-.48.2l-.37.23l-.26.24l-.25.3l-.24.42l-.2.72v13.6l.16.64L5 20l.44.45l.4.26l.48.2l.4.07H8.8l.4-.08l.48-.2l.32-.2l.29-.26l.26-.32l.23-.4l.2-.72V5.2l-.16-.64L10.5 4l-.42-.44l-.4-.26l-.48-.2l-.4-.08Z"),
                shape!("m6.64 3.03l-.32.06l-.48.2l-.37.23l-.26.24l-.25.3l-.24.42l-.2.72v13.6l.16.64L5 20l.44.45l.4.26l.48.2l.4.07H8.8l.4-.08l.48-.2l.32-.2l.29-.26l.26-.32l.23-.4l.2-.72V5.2l-.16-.64L10.5 4l-.42-.44l-.4-.26l-.48-.2l-.4-.08Z"),
            ).high(SQUEEZE),
            part(
                shape!("m15.12 3.03l-.32.07l-.48.2l-.32.2l-.29.26l-.26.32l-.23.4l-.2.72v13.6l.16.64l.32.56l.42.44l.4.26l.48.2l.4.08h2.08l.4-.07l.4-.16l.4-.24l.31-.27l.25-.3l.24-.42l.2-.72V5.2l-.16-.64L19 4l-.44-.45l-.4-.26l-.48-.2l-.4-.07Z"),
                shape!("m15.12 3.03l-.32.07l-.48.2l-.32.2l-.29.26l-.26.32l-.23.4l-.2.72v13.6l.16.64l.32.56l.42.44l.4.26l.48.2l.4.08h2.08l.4-.07l.4-.16l.4-.24l.31-.27l.25-.3l.24-.42l.2-.72V5.2l-.16-.64L19 4l-.44-.45l-.4-.26l-.48-.2l-.4-.07Z"),
            ).high(SQUEEZE).after(80.),
        ],
    },
    Alive {
        name: "download",
        takes: 920.,
        parts: &[
            part(line!("M3.5 14.5v4a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-4"), ""),
            part(line!("M12 3.5v11m-5-5l5 5l5-5"), "").down(&[(0., 0.), (280., 3.), (640., -0.7), (900., 0.)]),
        ],
    },
    // The dots nod in turn.
    Alive {
        name: "ellipsis",
        takes: 1000.,
        parts: &[
            part(line!("M5.875 12a.875.875 0 1 1-1.75 0a.875.875 0 1 1 1.75 0"), "").down(NOD),
            part(line!("M12.875 12a.875.875 0 1 1-1.75 0a.875.875 0 1 1 1.75 0"), "").down(NOD).after(90.),
            part(line!("M19.875 12a.875.875 0 1 1-1.75 0a.875.875 0 1 1 1.75 0"), "").down(NOD).after(180.),
        ],
    },
];

// ---- what changes its shape -----------------------------------------------------------------------------

/// The cloth of the flag: its edges are one wave long, that wave goes along by twice its length, and the wind lifts it.
fn cloth(t: f32, filled: bool) -> String {
    let gone = 2. * PI * at(&[(0., 0.), (2080., 2.)], t, 0.);
    let high = -at(&[(0., 0.94), (620., 1.5), (1180., 1.36), (2080., 0.94)], t, 0.);
    let y = |x: f32| {
        // It holds at the pole.
        let held = 1. - (x - 5.) / 15.;
        high * ((2. * PI * (x - 5.) / 15. - gone).sin() + gone.sin() * held)
    };
    let edge = |i: u8, top: f32| {
        let x = 5. + 1.25 * f32::from(i);
        format!("L{x:.2} {:.2}", top + y(x))
    };
    let out: String = (0..=12).map(|i| edge(i, 3.5)).collect();
    let back: String = (0..=12).rev().map(|i| edge(i, 13.5)).collect();
    let fill = if filled { "currentColor" } else { "none" };
    svg(&format!(
        r#"<path fill="{fill}" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M{}{back}Z"/>"#,
        &out[1..],
    ))
}

/// The solid gauge: the needle is cut out of its face.
fn face(t: f32) -> String {
    let turn = at(NEEDLE, t, 0.);
    svg(&format!(
        concat!(
            r##"<mask id="m"><path fill="#fff" d="M0 0h24v24H0z"/><path stroke="#000" stroke-width="1.7" stroke-linecap="round" "##,
            r##"transform="rotate({turn:.2} 12 14)" d="M12 14l3.4-3.4"/><circle cx="12" cy="14" r="2" fill="#000"/></mask>"##,
            r##"<path fill="currentColor" mask="url(#m)" d="m11.04 4.08l-1.2.18l-1.2.35l-1.2.52l-1.12.67l-.64.48l-.96.89l-.8.97"##,
            "l-.72 1.14l-.4.83l-.44 1.25l-.25 1.2L2 13.92l.07 1.28l.26 1.36l.4 1.2l.57 1.2l.35.56l.19.23l.32.19l.32.06h14.96",
            "l.32-.04l.24-.1l.3-.26l.34-.55l.63-1.29l.42-1.28l.17-.8l.1-.8l.04-.64l-.04-1.04l-.2-1.36l-.41-1.36l-.59-1.28",
            r##"l-.39-.64l-.65-.88l-.92-.98l-1.06-.86l-1.18-.71l-1.36-.58l-1.36-.35l-1.28-.16l-.72-.01Z"/>"##,
        ),
        turn = turn,
    ))
}

/// The check on the sheet. The old one goes (its ink says how), then a pen writes it again: off at once, slower to the end.
fn check(t: f32) -> String {
    const LONG: f32 = 10.26;
    let left = 1. - ((t - 130.) / 570.).clamp(0., 1.);
    let written = if t < 130. { 1. } else { 1. - left * left * left };
    let dash = if written < 1. { format!(r#" stroke-dasharray="{:.2} 20""#, (LONG * written).max(0.05)) } else { String::new() };
    svg(&format!(
        r#"<path fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round" stroke-width="2"{dash} d="M8.5 14.75l2.5 2.5l4.5-5"/>"#
    ))
}

fn svg(body: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{body}</svg>"#)
}

// ---- how it moves ------------------------------------------------------------------------------------------

/// From 0 to 1, softly off and softly there.
fn soft(u: f32) -> f32 {
    let u = u.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

/// A number at `t` ms of its way; `rest` where it has none.
fn at(way: Way, t: f32, rest: f32) -> f32 {
    let Some(i) = way.iter().rposition(|k| k.0 <= t) else {
        return way.first().map_or(rest, |k| k.1);
    };
    let (from, a) = way[i];
    way.get(i + 1).map_or(a, |(to, b)| a + (b - a) * soft((t - from) / (to - from)))
}

/// How far a thing on a stem leans `t` ms after a gust came to it, 1 where a steady wind would hold it: it goes over,
/// swings back past the middle, less each time, and stands.
fn lean(t: f32, stem: Stem) -> f32 {
    /// It stands by then: the last of the swing fades.
    const DONE: f32 = 2300.;
    const FADES: f32 = 700.;
    const STEP: f32 = 4.;
    if t <= 0. || t >= DONE {
        return 0.;
    }
    let (w, dt) = (2. * PI / (stem.beat / 1000.), STEP / 1000.);
    let (mut x, mut v, mut now) = (0., 0., 0.);
    while now < t + HEAD {
        let breath = |from: f32| if (from..from + GUST).contains(&now) { (PI * (now - from) / GUST).sin().powi(2) } else { 0. };
        let gust = breath(0.) + AGAIN.1 * breath(AGAIN.0);
        v += (w * w * (gust - x) - 2. * stem.damp * w * v) * dt;
        x += v * dt;
        now += STEP;
    }
    x * (1. - soft((t - DONE + FADES) / FADES))
}

/// A move as it is now: so many ms old, from the left (1) or from the right (-1), with a leaf or without.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moment {
    t: f32,
    side: f32,
    leaf: bool,
}

/// How a part stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    go: (f32, f32),
    /// Degrees.
    turn: f32,
    scale: (f32, f32),
    /// How much of its colour it has.
    ink: f32,
}

const REST: Pose = Pose { go: (0., 0.), turn: 0., scale: (1., 1.), ink: 1. };

impl Part {
    /// `wood`: where the first stem of the icon stands, and the last.
    fn pose(&self, moves: &[Moment], wood: (f32, f32)) -> Pose {
        if let Some(stem) = self.stem {
            let x = self.about.0;
            let lean = |m: &Moment| {
                let before = if m.side > 0. { x - wood.0 } else { wood.1 - x };
                m.side * lean(m.t - before * PACE - stem.late, stem)
            };
            let all: f32 = moves.iter().map(lean).sum();
            return Pose { turn: stem.by * STIFF * (all / STIFF).tanh(), ..REST };
        }
        if let Some(leaf) = self.leaf {
            let fell = moves.iter().rfind(|m| m.leaf).map(|m| (((m.t - 340.) / 1300.).clamp(0., 1.), m.side));
            let (s, side) = fell.unwrap_or((0., 1.));
            // It rocks on its way down and is gone before the ground.
            let (fall, rock) = (soft(s), 2.6 * (9. * s).sin() * s * (1. - s));
            return Pose {
                go: (leaf.from.0 + side * (leaf.out + leaf.drift * fall) + rock - 12., leaf.from.1 + 9.4 * fall - 12.),
                ink: (s / 0.12).min((1. - s) / 0.35).clamp(0., 1.),
                ..REST
            };
        }
        let t = moves.first().map_or(0., |m| m.t) - self.after;
        Pose {
            go: (at(self.right, t, 0.), at(self.down, t, 0.)),
            turn: at(self.turn, t, 0.),
            scale: (at(self.wide, t, 1.), at(self.high, t, 1.)),
            ink: at(self.ink, t, 1.),
        }
    }

    /// Its file and its pose now; None where the icon has no such part.
    fn now(&self, filled: bool, moves: &[Moment], wood: (f32, f32)) -> Option<(Cow<'static, str>, Pose)> {
        match if filled { self.solid } else { self.line } {
            Drawing::None | Drawing::Is("") => None,
            Drawing::Is(file) => Some((file.into(), self.pose(moves, wood))),
            Drawing::Bends(file) => {
                let m = moves.first().copied().unwrap_or(Moment { t: 0., side: 1., leaf: false });
                let t = (m.t / FRAME).floor() * FRAME;
                Some((file(t).into(), self.pose(&[Moment { t, ..m }], wood)))
            }
        }
    }
}

impl Pose {
    fn matrix(&self, about: (f32, f32), b: Bounds<Pixels>, scale: f32) -> TransformationMatrix {
        let unit = b.size.width.as_f32() / 24.;
        let length = |v: (f32, f32)| point(px(v.0 * unit), px(v.1 * unit));
        let foot = b.origin + length(about);
        TransformationMatrix::unit()
            .translate(foot.scale(scale) + length(self.go).scale(scale))
            .rotate(radians(self.turn.to_radians()))
            .scale(size(self.scale.0, self.scale.1))
            .translate(foot.scale(-scale))
    }
}

/// What an icon in the window knows of its moves.
#[derive(Default)]
struct Life {
    /// The coming of the hand it has answered.
    seen: Option<Instant>,
    moves: Vec<(Instant, f32, bool)>,
    gusts: u32,
}

fn ms_since(at: Instant) -> f32 {
    at.elapsed().as_secs_f32() * 1000. / slow()
}

impl Life {
    /// Its moves now, the icon's middle being at `x`, and whether it wants another frame.
    fn answer(&mut self, icon: &Alive, hand: &Hand, x: Pixels) -> (Vec<Moment>, bool) {
        self.moves.retain(|m| ms_since(m.0) < icon.takes);
        let wind = icon.wind();
        let mut waits = false;
        if let Some(came) = hand.came().filter(|c| Some(c.at) != self.seen) {
            let stayed = wind || ms_since(came.at) >= DWELL;
            waits = !stayed && hand.over() && !came.pressed;
            if !waits {
                self.seen = Some(came.at);
                // A press says something to a tree; a button has its own answer to it.
                let counts = stayed && (wind || !came.pressed);
                if counts && self.moves.len() < if wind { GUSTS } else { 1 } {
                    let side = if came.from.x < x { 1. } else { -1. };
                    self.moves.push((Instant::now(), side, self.gusts.is_multiple_of(LEAVES)));
                    self.gusts += 1;
                }
            }
        }
        let now = self.moves.iter().map(|&(at, side, leaf)| Moment { t: ms_since(at), side, leaf }).collect();
        (now, waits || !self.moves.is_empty())
    }
}

/// An icon of the set that moves when the hand comes to the control it stands in (`touch::Touch::touch`,
/// `touch::Touch::feels`), solid when `filled`, in `color` or else the colour of the text around it.
pub fn icon(name: &str, side: f32, filled: bool, color: Option<Hsla>) -> Canvas<()> {
    let path = theme::icon_path(name, filled);
    let icon = ALIVE.iter().find(|a| a.name == name);
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, cx| {
            let color = color.unwrap_or_else(|| window.text_style().color);
            let moves = icon.filter(|_| !cx.reduce_motion()).map_or_else(Vec::new, |icon| {
                let hand = hand_of(window, false);
                let (moves, more) = life_of(icon.name, window).borrow_mut().answer(icon, &hand.borrow(), b.center().x);
                if more {
                    window.request_animation_frame();
                }
                moves
            });
            let Some(icon) = icon.filter(|i| !moves.is_empty() && i.has(filled)) else {
                // The set has every icon it is asked for (a test says so).
                let _ = window.paint_svg(b, path, None, TransformationMatrix::unit(), color, cx);
                return;
            };
            #[cfg(test)]
            PLAYED.with_borrow_mut(|all| all.push(icon.name));
            for p in icon.parts {
                if let Some((file, pose)) = p.now(filled, &moves, icon.wood()).filter(|(_, pose)| pose.ink > 0.01) {
                    let (file, m) = (SharedString::from(file), pose.matrix(p.about, b, window.scale_factor()));
                    let _ = window.paint_svg(b, file.clone(), Some(file.as_bytes()), m, color.opacity(pose.ink), cx);
                }
            }
        },
    )
    .size(px(theme::icon_size(side)))
    .flex_shrink_0()
}

/// [`icon`] by a glyph constant (`theme::glyph`), as a line in the colour of the text around it.
pub fn glyph(g: char, side: f32) -> Canvas<()> {
    icon(theme::glyph_key(g).unwrap_or_default(), side, false, None)
}

/// So far past its sides a mark feels the hand, px.
const REACH: f32 = 5.;

/// [`icon`] by itself: a mark that does nothing, with a field of its own around it.
pub fn mark(id: impl Into<SharedString>, name: &str, side: f32, filled: bool, color: Hsla) -> Stateful<Div> {
    div().id(id.into()).flex_shrink_0().feels_past(REACH).child(icon(name, side, filled, Some(color)))
}

/// The state of the icon being painted, kept by the id around it and its name.
fn life_of(name: &'static str, window: &mut Window) -> Rc<RefCell<Life>> {
    window.with_global_id(ElementId::Name(name.into()), |id, window| {
        window.with_element_state::<Rc<RefCell<Life>>, _>(id, |was, _| {
            let life = was.unwrap_or_default();
            (life.clone(), life)
        })
    })
}

impl Alive {
    fn has(&self, filled: bool) -> bool {
        self.parts.iter().any(|p| !matches!(if filled { p.solid } else { p.line }, Drawing::None | Drawing::Is("")))
    }

    fn wood(&self) -> (f32, f32) {
        let stems = self.parts.iter().filter(|p| p.stem.is_some()).map(|p| p.about.0);
        stems.fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(x), b.max(x)))
    }
}

#[cfg(test)]
thread_local! {
    static PLAYED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// The icons that were drawn on the move since the last time it was asked, a name for each time.
#[cfg(test)]
pub fn played() -> Vec<&'static str> {
    PLAYED.take()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::touch::Came;
    use gpui_kit::SvgRenderer;
    use std::{sync::Arc, time::Duration};

    fn once(t: f32, side: f32) -> [Moment; 1] {
        [Moment { t, side, leaf: false }]
    }

    /// Every icon with each of its drawings that has parts: the line, the solid.
    fn all() -> impl Iterator<Item = (&'static Alive, bool)> {
        ALIVE.iter().flat_map(|a| [(a, false), (a, true)]).filter(|(a, filled)| a.has(*filled))
    }

    /// How much ink lies on each point of a drawing 96 px wide.
    fn ink(of: &SvgRenderer, svg: &str) -> Vec<f32> {
        let image = of.render_single_frame(svg.as_bytes(), 2.).unwrap_or_else(|e| panic!("{e}: {svg}"));
        image.as_bytes(0).unwrap().as_chunks::<4>().0.iter().map(|p| f32::from(p[3]) / 255.).collect()
    }

    fn apart(a: &[f32], b: &[f32]) -> f32 {
        a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum::<f32>() / a.len() as f32
    }

    /// What is seen of an icon at a moment, but for the poses of its parts.
    fn whole(icon: &Alive, filled: bool, t: f32) -> String {
        let parts = icon.parts.iter().filter_map(|p| p.now(filled, &once(t, 1.), icon.wood()));
        let body = parts.filter(|(_, pose)| pose.ink > 0.01).map(|(file, _)| {
            let (_, body) = file.split_once('>').expect("a file");
            body.strip_suffix("</svg>").expect("a file").to_owned()
        });
        svg(&body.collect::<String>())
    }

    #[test]
    fn the_parts_make_the_icon() {
        let of = SvgRenderer::new(Arc::new(crate::icons::Assets));
        for (icon, filled) in all() {
            let path = theme::icon_path(icon.name, filled);
            let set = std::str::from_utf8(crate::icons::find(&path).expect("an icon of the set")).unwrap();
            let (set, parts) = (ink(&of, set), ink(&of, &whole(icon, filled, 0.)));
            let off = apart(&set, &parts);
            assert!(off < 0.012, "{} (solid: {filled}) is {off:.4} off", icon.name);
            // What bends is back in its shape at the end.
            let off = apart(&parts, &ink(&of, &whole(icon, filled, icon.takes)));
            assert!(off < 0.004, "{} (solid: {filled}) ends {off:.4} off", icon.name);
        }
    }

    /// Where a point of a part is.
    fn moved(p: &Part, pose: Pose, at: (f32, f32)) -> (f32, f32) {
        let (x, y) = ((at.0 - p.about.0) * pose.scale.0, (at.1 - p.about.1) * pose.scale.1);
        let (sin, cos) = pose.turn.to_radians().sin_cos();
        (p.about.0 + pose.go.0 + x * cos - y * sin, p.about.1 + pose.go.1 + x * sin + y * cos)
    }

    const SOME: [(f32, f32); 6] = [(4., 4.), (12., 3.), (20., 4.), (4., 20.), (12., 21.), (20., 20.)];

    #[test]
    fn a_move_is_seen_and_small_and_soft_and_ends_as_it_began() {
        for icon in ALIVE {
            let mut most = 0f32;
            for (i, p) in icon.parts.iter().enumerate().filter(|(_, p)| p.leaf.is_none()) {
                let what = format!("{} part {i}", icon.name);
                let sides: &[f32] = if icon.wind() { &[1., -1.] } else { &[1.] };
                for &side in sides {
                    let pose = |t: f32| p.pose(&once(t, side), icon.wood());
                    let rest = pose(0.);
                    assert_eq!((rest.go.0, rest.turn, rest.scale), (0., 0., (1., 1.)), "{what}");
                    let (mut was, mut t) = (rest, 0.);
                    while t < icon.takes {
                        t += 4.;
                        let now = pose(t);
                        let far = |a: Pose, b: Pose| {
                            let of = |at| (moved(p, a, at), moved(p, b, at));
                            SOME.iter().map(|&at| of(at)).map(|((x, y), (u, v))| (x - u).hypot(y - v)).fold(0., f32::max)
                        };
                        let step = far(was, now);
                        // In the first 16 ms it has hardly set off: no jerk.
                        let most_so = if t <= 16. { 0.03 } else { 0.26 };
                        // Where nothing of it is seen it may come from anywhere: the next ring of a signal does.
                        let seen = was.ink.max(now.ink) > 0.01;
                        assert!(!seen || step < most_so, "{what} jumps by {step:.3} at {t} ms");
                        assert!((was.ink - now.ink).abs() < 0.08 || p.ink.len() == 3 && t < 140., "{what} blinks at {t} ms");
                        // A thing that looks the same after a turn may go a long way round.
                        if now.turn.abs() <= 14. {
                            most = most.max(far(rest, now));
                        }
                        was = now;
                    }
                    let end = pose(icon.takes);
                    let same = [0., 45., 90.].contains(&end.turn);
                    assert!(same && end.go.0.hypot(end.go.1 - rest.go.1) < 0.01 || end.ink == 0., "{what} ends {end:?}");
                    assert_eq!((end.scale, end.ink), (rest.scale, rest.ink), "{what}");
                }
            }
            let bends = icon.parts.iter().any(|p| matches!(p.line, Drawing::Bends(_)));
            // Two pixels at least, and never so far that it is another picture.
            assert!(bends || (2.0..6.0).contains(&most), "{} goes {most:.2} of the 24", icon.name);
        }
    }

    /// Writes the moves as they are here for a page that plays them (`docs\internal\round50-icons\make.py`):
    /// `BT_MOVES=<file>.json` in the environment, `--ignored`.
    #[test]
    #[ignore = "writes a file for a page"]
    fn moves_for_a_page() {
        let part = |icon: &Alive, p: &Part, filled: bool| {
            let way = |side: f32| {
                let steps = (0..=icon.takes as usize / 16 + 1).map(|i| [Moment { t: i as f32 * 16., side, leaf: true }]);
                let poses = steps.filter_map(|m| p.now(filled, &m, icon.wood()).map(|(_, q)| q));
                poses.map(|q| [q.go.0, q.go.1, q.turn, q.scale.0, q.scale.1, q.ink]).collect::<Vec<_>>()
            };
            let mut files: Vec<String> = (0..=(icon.takes / FRAME) as usize)
                .filter_map(|i| p.now(filled, &once(i as f32 * FRAME, 1.), icon.wood()).map(|(file, _)| file.into_owned()))
                .collect();
            if files.windows(2).all(|two| two[0] == two[1]) {
                files.truncate(1);
            }
            serde_json::json!({ "about": p.about, "leaf": p.leaf.is_some(), "files": files, "ways": [way(1.), way(-1.)] })
        };
        let all = ALIVE.iter().map(|icon| {
            let of = |filled: bool| -> Vec<serde_json::Value> {
                let drawn = |p: &&Part| p.now(filled, &once(0., 1.), icon.wood()).is_some();
                icon.parts.iter().filter(drawn).map(|p| part(icon, p, filled)).collect()
            };
            let about = serde_json::json!({ "takes": icon.takes, "wind": icon.wind(), "line": of(false), "solid": of(true) });
            (icon.name.to_owned(), about)
        });
        let to = std::env::var("BT_MOVES").expect("BT_MOVES names a file");
        std::fs::write(to, serde_json::Value::Object(all.collect()).to_string()).unwrap();
    }

    /// The wind takes the trees of a wood one after another, from the side of the hand.
    #[test]
    fn the_first_tree_leans_first() {
        let grove = ALIVE.iter().find(|a| a.name == "grove").unwrap();
        let turns = |side: f32| {
            let of = |i: usize| grove.parts[i].pose(&once(220., side), grove.wood()).turn;
            (of(1), of(3))
        };
        let ((left, right), (left2, right2)) = (turns(1.), turns(-1.));
        assert!(left > 0.5 && right.abs() < left / 3., "{left} {right}");
        assert!(right2 < -0.5 && left2.abs() < -right2 / 3., "{left2} {right2}");
    }

    /// However many gusts come at a time, a tree is not laid on the ground.
    #[test]
    fn gusts_add_up_but_a_stem_is_stiff() {
        for (icon, stem) in ALIVE.iter().flat_map(|a| a.parts.iter().filter_map(move |p| p.stem.map(|s| (a, (p, s))))) {
            let (p, stem) = stem;
            let lean = |n: usize, t: f32| p.pose(&vec![Moment { t, side: 1., leaf: false }; n], icon.wood()).turn;
            let most = |n: usize| (0..icon.takes as usize / 8).map(|i| lean(n, i as f32 * 8.).abs()).fold(0., f32::max);
            let (one, all) = (most(1), most(GUSTS));
            assert!(all > one * 1.3 && all < stem.by * STIFF, "{}: {one:.1} and {all:.1} degrees", icon.name);
        }
    }

    #[test]
    fn it_answers_a_hand_that_stays_and_a_tree_one_that_passes() {
        let find = |name| ALIVE.iter().find(|a| a.name == name).unwrap();
        let (gear, tree) = (find("settings"), find("tree"));
        let came = |ago: u64, over: bool, x: f32, pressed: bool| {
            let mut hand = Hand::new(over);
            hand.comes(Came { at: Instant::now() - Duration::from_millis(ago), from: point(px(x), px(5.)), pressed });
            hand
        };
        let count = |life: &mut Life, icon: &Alive, hand: &Hand| life.answer(icon, hand, px(50.)).0.len();

        let mut life = Life::default();
        assert_eq!(life.answer(gear, &came(10, true, 0., false), px(50.)), (vec![], true), "it waits to see");
        assert_eq!(life.answer(gear, &came(10, false, 0., false), px(50.)), (vec![], false), "the hand only passed");
        let stays = came(200, true, 0., false);
        assert_eq!(count(&mut life, gear, &stays), 1);
        assert_eq!(count(&mut life, gear, &came(150, true, 0., false)), 1, "one that comes meanwhile begins nothing");
        life.moves[0].0 = Instant::now() - Duration::from_secs(3);
        assert_eq!(count(&mut life, gear, &came(150, true, 0., true)), 0, "nor does a press");
        assert_eq!(count(&mut life, gear, &came(140, true, 0., false)), 1);

        let mut life = Life::default();
        let (moves, _) = life.answer(tree, &came(1, false, 0., false), px(50.));
        assert_eq!((moves.len(), moves[0].side, moves[0].leaf), (1, 1., true), "brushed from the left, and a leaf lets go");
        let (moves, _) = life.answer(tree, &came(1, true, 90., true), px(50.));
        assert_eq!((moves.len(), moves[1].side, moves[1].leaf), (2, -1., false), "a press is a gust too");
        let (moves, _) = life.answer(tree, &came(0, true, 0., false), px(50.));
        assert!(moves[2].leaf && moves.len() == GUSTS, "every other gust takes a leaf");
        assert_eq!(count(&mut life, tree, &came(2, true, 0., false)), GUSTS);
    }
}
