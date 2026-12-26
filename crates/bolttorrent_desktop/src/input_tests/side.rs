//! Round 44: the column beside the list with nothing selected, and the bubble over a stretch of the
//! speed tile's chart, in the real window.

use gpui_kit::{Bounds, Modifiers, MouseButton, Pixels, TestAppContext, point, px, size};

use super::{Win, open_on};
use crate::{
    api::{
        ChartSpan, Kind,
        demo::{DemoBackend, DemoOptions, Scenario},
    },
    layout::Tile,
    model::StartOptions,
    model_chart::ChartAt,
    prefs::{Look, Prefs},
};

/// The window on a scenario's downloads (or on Air), nothing selected.
fn on(cx: &mut TestAppContext, scenario: Scenario, mode: Kind) -> Win {
    let demo = DemoBackend::without_clock(DemoOptions { scenario, ..DemoOptions::default() });
    let mut w = open_on(cx, Look::Tablo, std::sync::Arc::new(demo), Prefs::default(), StartOptions::default());
    w.wait(|m| m.snap.is_some() && !m.journal.events.is_empty());
    w.update_model(|m, cx| {
        m.set_mode(mode, cx);
        m.select(None, cx);
    });
    w.frames(3);
    w
}

impl Win {
    fn sized(&mut self, w: f32, h: f32) {
        self.cx.simulate_resize(size(px(w), px(h)));
        self.frames(5);
    }

    fn place_of(&mut self, id: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} is drawn"))
    }
}

// ---- the bubble over the chart -------------------------------------------------------------------

/// How far the middle of the stretch picked is from the left edge of the chart, by the time it is.
fn band_middle(w: &mut Win) -> f32 {
    let (b, end, span) = w.read(|m| {
        let span = m.chart_span();
        (m.charts.brush.expect("picked"), m.history_of(span).unwrap().end_unix, span)
    });
    let chart = w.place_of("hero-chart");
    let start = (end / span.step() * span.step() + span.step()) as f32 - span.secs() as f32;
    let share = ((b.from + b.to) as f32 / 2. - start) / span.secs() as f32;
    chart.left().as_f32() + chart.size.width.as_f32() * share
}

/// Note 10 of the review of 24 December: the window gets wider and narrower, and the bubble stays over
/// the stretch it speaks of, in the window, off the other tiles and off the label under the pointer.
#[gpui_kit::test]
fn the_bubble_stays_over_its_stretch_at_every_width(cx: &mut TestAppContext) {
    let mut w = on(cx, Scenario::Few, Kind::Air);
    w.update_model(|m, cx| m.set_chart(ChartAt::Tile, Some(ChartSpan::Hours3), cx));
    w.sized(1430., 766.);
    for (from, to) in [(0.05, 0.15), (0.45, 0.6), (0.85, 0.97)] {
        w.drag_chart(from, to);
        for width in [1430., 1900., 1240., 1010., 2400., 1100., 1430.] {
            w.sized(width, 766.);
            let (bubble, tile) = (w.place_of("hero-bubble"), w.place_of("hero-chart"));
            let (l, r, middle) = (bubble.left().as_f32(), bubble.right().as_f32(), band_middle(&mut w));
            assert!(l >= 7. && r <= width - 7., "{width}: {l}..{r} is out of the window");
            assert!((l..=r).contains(&middle), "{width}: {l}..{r} is not over {middle}");
            assert!(bubble.bottom() < tile.top() + px(4.), "{width}: it hides the columns");
            // Over its own tile alone, whose padding is a little more than this.
            let (tl, tr) = (tile.left().as_f32() - 9., tile.right().as_f32() + 9.);
            if tr - tl > 300. {
                assert!(l >= tl && r <= tr, "{width}: {l}..{r} leaves the tile {tl}..{tr}");
            }
            // In the middle, unless an edge is nearer. The columns are whole pixels wide, so the chart
            // ends a little before its tile does.
            let off = (l + r) / 2. - middle;
            assert!(off.abs() < 6. + (tr - tl) * 0.02 || (l - tl).abs() < 3. || (r - tr).abs() < 3. || tr - tl <= 300., "{width}: off by {off}");
        }
        // The label under the pointer is beside the bubble, not under it.
        let chart = w.place_of("hero-chart");
        w.cx.simulate_mouse_move(point(chart.center().x, chart.bottom() - px(8.)), None, Modifiers::none());
        w.frames(2);
        let (label, bubble) = (w.place_of("hero-tip"), w.place_of("hero-bubble"));
        assert!(!label.intersects(&bubble), "{label:?} {bubble:?}");
    }
    // The details beside the list open and close: the tile's width changes, the window's does not.
    let hash = w.read(|m| m.torrents_of(Kind::Air)[0].info_hash.clone());
    for open in [Some(hash), None] {
        w.update_model(|m, cx| m.edit_layout(|l| l.tablo.toggle_tile(Tile::Copies), cx));
        w.update_model(|m, cx| m.select(open, cx));
        w.frames(5);
        let (bubble, middle) = (w.place_of("hero-bubble"), band_middle(&mut w));
        assert!((bubble.left().as_f32()..=bubble.right().as_f32()).contains(&middle));
    }
    // Another span lets the stretch go, and its bubble with it.
    w.update_model(|m, cx| m.set_chart(ChartAt::Tile, Some(ChartSpan::HalfHour), cx));
    w.frames(5);
    assert!(!w.drawn("hero-bubble"));
}

/// Time carries the stretch off the chart: the band goes to the edge and no further, and once it is
/// gone the list is no longer coloured by it.
#[gpui_kit::test]
fn a_stretch_that_left_the_chart_is_let_go(cx: &mut TestAppContext) {
    let demo = std::sync::Arc::new(DemoBackend::without_clock(DemoOptions::default()));
    let mut w = open_on(cx, Look::Tablo, demo.clone(), Prefs::default(), StartOptions::default());
    w.wait(|m| m.charts.history.is_some());
    w.sized(1430., 766.);
    w.drag_chart(0.004, 0.03);
    let b = w.read(|m| m.charts.brush).expect("picked");
    let secs = w.read(|m| m.charts.history.as_ref().unwrap().end_unix) - b.from;
    let left = 1800 - secs + (b.to - b.from);
    for _ in 0..left / 2 {
        demo.tick();
    }
    w.wait(move |m| m.charts.history.as_ref().unwrap().end_unix >= b.from + secs + left / 2);
    w.frames(3);
    if w.read(|m| m.charts.brush.is_some()) {
        let (bubble, chart) = (w.place_of("hero-bubble"), w.place_of("hero-chart"));
        assert!(bubble.left() >= chart.left() - px(10.), "{bubble:?}");
    }
    for _ in 0..left {
        demo.tick();
    }
    w.wait(|m| m.charts.brush.is_none());
    w.frames(3);
    assert!(!w.drawn("hero-bubble") && w.read(|m| m.charts.shares.is_none()));
}

/// An open menu of a tile has a place of its own in the window: it does not stay there when the window
/// changes under it.
#[gpui_kit::test]
fn a_tiles_menu_goes_when_the_window_is_resized(cx: &mut TestAppContext) {
    let mut w = on(cx, Scenario::Few, Kind::Air);
    w.sized(1430., 766.);
    w.click_at("hero-span");
    assert!(w.drawn("hero-menu"));
    w.sized(1100., 766.);
    w.tick_until("the menu is gone", |w| {
        w.frames(1);
        !w.drawn("hero-menu")
    });
    assert_eq!(w.read(|m| m.chart_span()), ChartSpan::HalfHour, "nothing was picked");
}

// ---- the column --------------------------------------------------------------------------------

/// Notes 11 and 12: the rules of new downloads are in sight without scrolling, over a log of a hundred
/// lines, and are changed where they stand.
#[gpui_kit::test]
fn the_rules_are_in_sight_and_change_in_place(cx: &mut TestAppContext) {
    let mut w = on(cx, Scenario::Again, Kind::Intake);
    w.sized(1430., 766.);
    let column = w.place_of("side-column");
    for id in ["side-at-once-more", "side-ratio-less", "side-disk", "side-log-all", "side-log-0"] {
        let at = w.place_of(id);
        assert!(at.bottom() < column.bottom(), "{id} is below the fold: {at:?}");
    }
    let rules = |w: &mut Win| {
        w.read(|m| {
            let s = &m.snap.as_ref().unwrap().settings;
            (s.max_active_downloads, s.default_ratio_limit)
        })
    };
    assert_eq!(rules(&mut w), (3, Some(2.)));
    w.click_at("side-at-once-more");
    w.wait(|m| m.snap.as_ref().unwrap().settings.max_active_downloads == 4);
    w.click_at("side-ratio-more");
    w.wait(|m| m.snap.as_ref().unwrap().settings.default_ratio_limit == Some(3.));
    w.click_at("side-ratio-more");
    w.wait(|m| m.snap.as_ref().unwrap().settings.default_ratio_limit.is_none());
    // There is nothing past no limit.
    w.click_at("side-ratio-more");
    w.frames(3);
    assert_eq!(rules(&mut w), (4, None));
    // The rest of them, and the disk.
    w.click_at("side-disk");
    assert!(w.read(|m| m.dialogs.space_open));
    w.update_model(|m, cx| m.close_space(cx));
    w.frames(3);
    w.click_at("side-rules");
    assert!(w.read(|m| m.dialogs.settings_open));
}

/// A limit that would delete finished downloads at once is asked about here as in Settings.
#[gpui_kit::test]
fn a_limit_that_deletes_asks_first(cx: &mut TestAppContext) {
    let mut w = on(cx, Scenario::Plain, Kind::Intake);
    w.update_model(|m, cx| {
        let mut share = m.snap.as_ref().unwrap().settings.share.clone();
        share.action = crate::api::ShareAction::RemoveWithFiles;
        let call = m.backend().settings().set_share_settings(share);
        m.act("share", call, cx).detach();
    });
    w.wait(|m| m.snap.as_ref().unwrap().settings.share.action.removes());
    let before = w.read(|m| m.snap.as_ref().unwrap().settings.default_ratio_limit);
    for _ in 0..5 {
        if w.read(|m| m.win.confirm.is_some()) {
            break;
        }
        w.click_at("side-ratio-less");
        w.settle();
        w.frames(3);
    }
    assert!(w.read(|m| m.win.confirm.is_some()), "nobody asked");
    assert!(w.read(|m| m.snap.as_ref().unwrap().settings.default_ratio_limit) <= before);
}

/// The log says a thing once, with how often it was; a press opens it at that torrent, and «Show all»
/// the whole of it.
#[gpui_kit::test]
fn the_log_is_short_and_leads_on(cx: &mut TestAppContext) {
    let mut w = on(cx, Scenario::Again, Kind::Intake);
    w.sized(1430., 766.);
    assert!(w.read(|m| m.journal.events.len()) > 50);
    // Two torrents: a story each, however often it was said.
    assert!(w.drawn("side-log-0") && w.drawn("side-log-1") && !w.drawn("side-log-2"));
    w.click_at("side-log-0");
    let refused = w.read(|m| m.selected_torrent().map(|t| t.name.clone())).expect("opened");
    assert!(refused.starts_with("Trackspacer"), "{refused}");
    w.tick_until("its log is open at that line", |w| {
        w.frames(1);
        w.drawn("journal-lit")
    });
    w.update_model(|m, cx| m.select(None, cx));
    w.frames(3);
    w.click_at("side-log-all");
    assert!(w.read(|m| m.dialogs.logs_open));
}

/// What comes, in its order; a press shows the torrent. What was finished opens its folder.
#[gpui_kit::test]
fn the_column_tells_what_comes_next(cx: &mut TestAppContext) {
    let mut w = on(cx, Scenario::Queue, Kind::Intake);
    w.sized(1430., 900.);
    assert!(w.drawn("side-next-0") && w.drawn("side-next-3") && !w.drawn("side-next-4"));
    w.click_at("side-next-0");
    let first = w.read(|m| m.selected_torrent().map(|t| (t.finished, t.eta_secs))).expect("shown");
    let least = w.read(|m| m.torrents_of(Kind::Intake).iter().filter(|t| t.down_bps > 0).filter_map(|t| t.eta_secs).min());
    assert_eq!(first, (false, least));
    // Air: its torrents nearest to a milestone, with its days and its speed.
    let mut w = on(cx, Scenario::Troubles, Kind::Air);
    w.sized(1430., 900.);
    assert!(w.drawn("side-next-0") && w.drawn("speed-0") && w.drawn("side-trouble-0"));
    assert!(!w.drawn("side-rules"), "Air has no queue");
    w.click_at("side-trouble-0");
    assert!(w.read(|m| m.fixes.open));
}

/// The plate under the pointer belongs to one line, and comes in rather than jumps. The column is not
/// drawn again for a snapshot that changes nothing in it.
#[gpui_kit::test]
fn a_quiet_snapshot_does_not_draw_the_column(cx: &mut TestAppContext) {
    let demo = std::sync::Arc::new(DemoBackend::without_clock(DemoOptions {
        scenario: Scenario::Again,
        ..DemoOptions::default()
    }));
    let mut w = open_on(cx, Look::Tablo, demo.clone(), Prefs::default(), StartOptions::default());
    w.wait(|m| !m.journal.events.is_empty());
    w.update_model(|m, cx| {
        m.set_mode(Kind::Intake, cx);
        m.select(None, cx);
    });
    w.sized(1430., 766.);
    let side = w.cx.update(|window, cx| {
        let root = window.root::<gpui_kit::base::Root>().flatten().expect("the root");
        let app = root.read(cx).view().clone().downcast::<crate::app::AppView>().expect("the app");
        app.read(cx).side_view()
    });
    let told = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = told.clone();
    let _sub = w.cx.update(|_, cx| cx.observe(&side, move |_, _| count.set(count.get() + 1)));
    let before = w.read(|m| m.charts.history.as_ref().map(|h| h.end_unix));
    for _ in 0..10 {
        demo.tick();
        w.settle();
        w.frames(1);
    }
    assert!(w.read(|m| m.charts.history.as_ref().map(|h| h.end_unix)) > before, "time went on");
    assert!(told.get() <= 1, "drawn {} times in ten quiet seconds", told.get());
    // Over a line it is drawn for that line, and when the plate has come in no more.
    let at = w.place_of("side-done-0").center();
    w.cx.simulate_mouse_move(at, None::<MouseButton>, Modifiers::none());
    assert!(told.get() >= 1);
}

/// The right button has a menu on every line of the column, and its Escape goes to the menu alone.
#[gpui_kit::test]
fn the_lines_of_the_column_have_menus(cx: &mut TestAppContext) {
    let mut w = on(cx, Scenario::Normal, Kind::Intake);
    w.sized(1430., 766.);
    for (line, then) in [
        ("side-next-0", "r-details"),
        ("side-done-0", "r-folder"),
        ("side-at-once-more", "r-after"),
        ("side-log-0", "r-only"),
    ] {
        let at = w.place_of(line).center();
        w.right_press(at);
        assert!(w.is_there(then), "{line}: {then} is in its menu");
        w.keys("escape");
        w.frames(2);
        assert!(!w.is_there(then), "{line}: Esc puts it away");
    }
}
