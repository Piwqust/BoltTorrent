//! Issue #92: the peers of the details picked by hand and by keys, in both looks, and what is done to several.

use std::sync::Arc;

use gpui_kit::{Modifiers, MouseButton, TestAppContext};

use super::{Win, open_on};
use crate::{
    api::{
        Kind,
        demo::{DemoBackend, DemoOptions},
    },
    model::{DetailsTab, StartOptions},
    prefs::{Look, Prefs},
};

/// The window on the peers of a download that has twelve of them.
fn on_peers(cx: &mut TestAppContext, look: Look) -> Win {
    let b = Arc::new(DemoBackend::without_clock(DemoOptions::default()));
    let hash = b.big_torrent(3, 12);
    let mut w = open_on(cx, look, b, Prefs::default(), StartOptions::default());
    w.update_model(|m, cx| {
        m.set_mode(Kind::Intake, cx);
        m.open_details(Some(hash), Some(DetailsTab::Peers), cx);
    });
    w.frames(4);
    w
}

/// The lines as they are drawn, from the top down: what they are known by in this look.
fn rows(w: &mut Win, look: Look) -> Vec<&'static str> {
    if look == Look::Tablo {
        let all = (0..12).map(|i| -> &'static str { format!("panel-peer-{i}").leak() });
        return all.filter(|s| w.cx.debug_bounds(s).is_some()).collect();
    }
    let hash = w.read(|m| m.list.selected.get(m.mode).as_deref().unwrap().to_owned());
    let call = w.read(|m| m.backend().swarm().peers(&hash));
    let of = futures::executor::block_on(call).unwrap().into_iter();
    let mut at: Vec<_> = of
        .map(|x| -> &'static str { format!("pane-peer-{}", x.addr).leak() })
        .filter_map(|s| Some((w.cx.debug_bounds(s)?.top(), s)))
        .collect();
    at.sort_by_key(|x| x.0);
    at.into_iter().map(|x| x.1).collect()
}

fn click(w: &mut Win, on: &'static str, keys: Modifiers) {
    let at = w.cx.debug_bounds(on).unwrap_or_else(|| panic!("{on} is not drawn")).center();
    w.cx.simulate_click(at, keys);
    w.frames(2);
}

fn right_click(w: &mut Win, on: &'static str) {
    let at = w.cx.debug_bounds(on).unwrap_or_else(|| panic!("{on} is not drawn")).center();
    w.cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    w.cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    w.frames(2);
}

/// How many addresses Ctrl+C takes; 0 where it takes nothing.
fn copied(w: &mut Win) -> usize {
    w.clip("");
    w.keys("ctrl-c");
    w.clipboard().unwrap_or_default().lines().count()
}

fn picks(cx: &mut TestAppContext, look: Look) {
    let mut w = on_peers(cx, look);
    let of = rows(&mut w, look);
    assert!(of.len() >= 5, "{of:?}");
    let torrent = w.read(|m| m.list.selected.get(m.mode).clone());
    let ctrl = w.cx.update(|_, cx| Modifiers::secondary_key(cx));

    click(&mut w, of[1], Modifiers::none());
    assert_eq!(copied(&mut w), 1);
    let one = w.clipboard().unwrap();
    click(&mut w, of[3], Modifiers::shift());
    assert_eq!(copied(&mut w), 3);
    assert!(w.clipboard().unwrap().starts_with(&one), "in the order of the list");
    click(&mut w, of[2], ctrl);
    assert_eq!(copied(&mut w), 2);
    // The arrows go on from the last one touched.
    w.keys("down");
    assert_eq!(copied(&mut w), 1);
    w.keys("shift-down");
    assert_eq!(copied(&mut w), 2);
    // All of them, and none of the torrents.
    w.keys("ctrl-a");
    assert!(copied(&mut w) >= of.len());
    assert!(w.read(|m| m.list.picked.is_empty()));
    // Delete is not about the torrent while the peers have the keys.
    w.keys("delete");
    assert!(w.read(|m| m.dialogs.removing.is_none()));
    w.keys("escape");
    assert_eq!(copied(&mut w), 0, "Esc lets go of them");
    assert!(w.drawn(of[0]), "and leaves the details open");
    assert_eq!(w.read(|m| m.list.selected.get(m.mode).clone()), torrent);

    // The menu of one of several is about all of them, of another about that one.
    click(&mut w, of[0], Modifiers::none());
    click(&mut w, of[1], ctrl);
    right_click(&mut w, of[1]);
    w.click_at("peer-menu-copy");
    assert_eq!(w.clipboard().unwrap().lines().count(), 2);
    right_click(&mut w, of[3]);
    assert!(w.drawn("peer-menu-log"));
    w.keys("escape");
    assert_eq!(copied(&mut w), 1, "it is the picked one now");

    let banned = |w: &mut Win| w.read(|m| m.snap.as_ref().unwrap().settings.banned.len());
    let before = banned(&mut w);
    click(&mut w, of[0], Modifiers::none());
    click(&mut w, of[2], Modifiers::shift());
    right_click(&mut w, of[1]);
    w.click_at("peer-menu-ban");
    w.tick_until("three are banned", |w| banned(w) == before + 3);
}

#[gpui_kit::test]
fn peers_are_picked_in_classic(cx: &mut TestAppContext) {
    picks(cx, Look::Classic);
}

#[gpui_kit::test]
fn peers_are_picked_in_tablo(cx: &mut TestAppContext) {
    picks(cx, Look::Tablo);
}
