//! Round 21: the details of a torrent. Own share limits wait for their value, the boxes of
//! Options follow the torrent, what was removed comes back with «Undo».

use futures::executor::block_on;
use gpui_kit::{Modifiers, TestAppContext, point, px};

use super::{Win, open, open_on};
use crate::{
    api::{
        Kind, LimitChoice, SeedLimits, ShareAction, Torrent,
        demo::{DemoBackend, DemoOptions},
    },
    model::{AppModel, DetailsTab, PaneTab, StartOptions},
    prefs::{Look, Prefs},
};

/// The torrent as the engine has it now, once the window has it too.
fn engine(w: &mut Win, hash: &str) -> Torrent {
    w.settle();
    let b = w.read(|m| m.backend());
    let snap = block_on(b.snapshot()).unwrap();
    let t = snap
        .torrents
        .iter()
        .find(|t| t.info_hash == hash)
        .expect("the torrent is in the list")
        .clone();
    let set = |t: &Torrent| {
        let limits = (t.up_limit_kib, t.down_limit_kib, t.peer_limit);
        (t.share, limits, t.display_name.clone(), t.category.clone(), t.tags.clone())
    };
    w.tick_until("the window follows the engine", |w| {
        w.read(|m| m.torrent(hash).map(set)) == Some(set(&t))
    });
    w.frames(1);
    t
}

/// Opens Classic's pane on `tab` for the first torrent that is `like` this.
fn pane(w: &mut Win, tab: PaneTab, like: impl Fn(&Torrent) -> bool) -> Torrent {
    let t = w.read(|m| {
        let s = m.snap.as_ref().unwrap();
        s.torrents.iter().find(|t| like(t)).unwrap().clone()
    });
    let (h, kind) = (t.info_hash.clone(), t.kind);
    w.update_model(|m, cx| {
        m.set_mode(kind, cx);
        m.select(Some(h), cx);
        m.pane_tab = tab;
        cx.notify();
    });
    w.frames(2);
    t
}

/// Opens Tablo's details (the column on the right, as high as the window) on `tab`.
fn column(w: &mut Win, tab: DetailsTab, like: impl Fn(&Torrent) -> bool) -> Torrent {
    let t = w.read(|m| {
        let s = m.snap.as_ref().unwrap();
        s.torrents.iter().find(|t| like(t)).unwrap().clone()
    });
    let (h, kind) = (t.info_hash.clone(), t.kind);
    w.update_model(|m, cx| {
        m.set_mode(kind, cx);
        m.open_details(Some(h), Some(tab), cx);
    });
    w.frames(2);
    t
}

fn seeded_download(t: &Torrent) -> bool {
    t.kind == Kind::Intake && t.finished && t.uploaded_bytes > 0 && t.seeding_secs > 600
}

/// Pressing «Own» sends nothing: the torrent may be past the starting value, and the action at
/// the limits may be its removal. The button then names the removal, and only it or Enter
/// confirm one; any other value applies on leaving the box too.
#[gpui_kit::test]
fn an_own_share_limit_waits_for_its_value(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.cx.update(|window, _| window.activate_window());
    let t = column(&mut w, DetailsTab::Options, seeded_download);
    let h = t.info_hash.clone();
    let start = SeedLimits {
        ratio: LimitChoice::Unlimited,
        seed_time_mins: LimitChoice::Global,
        inactive_mins: LimitChoice::Unlimited,
        action: Some(ShareAction::RemoveWithFiles),
    };
    let set = |w: &mut Win, l: SeedLimits| {
        let b = w.read(|m| m.backend());
        block_on(b.set_share_limits(&h, l)).unwrap();
        engine(w, &h);
    };
    set(&mut w, start);
    w.scroll_to("to-share-time-own");
    w.click_at("to-share-time-own");
    w.frames(2);
    assert_eq!(engine(&mut w, &h).share, start, "only the box opened");
    assert!(w.drawn("to-share-time-apply"));

    // A value the torrent is past: leaving the box does not remove it.
    w.type_text("5");
    w.frames(1);
    assert!(w.drawn("to-share-time-soon"), "what follows is said");
    w.click_at("to-share-ratio-label");
    w.frames(2);
    assert_eq!(engine(&mut w, &h).share, start, "left, not confirmed");
    w.scroll_to("to-share-time-apply");
    w.click_at("to-share-time-apply");
    w.frames(2);
    let own = SeedLimits {
        seed_time_mins: LimitChoice::Own(5),
        ..start
    };
    assert_eq!(engine(&mut w, &h).share, own, "the button confirms it");
    assert!(!w.drawn("to-share-time-apply"));

    // «General» while the box is open changes nothing either.
    set(&mut w, start);
    w.click_at("to-share-time-own");
    w.type_text("7");
    w.click_at("to-share-time-general");
    w.frames(2);
    assert_eq!(engine(&mut w, &h).share, start);
    assert!(!w.drawn("to-share-time-apply"));

    // Stopping is not removing: leaving the box applies it, Esc does not.
    let stop = SeedLimits {
        action: Some(ShareAction::Stop),
        ..start
    };
    set(&mut w, stop);
    w.click_at("to-share-time-own");
    w.click_at("to-share-ratio-label");
    w.frames(2);
    assert_eq!(engine(&mut w, &h).share, stop, "nothing was typed");
    w.click_at("to-share-time-general");
    w.click_at("to-share-time-own");
    w.type_text("9");
    w.keys("escape");
    w.frames(2);
    assert_eq!(engine(&mut w, &h).share, stop, "Esc applies nothing");
    w.click_at("to-share-time-general");
    w.click_at("to-share-time-own");
    w.type_text("8");
    w.click_at("to-share-ratio-label");
    w.frames(2);
    assert_eq!(
        engine(&mut w, &h).share.seed_time_mins,
        LimitChoice::Own(8),
        "leaving the box applies what was typed"
    );
}

/// Save sends what was changed here and keeps what changed elsewhere; untouched boxes follow.
#[gpui_kit::test]
fn the_boxes_of_options_follow_the_torrent(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    let t = pane(&mut w, PaneTab::Options, seeded_download);
    let h = t.info_hash.clone();
    let b = w.read(|m| m.backend());
    block_on(b.set_torrent_meta(&h, None, None, vec!["one".into()])).unwrap();
    engine(&mut w, &h);
    let tags = w.find(&["e.g. linux, iso", "например, linux, iso"]);
    assert_eq!(tags.value(&mut w.cx), "one");

    let name = w.find(&[t.original_name.as_str()]);
    w.click(&name);
    w.type_text("Mine");
    // The edit window, a rule or the Web UI changes the rest meanwhile.
    block_on(b.set_torrent_meta(&h, None, None, vec!["one".into(), "two".into()])).unwrap();
    block_on(b.set_torrent_limits(&h, Some(70), None, None)).unwrap();
    engine(&mut w, &h);
    assert_eq!(tags.value(&mut w.cx), "one, two");
    assert_eq!(name.value(&mut w.cx), "Mine", "what is being typed stays");
    w.keys("enter");
    w.frames(2);
    let now = engine(&mut w, &h);
    assert_eq!(now.display_name.as_deref(), Some("Mine"));
    assert_eq!(now.tags, ["one", "two"]);
    assert_eq!(now.up_limit_kib, Some(70));
    assert!(!w.drawn("to-save"), "nothing is left to save");

    // The torrent's own name is no name of its own, and blanks are no change.
    w.click(&name);
    w.keys("ctrl-a");
    let own = format!("{} ", t.original_name);
    w.type_text(&own);
    w.keys("enter");
    w.frames(2);
    assert_eq!(engine(&mut w, &h).display_name, None);
    assert!(!w.drawn("to-save"));
}

/// Air never waits in a queue, so it is not offered to jump one.
#[gpui_kit::test]
fn force_start_is_offered_to_downloads_only(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    pane(&mut w, PaneTab::Options, |t| t.kind == Kind::Intake);
    assert!(w.drawn("to-force"));
    pane(&mut w, PaneTab::Options, |t| t.kind == Kind::Air);
    assert!(!w.drawn("to-force"));
}

/// A tracker goes by its address: a double click takes one, and «Undo» puts it in its place.
#[gpui_kit::test]
fn a_removed_tracker_comes_back(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let h = w.read(|m| {
        let s = m.snap.as_ref().unwrap();
        s.torrents
            .iter()
            .find(|t| t.trackers.len() > 2)
            .unwrap()
            .info_hash
            .clone()
    });
    let hash = h.clone();
    w.update_model(|m, cx| m.open_details(Some(hash), Some(DetailsTab::Trackers), cx));
    w.frames(2);
    let b = w.read(|m| m.backend());
    let before = block_on(b.trackers(&h)).unwrap();
    w.scroll_to("dt-url-rm-0");
    let at = w.cx.debug_bounds("dt-url-rm-0").unwrap().center();
    for n in [1, 2] {
        w.cx.simulate_event(gpui_kit::MouseDownEvent {
            button: gpui_kit::MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: n,
            first_mouse: false,
        });
        w.cx.simulate_event(gpui_kit::MouseUpEvent {
            button: gpui_kit::MouseButton::Left,
            position: at,
            modifiers: Modifiers::none(),
            click_count: n,
        });
        w.frames(2);
    }
    assert_eq!(block_on(b.trackers(&h)).unwrap(), before[1..], "one went");
    let undo = w.read(|m| m.toasts.iter().find(|t| t.action.is_some()).map(|t| t.id));
    w.update_model(|m, cx| m.run_toast_action(undo.expect("a toast offers it back"), cx));
    w.frames(2);
    assert_eq!(block_on(b.trackers(&h)).unwrap(), before, "in its place");
    // From the list as it was drawn before: gone, and nothing else in its place.
    block_on(b.remove_tracker(&h, before[0].id)).unwrap();
    assert!(block_on(b.remove_tracker(&h, before[0].id)).is_err());
    assert_eq!(block_on(b.trackers(&h)).unwrap(), before[1..]);
    w.cx.simulate_mouse_move(point(px(5.), px(5.)), None, Modifiers::none());
}

/// Two HTTP sources removed one after the other both go, and one comes back.
#[gpui_kit::test]
fn removed_http_sources_do_not_return_by_themselves(cx: &mut TestAppContext) {
    use crate::api::HttpSource;
    let mut w = open(cx, Look::Classic);
    let t = pane(&mut w, PaneTab::Sources, |t| t.kind == Kind::Intake);
    let b = w.read(|m| m.backend());
    let all: Vec<HttpSource> = ["http://a.example/", "http://b.example/", "http://c.example/"]
        .map(HttpSource::web)
        .to_vec();
    block_on(b.set_web_seeds(&t.info_hash, all.clone())).unwrap();
    pane(&mut w, PaneTab::Peers, |x| x.info_hash == t.info_hash);
    pane(&mut w, PaneTab::Sources, |x| x.info_hash == t.info_hash);
    w.click_at("dt-src-rm-0");
    w.frames(2);
    w.click_at("dt-src-rm-0");
    w.frames(2);
    assert_eq!(block_on(b.web_seeds(&t.info_hash)).unwrap(), all[2..]);
    let undo = w.read(|m| m.toasts.last().unwrap().id);
    w.update_model(|m, cx| m.run_toast_action(undo, cx));
    w.frames(2);
    assert_eq!(block_on(b.web_seeds(&t.info_hash)).unwrap(), all[1..]);
}

/// The addresses typed for one torrent are not offered to the next one.
#[gpui_kit::test]
fn the_tracker_box_empties_for_another_torrent(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let a = column(&mut w, DetailsTab::Trackers, |t| t.kind == Kind::Intake);
    let boxed = w.find(&["udp://tracker.example.org:1337/announce"]);
    w.click(&boxed);
    w.type_text("udp://x.example:1/announce");
    assert!(boxed.value(&mut w.cx).contains("x.example"));
    column(&mut w, DetailsTab::Trackers, |t| {
        t.kind == Kind::Intake && t.info_hash != a.info_hash
    });
    assert_eq!(boxed.value(&mut w.cx), "");
}

/// The peers are asked for again and again only while the pane is seen: not folded, not under
/// Statistics, not with the window in the tray. Unfolded, they load at once.
#[gpui_kit::test]
fn unseen_details_ask_for_nothing(cx: &mut TestAppContext) {
    use std::sync::{Arc, atomic::Ordering};
    let demo = Arc::new(DemoBackend::without_clock(DemoOptions::default()));
    let (prefs, start) = (Prefs::default(), StartOptions::default());
    let mut w = open_on(cx, Look::Classic, demo.clone(), prefs, start);
    pane(&mut w, PaneTab::Peers, |t| t.peers_connected > 0);
    let asked = |w: &mut Win| {
        let n = || demo.peers_asked.load(Ordering::Relaxed);
        let before = n();
        for _ in 0..5 {
            w.cx.executor().advance_clock(std::time::Duration::from_millis(1600));
            w.frames(1);
        }
        n() - before
    };
    assert!(asked(&mut w) >= 4, "seen: they refresh");
    type Set = fn(&mut AppModel, bool, &mut gpui_kit::Context<AppModel>);
    let hide: [(&str, Set); 3] = [
        ("folded", |m, on, cx| m.fold_pane(on, cx)),
        ("Statistics", |m, on, cx| if on { m.open_stats(cx) } else { m.close_stats(cx) }),
        ("tray", |m, on, cx| m.set_shown(!on, cx)),
    ];
    for (what, set) in hide {
        w.update_model(|m, cx| set(m, true, cx));
        w.frames(2);
        assert_eq!(asked(&mut w), 0, "{what}");
        let n = demo.peers_asked.load(std::sync::atomic::Ordering::Relaxed);
        w.update_model(|m, cx| set(m, false, cx));
        w.frames(2);
        let now = demo.peers_asked.load(std::sync::atomic::Ordering::Relaxed);
        assert!(now > n || what == "tray", "{what}: back at once");
        assert!(asked(&mut w) >= 4, "{what}: back");
    }
}

/// An award earned while the window is in the tray is greeted when it is back.
#[gpui_kit::test]
fn an_award_waits_for_the_window(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let list = block_on(w.read(|m| m.backend()).achievements()).unwrap();
    let mut one = list.iter().find(|a| a.earned()).expect("an earned award").clone();
    (one.seen, one.past) = (false, false);
    w.update_model(|m, cx| {
        m.achievements_shown.clear();
        m.toasts.clear();
        m.set_shown(false, cx);
        m.set_achievements(vec![one.clone()], cx);
    });
    w.frames(1);
    assert_eq!(w.read(|m| m.toasts.len()), 0, "nobody would see it");
    w.update_model(|m, cx| m.set_shown(true, cx));
    w.frames(1);
    assert_eq!(w.read(|m| m.toasts.iter().filter(|t| t.awards == [one.award]).count()), 1);
    // And only once.
    w.update_model(|m, cx| {
        m.set_shown(false, cx);
        m.set_shown(true, cx);
    });
    assert_eq!(w.read(|m| m.toasts.iter().filter(|t| t.awards == [one.award]).count()), 1);
}
