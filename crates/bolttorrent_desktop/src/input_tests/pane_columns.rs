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
    with_prefs(cx, tab, Prefs::default())
}

fn with_prefs(cx: &mut TestAppContext, tab: PaneTab, prefs: Prefs) -> Win {
    let mut w = open_with(cx, Look::Classic, Scenario::Normal, prefs, StartOptions::default());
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
    let gap = w.read(|m| m.prefs.layout.classic.gap());
    assert!((px(1430. - gap - 16. - 24. - 10.) - last.right()).abs() < px(3.), "{last:?}");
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

/// Issue #111: beside the table the bars lay over the names of the files. A file is told by its name: what is
/// left, the priority and Play go for it, the line's menu has the last two, and a wide pane has them all.
#[gpui_kit::test]
fn a_narrow_pane_keeps_the_names_of_the_files(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Files);
    let hash = w.download("Sintel");
    w.update_model(move |m, cx| m.select(Some(hash), cx));
    w.frames(6);
    let columns = |w: &mut Win| ["ft-th-Left", "ft-th-Priority"].map(|c| w.drawn(c));
    assert_eq!(columns(&mut w), [true, true]);
    let beside = |w: &mut Win, pane_w: f32| {
        w.update_model(|m, cx| {
            m.edit_layout(
                |l| {
                    l.classic.pane = crate::layout::PaneDock::Right;
                    l.classic.pane_w = pane_w;
                },
                cx,
            )
        });
        w.frames(3);
    };
    for pane_w in [400., 480.] {
        beside(&mut w, pane_w);
        assert_eq!(columns(&mut w), [false, false], "{pane_w}");
        let (name, done) = (at(&mut w, "ft-th-Name"), at(&mut w, "ft-th-Progress"));
        assert!(name.size.width >= drawn_w(200.) - px(1.), "{pane_w}: {name:?}");
        let file = at(&mut w, "ft-name-1");
        assert!(file.size.width > drawn_w(80.) && file.right() <= done.left(), "{pane_w}: {file:?}");
        assert!(at(&mut w, "ft-th-Size").right() <= px(1430.));
    }

    // Its priority is in its menu, and a mark beside the name says it.
    beside(&mut w, 400.);
    let right_click = |w: &mut Win| {
        let position = at(w, "ft-name-1").center();
        let (button, modifiers) = (MouseButton::Right, Modifiers::none());
        w.cx.simulate_event(MouseDownEvent { position, button, modifiers, click_count: 1, first_mouse: false });
        w.cx.simulate_event(MouseUpEvent { position, button, modifiers, click_count: 1 });
        w.frames(2);
    };
    assert!(!w.drawn("ft-hi-1"));
    right_click(&mut w);
    assert!(w.drawn("file-menu-play"));
    w.click_at("file-menu-high");
    w.tick_until("the mark comes", |w| w.drawn("ft-hi-1"));
    right_click(&mut w);
    w.click_at("file-menu-high");
    w.tick_until("the mark goes", |w| !w.drawn("ft-hi-1"));

    // A width the user gave the name is kept, and comes back with the room.
    w.update_model(|m, cx| m.edit_layout(|l| l.classic.set_pane_width("files-name", Some(300.)), cx));
    w.frames(3);
    assert!(at(&mut w, "ft-th-Size").right() <= px(1430.));
    w.update_model(|m, cx| m.edit_layout(|l| l.classic.pane = crate::layout::PaneDock::Bottom, cx));
    w.frames(3);
    assert_eq!(columns(&mut w), [true, true]);
    assert!((at(&mut w, "ft-th-Name").size.width - drawn_w(300.)).abs() < px(2.));
    right_click(&mut w);
    assert!(w.drawn("file-menu-copy") && !w.drawn("file-menu-high") && !w.drawn("file-menu-play"));
}

/// Issue #179: every column of the files has an edge, its right one.
#[gpui_kit::test]
fn the_files_columns_are_dragged(cx: &mut TestAppContext) {
    let mut w = on(cx, PaneTab::Files);
    let of = ["Name", "Progress", "Priority", "Size", "Left"];
    let all = |w: &mut Win| of.map(|c| at(w, &format!("ft-th-{c}")));
    let first = all(&mut w);
    for (i, key) in [(1, "done"), (2, "priority"), (3, "size"), (4, "left")] {
        let edge = format!("ft-th-edge-files-{key}");
        let was = all(&mut w);
        pull(&mut w, &edge, 40.);
        let now = all(&mut w);
        assert!((now[i].size.width - was[i].size.width - px(40.)).abs() < px(3.), "{key}: {was:?} {now:?}");
        assert_eq!(now[..i], was[..i], "{key}: those before it stay");
        assert!((now[i].left() - was[i].left()).abs() < px(1.), "{key}: it grows under the pointer");
        // Never out of the pane: the name gives what is empty, and more of itself, but stays a name.
        pull(&mut w, &edge, 5000.);
        let most = all(&mut w);
        assert!(most[4].right() <= px(1430. - 11.), "{key}: {most:?}");
        assert!(most[0].size.width >= drawn_w(200.) - px(2.), "{key}: {most:?}");
        pull(&mut w, &edge, -5000.);
        let least = all(&mut w)[i].size.width;
        assert!(least >= drawn_w(58.) - px(1.) && least < was[i].size.width, "{key}: {least:?}");
        double_click(&mut w, &edge);
        assert_eq!(all(&mut w)[i].size.width, first[i].size.width, "{key}: as it was");
    }
    assert_eq!(all(&mut w), first);
    assert!(w.read(|m| m.prefs.layout.classic.pane_widths.is_empty()));

    // Kept from a wide pane they push no column out of a narrow one, and are back with the room.
    w.update_model(|m, cx| {
        m.edit_layout(
            |l| {
                for key in ["files-done", "files-size", "files-left"] {
                    l.classic.set_pane_width(key, Some(200.));
                }
            },
            cx,
        )
    });
    w.frames(3);
    assert!((at(&mut w, "ft-th-Size").size.width - drawn_w(200.)).abs() < px(2.));
    w.cx.simulate_resize(gpui_kit::size(px(960.), px(766.)));
    w.frames(3);
    let narrow = all(&mut w);
    assert!(narrow[0].size.width >= drawn_w(200.) - px(2.) && narrow[4].right() <= px(960.), "{narrow:?}");
    w.cx.simulate_resize(gpui_kit::size(px(1430.), px(766.)));
    w.frames(3);
    assert!((at(&mut w, "ft-th-Size").size.width - drawn_w(200.)).abs() < px(2.));
}

/// Issue #179: a name of a column is seen whole in every language there is, with the arrow of the order beside it.
#[gpui_kit::test]
fn the_names_of_the_files_columns_are_whole(cx: &mut TestAppContext) {
    use crate::i18n::{Lang, own_lang, set_lang};
    let _g = own_lang();
    let mut w = on(cx, PaneTab::Files);
    for lang in Lang::packed() {
        set_lang(lang);
        w.update_model(|m, cx| m.edit_layout(|_| (), cx));
        w.frames(3);
        for key in crate::layout::FileKey::ALL {
            let cell = at(&mut w, &format!("ft-th-{key:?}"));
            let text = w.cx.update(|window, _| {
                let size = crate::theme::fs(11.5);
                crate::views::tablo::text_width(window, key.label(), size, gpui_kit::FontWeight::NORMAL)
            });
            assert!(cell.size.width >= px(text + 15.), "{lang:?} {}: {cell:?}, {text}", key.label());
        }
    }
    set_lang(Lang::En);
}

/// The next start reads the widths from window.json; one of an older version has the name's alone, and the other
/// columns are as they are by themselves.
#[gpui_kit::test]
fn the_next_start_has_the_widths_of_the_files_columns(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("bt-files-widths-{}.json", std::process::id()));
    let all = |w: &mut Win| {
        ["Name", "Progress", "Priority", "Size", "Left"].map(|c| at(w, &format!("ft-th-{c}")).size.width)
    };
    let mut w = on(cx, PaneTab::Files);
    let usual = all(&mut w);
    for (key, by) in [("name", 30.), ("done", 50.), ("priority", 20.), ("size", 25.), ("left", 35.)] {
        pull(&mut w, &format!("ft-th-edge-files-{key}"), by);
    }
    let dragged = all(&mut w);
    assert!((0..5).all(|i| dragged[i] > usual[i] + px(15.)), "{usual:?} {dragged:?}");
    w.read(|m| m.prefs.save_to(Some(&file))).unwrap();
    let mut again = with_prefs(cx, PaneTab::Files, Prefs::load_from(Some(&file)));
    assert_eq!(all(&mut again), dragged);

    std::fs::write(&file, r#"{"look":"classic","layout":{"classic":{"pane_widths":{"files-name":350}}}}"#).unwrap();
    let mut old = with_prefs(cx, PaneTab::Files, Prefs::load_from(Some(&file)));
    let now = all(&mut old);
    assert!((now[0] - drawn_w(350.)).abs() < px(2.), "{now:?}");
    assert_eq!(now[1..], usual[1..]);
    std::fs::remove_file(&file).unwrap();
}

fn peer_table(w: &mut Win) -> crate::layout::PeerTable {
    w.read(|m| m.prefs.layout.classic.peer_table.clone())
}

fn press_right(w: &mut Win, selector: &str) {
    let position = at(w, selector).center();
    let (button, modifiers) = (MouseButton::Right, Modifiers::none());
    w.cx.simulate_event(MouseDownEvent { position, button, modifiers, click_count: 1, first_mouse: false });
    w.cx.simulate_event(MouseUpEvent { position, button, modifiers, click_count: 1 });
    w.frames(3);
}

/// The columns of the peers that are drawn, from left to right.
fn headings(w: &mut Win) -> Vec<crate::layout::PeerColumn> {
    let mut seen = Vec::new();
    for c in crate::layout::PeerColumn::ALL {
        if w.drawn(format!("pane-th-{c:?}").leak()) {
            seen.push((at(w, &format!("pane-th-{c:?}")).left(), c));
        }
    }
    seen.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    seen.into_iter().map(|x| x.1).collect()
}

/// Issue #199: a column of the peers is hidden and shown from the menu of the headings, and a heading is dragged to
/// another place; the lines follow, the next start has it, and one press puts all of it back.
#[gpui_kit::test]
fn the_peers_columns_are_hidden_and_moved(cx: &mut TestAppContext) {
    use crate::layout::PeerColumn as Col;
    let mut w = on(cx, PaneTab::Peers);
    w.cx.simulate_resize(gpui_kit::size(px(1900.), px(766.)));
    w.frames(3);
    // The provider's is there once it is asked for in Settings (issue #225).
    let known: Vec<_> = Col::ALL.into_iter().filter(|c| *c != Col::Provider).collect();
    assert_eq!(headings(&mut w), known);
    let provider = |w: &mut Win, on| {
        w.update_model(|m, cx| {
            let _ = m.save_app_settings("peers", |a| a.resolve_peer_providers = on, cx);
        });
        w.tick_until("the peers say so", |w| w.drawn("pane-th-Provider") == on);
    };
    provider(&mut w, true);
    assert_eq!(headings(&mut w), Col::ALL);
    provider(&mut w, false);
    press_right(&mut w, "pane-th-Flags");
    w.click_at("peer-columns-hide");
    w.frames(3);
    assert!(!w.drawn("peer-columns") && !headings(&mut w).contains(&Col::Flags));
    assert!(!peer_table(&mut w).wide, "nothing was put in place");

    // The upload to the left of the client, and the way it was sorted stays.
    let (from, to) = (at(&mut w, "pane-th-Up").center(), at(&mut w, "pane-th-Client"));
    w.drag(from, gpui_kit::point(to.left() + px(4.), to.center().y));
    w.frames(3);
    let now = headings(&mut w);
    assert_eq!(now[..4], [Col::Country, Col::Addr, Col::Up, Col::Client], "{now:?}");
    // Its edge is its right one now, for it stands left of the client.
    let up = at(&mut w, "pane-th-Up");
    pull(&mut w, "pane-th-edge-peers-up", 30.);
    let wider = at(&mut w, "pane-th-Up");
    assert!((wider.size.width - up.size.width - px(30.)).abs() < px(3.) && wider.left() == up.left(), "{up:?} {wider:?}");

    let file = std::env::temp_dir().join(format!("bt-peer-columns-{}.json", std::process::id()));
    w.read(|m| m.prefs.save_to(Some(&file))).unwrap();
    let kept = peer_table(&mut w);
    assert_eq!(Prefs::load_from(Some(&file)).layout.classic.peer_table, kept);
    // A file of an older version, and one that somebody wrote nonsense into.
    for (text, hidden) in [
        (r#"{"layout":{"classic":{"pane_widths":{"peers-up":90}}}}"#, vec![]),
        (r#"{"layout":{"classic":{"peer_table":{"columns":["up","what"],"hidden":["addr","flags","flags"]}}}}"#, vec![Col::Flags]),
    ] {
        std::fs::write(&file, text).unwrap();
        let t = Prefs::load_from(Some(&file)).layout.classic.peer_table;
        assert_eq!((t.columns.len(), t.hidden, t.wide), (Col::ALL.len(), hidden, false));
    }
    std::fs::remove_file(&file).unwrap();

    // The button over the table opens the same menu; it stays while columns are ticked. The address stays always.
    w.click_at("pane-peers-columns");
    w.frames(3);
    w.click_at("peer-column-Addr");
    w.click_at("peer-column-Flags");
    w.click_at("peer-column-Link");
    w.frames(3);
    assert!(w.drawn("peer-columns"));
    assert_eq!(peer_table(&mut w).hidden, [Col::Link]);
    w.click_at("peer-columns-reset");
    w.frames(3);
    assert!(!w.drawn("peer-columns"));
    assert_eq!(headings(&mut w), known);
    assert!(w.read(|m| m.prefs.layout.classic.pane_widths.is_empty()));
}

/// Issue #199: in a narrow pane the least needed columns go quietly, as they did, and the button says which. Told to
/// scroll sideways, or with a column put in place by hand, the table has them all and a thumb that is seen.
#[gpui_kit::test]
fn a_narrow_pane_scrolls_the_peers_sideways(cx: &mut TestAppContext) {
    use crate::layout::PeerColumn as Col;
    let mut w = on(cx, PaneTab::Peers);
    w.cx.simulate_resize(gpui_kit::size(px(960.), px(700.)));
    w.frames(3);
    let few = headings(&mut w);
    assert!(!few.contains(&Col::Files) && !w.drawn("pane-wide-thumb"), "{few:?}");
    w.click_at("pane-peers-columns");
    w.frames(3);
    w.click_at("peer-columns-wide");
    w.keys("escape");
    w.frames(4);
    assert!(!w.drawn("peer-columns"), "Esc closes it");
    let end = at(&mut w, "pane-th-Link");
    assert!(end.left() > px(960.), "{end:?}");
    let thumb = at(&mut w, "pane-wide-thumb");
    assert!(thumb.bottom() <= px(700.) && thumb.size.width < px(900.), "{thumb:?}");
    // Dragged to the end, the last of them is in sight, over its lines.
    w.drag(thumb.center(), gpui_kit::point(px(955.), thumb.center().y));
    w.frames(3);
    let now = at(&mut w, "pane-th-Link");
    assert!(now.right() <= px(960.) && now.left() < end.left(), "{now:?}");
    // The wheel turns the lines, never the columns.
    let position = now.center();
    let delta = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(200.)));
    w.cx.simulate_event(gpui_kit::ScrollEvent { position, delta, ..Default::default() });
    w.frames(2);
    assert_eq!(at(&mut w, "pane-th-Link").left(), now.left());
    // Any column can be as wide as it takes.
    pull(&mut w, "pane-th-edge-peers-link", 15.);
    assert!((w.read(|m| m.prefs.layout.classic.pane_widths["peers-link"]) - 79.).abs() < 3.);

    // Off again, and a column that had no room is asked for by hand.
    w.update_model(|m, cx| m.edit_layout(|l| l.classic.reset_peer_columns(), cx));
    w.frames(3);
    assert_eq!(headings(&mut w), few);
    w.click_at("pane-peers-columns");
    w.frames(3);
    w.click_at("peer-column-Files");
    w.click_at("peer-column-Files");
    w.frames(3);
    assert!(peer_table(&mut w).wide && w.drawn("pane-wide-thumb"));
}

/// A peer that is called back says when across the bar and the speeds: apart, in the widest place, and the cells of
/// the line stay under their headings.
#[gpui_kit::test]
fn a_peer_called_back_says_so_in_any_order_of_the_columns(cx: &mut TestAppContext) {
    use crate::layout::PeerColumn as Col;
    let mut w = on(cx, PaneTab::Peers);
    w.cx.simulate_resize(gpui_kit::size(px(1900.), px(766.)));
    let call = |w: &mut Win| {
        let of = (0..200).find_map(|i| w.cx.debug_bounds(format!("pane-call-{i}").leak()));
        of.expect("nobody is called back")
    };
    for name in ["Arch", "Kdenlive", "Godot", "Sintel", "OpenStreetMap"] {
        let hash = w.download(name);
        w.update_model(move |m, cx| m.select(Some(hash), cx));
        w.frames(6);
        w.click_at("pane-peers-all");
        w.frames(3);
        if (0..200).any(|i| w.cx.debug_bounds(format!("pane-call-{i}").leak()).is_some()) {
            break;
        }
        w.click_at("pane-peers-all");
        w.frames(3);
    }
    assert_eq!(call(&mut w).left(), at(&mut w, "pane-th-Progress").left());
    w.update_model(|m, cx| m.edit_layout(|l| l.classic.peer_table.move_column(Col::Progress, Col::Addr, false), cx));
    w.frames(3);
    assert_eq!(call(&mut w).left(), at(&mut w, "pane-th-Down").left(), "two speeds have more room than the bar");
    w.update_model(|m, cx| {
        m.edit_layout(|l| [Col::Down, Col::Up].into_iter().for_each(|c| l.classic.peer_table.toggle_column(c)), cx)
    });
    w.frames(3);
    assert_eq!(call(&mut w).left(), at(&mut w, "pane-th-Progress").left());
}
