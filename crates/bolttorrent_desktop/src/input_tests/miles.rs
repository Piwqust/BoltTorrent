//! Round 25: the road of copies. The details show what lies ahead without a press and fold what is
//! long behind; a new rank is told once, in one note, to who is there to see it.

use std::sync::Arc;

use futures::executor::block_on;
use gpui_kit::TestAppContext;

use super::{Win, open, open_with};
use crate::{
    api::{BackendEvent, CopyMark, Kind, demo::Scenario},
    model::{DetailsTab, StartOptions},
    prefs::{Look, Prefs},
};

/// The engine marks `copies` for the torrents whose names start so, all in one look.
fn mark(w: &mut Win, reached: &[(&str, u32)]) {
    w.update_model(|m, cx| {
        let mut s = m.snap.as_deref().expect("a snapshot").clone();
        for (name, copies) in reached {
            let t = s.torrents.iter_mut().find(|t| t.name.starts_with(name)).unwrap();
            t.copy_marks.push(CopyMark {
                copies: *copies,
                at_unix: Some(1),
            });
        }
        s.events_rev += 1;
        m.win.snap_at = None;
        m.on_event(BackendEvent::Snapshot(Arc::new(s)), cx);
    });
    w.frames(2);
}

fn notes(w: &mut Win) -> Vec<String> {
    w.read(|m| m.toaster.toasts.iter().map(|t| t.text.replace('\u{a0}', " ")).collect())
}

#[gpui_kit::test]
fn a_new_rank_is_told_once_and_to_who_sees_it(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, _| m.toaster.toasts.clear());

    // The start is no news, however many copies there are; nor is a milestone within a rank.
    mark(&mut w, &[("Blender", 5)]);
    assert!(notes(&mut w).is_empty(), "5× is a milestone, not a rank");

    // Two at once: one note; a third joins it while it is out.
    mark(&mut w, &[("Blender", 10), ("MIT", 10)]);
    let one = notes(&mut w);
    assert_eq!(one.len(), 1, "{one:?}");
    assert!(one[0].starts_with("2 torrents have grown"), "{one:?}");
    mark(&mut w, &[("Ubuntu", 100)]);
    let one = notes(&mut w);
    assert_eq!(one.len(), 1, "{one:?}");
    assert!(one[0].starts_with("3 torrents have grown"), "{one:?}");

    // Nobody looks: it waits for the window.
    w.update_model(|m, cx| {
        m.toaster.toasts.clear();
        m.set_shown(false, cx);
    });
    mark(&mut w, &[("Moby", 1)]);
    assert!(notes(&mut w).is_empty());
    w.update_model(|m, cx| m.set_shown(true, cx));
    w.frames(1);
    assert_eq!(
        notes(&mut w),
        ["Moby-Dick, audiobook (LibriV…\nNow a Sprout, the first copy"]
    );

    // Turned off in Settings → Notifications.
    w.update_model(|m, _| m.toaster.toasts.clear());
    let alerts = w.read(|m| m.backend().alerts());
    let mut a = block_on(alerts.settings()).unwrap();
    assert!(a.ranks, "on by itself");
    a.ranks = false;
    block_on(alerts.set_settings(a, None)).unwrap();
    mark(&mut w, &[("Moby", 10)]);
    assert!(notes(&mut w).is_empty());
}

#[gpui_kit::test]
fn the_details_show_the_way_ahead_and_fold_what_is_behind(cx: &mut TestAppContext) {
    let start = StartOptions::default();
    let mut w = open_with(cx, Look::Tablo, Scenario::Miles, Prefs::default(), start);
    let hash = w.read(|m| {
        let s = m.snap.as_ref().unwrap();
        let t = s.torrents.iter().find(|t| t.name.starts_with("Blender"));
        t.unwrap().info_hash.clone()
    });
    w.update_model(|m, cx| {
        m.set_mode(Kind::Air, cx);
        m.open_details(Some(hash), Some(DetailsTab::Overview), cx);
    });
    w.frames(2);
    // At 41×: a hundred and two hundred lie ahead, 20× and 10× belong to this tenfold.
    for shown in ["panel-mile-100", "panel-mile-200", "panel-mile-20", "panel-mile-10"] {
        assert!(w.drawn(shown), "{shown}");
    }
    assert!(!w.drawn("panel-mile-5"), "the older ones are one line");
    w.click_at("panel-miles-older");
    w.frames(1);
    for shown in ["panel-mile-5", "panel-mile-2", "panel-mile-1"] {
        assert!(w.drawn(shown), "{shown}");
    }
    w.click_at("panel-miles-older");
    w.frames(1);
    assert!(!w.drawn("panel-mile-5"));
}
