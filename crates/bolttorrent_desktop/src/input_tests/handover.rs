//! After an update the window opens as it was left, and until then the old one stands as a picture
//! (`crate::handover`; how the two windows change places is Windows' own and checked by `tools\update-test.ps1`).

use std::sync::Arc;

use gpui_kit::TestAppContext;

use super::{Win, open, open_handed};
use crate::{
    api::{
        BackendEvent, Kind, Source,
        demo::{DemoBackend, DemoOptions, MOVES_RUNNING, Scenario},
    },
    handover::Open,
    model::{DetailsTab, Filter, SettingsSection, StartOptions},
    prefs::{Look, Prefs},
    views::session_ctl::Leaving,
};

/// The next start, over the same torrents.
fn next(cx: &mut TestAppContext, look: Look, scenario: Scenario, prefs: Prefs, open: Open) -> Win {
    let demo = DemoBackend::without_clock(DemoOptions { scenario, ..Default::default() });
    let mut w = open_handed(cx, look, Arc::new(demo), prefs, StartOptions::default(), Some(open));
    w.frames(3);
    w
}

#[gpui_kit::test]
fn what_was_open_is_open_again(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let hash = w.read(|m| m.list_torrents()[1].info_hash.clone());
    w.update_model(|m, cx| {
        m.open_details(Some(hash.clone()), Some(DetailsTab::Files), cx);
        m.list.merged_filter = Filter::Active;
        m.list.filter.intake = Filter::Done;
        m.set_search("a".into(), cx);
        m.list.picked = vec![hash.clone(), "of a torrent that is gone".into()];
        m.open_settings(true, Some(SettingsSection::Vpn), cx);
    });
    let left = w.read(|m| m.open_now());
    let mut w = next(cx, Look::Tablo, Scenario::Normal, Prefs::default(), left);
    let (filters, tab) = w.read(|m| ((m.list.merged_filter, m.list.filter.intake, m.list.filter.air), m.panes.panel_tab));
    assert_eq!(filters, (Filter::Active, Filter::Done, Filter::All));
    assert_eq!((tab, w.read(|m| m.list.search.clone())), (DetailsTab::Files, "a".to_owned()));
    assert_eq!(w.read(|m| m.list.picked.clone()), [hash]);
    assert!(w.read(|m| m.dialogs.settings_open && m.dialogs.settings_section == SettingsSection::Vpn));
    assert_eq!(w.find(&["Find in the list", "Найти в списке"]).value(&mut w.cx), "a", "the box says it too");

    // Under the lock nothing opens over the password.
    let left = Open { stats: true, settings: Some("vpn".into()), logs: true, ..Open::default() };
    let locked = Prefs { locked: true, ..Prefs::default() };
    let mut w = open_locked(cx, locked, left);
    assert!(w.read(|m| m.win.locked && !m.dialogs.settings_open && !m.dialogs.logs_open));
}

/// The demo has no password, so the lock goes with the first snapshot; here it is on before the note is read.
fn open_locked(cx: &mut TestAppContext, prefs: Prefs, left: Open) -> Win {
    let mut w = next(cx, Look::Tablo, Scenario::Normal, prefs, Open::default());
    w.update_model(|m, cx| {
        m.win.locked = true;
        m.reopen(left, cx);
    });
    w
}

/// A torrent that was being added is asked about again: its file or link is not lost.
#[gpui_kit::test]
fn what_was_being_added_is_asked_about_again(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    let link = |n: u32| Source::Magnet(format!("magnet:?xt=urn:btih:{n:040x}&dn=one"));
    w.update_model(|m, cx| m.ask_about(Kind::Intake, vec![link(1), link(2)], cx));
    let left = w.read(|m| m.open_now());
    assert_eq!(left.adding.len(), 2);
    let mut w = next(cx, Look::Classic, Scenario::Normal, Prefs::default(), left);
    assert_eq!(w.read(|m| m.adding.sources().cloned().collect::<Vec<_>>()), [link(1), link(2)]);
}

#[gpui_kit::test]
fn the_list_is_scrolled_as_it_was(cx: &mut TestAppContext) {
    let left = Open { scrolls: [("list".to_owned(), [0., -180.])].into(), ..Open::default() };
    let mut w = next(cx, Look::Tablo, Scenario::Full, Prefs::default(), left.clone());
    w.update_model(|m, cx| m.scroll_back(cx));
    w.frames(2);
    assert_eq!(w.read(|m| m.open_now().scrolls), left.scrolls);
    // A list that is short now is not scrolled past its end.
    let mut w = next(cx, Look::Tablo, Scenario::Few, Prefs::default(), left);
    w.update_model(|m, cx| m.scroll_back(cx));
    w.frames(2);
    assert!(w.read(|m| m.open_now().scrolls.get("list").is_none_or(|at| at[1] > -180.)));
}

/// The engine closes behind the picture: speeds of nothing, an adapter "lost" and calls nobody answers are not
/// told of. After a moment one line says what is going on.
#[gpui_kit::test]
fn a_window_that_stands_shows_what_was(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    assert!(w.cx.debug_bounds("veil").is_none());
    let was = w.read(|m| m.snap.as_deref().unwrap().torrents.len());
    w.update_model(|m, cx| {
        m.win.leaving = Leaving::Standing;
        let empty = crate::api::Snapshot { torrents: Vec::new(), ..m.snap.as_deref().unwrap().clone() };
        m.on_event(BackendEvent::Snapshot(Arc::new(empty)), cx);
        m.failed("Couldn't pause", &anyhow::anyhow!("no engine"), cx);
    });
    w.frames(2);
    assert_eq!(w.read(|m| (m.snap.as_deref().unwrap().torrents.len(), m.toaster.toasts.len())), (was, 0));
    assert!(w.cx.debug_bounds("veil").is_some(), "nothing under it answers");
    assert!(w.cx.debug_bounds("veil-line").is_none(), "a moment needs no words");
    w.update_model(|m, cx| {
        m.win.stands_long = true;
        cx.notify();
    });
    w.frames(2);
    assert!(w.cx.debug_bounds("veil-line").is_some());
    // The news said «Restarting…» on their button already.
    w.update_model(|m, cx| m.open_news(cx));
    w.frames(2);
    assert!(w.cx.debug_bounds("veil-line").is_none());
}

/// Files on their way to another folder are waited for, here as when quitting.
#[gpui_kit::test]
fn making_way_waits_for_files_that_are_moved(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    MOVES_RUNNING.set(true);
    w.update_model(|m, cx| m.make_way(cx));
    assert_eq!(w.read(|m| m.win.leaving), Leaving::AfterMoves);
    MOVES_RUNNING.set(false);
    w.cx.executor().advance_clock(std::time::Duration::from_secs(1));
    w.settle();
    // The demo holds no data folder to let go of: it quits.
    assert_eq!(w.read(|m| m.win.leaving), Leaving::Now);
}
