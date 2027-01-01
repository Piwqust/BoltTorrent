//! Discussion #200: a new award is told of in the status bar, where it covers nothing, and not at all if nobody
//! wants to hear of it.

use std::time::Duration;

use futures::executor::block_on;
use gpui_kit::{AppContext as _, Modifiers, TestAppContext, point, px};

use super::{Win, open, open_with};
use crate::{
    api::{Award, AwardState, demo::Scenario},
    model::{SettingsSection, StartOptions},
    prefs::{AwardNews, AwardPrefs, Look, Prefs},
    views::{achievements::line::KEPT, palette::PaletteView},
};

const BOTH: [Look; 2] = [Look::Tablo, Look::Classic];

/// The list as it would be had `new` been earned this moment.
fn list(w: &mut Win, new: &[Award]) -> Vec<AwardState> {
    let all = block_on(w.read(|m| m.backend()).achievements().list()).unwrap();
    all.into_iter()
        .map(|mut s| {
            let now = new.contains(&s.award);
            s.seen = !now;
            if now {
                (s.earned_unix, s.past) = (Some(1_790_000_000), false);
            }
            s
        })
        .collect()
}

fn earn(w: &mut Win, new: &[Award]) {
    let list = list(w, new);
    w.update_model(|m, cx| {
        m.awards.told.clear();
        m.toaster.toasts.clear();
        m.set_achievements(list, cx);
    });
    w.frames(3);
}

fn toasts(w: &mut Win) -> usize {
    w.read(|m| m.toaster.toasts.len())
}

fn after(w: &mut Win, ms: u64) {
    w.cx.executor().advance_clock(Duration::from_millis(ms));
    w.frames(3);
}

fn point_at(w: &mut Win, selector: &'static str) {
    let at = w.cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not there")).center();
    w.cx.simulate_mouse_move(at, None, Modifiers::none());
    w.frames(1);
}

#[gpui_kit::test]
fn words_then_a_cup_then_the_trophy_under_the_pointer(cx: &mut TestAppContext) {
    for look in BOTH {
        let mut w = open(cx, look);
        assert!(!w.drawn("cup-line"), "{look:?}: nothing new");
        earn(&mut w, &[Award::Up1T]);
        assert_eq!(toasts(&mut w), 0, "{look:?}: no card over the window");
        assert!(w.drawn("cup-words"), "{look:?}");
        after(&mut w, 5_100);
        w.tick_until("only the cup", |w| w.drawn("cup-line") && !w.drawn("cup-words"));
        assert!(!w.drawn("cup-card"));

        // It is not for who only passes over it.
        point_at(&mut w, "cup-line");
        assert!(!w.drawn("cup-card"), "{look:?}: passed over");
        after(&mut w, 150);
        assert!(w.drawn("cup-card"), "{look:?}: the trophy");
        // Into the card, over the gap between them: it stays.
        w.cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::none());
        after(&mut w, 100);
        point_at(&mut w, "cup-card");
        after(&mut w, 1_000);
        assert!(w.drawn("cup-card"), "{look:?}: read at leisure");
        // Looked at: both are gone, and the award is not new any more.
        w.cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::none());
        after(&mut w, 300);
        w.tick_until("gone", |w| !w.drawn("cup-card") && !w.drawn("cup-line"));
        assert!(w.read(|m| m.cup.awards.is_empty()));
    }
}

#[gpui_kit::test]
fn a_press_opens_the_gallery_at_it(cx: &mut TestAppContext) {
    for look in BOTH {
        let mut w = open(cx, look);
        earn(&mut w, &[Award::Ratio2]);
        w.click_at("cup-line");
        assert!(w.drawn("ach-picked-ratio_2"), "{look:?}");
        assert!(w.read(|m| m.cup.awards.is_empty()), "{look:?}: looked at");
    }
}

/// Who opens the window for something else is not met with news: there is the cup with their number.
#[gpui_kit::test]
fn what_came_in_the_tray_is_only_a_cup(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    w.update_model(|m, cx| m.set_shown(false, cx));
    earn(&mut w, &[Award::Up1T, Award::Ratio2, Award::Ratio5]);
    assert!(w.read(|m| m.cup.awards.is_empty()), "nobody would see it");
    w.update_model(|m, cx| m.set_shown(true, cx));
    w.frames(3);
    assert_eq!(toasts(&mut w), 0);
    assert!(w.drawn("cup-line") && !w.drawn("cup-words"));
    assert_eq!(w.read(|m| (m.cup.awards.len(), m.cup.said.len())), (3, 0));
    // A day later it is gone by itself.
    after(&mut w, KEPT.as_millis() as u64 + 1000);
    assert!(w.read(|m| m.cup.awards.is_empty()));
}

/// The parts of the bar stand where they stood, with the words and without.
#[gpui_kit::test]
fn nothing_steps_aside_for_the_words(cx: &mut TestAppContext) {
    for (look, parts) in [
        (Look::Classic, ["cl-sb-free", "disk-line"]),
        (Look::Tablo, ["sb-free", "sb-session"]),
    ] {
        for width in [1430., 960.] {
            let mut w = open(cx, look);
            w.cx.simulate_resize(gpui_kit::size(px(width), px(700.)));
            w.frames(2);
            let at = |w: &mut Win| parts.map(|s| w.cx.debug_bounds(s));
            earn(&mut w, &[Award::Up1T]);
            let said = at(&mut w);
            after(&mut w, 5_100);
            w.tick_until("only the cup", |w| !w.drawn("cup-words"));
            assert_eq!(at(&mut w), said, "{look:?} at {width}");
            // And the line is inside the window, whole.
            let line = w.cx.debug_bounds("cup-line").expect("the cup");
            assert!(line.left() > px(0.) && line.right() < px(width), "{look:?} at {width}: {line:?}");
        }
    }
}

#[gpui_kit::test]
fn a_card_is_for_who_wants_it_and_silence_too(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.tell_awards(AwardNews::Card, cx));
    earn(&mut w, &[Award::Up1T]);
    assert_eq!(toasts(&mut w), 1);
    assert!(!w.drawn("cup-line"));
    // Silent from now on: the card that is out goes too.
    w.update_model(|m, cx| m.tell_awards(AwardNews::Silent, cx));
    assert_eq!(toasts(&mut w), 0);
    earn(&mut w, &[Award::Ratio2]);
    assert_eq!(toasts(&mut w), 0);
    assert!(!w.drawn("cup-line"));
    // What was not told is not news later.
    let list = list(&mut w, &[Award::Ratio2]);
    w.update_model(|m, cx| {
        m.tell_awards(AwardNews::Line, cx);
        m.set_achievements(list, cx);
    });
    w.frames(2);
    assert!(!w.drawn("cup-line"));
}

/// Without awards they are nowhere: not in Statistics, not in the palette, not told. Back again they are all there.
#[gpui_kit::test]
fn without_awards_they_are_nowhere(cx: &mut TestAppContext) {
    for look in BOTH {
        let mut w = open_with(cx, look, Scenario::Plain, Prefs::default(), StartOptions::default());
        w.wait(|m| !m.awards().is_empty());
        let hidden = |on| AwardPrefs { hidden: on, ..Default::default() };
        w.update_model(|m, cx| {
            m.set_award_prefs(hidden(true), cx);
            m.open_stats(cx);
        });
        w.frames(2);
        assert!(!w.drawn("stats-awards"), "{look:?}");
        earn(&mut w, &[Award::Up1T]);
        assert!(!w.drawn("cup-line") && toasts(&mut w) == 0, "{look:?}");
        let offered = |w: &mut Win| {
            let model = w.model.clone();
            let palette = w.cx.update(|_, cx| cx.new(|cx| PaletteView::new(model, cx)));
            w.cx.update(|_, cx| palette.read(cx).known(cx).iter().any(|(_, title, _)| title == "Open awards"))
        };
        assert!(!offered(&mut w), "{look:?}");
        w.update_model(|m, cx| m.set_award_prefs(hidden(false), cx));
        w.frames(2);
        assert!(w.drawn("stats-awards") && offered(&mut w), "{look:?}");
        assert!(!w.drawn("cup-line"), "{look:?}: nothing piled up");
    }
}

#[gpui_kit::test]
fn the_settings_have_it_all_in_one_place(cx: &mut TestAppContext) {
    let mut w = open_with(cx, Look::Tablo, Scenario::Plain, Prefs::default(), StartOptions::default());
    w.section(SettingsSection::Notifications);
    w.tick_until("the page is read", |w| w.drawn("set-al-show"));
    w.scroll_to("set-awards");
    w.click_at("set-awards");
    assert!(w.read(|m| m.prefs.awards.hidden));
    w.undo_until("awards again", |w| w.read(|m| !m.prefs.awards.hidden));
    w.scroll_to("set-award-news-1");
    w.click_at("set-award-news-1");
    assert_eq!(w.read(|m| m.prefs.awards.news), AwardNews::Card);
    w.click_at("set-award-news-2");
    assert_eq!(w.read(|m| m.prefs.awards.news), AwardNews::Silent);
}
