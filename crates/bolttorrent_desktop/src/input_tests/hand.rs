//! What answers the hand in Tablo's list (round 44): the pointer that runs down the rows draws anew
//! only what it touches, and what comes under it comes over nothing.

use std::time::{Duration, Instant};

use gpui_kit::{Modifiers, TestAppContext, point, px};

use super::{Win, list::populate, open, open_with};
use crate::{
    api::demo::Scenario,
    appearance::MotionPref,
    model::{StartOptions, ViewMode},
    motion::alive,
    prefs::{Look, Prefs},
    views::list::DRAWN,
};

/// The motion as most people have it: the tests' windows are opened without any.
fn moving(w: &mut Win) {
    w.update_model(|m, cx| {
        let mut a = m.prefs.appearance.clone();
        a.motion = MotionPref::Full;
        m.set_appearance(a, cx);
    });
    w.frames(2);
}

impl Win {
    /// The pointer goes there, and the window draws what it asks for itself: no more.
    fn hand_at(&mut self, x: f32, y: f32) {
        self.cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
        self.settle();
    }

    /// The next frame, if something on its way asked for one.
    fn next_frame(&mut self) -> bool {
        let asked = self.cx.update(|window, cx| window.simulate_next_frame(cx)) > 0;
        self.settle();
        asked
    }
}

/// The hash of the line `i` of [`populate`]'s list.
fn hash(i: usize) -> String {
    format!("{i:040x}")
}

/// The rows of 30 torrents with the motion on, and where the third and the fourth of them stand.
fn thirty(cx: &mut TestAppContext, view: ViewMode) -> (Win, [(f32, f32); 2]) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_view(view, cx));
    populate(&mut w, 30);
    moving(&mut w);
    let at = [2, 3].map(|i| {
        let c = w.at(format!("torrent-row-{}", hash(i))).expect("a row in sight").center();
        (c.x.as_f32(), c.y.as_f32())
    });
    (w, at)
}

/// Until nothing asks for a frame; how many there were.
fn rest(w: &mut Win) -> usize {
    let until = Instant::now() + Duration::from_secs(20);
    let mut n = 0;
    while w.next_frame() {
        assert!(Instant::now() < until, "something never comes to rest");
        n += 1;
        std::thread::sleep(Duration::from_millis(5));
    }
    n
}

/// «Когда я навожусь на что-либо, почему-то подлагивает»: the list was built anew for every row passed.
#[gpui_kit::test]
fn a_pointer_over_the_rows_draws_none_of_them_anew(cx: &mut TestAppContext) {
    for (view, button) in [(ViewMode::Rows, "row-pause"), (ViewMode::Table, "tt-pause")] {
        let (mut w, [a, b]) = thirty(cx, view);
        rest(&mut w);
        let before = DRAWN.get();
        w.hand_at(a.0, a.1);
        assert!(w.at(format!("{button}-{}", hash(2))).is_some(), "{view:?}: its buttons");
        assert!(rest(&mut w) > 0, "{view:?}: they come in");
        w.hand_at(b.0, b.1);
        assert!(w.at(format!("{button}-{}", hash(3))).is_some());
        rest(&mut w);
        assert!(w.at(format!("{button}-{}", hash(2))).is_none(), "the row left behind went out");
        assert_eq!(DRAWN.get(), before, "{view:?}: the list was left alone");
        // Off the rows nothing is left over them.
        w.hand_at(b.0, 4.);
        rest(&mut w);
        assert!(w.at(format!("{button}-{}", hash(3))).is_none());
    }
}

/// «Чтобы я наводил на вот такие очень маленькие иконки, и они хоть немного анимировались»: the tree beside a
/// name of the table does nothing, and answers. It moves once, by the hand alone, and then the window rests.
#[gpui_kit::test]
fn an_icon_that_does_nothing_answers_the_hand_too(cx: &mut TestAppContext) {
    let mut w = open_with(cx, Look::Tablo, Scenario::Few, Prefs::default(), StartOptions::default());
    w.update_model(|m, cx| m.set_view(ViewMode::Table, cx));
    moving(&mut w);
    let tree = a_tree(&mut w);
    w.hand_at(tree.0 + 90., 4.);
    rest(&mut w);
    assert!(alive::moving().is_empty(), "nobody pointed at one");
    w.hand_at(tree.0, tree.1);
    assert_eq!(alive::moving().len(), 1, "{:?}", alive::moving());
    assert!(rest(&mut w) > 3, "it is seen moving");
    // The pointer stays, and so does the icon.
    w.hand_at(tree.0 + 1., tree.1);
    assert_eq!(rest(&mut w), 0);
    // Away and back: once more.
    w.hand_at(tree.0 + 90., 4.);
    rest(&mut w);
    std::thread::sleep(Duration::from_millis(650));
    w.hand_at(tree.0, tree.1);
    assert_eq!(alive::moving().len(), 1);
}

/// The middle of the mark of a torrent of the table that has grown.
fn a_tree(w: &mut Win) -> (f32, f32) {
    let hashes = w.read(|m| m.snap.as_ref().unwrap().torrents.iter().map(|t| t.info_hash.clone()).collect::<Vec<_>>());
    let tree = hashes.iter().find_map(|h| w.at(format!("tt-rank-{h}"))).expect("one that has grown").center();
    (tree.x.as_f32(), tree.y.as_f32())
}

/// With motion off no icon moves.
#[gpui_kit::test]
fn with_reduced_motion_the_icons_stand(cx: &mut TestAppContext) {
    let mut w = open_with(cx, Look::Tablo, Scenario::Few, Prefs::default(), StartOptions::default());
    w.update_model(|m, cx| m.set_view(ViewMode::Table, cx));
    w.frames(2);
    let tree = a_tree(&mut w);
    w.hand_at(tree.0, tree.1);
    assert!(alive::moving().is_empty());
}

/// Another order asked for: the rows go to their places, once, and the window rests. The speeds move nothing so.
#[gpui_kit::test]
fn rows_go_to_another_order_and_then_rest(cx: &mut TestAppContext) {
    let (mut w, _) = thirty(cx, ViewMode::Rows);
    rest(&mut w);
    let top = |w: &mut Win, i: usize| w.at(format!("torrent-row-{}", hash(i))).map(|b| b.top().as_f32());
    let was = top(&mut w, 0).unwrap();
    // By name from the end: the first row leaves its place on the way to the last one.
    w.update_model(|m, cx| m.set_sort(crate::model::SortKey::Name, cx));
    rest(&mut w);
    w.click_at("rh-Name");
    let now = top(&mut w, 29).expect("the last one comes first");
    assert!((now - was).abs() > 1., "it is on its way, not there: {now} {was}");
    assert!(rest(&mut w) > 2);
    assert!((top(&mut w, 29).unwrap() - was).abs() < 1.);
    assert_eq!(rest(&mut w), 0);
}

/// The shade follows the rows and not the glass: a wheel under a resting pointer.
#[gpui_kit::test]
fn a_scroll_brings_the_buttons_to_the_row_that_came(cx: &mut TestAppContext) {
    let (mut w, [a, b]) = thirty(cx, ViewMode::Rows);
    w.hand_at(a.0, a.1);
    rest(&mut w);
    w.cx.simulate_event(gpui_kit::ScrollEvent {
        position: point(px(a.0), px(a.1)),
        delta: gpui_kit::ScrollDelta::Pixels(point(px(0.), px(a.1 - b.1))),
        ..Default::default()
    });
    w.settle();
    rest(&mut w);
    assert!(w.at(format!("row-pause-{}", hash(3))).is_some(), "the next row is under the pointer now");
    assert!(w.at(format!("row-pause-{}", hash(2))).is_none());
}

/// The plate of Rows and Table goes from the one to the other, and the window rests after it.
#[gpui_kit::test]
fn the_switch_of_the_view_slides_and_then_rests(cx: &mut TestAppContext) {
    let (mut w, _) = thirty(cx, ViewMode::Rows);
    rest(&mut w);
    w.click_at("list-table");
    assert!(w.read(|m| m.view) == ViewMode::Table);
    assert!(rest(&mut w) > 0, "it is on its way");
    assert_eq!(rest(&mut w), 0);
    w.click_at("list-rows");
    assert!(w.read(|m| m.view) == ViewMode::Rows);
}

/// The chart of the day and the total go before a name is cut, at every width of the list.
#[gpui_kit::test]
fn a_name_is_cut_only_where_the_chart_is_gone(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_view(ViewMode::Rows, cx));
    let mut charts = 0;
    for width in (960..2000).step_by(80) {
        w.cx.simulate_resize(gpui_kit::size(px(width as f32), px(1300.)));
        w.frames(3);
        let h = w.named("MIT 18.01");
        assert!(w.at(format!("torrent-row-{h}")).is_some());
        let whole = w.at(format!("row-name-whole-{h}")).is_some();
        let chart = w.at(format!("row-day-{h}")).is_some();
        assert!(whole || !chart, "cut beside a chart at {width}");
        assert!(w.at(format!("row-bar-{h}")).is_some() && w.at(format!("row-speed-{h}")).is_some());
        charts += usize::from(chart);
    }
    assert!(charts > 3, "a wide list has them");
}

/// Whoever turned the motion off gets the light and the buttons at once, and no frame more.
#[gpui_kit::test]
fn without_motion_everything_is_there_at_once(cx: &mut TestAppContext) {
    let (mut w, [a, _]) = thirty(cx, ViewMode::Rows);
    w.update_model(|m, cx| {
        let mut a = m.prefs.appearance.clone();
        a.motion = MotionPref::Reduced;
        m.set_appearance(a, cx);
    });
    rest(&mut w);
    w.hand_at(a.0, a.1);
    assert!(w.at(format!("row-pause-{}", hash(2))).is_some());
    let button = w.at(format!("row-pause-{}", hash(2))).unwrap().center();
    w.hand_at(button.x.as_f32(), button.y.as_f32());
    // At most the frame in which the layer finds what lies under the pointer.
    assert!(rest(&mut w) <= 1);
}

/// How long a frame of a pointer that runs down the list takes: `--ignored --nocapture`.
#[gpui_kit::test]
#[ignore = "a measurement, not a check"]
fn how_long_the_pointer_takes(cx: &mut TestAppContext) {
    for view in [ViewMode::Rows, ViewMode::Table] {
        for n in [30, 3000] {
            let mut w = open(cx, Look::Tablo);
            w.update_model(|m, cx| m.set_view(view, cx));
            populate(&mut w, n);
            moving(&mut w);
            w.hand_at(400., 420.);
            let (mut took, mut drawn) = (Vec::new(), 0);
            let mut frame = |w: &mut Win, act: &mut dyn FnMut(&mut Win)| {
                let (before, at) = (DRAWN.get(), Instant::now());
                act(w);
                took.push(at.elapsed());
                drawn += DRAWN.get() - before;
            };
            for step in 0..120 {
                let y = 420. + (step * 7 % 360) as f32;
                frame(&mut w, &mut |w| w.hand_at(400., y));
                frame(&mut w, &mut |w| {
                    w.next_frame();
                });
            }
            took.sort();
            let ms = |d: Duration| d.as_secs_f64() * 1000.;
            println!(
                "{view:?} of {n}: {:.2} ms a frame, {:.2} of the slowest twentieth, {:.1} rows drawn",
                ms(took[took.len() / 2]),
                ms(took[took.len() * 95 / 100]),
                drawn as f64 / took.len() as f64,
            );
        }
    }
}
