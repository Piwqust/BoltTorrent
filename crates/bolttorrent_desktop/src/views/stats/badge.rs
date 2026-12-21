//! The «Награды» tile of the Statistics screen: the newest awards and the next ones with their
//! progress. A badge opens the gallery at itself, «Все награды →» opens it at the start. The
//! rules live in bolttorrent_services, the badges in `views::achievements`.

use crate::theme::KeyStop as _;
use std::cmp::Reverse;

use gpui_kit::{
    Div, Entity, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use crate::{
    api::AwardState,
    i18n::{L, Lang, lang},
    model::AppModel,
    theme::Palette,
    views::{
        achievements::{
            accent,
            art::{Shown, badge},
            copy, status_line,
        },
        dialogs::tip,
    },
};


/// How many badges the tile shows.
const SHOWN: usize = 4;

/// «Марафон»: 30 days of upload in a row (the statistics' tests check their streak by it).
#[cfg(test)]
pub(super) fn marathon_earned(longest_upload_streak: u32) -> bool {
    u64::from(longest_upload_streak) >= crate::api::Award::Streak30.rule().target
}

/// The badges of the tile: the newest earned (two, or more while little is ahead) and then the
/// closest ahead. A secret never shows before it is earned.
fn pick(list: &[AwardState]) -> Vec<&AwardState> {
    let mut earned: Vec<&AwardState> = list.iter().filter(|s| s.earned()).collect();
    earned.sort_by_key(|s| Reverse(s.earned_unix));
    let mut ahead: Vec<&AwardState> = list
        .iter()
        .filter(|s| !s.earned() && !copy::hidden(s))
        .collect();
    // The catalogue's order among equals: the easier step of a family first.
    ahead.sort_by(|a, b| b.fraction().total_cmp(&a.fraction()));
    let newest = earned.len().min(SHOWN.saturating_sub(ahead.len().min(2)));
    earned
        .into_iter()
        .take(newest)
        .chain(ahead)
        .take(SHOWN)
        .collect()
}

/// The tile fits the 180 px the Statistics screen gives its lower row at the smallest window:
/// a line of four badges; the head's caption («Все награды →») opens the gallery.
/// `docked`: on the main window's Statistics; in the Statistics window of its own the gallery
/// opens in the main window, which comes forward to show it. `panel`: the screen's own card.
pub(super) fn tile(
    list: &[AwardState],
    model: &Entity<AppModel>,
    docked: bool,
    panel: Div,
    wide: bool,
    p: &Palette,
) -> Div {
    // In a window that has the room the trophies take it.
    let trophy = if wide { 92. } else { 68. };
    let earned = list.iter().filter(|s| s.earned()).count();
    let caption = match lang() {
        Lang::En => format!("{earned} of {} · All awards →", list.len()),
        Lang::Ru => format!("{earned} из {} · Все награды →", list.len()),
        Lang::PtBr => format!("{earned} de {} · Todas as conquistas →", list.len()),
    };
    let (hover, press) = (p.raise_2, p.raise_3);
    let item = |s: &AwardState| {
        let a = s.award;
        let model = model.clone();
        div()
            .id(SharedString::from(format!("stats-ach-{}", a.rule().key)))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(4.))
            .text_center()
            // A shade over the badge and its words, on a box a little bigger than them; the
            // margins give the padding back, so the row stays where it was.
            .p(px(4.))
            .m(px(-4.))
            .rounded(crate::theme::r(10.))
            .cursor_pointer()
            .key_stop()
            .hover(move |s| s.bg(hover))
            .active(move |s| s.bg(press))
            .tooltip(tip(copy::name(s)))
            .child(badge(a, Shown::of(s), trophy))
            .child(
                div()
                    .max_w_full()
                    .text_size(crate::theme::fs(12.))
                    .line_height(crate::theme::fs(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if s.earned() { p.text } else { p.text_2 })
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .child(copy::name(s)),
            )
            .child(status_line(s, trophy + 4., p))
            .on_click(move |_, _, cx| {
                model.update(cx, |m, cx| m.open_achievements(true, Some(a), cx));
                if !docked {
                    crate::views::mini::show_main(cx);
                }
            })
    };
    // The newest on the left, what comes next on the right; each group as wide as its badges.
    let (got, ahead): (Vec<&AwardState>, Vec<&AwardState>) =
        pick(list).into_iter().partition(|s| s.earned());
    let group = |label: &'static str, items: &[&AwardState]| {
        div()
            .flex_grow(items.len() as f32)
            .flex_basis(px(0.))
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(crate::theme::fs(11.))
                    .line_height(crate::theme::fs(13.))
                    .text_color(p.text_3)
                    .child(label),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.))
                    .children(items.iter().map(|s| item(s))),
            )
    };
    let mut row = div().flex().items_start().gap(px(16.));
    if !got.is_empty() {
        row = row.child(group(L("Latest", "Последние"), &got));
    }
    if !got.is_empty() && !ahead.is_empty() {
        row = row.child(div().w(px(1.)).h(px(trophy + 36.)).mt(px(6.)).bg(p.line));
    }
    if !ahead.is_empty() {
        row = row.child(group(L("Next", "Следующие"), &ahead));
    }
    let model = model.clone();
    let (link, lit) = (p.text_3, accent(p));
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .text_size(crate::theme::fs(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .whitespace_nowrap()
                .child(L("Badges", "Награды")),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("stats-ach-all")
                .px(px(6.))
                .py(px(3.))
                .mx(px(-6.))
                .my(px(-3.))
                .rounded(crate::theme::r(6.))
                .text_size(crate::theme::fs(11.5))
                .text_color(link)
                .whitespace_nowrap()
                .cursor_pointer()
                .key_stop()
                .hover(move |s| s.text_color(lit))
                .active(move |s| s.text_color(lit).bg(press))
                .child(caption)
                .on_click(move |_, _, cx| {
                    model.update(cx, |m, cx| m.open_achievements(true, None, cx));
                    if !docked {
                        crate::views::mini::show_main(cx);
                    }
                }),
        );
    panel
        .flex_1()
        .flex_grow(1.2)
        .min_w_0()
        .child(head)
        // The badges in the middle of the free height.
        .child(div().flex_1().flex().flex_col().justify_center().child(row))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Award;

    fn state(award: Award, value: u64, earned: Option<u64>) -> AwardState {
        let r = award.rule();
        AwardState {
            award,
            group: r.group,
            tier: r.tier,
            unit: r.metric.unit(),
            value,
            target: r.target,
            earned_unix: earned,
            past: false,
            seen: true,
        }
    }

    fn awards(v: Vec<&AwardState>) -> Vec<Award> {
        v.into_iter().map(|s| s.award).collect()
    }

    #[test]
    fn the_tile_shows_the_newest_then_the_closest() {
        assert!(marathon_earned(30));
        assert!(!marathon_earned(29));
        let list = vec![
            state(Award::FirstCopy, 300, Some(10)),
            state(Award::Ratio2, 300, Some(30)),
            state(Award::Ratio5, 300, None),
            state(Award::Streak7, 7, Some(20)),
            state(Award::Streak30, 23, None),
            state(Award::Up10T, 1, None),
            state(Award::Lightspeed, 99 << 20, None),
        ];
        assert_eq!(
            awards(pick(&list)),
            vec![
                Award::Ratio2,
                Award::Streak7,
                Award::Streak30,
                Award::Ratio5
            ]
        );
        // Nothing earned: four ahead, never a hidden secret.
        let fresh: Vec<_> = list.iter().map(|s| state(s.award, s.value, None)).collect();
        let picked = awards(pick(&fresh));
        assert_eq!(picked.len(), 4);
        assert!(!picked.contains(&Award::Lightspeed));
        // Little ahead: more of the earned.
        let done: Vec<_> = list
            .iter()
            .filter(|s| s.award != Award::Lightspeed)
            .map(|s| state(s.award, s.value, Some(s.value)))
            .collect();
        assert_eq!(pick(&done).len(), 4);
    }
}
