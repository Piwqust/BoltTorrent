//! Discussion #222: "Files not in the torrent", from the menu and after a check.

use gpui_kit::TestAppContext;

use super::{Win, open_with};
use crate::{
    api::{Kind, RemoveMode, StateName, demo::{A_FILE_STAYS, Scenario}},
    model::{StartOptions, ToastTone},
    prefs::{Look, Prefs},
    views::{dialogs::extras, list::actions::{FindExtraFiles, Recheck}},
};

fn season(cx: &mut TestAppContext, look: Look) -> Win {
    let mut w = open_with(cx, look, Scenario::Season, Prefs::default(), StartOptions::default());
    w.cx.update(|window, _| window.activate_window());
    w.frames(2);
    w
}

impl Win {
    fn ask_extras(&mut self, hash: &str) {
        let hash = hash.to_owned();
        self.update_model(|m, cx| extras::open(m, hash, None, cx));
        self.tick_until("the look is over", |w| w.drawn("ex-all") || w.drawn("ex-none"));
    }

    /// The paths of the lines, a folder with the number of its files.
    fn extra_lines(&mut self) -> Vec<(String, u64)> {
        let found = self.read(|m| m.dialogs.extras.as_ref().and_then(|e| e.found.clone())).expect("the look is over");
        found.lines.iter().map(|l| (l.path.display().to_string(), l.files())).collect()
    }

    fn last_note(&mut self) -> Option<(String, ToastTone)> {
        self.read(|m| m.toaster.toasts.last().map(|t| (t.text.replace('\u{a0}', " "), t.tone)))
    }

    fn bin_is(&mut self, on: bool) {
        let mode = if on { RemoveMode::RecycleBin } else { RemoveMode::Delete };
        let backend = self.read(|m| m.backend());
        let mut adding = self.read(|m| m.snap.as_ref().unwrap().settings.adding.clone());
        adding.remove_mode = mode;
        futures::executor::block_on(backend.settings().set_adding(adding)).unwrap();
    }
}

/// From the menu of a torrent in both looks. Nothing is ticked at first, and nothing can be done then.
#[gpui_kit::test]
fn they_are_found_from_the_menu_and_moved(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = season(cx, look);
        let hash = w.download("Harbour");
        w.update_model(|m, cx| m.select(Some(hash.clone()), cx));
        w.frames(2);
        if look == Look::Tablo {
            w.right_click_on(&format!("torrent-row-{hash}"));
            w.click_on("menu-MoreMenu");
            w.click_on("menu-Extras");
        } else {
            w.cx.dispatch_action(FindExtraFiles);
            w.frames(2);
        }
        w.tick_until("the lines are there", |w| w.drawn("ex-row-4"));
        let all = w.extra_lines();
        assert_eq!((all.len(), all[0].1), (5, 4), "{look:?}");
        w.click_at("ex-move");
        w.click_at("ex-delete");
        w.keys("enter");
        assert!(w.read(|m| m.dialogs.extras.as_ref().unwrap().going.is_none() && m.win.confirm.is_none()), "{look:?}");

        w.click_at("ex-row-1");
        w.click_at("ex-row-4");
        w.click_at("ex-move");
        w.tick_until("the others are left", |w| w.drawn("ex-row-2") && !w.drawn("ex-row-3"));
        let (text, tone) = w.last_note().unwrap();
        assert!(text.starts_with("Moved to “") && text.ends_with("Harbour sounds (extras)”: 2 files") && tone == ToastTone::Ok, "{text}");
        let left: Vec<_> = all.iter().enumerate().filter(|(i, _)| ![1, 4].contains(i)).map(|(_, l)| l.clone()).collect();
        assert_eq!(w.extra_lines(), left, "{look:?}");

        // All that is left: nothing stays to look at.
        w.click_at("ex-all");
        w.click_at("ex-move");
        w.wait(|m| m.dialogs.extras.is_none());
        w.ask_extras(&hash);
        assert!(w.drawn("ex-none") && !w.drawn("ex-move"), "{look:?}");
        w.keys("escape");
        assert!(w.read(|m| m.dialogs.extras.is_none()));
    }
}

/// For good only after a question; into the bin the yes of this window is enough. What stays is named in the window.
#[gpui_kit::test]
fn for_good_only_after_a_question(cx: &mut TestAppContext) {
    let mut w = season(cx, Look::Classic);
    w.bin_is(false);
    let hash = w.download("Harbour");
    w.ask_extras(&hash);
    w.click_at("ex-row-0");
    w.click_at("ex-delete");
    w.tick_until("the window asks", |w| w.drawn("confirm-ok"));
    assert_eq!(w.read(|m| m.win.confirm.as_ref().unwrap().title.replace('\u{a0}', " ")), "Delete 4 files for good?");
    w.click_at("confirm-cancel");
    assert_eq!(w.extra_lines().len(), 5);
    w.click_at("ex-delete");
    w.tick_until("the window asks", |w| w.drawn("confirm-ok"));
    w.click_at("confirm-ok");
    w.tick_until("they are gone", |w| w.drawn("ex-row-3") && !w.drawn("ex-row-4"));
    assert!(w.last_note().unwrap().0.starts_with("Deleted from the disk: 4 files"));

    w.bin_is(true);
    w.keys("escape");
    w.ask_extras(&hash);
    A_FILE_STAYS.set(true);
    w.click_at("ex-row-0");
    w.click_at("ex-row-1");
    w.click_at("ex-delete");
    w.tick_until("what stays is named", |w| w.drawn("ex-kept") && w.drawn("ex-row-2"));
    A_FILE_STAYS.set(false);
    assert!(w.read(|m| m.win.confirm.is_none()));
    let (text, tone) = w.last_note().unwrap();
    assert!(text.contains("Left where it was: ") && tone == ToastTone::Error, "{text}");
}

/// The keys: Space ticks, Shift with an arrow goes on, Ctrl+A takes all of them.
#[gpui_kit::test]
fn the_list_by_keys(cx: &mut TestAppContext) {
    let mut w = season(cx, Look::Tablo);
    let hash = w.download("Harbour");
    w.ask_extras(&hash);
    let sum = |w: &mut Win| {
        w.frames(1);
        w.read(|m| m.dialogs.extras.clone()).unwrap().going
    };
    // The press puts the keys into the list.
    w.click_at("ex-row-0");
    w.keys("shift-down shift-down");
    w.keys("down space");
    assert_eq!(sum(&mut w), None);
    w.click_at("ex-move");
    w.tick_until("one is left", |w| w.drawn("ex-row-0") && !w.drawn("ex-row-1"));
    w.click_at("ex-row-0");
    w.keys("space");
    w.click_at("ex-move");
    assert_eq!(sum(&mut w), None, "nothing is ticked");
    w.click_at("ex-row-0");
    w.keys("ctrl-a");
    w.click_at("ex-move");
    w.wait(|m| m.dialogs.extras.is_none());
}

/// A stretch by the keys begins where they were put, not at a row ticked long before.
#[gpui_kit::test]
fn a_stretch_begins_where_the_keys_stand(cx: &mut TestAppContext) {
    let mut w = season(cx, Look::Tablo);
    let hash = w.download("Harbour");
    w.ask_extras(&hash);
    let all = w.extra_lines();
    w.click_at("ex-row-0");
    // Down to the third row, which is ticked, and on to the fourth: the second one is not touched.
    w.keys("down down space shift-down");
    w.click_at("ex-move");
    w.tick_until("two are left", |w| w.drawn("ex-row-1") && !w.drawn("ex-row-2"));
    assert_eq!(w.extra_lines(), [all[1].clone(), all[4].clone()]);
    // From a row that is not ticked nothing gets a tick.
    w.click_at("ex-row-0");
    w.keys("space down shift-up");
    w.click_at("ex-move");
    assert!(w.read(|m| m.dialogs.extras.as_ref().unwrap().going.is_none()), "nothing is ticked");
}

/// The settings change between the question and the yes: nothing is deleted another way than was said.
#[gpui_kit::test]
fn the_yes_is_for_what_was_asked(cx: &mut TestAppContext) {
    let mut w = season(cx, Look::Classic);
    w.bin_is(true);
    let hash = w.download("Harbour");
    w.ask_extras(&hash);
    w.bin_is(false);
    w.click_at("ex-row-0");
    w.click_at("ex-delete");
    w.tick_until("it says why", |w| w.last_note().is_some_and(|n| n.0.contains("have changed meanwhile")));
    w.tick_until("the files are looked at again", |w| w.drawn("ex-all"));
    assert_eq!(w.extra_lines().len(), 5);
    assert!(!w.read(|m| m.dialogs.extras.as_ref().unwrap().found.as_ref().unwrap().to_bin));
}

/// What was passed over is told of, with lines and without, and then not everything is said to be the torrent's.
#[gpui_kit::test]
fn what_was_left_out_is_said(cx: &mut TestAppContext) {
    let mut w = season(cx, Look::Classic);
    let (some, none) = (w.download("Harbour"), w.download("Tide"));
    w.ask_extras(&some);
    assert!(w.drawn("ex-left-out"));
    w.click_at("ex-all");
    w.click_at("ex-move");
    w.wait(|m| m.dialogs.extras.is_none());
    w.ask_extras(&some);
    assert!(w.drawn("ex-none") && w.drawn("ex-left-out"));
    w.keys("escape");
    w.ask_extras(&none);
    assert!(w.drawn("ex-none") && !w.drawn("ex-left-out"));
}

/// A torrent without files of others has no note after its check, and one with them has one that leads to them.
#[gpui_kit::test]
fn a_check_says_that_there_are_some(cx: &mut TestAppContext) {
    let mut w = season(cx, Look::Classic);
    let (some, none) = (w.download("Harbour"), w.download("Tide"));
    let notes = |w: &mut Win| {
        w.read(|m| m.toaster.toasts.iter().filter(|t| t.text.contains("not part of the torrent")).count())
    };
    let app = w.read(|m| m.app.as_ref().unwrap().behaviour.confirm_recheck);
    assert!(!app, "no question before a check by default");
    let check = |w: &mut Win, these: &[&String]| {
        let (first, all) = (these[0].clone(), these.iter().map(|h| (*h).clone()).collect::<Vec<_>>());
        w.update_model(|m, cx| {
            m.select(Some(first), cx);
            m.list.picked = all.into_iter().collect();
            cx.notify();
        });
        w.frames(2);
        w.cx.dispatch_action(Recheck);
        w.frames(1);
        let is_checked = w.read(|m| m.torrent(&these[0][..]).unwrap().state == StateName::Checking);
        assert!(is_checked);
    };
    check(&mut w, &[&none]);
    check(&mut w, &[&some, &none]);
    for _ in 0..30 {
        w.cx.executor().advance_clock(std::time::Duration::from_millis(100));
        w.settle();
    }
    assert_eq!(notes(&mut w), 0, "nothing beside it, and of several there are no notes");
    check(&mut w, &[&some]);
    w.tick_until("the note is there", |w| notes(w) == 1);
    let (id, text) = w.read(|m| m.toaster.toasts.last().map(|t| (t.id, t.text.clone())).unwrap());
    assert!(text.contains("Harbour") && text.ends_with(": 13"), "{text}");
    w.update_model(|m, cx| m.run_toast_action(id, cx));
    w.tick_until("the lines are there", |w| w.drawn("ex-row-0"));
}

/// Only where they can be told: not in Air, not for several. The folder of a running download waits.
#[gpui_kit::test]
fn where_it_is_offered(cx: &mut TestAppContext) {
    let mut w = season(cx, Look::Tablo);
    let (a, b) = (w.download("Harbour"), w.download("Keeper"));
    let t = |w: &mut Win, hash: &str| w.read(|m| m.torrent(hash).cloned()).unwrap();
    let mut one = t(&mut w, &a);
    assert!(extras::can(&one));
    one.kind = Kind::Air;
    assert!(!extras::can(&one));
    let mut one = t(&mut w, &a);
    std::sync::Arc::make_mut(&mut one.record).own_folder = false;
    assert!(!extras::can(&one));
    w.update_model(|m, cx| {
        m.list.picked = [a.clone(), b.clone()].into();
        cx.notify();
    });
    w.frames(2);
    w.right_click_on(&format!("torrent-row-{a}"));
    w.click_on("menu-MoreMenu");
    assert!(w.here("menu-Announce") && !w.here("menu-Extras"));
    w.keys("escape");
    assert_eq!(t(&mut w, &b).state, StateName::Downloading);
}
