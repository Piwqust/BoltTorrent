//! Issues #81 and #92: the columns of the pane's tables under the user's hand, and the percent of each file.

use gpui_kit::{Bounds, MouseButton, MouseDownEvent, MouseUpEvent};

use super::*;
use crate::model::PaneTab;

/// A width as the layout keeps it (at 100 % text), as it is drawn: a Mac's text is a little larger.
fn drawn_w(w: f32) -> Pixels {
    px(w * crate::theme::fs(16.).as_f32() / 16.)
}

fn at(w: &mut Win, selector: &str) -> Bounds<Pixels> {
    let s: &'static str = selector.to_owned().leak();
    w.cx.debug_bounds(s).unwrap_or_else(|| panic!("{selector} is not drawn"))
}

fn on(cx: &mut TestAppContext, tab: PaneTab) -> Win {
    let mut w = open_with(cx, Look::Classic, Scenario::Normal, Prefs::default(), StartOptions::default());
    w.cx.simulate_resize(gpui_kit::size(px(1430.), px(766.)));
    w.update_model(move |m, cx| {
        m.set_mode(Kind::Intake, cx);
        m.set_pane_tab(tab, cx);
    });
    let hash = w.download("Arch");
    w.update_model(move |m, cx| m.select(Some(hash), cx));
    w.frames(6);
    w
}

fn double_click(w: &mut Win, selector: &str) {
    let position = at(w, selector).center();
    for click_count in [1, 2] {
        let (button, modifiers) = (MouseButton::Left, Modifiers::none());
        w.cx.simulate_event(MouseDownEvent { position, button, modifiers, click_count, first_mouse: false });
        w.cx.simulate_event(MouseUpEvent { position, button, modifiers, click_count });
    }
    w.frames(3);
}

fn pull(w: &mut Win, edge: &str, by: f32) {
    let from = at(w, edge).center();
    w.drag(from, gpui_kit::point(from.x + px(by), from.y));
    w.frames(3);
}

#[gpui_kit::test]
fn the_name_of_the_files_table_leaves_no_desert(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Files);
    let (name, done) = (at(&mut w, "ft-th-Name"), at(&mut w, "ft-th-Progress"));
    assert!(name.size.width < px(600.), "one short name does not take the whole screen: {name:?}");
    assert!(done.size.width > px(100.), "the bar and its percent");
    // Wider by hand, and the others move away; the width is there at the next start.
    pull(&mut w, "ft-th-edge-files-name", 200.);
    let wider = at(&mut w, "ft-th-Name").size.width;
    assert!((wider - name.size.width - px(200.)).abs() < px(3.), "{wider:?}");
    let kept = w.read(|m| m.prefs.layout.classic.pane_widths.clone());
    assert!((drawn_w(kept["files-name"]) - wider).abs() < px(3.), "{kept:?}");
    let again: crate::layout::Layout = serde_json::from_value(serde_json::to_value(w.read(|m| m.prefs.layout.clone())).unwrap()).unwrap();
    assert_eq!(again.classic.pane_widths, kept);
    // Never over the edge of the pane.
    pull(&mut w, "ft-th-edge-files-name", 3000.);
    let left = at(&mut w, "ft-th-Left");
    assert!(left.right() <= px(1430.), "{left:?}");
    double_click(&mut w, "ft-th-edge-files-name");
    assert_eq!(at(&mut w, "ft-th-Name").size.width, name.size.width, "as it was");
    assert!(w.read(|m| m.prefs.layout.classic.pane_widths.is_empty()));
}

#[gpui_kit::test]
fn the_peers_columns_are_dragged(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Peers);
    let (addr, up) = (at(&mut w, "pane-th-Addr"), at(&mut w, "pane-th-Up"));
    // Left of the client by the right edge, right of it by the left one.
    pull(&mut w, "pane-th-edge-peers-address", -60.);
    let now = at(&mut w, "pane-th-Addr");
    assert!((addr.size.width - now.size.width - px(60.)).abs() < px(3.), "{now:?}");
    assert_eq!(at(&mut w, "pane-th-Up"), up, "the client gives the difference");
    pull(&mut w, "pane-th-edge-peers-up", -20.);
    let wider = at(&mut w, "pane-th-Up");
    assert!((wider.size.width - up.size.width - px(20.)).abs() < px(3.), "{wider:?}");
    assert_eq!(wider.right(), up.right());
    // The order did not change under the hand, and nothing went out of the window.
    pull(&mut w, "pane-th-edge-peers-address", 3000.);
    assert!(at(&mut w, "pane-th-Down").right() <= px(1430.));
    double_click(&mut w, "pane-th-edge-peers-address");
    assert_eq!(at(&mut w, "pane-th-Addr").left(), addr.left());
    assert!(!w.read(|m| m.prefs.layout.classic.pane_widths.contains_key("peers-address")));
}

/// Beside the table there is no room for the client; the address has all that is left, not a part.
#[gpui_kit::test]
fn a_narrow_pane_gives_the_address_what_is_left(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Peers);
    w.update_model(|m, cx| {
        m.edit_layout(
            |l| {
                l.classic.pane = crate::layout::PaneDock::Right;
                l.classic.pane_w = 440.;
            },
            cx,
        )
    });
    w.frames(3);
    assert!(!w.drawn("pane-th-Client"));
    // After the last column only the ban button stands, with a gap before it and the pane's padding.
    let last = at(&mut w, "pane-th-Down");
    assert!((px(1430. - 16. - 24. - 10.) - last.right()).abs() < px(3.), "{last:?}");
}

/// The digits of a speed stand at the right: a column cut to 36 px made 37 KB/s of 337.
#[gpui_kit::test]
fn a_figure_is_never_cut(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Peers);
    pull(&mut w, "pane-th-edge-peers-down", 300.);
    let down = at(&mut w, "pane-th-Down").size.width;
    assert!((down - drawn_w(68.)).abs() < px(1.), "{down:?}");
}

/// Dragged to its end the name's column still shows names: its buttons went under the bars.
#[gpui_kit::test]
fn a_narrow_name_is_a_name(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Files);
    assert!(w.drawn("ft-cp-f0"));
    pull(&mut w, "ft-th-edge-files-name", -3000.);
    let name = at(&mut w, "ft-th-Name");
    assert!((name.size.width - drawn_w(140.)).abs() < px(2.), "{name:?}");
    assert!(!w.drawn("ft-cp-f0"), "the menu of the line has it");
    // A width of the version before, narrower than that.
    w.update_model(|m, cx| m.edit_layout(|l| l.classic.set_pane_width("files-name", Some(36.)), cx));
    w.frames(3);
    assert_eq!(at(&mut w, "ft-th-Name").size.width, name.size.width);
}

/// In a window all columns of which leave the address no room a long host was cut, and a drag gave it
/// ten pixels: it pushes the least needed of the others out, and they are back when it is let go.
#[gpui_kit::test]
fn a_host_is_dragged_as_wide_as_its_name(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Peers);
    let (addr, country) = (at(&mut w, "pane-th-Addr"), at(&mut w, "pane-th-Country"));
    assert!(w.drawn("pane-th-Sent"));
    pull(&mut w, "pane-th-edge-peers-address", 250.);
    let now = at(&mut w, "pane-th-Addr");
    assert!((now.size.width - addr.size.width - px(250.)).abs() < px(3.), "{addr:?} {now:?}");
    assert_eq!(now.left(), addr.left(), "it grows to the right, under the pointer");
    assert!(!w.drawn("pane-th-Relevance"));
    pull(&mut w, "pane-th-edge-peers-address", 3000.);
    assert_eq!(at(&mut w, "pane-th-Country"), country);
    assert!(at(&mut w, "pane-th-Down").right() <= px(1430.), "what matters most stays");
    double_click(&mut w, "pane-th-edge-peers-address");
    assert_eq!(at(&mut w, "pane-th-Addr"), addr);
    assert!(w.drawn("pane-th-Sent"));
}

/// A width kept from a wide window took the address below its usual one in a narrow window, and the
/// country and a speed went with it.
#[gpui_kit::test]
fn a_kept_width_gives_way_in_a_narrower_window(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Peers);
    let small = gpui_kit::size(px(960.), px(700.));
    w.cx.simulate_resize(small);
    w.frames(3);
    let usual = at(&mut w, "pane-th-Addr").size.width;
    w.update_model(|m, cx| m.edit_layout(|l| l.classic.set_pane_width("peers-address", Some(600.)), cx));
    w.frames(3);
    let kept = at(&mut w, "pane-th-Addr").size.width;
    assert!(kept > usual, "{kept:?} {usual:?}");
    assert!(w.drawn("pane-th-Country") && w.drawn("pane-th-Client"));
    assert!(at(&mut w, "pane-th-Down").right() <= px(960.));
    // The width itself is not lost.
    w.cx.simulate_resize(gpui_kit::size(px(2000.), px(766.)));
    w.frames(3);
    assert!((at(&mut w, "pane-th-Addr").size.width - drawn_w(600.)).abs() < px(1.));
}

/// The address is as wide as the longest host asks for. The peer that has it leaves, and the columns
/// beside it stay where they are read.
#[gpui_kit::test]
fn a_peer_that_leaves_moves_no_column(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Peers);
    w.cx.simulate_resize(gpui_kit::size(px(2400.), px(766.)));
    let mut grew = 0;
    for name in ["OpenStreetMap", "Kdenlive", "Godot", "Sintel"] {
        let hash = w.download(name);
        w.update_model(move |m, cx| m.select(Some(hash), cx));
        w.frames(6);
        let few = at(&mut w, "pane-th-Client");
        w.click_at("pane-peers-all");
        w.frames(3);
        let all = at(&mut w, "pane-th-Client");
        w.click_at("pane-peers-all");
        w.frames(3);
        assert_eq!(at(&mut w, "pane-th-Client"), all, "{name}, {few:?} at first");
        grew += usize::from(all.left() > few.left());
    }
    assert!(grew > 0, "no torrent of the demo has its longest host among the peers that are gone");
}

#[gpui_kit::test]
fn the_trackers_columns_are_dragged(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Trackers);
    let of = ["Tracker", "Status", "Seeds", "Peers", "Next"];
    let all = |w: &mut Win| of.map(|c| at(w, &format!("dt-tr-th-{c}")));
    let first = all(&mut w);
    // The name by its right edge; the status gives the difference, the numbers stay.
    pull(&mut w, "dt-tr-th-edge-trackers-name", 120.);
    let now = all(&mut w);
    assert!((now[0].size.width - first[0].size.width - px(120.)).abs() < px(3.), "{first:?} {now:?}");
    assert_eq!(now[2..], first[2..]);
    // A number by its left one.
    pull(&mut w, "dt-tr-th-edge-trackers-peers", -40.);
    let wider = all(&mut w);
    assert!((wider[3].size.width - now[3].size.width - px(40.)).abs() < px(3.), "{now:?} {wider:?}");
    assert_eq!((wider[3].right(), wider[0]), (now[3].right(), now[0]));
    // Never out of the pane, never to nothing.
    pull(&mut w, "dt-tr-th-edge-trackers-name", 3000.);
    let most = all(&mut w);
    assert!(most[1].size.width >= drawn_w(89.) && most[4].right() <= px(1430.), "{most:?}");
    pull(&mut w, "dt-tr-th-edge-trackers-peers", 3000.);
    assert!((all(&mut w)[3].size.width - drawn_w(60.)).abs() < px(1.));
    // A pane too narrow for them: as wide as by themselves, and each has its room.
    w.cx.simulate_resize(gpui_kit::size(px(1000.), px(766.)));
    w.frames(3);
    if w.drawn("dt-tr-th-Status") {
        let narrow = all(&mut w);
        assert!(narrow[1].size.width >= drawn_w(89.) && narrow[4].right() <= px(1000.), "{narrow:?}");
    }
    w.cx.simulate_resize(gpui_kit::size(px(1430.), px(766.)));
    w.frames(3);
    for key in ["name", "peers"] {
        double_click(&mut w, &format!("dt-tr-th-edge-trackers-{key}"));
    }
    assert_eq!(all(&mut w), first);
}
