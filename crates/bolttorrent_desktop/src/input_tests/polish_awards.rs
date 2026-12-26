//! The awards in Statistics: the card under the chart, what it says in each state, its way into
//! the gallery, and who plays on it when.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use gpui_kit::{App, Entity, Modifiers, TestAppContext};

use super::{Win, open_on};
use crate::{
    api::{
        Award, ThemePref,
        demo::{DemoAwards, DemoBackend, DemoOptions, Scenario},
    },
    app::AppView,
    appearance::MotionPref,
    model::StartOptions,
    prefs::{Look, Prefs},
    views::{
        achievements::{
            art::{self, Place, Shown},
            play::Act,
            stage::Stage,
        },
        stats::StatsView,
    },
};

/// The frames of one act: the calm loop begins there.
const ACT: u32 = 180;

fn on(cx: &mut TestAppContext, look: Look, scenario: Scenario, awards: Option<DemoAwards>) -> Win {
    let backend = DemoBackend::without_clock(DemoOptions {
        scenario,
        reach_none: false,
        awards,
        theme: ThemePref::Dark,
        update: None,
    });
    let mut w = open_on(cx, look, Arc::new(backend), Prefs::default(), StartOptions::default());
    w.wait(|m| !m.awards().is_empty());
    w
}

fn on_page<T>(w: &mut Win, ask: impl FnOnce(&StatsView, &App) -> T) -> T {
    w.cx.update(|window, cx| {
        let root = window.root::<gpui_kit::base::Root>().flatten().unwrap();
        let app = root.read(cx).view().clone().downcast::<AppView>().unwrap();
        let page = app.read(cx).stats_page();
        ask(page.read(cx), cx)
    })
}

fn stage(w: &mut Win) -> Vec<(Place, u32)> {
    on_page(w, |page, cx| page.on_stage(cx))
}

/// The newest is large, and a press on any of them opens the gallery at it.
#[gpui_kit::test]
fn the_card_leads_into_the_gallery(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = on(cx, look, Scenario::Plain, None);
        w.update_model(|m, cx| m.open_stats(cx));
        w.frames(2);
        for (id, picked) in [
            ("stats-ach-latest", "ach-picked-full_moon"),
            ("stats-ach-friday_13", "ach-picked-friday_13"),
            ("stats-ach-veteran", "ach-picked-veteran"),
            ("stats-ach-all", "ach-picked-full_moon"),
        ] {
            assert!(w.drawn(id), "{look:?}: {id}");
            w.scroll_to(id);
            w.click_at(id);
            assert!(w.read(|m| m.dialogs.achievements_open), "{look:?}: {id}");
            assert!(w.drawn(picked), "{look:?}: {id} leads to {picked}");
            w.keys("escape");
            w.tick_until("closed", |w| !w.drawn(picked));
        }
    }
}

/// Nothing yet, one, only secrets left, everything: the card says something in each.
#[gpui_kit::test]
fn every_number_of_awards_has_its_card(cx: &mut TestAppContext) {
    for (scenario, awards, there, gone) in [
        // The nearest is the large one, and the next stand beside it.
        (Scenario::Empty, None, "stats-ach-latest", "stats-ach-secrets"),
        (Scenario::Plain, Some(DemoAwards::None), "stats-ach-latest", "stats-ach-secrets"),
        (Scenario::Plain, Some(DemoAwards::One), "stats-ach-veteran", "stats-ach-secrets"),
        (Scenario::Plain, Some(DemoAwards::Secrets), "stats-ach-secrets", "stats-ach-whale"),
        (Scenario::Plain, Some(DemoAwards::All), "stats-ach-latest", "stats-ach-secrets"),
    ] {
        let mut w = on(cx, Look::Tablo, scenario, awards);
        w.update_model(|m, cx| m.open_stats(cx));
        w.frames(2);
        assert!(w.drawn("stats-awards"), "{awards:?}");
        assert!(w.drawn(there), "{awards:?}: {there}");
        assert!(!w.drawn(gone), "{awards:?}: {gone}");
    }
}

/// It comes with its scene once, when it is seen, and is simply there after that. With a dialog
/// over the page nobody plays, and what was not seen is still to come.
#[gpui_kit::test]
fn an_award_arrives_once_when_it_is_seen(cx: &mut TestAppContext) {
    let mut w = on(cx, Look::Tablo, Scenario::Plain, None);
    let met = |w: &mut Win| w.read(|m| m.prefs.stats.award.clone());
    w.update_model(|m, cx| {
        let mut a = m.prefs.appearance.clone();
        a.motion = MotionPref::Full;
        m.set_appearance(a, cx);
    });
    w.update_model(|m, cx| {
        m.open_settings(true, None, cx);
        m.open_stats(cx);
    });
    w.frames(2);
    assert_eq!((stage(&mut w), met(&mut w)), (Vec::new(), None), "under a dialog");
    let began = Instant::now();
    w.update_model(|m, cx| m.open_settings(false, None, cx));
    w.frames(1);
    // It has begun, from its first frame: it is no further than the time that went by. It plays by the
    // real clock, and a slow computer takes seconds for these pictures.
    let now = stage(&mut w);
    let (stood, took) = (met(&mut w), began.elapsed());
    let most = (took.as_secs_f32() * 60.) as u32 + 1;
    assert!(matches!(now[..], [(Place::Latest(_), t)] if t <= most), "{now:?} after {took:?}");
    if took < Duration::from_millis(1500) {
        assert_eq!(stood, None, "it has not stood up yet");
    }
    std::thread::sleep(Duration::from_millis(2300));
    w.frames(1);
    assert_eq!(met(&mut w).as_deref(), Some("full_moon"));
    // Away and back: it lives, it does not come again.
    w.update_model(|m, cx| m.close_stats(cx));
    w.update_model(|m, cx| m.open_stats(cx));
    w.frames(1);
    std::thread::sleep(Duration::from_millis(1000));
    w.frames(1);
    let now = stage(&mut w);
    assert!(matches!(now[..], [(Place::Latest(_), t)] if t >= ACT), "{now:?}");

    // The pointer rests on another one: that one lives.
    let b = w.cx.debug_bounds("stats-ach-veteran").unwrap();
    w.cx.simulate_mouse_move(b.center(), None, Modifiers::none());
    w.frames(1);
    let passed = stage(&mut w).into_iter().find(|(p, _)| *p == Place::Shelf(Award::Veteran));
    assert!(passed.is_none_or(|(_, t)| t == ACT), "only passed over so far: {passed:?}");
    w.cx.simulate_mouse_move(b.center() - gpui_kit::point(gpui_kit::px(400.), gpui_kit::px(400.)), None, Modifiers::none());
    w.frames(1);
    assert!(!stage(&mut w).iter().any(|(p, _)| *p == Place::Shelf(Award::Veteran)), "it never moved");
    w.cx.simulate_mouse_move(b.center(), None, Modifiers::none());
    w.frames(2);
    w.cx.executor().advance_clock(Duration::from_millis(100));
    w.frames(3);
    assert!(stage(&mut w).iter().any(|(p, _)| *p == Place::Shelf(Award::Veteran)));

    // Out of the page for a while: no picture is left.
    w.update_model(|m, cx| m.close_stats(cx));
    assert!(w.cx.update(|_, cx| art::held(art::Room::Stats, cx)) > 0);
    for _ in 0..2 {
        w.cx.executor().advance_clock(Duration::from_secs(61));
        w.settle();
    }
    assert_eq!(w.cx.update(|_, cx| art::held(art::Room::Stats, cx)), 0);
}

/// The page is open, and its window goes in the tray with a frame it still owes the trophy. In the next
/// one the trophy goes on.
#[gpui_kit::test]
fn the_trophies_go_on_in_the_next_window(cx: &mut TestAppContext) {
    let mut w = super::add_window::with_the_rest(on(cx, Look::Tablo, Scenario::Plain, None));
    full_motion(&mut w);
    w.update_model(|m, cx| m.open_stats(cx));
    let goes_on = |w: &mut Win| {
        let first = on_page(w, StatsView::painted);
        (0..500).any(|_| {
            std::thread::sleep(Duration::from_millis(10));
            // Nobody draws the window but the frames it was asked for.
            w.cx.update(|window, cx| window.simulate_next_frame(cx));
            w.settle();
            !first.is_empty() && on_page(w, StatsView::painted) != first
        })
    };
    w.frames(3);
    assert!(goes_on(&mut w));
    let mut w = w.through_the_tray();
    assert!(goes_on(&mut w), "it stands still");
}

/// With reduced motion nothing plays, and the award counts as seen all the same.
#[gpui_kit::test]
fn reduced_motion_stands_still(cx: &mut TestAppContext) {
    let mut w = on(cx, Look::Tablo, Scenario::Plain, None);
    w.update_model(|m, cx| m.open_stats(cx));
    w.frames(3);
    assert_eq!(stage(&mut w), Vec::new());
    assert_eq!(w.read(|m| m.prefs.stats.award.clone()).as_deref(), Some("full_moon"));
}

// ---- the window of awards (round 44) ----------------------------------------------------------------

fn full_motion(w: &mut Win) {
    w.update_model(|m, cx| {
        let mut a = m.prefs.appearance.clone();
        a.motion = MotionPref::Full;
        m.set_appearance(a, cx);
    });
}

fn gallery(w: &mut Win) -> (Entity<Stage>, usize) {
    w.cx.update(|window, cx| {
        let root = window.root::<gpui_kit::base::Root>().flatten().unwrap();
        let app = root.read(cx).view().clone().downcast::<AppView>().unwrap();
        let view = app.read(cx).awards();
        let view = view.read(cx);
        (view.stage(), view.made)
    })
}

/// What each trophy of the window does now.
fn acts(w: &mut Win) -> std::collections::HashMap<Place, Act> {
    let (stage, _) = gallery(w);
    w.cx.update(|_, cx| stage.read(cx).acts()).into_iter().collect()
}

/// Real time and the clock of the test together: a play goes by the first, a rest of the pointer
/// by the second.
fn pass(w: &mut Win, ms: u64) {
    for _ in 0..ms.div_ceil(20) {
        std::thread::sleep(Duration::from_millis(20));
        w.cx.executor().advance_clock(Duration::from_millis(20));
        w.frames(1);
    }
}

fn point_at(w: &mut Win, id: &'static str) {
    let b = w.cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
    w.cx.simulate_mouse_move(b.center(), None, Modifiers::none());
    w.frames(1);
}

/// What `place` does first once it moves (a busy computer takes its time to draw it).
fn first_act(w: &mut Win, place: Place) -> Act {
    for _ in 0..300 {
        pass(w, 20);
        if let Some(act) = acts(w).get(&place) {
            return *act;
        }
    }
    panic!("{place:?} never moved");
}

fn rests(w: &mut Win, place: Place) {
    for _ in 0..400 {
        pass(w, 20);
        if !acts(w).contains_key(&place) {
            return;
        }
    }
    panic!("{place:?} never came to rest");
}

/// Which of its plays an act is.
fn play_of(act: Act) -> u8 {
    match act {
        Act::Play(which) => which,
        act => panic!("{act:?} is no play"),
    }
}

/// The owner's «когда я навожу, там запускается анимация»: a card plays at once when the pointer rests
/// on it, a hand passing over many leaves them still, and the window itself is not made again
/// for any of it.
#[gpui_kit::test]
fn a_card_plays_under_the_pointer(cx: &mut TestAppContext) {
    let mut w = on(cx, Look::Tablo, Scenario::Few, None);
    full_motion(&mut w);
    w.update_model(|m, cx| m.open_achievements(true, Some(Award::Ratio2), cx));
    pass(&mut w, 400);
    let place = |a| Place::Card(a);
    // Over five of them quickly: nobody begins.
    for id in ["ach-first_copy", "ach-ratio_2", "ach-ratio_5", "ach-ratio_10"] {
        point_at(&mut w, id);
    }
    let now = acts(&mut w);
    assert!(!now.contains_key(&place(Award::FirstCopy)) && !now.contains_key(&place(Award::Ratio2)), "{now:?}");
    let first = play_of(first_act(&mut w, place(Award::Ratio10)));
    let (stage, _) = gallery(&mut w);
    let frame = |w: &mut Win| {
        w.cx.update(|_, cx| stage.update(cx, |_, cx| cx.notify()));
        w.settle();
    };
    // Now and then the engine has news of the awards, and then the window is made again.
    let alone = (0..20).any(|_| {
        let (_, made) = gallery(&mut w);
        frame(&mut w);
        gallery(&mut w).1 == made
    });
    assert!(alone, "a trophy that plays draws itself alone");
    // The pointer goes: it plays to the end, and rests.
    point_at(&mut w, "ach-f-all");
    rests(&mut w, place(Award::Ratio10));
    // Back again: something else.
    assert!(art::plays(Award::Ratio10, Shown::Earned) > 1);
    point_at(&mut w, "ach-ratio_10");
    assert_ne!(play_of(first_act(&mut w, place(Award::Ratio10))), first, "the same one twice in a row");
}

/// What comes is a surprise: each time the pointer comes back the trophy does something else than the last time,
/// wherever it stands, also while it still lives from the time before.
#[gpui_kit::test]
fn it_never_does_the_same_twice_in_a_row(cx: &mut TestAppContext) {
    let mut w = on(cx, Look::Tablo, Scenario::Few, None);
    full_motion(&mut w);
    let (a, card, step) = (Award::Ratio50, Place::Card(Award::Ratio50), Place::Step(Award::Ratio50));
    assert!(art::plays(a, Shown::Earned) > 1);
    w.update_model(|m, cx| m.open_achievements(true, Some(Award::Ratio2), cx));
    pass(&mut w, 400);
    let mut last = None;
    let mut new = |now: Act, how: &str| assert_ne!(last.replace(now), Some(now), "{how}");
    // Asked at once: what it stands ready with is what it plays.
    point_at(&mut w, "ach-ratio_50");
    let (stage, _) = gallery(&mut w);
    let ready = w.cx.update(|_, cx| stage.read(cx).ready_with(card)).expect("it gets ready while the pointer rests");
    let now = first_act(&mut w, card);
    assert_eq!(now, ready, "the pictures drawn ahead are those of another play");
    new(now, "the first");
    // Into its calm, away and back before the loop is over: it does not wait for its rest.
    let until = |w: &mut Win, calm: bool| {
        for _ in 0..400 {
            pass(w, 20);
            match acts(w).get(&card) {
                Some(act) if (*act == Act::Calm) == calm => return *act,
                Some(_) => {}
                None => panic!("it rests already"),
            }
        }
        panic!("never");
    };
    until(&mut w, true);
    point_at(&mut w, "ach-f-all");
    point_at(&mut w, "ach-ratio_50");
    new(until(&mut w, false), "back in its loop");
    // The same trophy in another place knows what it did here.
    point_at(&mut w, "ach-step-ratio_50");
    new(first_act(&mut w, step), "as a step");
}

/// The row of Statistics: there too it is another one each time.
#[gpui_kit::test]
fn the_row_of_statistics_surprises(cx: &mut TestAppContext) {
    let mut w = on(cx, Look::Tablo, Scenario::Plain, None);
    full_motion(&mut w);
    w.update_model(|m, cx| m.open_stats(cx));
    pass(&mut w, 100);
    let row: Vec<(&'static str, Award)> = Award::all()
        .filter(|a| art::plays(*a, Shown::Earned) > 1)
        .map(|a| (&*Box::leak(format!("stats-ach-{}", a.rule().key).into_boxed_str()), a))
        .filter(|(id, _)| w.cx.debug_bounds(id).is_some())
        .collect();
    let (id, a) = *row.first().expect("one with two plays stands in the row");
    w.scroll_to(id);
    let does = |w: &mut Win| {
        point_at(w, id);
        for _ in 0..300 {
            pass(w, 20);
            let now = on_page(w, |page, cx| page.acts(cx)).into_iter().find(|(p, _)| *p == Place::Shelf(a));
            if let Some((_, act)) = now {
                return play_of(act);
            }
        }
        panic!("{id} never moved");
    };
    let first = does(&mut w);
    w.cx.simulate_mouse_move(gpui_kit::point(gpui_kit::px(4.), gpui_kit::px(4.)), None, Modifiers::none());
    for _ in 0..400 {
        pass(&mut w, 20);
        if !stage(&mut w).iter().any(|(p, _)| *p == Place::Shelf(a)) {
            break;
        }
    }
    assert_ne!(does(&mut w), first, "{id}");
}

/// A press on the big one, and Enter, play it, in the middle of its loop too; a step under it plays
/// under the pointer.
#[gpui_kit::test]
fn the_big_one_plays_when_pressed(cx: &mut TestAppContext) {
    let mut w = on(cx, Look::Tablo, Scenario::Few, None);
    full_motion(&mut w);
    w.update_model(|m, cx| m.open_achievements(true, Some(Award::Ratio10), cx));
    // The act that was on before it, too: on a busy computer the pointer that came with the press may ask for one more
    // play when the first is as good as over.
    let until = |w: &mut Win, act: Act| {
        let mut before = None;
        for _ in 0..400 {
            pass(w, 20);
            match acts(w).get(&Place::Panel) {
                Some(now) if *now == act => return before,
                now => before = now.copied().or(before),
            }
        }
        panic!("the big one: never {act:?}");
    };
    until(&mut w, Act::Calm);
    // Asked right after the press, before the clock has gone on.
    let next = |w: &mut Win| {
        let (stage, _) = gallery(w);
        w.cx.update(|_, cx| stage.read(cx).next_act())
    };
    w.click_at("ach-picked-ratio_10");
    let first = next(&mut w).unwrap();
    // The way into the play is a piece of the loop: first the play, then the calm after it.
    until(&mut w, first);
    let last = until(&mut w, Act::Calm).unwrap_or(first);
    // The press gave it the keyboard. It does the other thing it knows.
    w.press("enter");
    assert_ne!(play_of(next(&mut w).unwrap()), play_of(last), "Enter");
    point_at(&mut w, "ach-step-ratio_5");
    play_of(first_act(&mut w, Place::Step(Award::Ratio5)));
}

/// With reduced motion nothing plays, pointed at or pressed.
#[gpui_kit::test]
fn reduced_motion_keeps_the_window_still(cx: &mut TestAppContext) {
    let mut w = on(cx, Look::Tablo, Scenario::Few, None);
    w.update_model(|m, cx| m.open_achievements(true, Some(Award::Ratio2), cx));
    point_at(&mut w, "ach-ratio_5");
    pass(&mut w, 200);
    w.click_at("ach-picked-ratio_2");
    pass(&mut w, 100);
    assert_eq!(acts(&mut w), Default::default());
}

/// The three lists have what their names and numbers say, and everything stands somewhere.
#[gpui_kit::test]
fn each_tab_has_its_awards(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = on(cx, look, Scenario::Few, None);
        w.update_model(|m, cx| m.open_achievements(true, None, cx));
        w.frames(2);
        let ids: Vec<(&'static str, bool)> = w.read(|m| {
            let named = |a: Award| -> &'static str { Box::leak(format!("ach-{}", a.rule().key).into_boxed_str()) };
            m.awards().iter().map(|s| (named(s.award), s.earned())).collect()
        });
        for (id, _) in &ids {
            assert!(w.drawn(id), "{look:?}: {id} is in the list of all");
        }
        assert!(w.drawn("ach-near-veteran"), "{look:?}: the nearest stands on top");
        for (tab, earned) in [("ach-f-earned", true), ("ach-f-ahead", false)] {
            w.click_at(tab);
            w.frames(2);
            for (id, got) in &ids {
                assert_eq!(w.drawn(id), *got == earned, "{look:?} {tab}: {id}");
            }
        }
    }
}
