//! Where the parts of a row of the rows view stand, and the headings over them (`row.rs` draws both).
//! Plain arithmetic, tested without a window. Every row of a frame has the same plan, so that the
//! figures stand in columns.
//!
//! A narrow list gives way in this order: the chart of the day goes, then the total, the bar gets
//! shorter, the picture smaller, and in the narrowest it goes and the columns stand closer; the name is
//! cut last. In a wide one the bar and the chart grow, then the columns move apart, so that the middle
//! of its rows is no hole.

/// Before the picture, between it and the name, and at the row's right end.
pub const PAD_L: f32 = 15.;
const PIC_GAP: f32 = 13.;
pub const PAD_R: f32 = 12.;
/// The «⋯» at the end, and the room it stands in.
pub const TOOL: f32 = 30.;
pub const MORE: f32 = 40.;
/// Before each column.
const WAY_GAP: f32 = 24.;
const DAY_GAP: f32 = 26.;
const SUM_GAP: f32 = 16.;
const NOW_GAP: f32 = 18.;
/// The bar: as designed, and in a wide list.
const WAY: f32 = 150.;
const WAY_MOST: f32 = 250.;
/// The chart of the day: 24 columns.
const DAY: f32 = 111.;
const DAY_MOST: f32 = 159.;
/// The name keeps this much before the bar gets shorter, and before columns go.
const NAME_LEAST: f32 = 170.;
const NAME_EASY: f32 = 300.;
/// The columns move so far apart at the most, each.
const APART_MOST: f32 = 220.;
/// The picture in a list too narrow for a whole one.
const PIC_LEAST: f32 = 30.;
/// In the narrowest the columns stand so much closer.
const CLOSER: f32 = 7.;

/// What the list asks for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Need {
    /// The longest name.
    pub name: f32,
    /// The headings and the widest things under them: the bar at its shortest, the total, what goes on now.
    pub way: f32,
    pub sum: f32,
    pub now: f32,
    /// The picture, by the height of a row.
    pub pic: f32,
    /// How much bigger the text is than the design's.
    pub grow: f32,
}

/// Where everything stands, from the left edge of a row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Plan {
    pub width: f32,
    /// None in the narrowest list.
    pub pic: Option<f32>,
    pub name: f32,
    pub way: f32,
    pub day: Option<f32>,
    pub sum: Option<f32>,
    pub now: f32,
    /// How far the columns moved apart, or closer.
    apart: f32,
}

impl Plan {
    /// Where the name begins.
    pub fn name_x(&self) -> f32 {
        PAD_L + self.pic.map_or(0., |w| w + PIC_GAP)
    }

    pub fn way_gap(&self) -> f32 {
        WAY_GAP + self.apart
    }

    pub fn day_gap(&self) -> f32 {
        DAY_GAP + self.apart
    }

    pub fn sum_gap(&self) -> f32 {
        SUM_GAP + self.apart
    }

    pub fn now_gap(&self) -> f32 {
        NOW_GAP + self.apart
    }

    /// From the row's right edge to where the last column begins: what its buttons may cover.
    pub fn end(&self) -> f32 {
        PAD_R + MORE + self.now
    }

    /// The room of the name when everything else stands as it does.
    fn room(&self) -> f32 {
        self.width
            - self.name_x()
            - self.way_gap()
            - self.way
            - self.day.map_or(0., |w| w + self.day_gap())
            - self.sum.map_or(0., |w| w + self.sum_gap())
            - self.now_gap()
            - self.end()
    }
}

/// The plan of a list `width` px wide.
pub fn fit(width: f32, need: &Need) -> Plan {
    let least = NAME_LEAST * need.grow;
    let easy = need.name.clamp(least, NAME_EASY * need.grow);
    let mut p = Plan {
        width,
        pic: Some(need.pic),
        name: 0.,
        way: WAY.max(need.way),
        day: Some(DAY),
        sum: Some(need.sum),
        now: need.now,
        apart: 0.,
    };
    let short = |p: &Plan| easy - p.room();
    if short(&p) > 0. {
        p.day = None;
    }
    if short(&p) > 0. {
        p.sum = None;
    }
    if short(&p) > 0. {
        p.way = (p.way - short(&p)).max(need.way);
    }
    if short(&p) > 0. {
        p.pic = Some(need.pic.min(PIC_LEAST));
    }
    if least - p.room() > 0. {
        (p.pic, p.apart) = (None, -CLOSER);
    }
    // The name has all it asks for, and some air: the rest is shared.
    let mut rest = p.room() - need.name.max(least) - 24.;
    if rest > 0. && p.day.is_some() {
        let way = (rest * 0.4).min(WAY_MOST - WAY);
        let day = (rest * 0.18).min(DAY_MOST - DAY);
        (p.way, p.day) = ((p.way + way).floor(), Some((DAY + day).floor()));
        rest -= way + day;
        // Four columns move, and the name takes its part.
        p.apart = (rest / 5.).clamp(0., APART_MOST).floor();
    }
    p.name = p.room().max(0.).floor();
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(name: f32) -> Need {
        Need { name, way: 100., sum: 72., now: 104., pic: 38., grow: 1. }
    }

    /// Everything of a row together.
    fn sum(p: &Plan) -> f32 {
        p.name_x() + p.name + p.way_gap() + p.way
            + p.day.map_or(0., |w| w + p.day_gap())
            + p.sum.map_or(0., |w| w + p.sum_gap())
            + p.now_gap() + p.end()
    }

    #[test]
    fn the_design_has_all_of_it() {
        // His window: the list beside the details.
        let p = fit(1016., &need(352.));
        assert_eq!((p.pic, p.way, p.day, p.sum, p.now), (Some(38.), 150., Some(111.), Some(72.), 104.));
        assert_eq!(p.name, 377., "as drawn");
    }

    #[test]
    fn a_narrow_list_lets_go_in_its_order() {
        let of = |w: f32| fit(w, &need(900.));
        let left = |p: &Plan| (p.day.is_some(), p.sum.is_some(), p.way, p.pic);
        assert_eq!(left(&of(939.)), (true, true, 150., Some(38.)));
        assert_eq!(left(&of(938.)), (false, true, 150., Some(38.)));
        assert_eq!(left(&of(801.)), (false, false, 150., Some(38.)));
        // The least the list is beside the details, the smallest window, and a Mac's.
        let p = of(690.);
        assert!(p.way > 100. && p.way < 150. && p.pic == Some(38.) && p.name >= 299., "{p:?}");
        assert_eq!((of(620.).way, of(620.).pic, of(620.).name), (100., Some(30.), 264.));
        assert_eq!((of(442.).pic, of(442.).name), (None, 143.), "the name is cut last");
        // Short names keep the columns longer.
        assert!(fit(820., &need(120.)).day.is_some());
    }

    #[test]
    fn nothing_overlaps_and_nothing_is_left_at_any_width() {
        for width in (420..2600).step_by(7) {
            for name in [60., 240., 352., 900.] {
                let p = fit(width as f32, &need(name));
                assert!((sum(&p) - p.width).abs() < 1.01 || p.name == 0., "{p:?}");
                assert!(p.way >= 100. && p.way <= WAY_MOST && p.name >= 0.);
            }
        }
    }

    #[test]
    fn a_wide_list_has_no_hole_in_its_middle() {
        let p = fit(1896., &need(300.));
        assert!(p.way > 200. && p.day.unwrap() > 140., "{p:?}");
        assert!(p.now_gap() > 150. && p.name < 600., "{p:?}");
        let narrow = fit(1016., &need(300.));
        assert!(narrow.way >= 150. && narrow.name >= 300. + 20., "{narrow:?}");
    }
}
