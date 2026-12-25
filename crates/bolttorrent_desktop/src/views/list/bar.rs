//! The one bar of the list, in rows and in the table: how much of a torrent is here, and once it
//! is here in full, how much of it was given back on the way to its goal. The language of a video
//! player: what is loaded, and what of that is played. It never becomes a map of pieces: a cell with
//! one piece of twenty was half lit there, and a download at 22 % looked full.
//!
//! In a row the bar is more than that ([`strip`], round 44): the road of a seed with the steps of its
//! tenfold, the mark of what it grows into at the end, and the last 24 hours growing from it as
//! columns; over a download's bar its last half hour. The dates of the steps are the details'.

use gpui_kit::{Canvas, Div, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px};

use crate::{
    api::{Kind, StateName, Torrent},
    i18n::{Lf},
    miles::{self, Rank, mile},
    present::{copies, share_unknown},
    theme::Palette,
    views::tablo::meters,
};

use super::{sort::have_of, ui::tip};

/// What a bar shows, each a share from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Fill {
    /// So much of it is here, or of its check or move is done.
    Part(f32),
    /// All of it is here, and it gave so much of the way to its goal.
    Whole(f32),
}

/// Everything chosen is here, so what tells is how many copies it gave away.
pub(super) fn whole(t: &Torrent) -> bool {
    !t.state.on_files() && (t.kind == Kind::Air || t.finished) && t.direct.is_none()
}

impl Fill {
    pub fn of(t: &Torrent) -> Fill {
        if share_unknown(t) {
            // Its files wait for a check: what is there is not known yet.
            Fill::Part(0.)
        } else if t.share_is_of_files() {
            Fill::Part(t.check_fraction.unwrap_or(0.))
        } else if whole(t) {
            Fill::Whole(miles::given(t))
        } else {
            Fill::Part(have_of(t) as f32)
        }
    }
}

/// It works now; the bar of one that stands is paler.
fn runs(t: &Torrent) -> bool {
    match t.state {
        StateName::Seeding | StateName::Downloading | StateName::Moving => true,
        StateName::Checking => !t.check_waits(),
        _ => false,
    }
}

/// The bar of `t`, `h` high; its width comes from the layout.
pub(super) fn bar(t: &Torrent, h: f32, p: &Palette) -> Canvas<()> {
    let k = if runs(t) { 1. } else { 0.55 };
    let on = p.text.opacity(k);
    match Fill::of(t) {
        Fill::Part(share) => meters::meter(share, h, on, p.piece_miss),
        Fill::Whole(share) => {
            // The ground of a whole one is itself a full bar, softer.
            meters::meter(share, h, on, meters::ink_soft(p).opacity(k.max(0.75)))
        }
    }
}

/// What a torrent has grown into, after its name. None before its first copy is out.
pub(super) fn rank_mark(id: impl Into<SharedString>, t: &Torrent, tips: bool, p: &Palette) -> Option<Stateful<Div>> {
    let rank = Rank::of(copies(t)).filter(|_| whole(t))?;
    let id: SharedString = id.into();
    let name = id.to_string();
    Some(
        div()
            .id(id)
            .debug_selector(move || name)
            .flex_shrink_0()
            .font_weight(FontWeight::NORMAL)
            .child(meters::rank_mark(rank, true, p.text_2))
            .when(tips, |d| d.tooltip(tip(rank_words(rank)))),
    )
}

/// How wide `rank_mark` is with the gap before it, if there is one.
pub(super) fn rank_w(t: &Torrent) -> f32 {
    if whole(t) && Rank::of(copies(t)).is_some() { RANK_W } else { 0. }
}

pub(super) const RANK_GAP: f32 = 7.;
pub(super) const RANK_W: f32 = 16. + RANK_GAP;

fn rank_words(r: Rank) -> String {
    let name = r.name();
    match r {
        Rank::Shoot => Lf!("{name}: the first full copy is given away", "{name}: отдана первая полная копия"),
        _ => Lf!(
            "{name}: {mile} copies given away",
            "{name}: роздано {mile} копий",
            mile = mile(r.opens_at()).trim_end_matches('×'),
        ),
    }
}

/// How tall the bar of a row and of a table's cell is.
pub(super) const ROW: f32 = 6.;
pub(super) const CELL: f32 = 5.;

/// The strip of a row: as high as the row's two lines, the road in the middle of the second.
pub(super) const STRIP_H: f32 = 37.;
/// The lower part, which the buttons leave free: the road and the air around it.
pub(super) const ROAD_ZONE: f32 = 13.;
const ROAD_UNDER: f32 = 5.;
/// The buttons that come over the columns: they end over the road.
pub(super) const TOOLS_H: f32 = 28.;
pub(super) const TOOLS_TOP: f32 = STRIP_H - ROAD_ZONE - TOOLS_H;
/// The columns: so high at most, so far over the road.
const GRASS: f32 = 19.;
const GRASS_OVER: f32 = 2.;
/// A step behind or ahead on the road, and the mark at its end with the air before it.
const PIP: f32 = 13.;
const SIGN: f32 = 16.;
const SIGN_GAP: f32 = 7.;
/// The room of the mark: the road and its columns end so far before the strip does.
pub(super) const TAIL: f32 = SIGN + SIGN_GAP;

/// The road of `t` in its row, `w` wide, and what grows from it. The room of the mark is left in every
/// row, so that all roads end on one line.
pub(super) fn strip(t: &Torrent, w: f32, minutes: Option<&[u64]>, p: &Palette) -> Div {
    let road_w = w - TAIL;
    let runs = runs(t);
    let seeds = whole(t);
    // Towards a limit of its own, or done with it, there is one goal and no steps.
    let walks = seeds && t.state != StateName::Done && miles::goal_limit(t).is_none();
    let place = miles::Place::of(copies(t));
    let road = match walks {
        true => meters::road(&place, PIP, ROW, p).when(!runs, |d| d.opacity(0.55)),
        false => bar(t, ROW, p),
    };
    let hours: Option<&[u64]> = if seeds { Some(&t.up_hours) } else { minutes };
    let hours = hours.filter(|_| road_w >= GRASS_FROM).map(|h| together(h, road_w));
    let most = hours.as_ref().and_then(|h| h.iter().copied().max()).filter(|m| *m > 0);
    let moves = runs && (t.up_bps > 0 && seeds || t.down_bps > 0 && !seeds);
    let grass = hours.zip(most).map(|(h, most)| {
        // A quiet hour beside a busy one is still seen: the root lifts the small ones.
        let heights = h.iter().map(|v| (*v as f32 / most as f32).sqrt()).collect();
        meters::grass(heights, p.text.opacity(0.42), moves.then_some(p.k))
            .absolute()
            .left_0()
            .w(px(road_w))
            .h(px(GRASS))
            .bottom(px(ROAD_UNDER + ROW + GRASS_OVER))
    });
    let next = Rank::ALL.into_iter().find(|r| f64::from(r.opens_at()) > copies(t)).filter(|_| walks);
    div()
        .relative()
        .flex_shrink_0()
        .w(px(w))
        .h(px(STRIP_H))
        .children(grass)
        .child(road.absolute().left_0().bottom(px(ROAD_UNDER)).w(px(road_w)))
        .children(next.map(|r| {
            div()
                .absolute()
                .right_0()
                .bottom(px(ROAD_UNDER + ROW / 2. - SIGN / 2.))
                .size(px(SIGN))
                .child(meters::rank_mark(r, false, p.text_3))
        }))
}

/// A shorter road stands alone: two or three columns over it tell nothing and look like dirt.
const GRASS_FROM: f32 = 90.;
/// The least a column takes with the air beside it.
const COLUMN: f32 = 5.;

/// `hours` in as many columns as `w` has room for: on a short road two or three of them stand as one,
/// the newest ones always whole.
fn together(hours: &[u64], w: f32) -> Vec<u64> {
    let by = (hours.len() as f32 * COLUMN / w.max(COLUMN)).ceil().max(1.) as usize;
    let mut out: Vec<u64> = hours.rchunks(by).map(|c| c.iter().sum()).collect();
    out.reverse();
    out
}

/// The bar in a box `w` wide.
pub(super) fn boxed(t: &Torrent, w: f32, h: f32, p: &Palette) -> Div {
    div().w(px(w)).flex_shrink_0().child(bar(t, h, p).w_full())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::list::sort::tests::torrent;

    #[test]
    fn a_short_road_has_fewer_and_wider_columns() {
        let day: Vec<u64> = (1..=24).collect();
        assert_eq!(together(&day, 240.), day);
        let half = together(&day, 100.);
        assert_eq!((half.len(), half[0], half[11]), (12, 3, 47), "two hours each");
        // Three hours each, and nothing of the day is lost.
        assert_eq!(together(&day, 41.).iter().sum::<u64>(), 300);
        assert_eq!(together(&[1, 2, 3, 4, 5], 13.), [1, 5, 9], "the newest are whole");
        assert!(together(&[], 50.).is_empty());
    }

    #[test]
    fn a_download_shows_what_is_here_and_a_whole_one_what_it_gave() {
        let mut t = torrent("t", Kind::Intake, StateName::Downloading);
        t.progress_bytes = 22;
        assert_eq!(Fill::of(&t), Fill::Part(0.22));
        // Paused, its bar is the same length.
        t.state = StateName::Paused;
        assert_eq!(Fill::of(&t), Fill::Part(0.22));
        (t.state, t.finished, t.progress_bytes) = (StateName::Seeding, true, 100);
        t.uploaded_bytes = 8;
        assert_eq!(Fill::of(&t), Fill::Whole(0.08), "of the first copy");
        // Its own limit is the goal: what the row's words say, «8 of 200».
        t.ratio_limit = Some(2.);
        assert_eq!(Fill::of(&t), Fill::Whole(0.04));
        (t.state, t.uploaded_bytes) = (StateName::Done, 200);
        assert_eq!(Fill::of(&t), Fill::Whole(1.));
        // Its files are checked: the check's own share.
        (t.state, t.check_fraction) = (StateName::Checking, Some(0.42));
        assert_eq!(Fill::of(&t), Fill::Part(0.42));
        t.check_fraction = None;
        assert_eq!(Fill::of(&t), Fill::Part(0.), "it waits for its check");
    }

    #[test]
    fn a_seed_walks_from_milestone_to_milestone() {
        let mut t = torrent("t", Kind::Air, StateName::Seeding);
        t.uploaded_bytes = 4100;
        assert_eq!(Fill::of(&t), Fill::Whole(0.7), "41 of the way from 20 to 50");
        assert_eq!(rank_w(&t), 23.);
        t.uploaded_bytes = 97;
        assert_eq!(rank_w(&t), 0., "no mark before the first copy");
        // Past its limit and seeding on, the way is the milestones' again.
        t.ratio_limit = Some(0.5);
        assert_eq!(Fill::of(&t), Fill::Whole(0.97));
    }
}
