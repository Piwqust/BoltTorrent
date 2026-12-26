//! Round 25: Statistics of one direction alone. The switch beside the period (and the palette)
//! governs the whole page, in both looks, and every state of the page can be drawn.

use gpui_kit::{
    Bounds, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext, point, px,
};

use super::{Win, open, open_with};
use crate::{
    api::{Award, demo::Scenario},
    app::AppView,
    appearance::MotionPref,
    model::StartOptions,
    prefs::{Flow, Look, Prefs},
    views::stats::StatsView,
};

fn flow(w: &mut Win) -> Flow {
    w.read(|m| m.prefs.stats.flow)
}

#[gpui_kit::test]
fn one_direction_governs_the_whole_page(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = open(cx, look);
        w.update_model(|m, cx| m.open_stats(cx));
        w.frames(2);
        assert_eq!(flow(&mut w), Flow::All);
        for id in ["stats-upload", "stats-download", "stats-ratio", "stats-peak"] {
            assert!(w.drawn(id), "{look:?}: {id} is of everything");
        }
        assert!(w.drawn("stats-ratio-line") && !w.drawn("stats-pace"));

        for (at, want) in [("stats-flow-1", Flow::Up), ("stats-flow-2", Flow::Down)] {
            w.click_at(at);
            w.frames(2);
            assert_eq!(flow(&mut w), want, "{look:?}");
            for id in ["stats-total", "stats-average", "stats-best-day", "stats-best-hour"] {
                assert!(w.drawn(id), "{look:?} {want:?}: {id}");
            }
            // Nothing of the two together, nor a switch of its own in a panel, is left.
            for id in [
                "stats-upload",
                "stats-download",
                "stats-ratio",
                "stats-peak",
                "stats-ratio-line",
                "stats-hours-0",
            ] {
                assert!(!w.drawn(id), "{look:?} {want:?}: {id}");
            }
            assert!(w.drawn("stats-pace"));
            // What was received ranks one way: there is no switch to contradict the page's.
            assert_eq!(w.drawn("stats-rank-0"), want == Flow::Up);
        }

        // Today has an hour's average and a usual day to stand beside.
        w.click_at("stats-period-0");
        w.frames(2);
        assert_eq!(w.read(|m| m.prefs.stats.period.clone()).as_deref(), Some("1d"));
        assert!(w.drawn("stats-usual") && !w.drawn("stats-best-day"));
        assert_eq!(flow(&mut w), Flow::Down, "the period leaves the direction");
        w.click_at("stats-flow-0");
        w.frames(2);
        assert!(w.drawn("stats-ratio-line") && w.drawn("stats-upload"));
    }
}

#[gpui_kit::test]
fn the_palette_opens_statistics_of_one_direction(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    for (words, want) in [
        ("statistics sent upload only", Flow::Up),
        ("statistics received download only", Flow::Down),
        ("statistics all both", Flow::All),
    ] {
        w.update_model(|m, cx| m.close_stats(cx));
        w.keys("ctrl-p");
        w.type_text(words);
        w.keys("enter");
        assert!(w.read(|m| m.stats_open && !m.dialogs.palette_open), "{words}");
        assert_eq!(flow(&mut w), want);
    }
}

/// A year of history, twelve days, the first day, none at all, and a window without Air: each
/// period and direction of them is drawn.
#[gpui_kit::test]
fn every_state_of_the_page_is_drawn(cx: &mut TestAppContext) {
    for scenario in [
        Scenario::Normal,
        Scenario::Young,
        Scenario::FirstDay,
        Scenario::Empty,
        Scenario::Plain,
    ] {
        let mut w = open_with(
            cx,
            Look::Tablo,
            scenario,
            Prefs::default(),
            StartOptions::default(),
        );
        w.update_model(|m, cx| m.open_stats(cx));
        for flow in Flow::ALL {
            for period in ["1d", "7d", "30d", "12m", "all"] {
                w.update_model(|m, cx| {
                    m.edit_stats(
                        |s| {
                            s.flow = flow;
                            s.period = Some(period.into());
                        },
                        cx,
                    )
                });
                w.frames(2);
                let first = if flow == Flow::All {
                    "stats-upload"
                } else {
                    "stats-total"
                };
                assert!(w.drawn(first), "{flow:?} {period}");
                // Under the chart there is something to show once there is a history.
                assert_eq!(w.drawn("stats-records"), scenario != Scenario::Empty);
            }
        }
    }
}

// ---- the chart under the pointer (round 44) --------------------------------------------------------

fn page(w: &mut Win) -> Entity<StatsView> {
    w.cx.update(|window, cx| {
        let root = window.root::<gpui_kit::base::Root>().flatten().unwrap();
        let app = root.read(cx).view().clone().downcast::<AppView>().unwrap();
        app.read(cx).stats_page()
    })
}

/// What the plot shows: the column pointed at, the ones added up, the ones its card tells of.
type Told = (Option<usize>, Option<(usize, usize)>, Option<(usize, usize)>);

fn told(w: &mut Win) -> Told {
    let page = page(w);
    w.cx.update(|_, cx| {
        let s = page.read(cx).on_plot(cx);
        (s.hover, s.sum, s.told)
    })
}

fn made(w: &mut Win) -> usize {
    let page = page(w);
    w.cx.update(|_, cx| page.read(cx).made)
}

/// The middle of column `i` of 30, `y` px under the top of the plot.
fn column(plot: Bounds<Pixels>, i: usize, y: f32) -> Point<Pixels> {
    let left = plot.origin.x + px(crate::views::stats::gutter_w());
    let slot = (plot.right() - left) / 30.;
    point(left + slot * (i as f32 + 0.5), plot.origin.y + px(y))
}

fn thirty_days(cx: &mut TestAppContext, look: Look) -> (Win, Bounds<Pixels>) {
    let mut w = open_with(cx, look, Scenario::Few, Prefs::default(), StartOptions::default());
    w.wait(|m| !m.awards().is_empty());
    w.update_model(|m, cx| {
        m.edit_stats(|s| s.period = Some("30d".into()), cx);
        m.open_stats(cx);
    });
    w.frames(3);
    let plot = w.cx.debug_bounds("stats-plot").expect("the plot");
    (w, plot)
}

fn walk_to(w: &mut Win, at: Point<Pixels>, held: bool) {
    w.cx.simulate_mouse_move(at, held.then_some(MouseButton::Left), Modifiers::none());
    w.settle();
}

/// The owner's «ещё подлагивает»: the pointer along the days draws the columns, not the page.
#[gpui_kit::test]
fn the_pointer_along_the_days_leaves_the_page_alone(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let (mut w, plot) = thirty_days(cx, look);
        assert_eq!(told(&mut w), (None, None, None));
        let before = made(&mut w);
        for i in [3, 4, 5, 9, 29] {
            walk_to(&mut w, column(plot, i, 60.), false);
            assert_eq!(told(&mut w), (Some(i), None, Some((i, i))), "{look:?}");
        }
        assert_eq!(made(&mut w), before, "{look:?}: the page was made again");
        walk_to(&mut w, plot.origin - point(px(0.), px(30.)), false);
        assert_eq!(told(&mut w).0, None, "{look:?}: the pointer has left");
    }
}

/// A pull along the days adds them up, either way, and past the plot's edge too. It stays until Esc,
/// which leaves the page where it is, or until the next press.
#[gpui_kit::test]
fn a_pull_adds_the_days_up(cx: &mut TestAppContext) {
    let (mut w, plot) = thirty_days(cx, Look::Tablo);
    let pull = |w: &mut Win, from: usize, to: Point<Pixels>| {
        let at = column(plot, from, 80.);
        walk_to(w, at, false);
        w.cx.simulate_event(MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        walk_to(w, to, true);
        w.cx.simulate_event(MouseUpEvent {
            position: to,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: 1,
        });
        w.settle();
    };
    pull(&mut w, 12, column(plot, 7, 80.));
    assert_eq!(told(&mut w).1, Some((7, 12)));
    // The pointer goes on: the sum stays.
    walk_to(&mut w, column(plot, 20, 80.), false);
    assert_eq!((told(&mut w).1, told(&mut w).2), (Some((7, 12)), Some((7, 12))));
    w.keys("escape");
    assert_eq!(told(&mut w).1, None);
    assert!(w.read(|m| m.stats_open), "Esc let the sum go, not the page");

    pull(&mut w, 26, point(plot.right() + px(400.), plot.top()));
    assert_eq!(told(&mut w).1, Some((26, 29)));
    // A press alone puts it away.
    let at = column(plot, 4, 80.);
    pull(&mut w, 4, at);
    assert_eq!((told(&mut w).0, told(&mut w).1), (Some(4), None));
    // Another period is another chart.
    pull(&mut w, 3, column(plot, 8, 80.));
    w.click_at("stats-period-1");
    w.frames(2);
    assert_eq!(told(&mut w).1, None);
}

/// The day an award was earned has its mark under the columns, and a press on it opens the award.
#[gpui_kit::test]
fn a_mark_opens_its_award(cx: &mut TestAppContext) {
    let (mut w, plot) = thirty_days(cx, Look::Tablo);
    let today = crate::clock::local().date_naive();
    let (award, i) = w.read(|m| {
        let newest = m.awards().into_iter().max_by_key(|s| s.earned_unix).unwrap();
        let day = crate::format::local(newest.earned_unix.unwrap()).date_naive();
        (newest.award, 29 - (today - day).num_days() as usize)
    });
    let mark = column(plot, i, crate::views::stats::CHART_H + 8.);
    walk_to(&mut w, mark, false);
    w.cx.simulate_click(mark, Modifiers::none());
    w.settle();
    assert_eq!(w.read(|m| (m.dialogs.achievements_open, m.dialogs.achievements_focus)), (true, Some::<Award>(award)));
}

/// With motion on the card is on its way for a moment and comes to rest: an idle page asks for
/// no more frames.
#[gpui_kit::test]
fn the_card_glides_and_rests(cx: &mut TestAppContext) {
    let (mut w, plot) = thirty_days(cx, Look::Tablo);
    w.update_model(|m, cx| {
        let mut a = m.prefs.appearance.clone();
        a.motion = MotionPref::Full;
        m.set_appearance(a, cx);
    });
    walk_to(&mut w, column(plot, 5, 60.), false);
    walk_to(&mut w, column(plot, 15, 60.), false);
    let page = page(&mut w);
    let moving = |w: &mut Win| w.cx.update(|_, cx| page.read(cx).plot_moves(cx));
    assert!(moving(&mut w));
    assert_eq!(told(&mut w).2, Some((15, 15)), "its words are already of the new day");
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        w.frames(1);
    }
    assert!(!moving(&mut w));
}

/// By the right edge the card goes over to the other side of its day. It does not cross the columns: it
/// comes up over there.
#[gpui_kit::test]
fn the_card_changes_sides_without_crossing_the_day(cx: &mut TestAppContext) {
    let (mut w, plot) = thirty_days(cx, Look::Tablo);
    w.update_model(|m, cx| {
        let mut a = m.prefs.appearance.clone();
        a.motion = MotionPref::Full;
        m.set_appearance(a, cx);
    });
    // A busy computer would find the card there already.
    crate::motion::set_slow(6.);
    let page = page(&mut w);
    let side = |w: &mut Win| w.cx.update(|_, cx| page.read(cx).card_side(cx));
    let mut turned = None;
    for i in 15..30 {
        walk_to(&mut w, column(plot, i, 60.), false);
        let (right, seen) = side(&mut w);
        if !right {
            turned = Some(seen);
            break;
        }
        assert_eq!(seen, 1.);
    }
    assert!(turned.expect("it turns before the last day") < 0.7, "{turned:?}: it goes out first");
    crate::motion::set_slow(1.);
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(10));
        w.frames(1);
    }
    assert_eq!(side(&mut w), (false, 1.));
}

/// A day with more to tell opens its part of the card, and a day with less shuts it: the height is on
/// its way for a moment (the owner, round 46: «увеличивается по высоте, нет никакой анимации»).
#[gpui_kit::test]
fn the_card_grows_with_what_it_tells(cx: &mut TestAppContext) {
    let (mut w, plot) = thirty_days(cx, Look::Tablo);
    w.update_model(|m, cx| {
        let mut a = m.prefs.appearance.clone();
        a.motion = MotionPref::Full;
        m.set_appearance(a, cx);
    });
    let page = page(&mut w);
    let height = |w: &mut Win| w.cx.update(|_, cx| page.read(cx).card_height(cx));
    let rest = |w: &mut Win| {
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            w.frames(1);
        }
    };
    // The days whose card stands on the same side: over there it comes up at its own height.
    let mut tall = Vec::new();
    for i in 0..20 {
        walk_to(&mut w, column(plot, i, 60.), false);
        assert!(w.cx.update(|_, cx| page.read(cx).card_side(cx)).0, "day {i}");
        tall.push(height(&mut w).1);
    }
    let by = |a: &usize, b: &usize| tall[*a].total_cmp(&tall[*b]);
    let (low, high) = ((0..20).min_by(by).unwrap(), (0..20).max_by(by).unwrap());
    assert!(tall[high] > tall[low] + 15., "{tall:?}");
    for (from, to) in [(low, high), (high, low)] {
        walk_to(&mut w, column(plot, from, 60.), false);
        rest(&mut w);
        assert_eq!(height(&mut w), (tall[from], tall[from]));
        walk_to(&mut w, column(plot, to, 60.), false);
        let (now, want) = height(&mut w);
        assert!(want == tall[to] && (now - want).abs() > 1., "it does not jump: {now} of {want}");
        rest(&mut w);
        assert_eq!(height(&mut w).0, tall[to]);
    }
}
