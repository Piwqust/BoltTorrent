//! Round 13 in the real window: the signs over the Air chart lead to the journal, Classic's empty
//! pane offers the ways to add a torrent, its toasts stand over the filter sidebar, and Settings
//! have «Подтверждения» and «Окно» apart.

use gpui_kit::{Bounds, Modifiers, Pixels, TestAppContext, px};

use super::{Win, air_on, open, open_with, split};
use crate::{
    api::{EngineEvent, EventKind, Kind, demo::Scenario},
    model::{DetailsTab, StartOptions, ToastTone},
    prefs::Look,
};

impl Win {
    fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.settle();
        self.cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("nothing drawn as {selector}"))
    }

    /// The newest event of a kind in the demo's journal.
    fn event(&mut self, k: EventKind) -> EngineEvent {
        self.read(|m| {
            m.events
                .iter()
                .find(|e| e.kind == k)
                .cloned()
                .expect("the demo has such an event")
        })
    }

    /// Hovers and clicks the marks over the chart one after another, with nothing selected and
    /// no dialog open, until one leads where `led` says. Returns that mark's bounds.
    fn click_mark(&mut self, led: impl Fn(&mut Win) -> bool) -> Bounds<Pixels> {
        const IDS: [&str; 8] = [
            "hero-ev-0", "hero-ev-1", "hero-ev-2", "hero-ev-3", "hero-ev-4", "hero-ev-5",
            "hero-ev-6", "hero-ev-7",
        ];
        for id in IDS {
            self.settle();
            let Some(b) = self.cx.debug_bounds(id) else {
                break;
            };
            self.cx.simulate_mouse_move(b.center(), None, Modifiers::none());
            self.settle();
            self.cx.simulate_click(b.center(), Modifiers::none());
            self.settle();
            if led(self) {
                return b;
            }
            self.update_model(|m, cx| {
                m.open_logs(false, cx);
                m.select(None, cx);
            });
        }
        panic!("no mark leads there");
    }
}

/// ✕ over the chart is a 24 px target; a click opens that torrent's details on «Журнал» with
/// the event lit and in sight.
#[gpui_kit::test]
fn a_torrents_mark_opens_its_journal_at_the_event(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_mode(Kind::Air, cx));
    let e = w.event(EventKind::TorrentError);
    let hash = e.info_hash.clone().expect("an error is about a torrent");
    let mark = w.click_mark(|w| {
        w.read(|m| m.selected_torrent().map(|t| t.info_hash.clone())) == Some(hash.clone())
    });
    assert_eq!((mark.size.width, mark.size.height), (px(24.), px(24.)));
    assert_eq!(w.read(|m| m.panel_tab), DetailsTab::Journal);
    assert!(!w.read(|m| m.logs_open), "not the window's journal");
    // The entry is lit, and the panel scrolled so it shows.
    w.frames(3);
    let lit = w.bounds("journal-lit");
    let vh = w.cx.update(|window, _| window.viewport_size().height);
    assert!(lit.top() > px(0.) && lit.bottom() < vh, "{lit:?} in {vh:?}");
    // Another torrent's journal has nothing lit, and coming back does not light it again.
    let other = w.read(|m| {
        m.torrents_of(Kind::Air)
            .iter()
            .map(|t| t.info_hash.clone())
            .find(|h| *h != hash)
            .expect("Air has several")
    });
    w.update_model(|m, cx| m.open_details(Some(other), None, cx));
    assert!(!w.drawn("journal-lit"));
    w.update_model(|m, cx| m.open_details(Some(hash), None, cx));
    assert!(!w.drawn("journal-lit"), "a pick is shown once");
}

#[gpui_kit::test]
fn clear_one_event_then_cancel_and_confirm_clear_all(cx: &mut TestAppContext) {
    let mut w = open_with(
        cx,
        Look::Tablo,
        Scenario::Normal,
        air_on(),
        StartOptions::default(),
    );
    w.wait(|m| m.event_ids.len() > 1);
    w.update_model(|m, cx| m.open_events(cx));
    let before = w.read(|m| m.event_ids.clone());
    w.click_at("events-clear-0");
    w.wait(|m| !m.event_ids.contains(&before[0]));
    assert_eq!(w.read(|m| m.event_ids.clone()), before[1..]);
    w.click_at("events-clear-all");
    w.click_at("confirm-cancel");
    assert_eq!(w.read(|m| m.event_ids.len()), before.len() - 1);
    w.frames(3);
    w.click_at("events-clear-all");
    w.click_at("confirm-ok");
    w.wait(|m| m.events.is_empty());
    assert!(!w.drawn("events-clear-all"));
    assert!(w.read(|m| !m.log_lines.is_empty()));
}

#[gpui_kit::test]
fn clearing_a_torrent_journal_keeps_shared_adapter_events(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.wait(|m| !m.event_ids.is_empty());
    let error = w.event(EventKind::TorrentError);
    let hash = error.info_hash.unwrap();
    w.update_model(|m, cx| {
        m.set_mode(Kind::Air, cx);
        m.open_details(Some(hash.clone()), Some(DetailsTab::Journal), cx);
    });
    w.click_at("journal-clear-all");
    w.click_at("confirm-ok");
    w.wait(|m| m.prefs.cleared_marks.iter().any(|mark| mark.hash == hash));
    assert!(!w.drawn("journal-clear-all"));
    assert!(w.read(|m| m.events.iter().any(|e| e.kind == EventKind::AdapterLost)));
    assert!(w.read(|m| m.torrent(&hash).is_some()));
}

/// Over a sign only its own label shows, under it and clear of the column's tip.
#[gpui_kit::test]
fn a_marks_label_stands_alone_under_its_sign(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_mode(Kind::Air, cx));
    let mark = w.bounds("hero-ev-0");
    // Just below the signs: the column's tip.
    let below = gpui_kit::point(mark.center().x, mark.bottom() + px(6.));
    w.cx.simulate_mouse_move(below, None, Modifiers::none());
    assert!(w.drawn("hero-tip") && !w.drawn("hero-ev-label"));
    w.cx.simulate_mouse_move(mark.center(), None, Modifiers::none());
    w.frames(2);
    assert!(!w.drawn("hero-tip"));
    assert!(w.bounds("hero-ev-label").top() >= mark.bottom());
    // In a window too narrow for it beside the sign the label moves, never past an edge.
    w.cx.simulate_resize(gpui_kit::size(px(960.), px(640.)));
    w.frames(3);
    for id in ["hero-ev-0", "hero-ev-1", "hero-ev-2", "hero-ev-3", "hero-ev-4"] {
        let at = w.bounds(id).center();
        w.cx.simulate_mouse_move(at, None, Modifiers::none());
        w.frames(2);
        let label = w.bounds("hero-ev-label");
        assert!(
            label.left() >= px(0.) && label.right() <= px(960.),
            "{id}: {label:?}"
        );
    }
}

/// ▲ is about the adapter: with a torrent of Air selected its journal tells of the loss; with
/// none selected the window's event journal opens at it, whatever was typed in its search.
#[gpui_kit::test]
fn the_adapters_mark_opens_a_journal_that_has_it(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_mode(Kind::Air, cx));
    let lost = w.event(EventKind::AdapterLost);
    let old = w.read(|m| {
        m.torrents_of(Kind::Air)
            .iter()
            .find(|t| t.added_unix < lost.at_unix)
            .map(|t| t.info_hash.clone())
            .expect("Air had torrents then")
    });

    let h = old.clone();
    w.update_model(|m, cx| m.open_details(Some(h), None, cx));
    let e = lost.clone();
    w.update_model(|m, cx| m.show_event(&e, cx));
    assert_eq!(w.read(|m| m.panel_tab), DetailsTab::Journal);
    assert!(w.drawn("journal-lit"));
    assert!(!w.read(|m| m.logs_open));

    w.update_model(|m, cx| m.select(None, cx));
    w.click_mark(|w| w.drawn("events-lit"));
    assert!(w.read(|m| m.logs_open));
    assert!(w.read(|m| m.events_focus.is_none()), "taken once");
    // Opened again from the menu: nothing is lit.
    w.update_model(|m, cx| m.open_logs(false, cx));
    w.settle();
    w.update_model(|m, cx| m.open_events(cx));
    assert!(!w.drawn("events-lit"));
}

/// Classic without a torrent: the pane shows the ways to add one, and what each button opens.
#[gpui_kit::test]
fn the_empty_classic_pane_offers_the_ways_to_add_a_torrent(cx: &mut TestAppContext) {
    let mut w = open_with(
        cx,
        Look::Classic,
        Scenario::Empty,
        split(air_on()),
        StartOptions::default(),
    );
    w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
    let pane = w.bounds("cl-ways");
    for id in ["cl-way-drop", "cl-way-link", "cl-way-search", "cl-way-rss"] {
        let b = w.bounds(id);
        assert!(
            b.top() >= pane.top() && b.bottom() <= pane.bottom(),
            "{id} {b:?} fits the pane {pane:?}"
        );
    }
    w.click_at("cl-way-link-go");
    assert!(w.read(|m| m.links.is_some()), "«Добавить по ссылке…»");
    w.update_model(|m, cx| m.open_links(None, cx));
    w.click_at("cl-way-search-go");
    assert!(w.read(|m| m.search_open), "«Открыть Поиск»");
    w.update_model(|m, cx| m.open_search(false, cx));
    w.click_at("cl-way-rss-go");
    assert!(w.read(|m| m.rss_open), "«Открыть RSS»");
    w.update_model(|m, cx| m.open_rss(false, cx));
    // Air takes no search results or feeds: it offers a torrent of the user's own files.
    w.update_model(|m, cx| m.set_mode(Kind::Air, cx));
    assert!(!w.drawn("cl-way-search") && !w.drawn("cl-way-rss"));
    w.click_at("cl-way-create-go");
    assert!(w.read(|m| m.create_open), "«Создать торрент…»");
}

/// With torrents in the list the pane is the details, not the hints.
#[gpui_kit::test]
fn the_hints_go_once_there_is_a_torrent(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
    assert!(!w.drawn("cl-ways"));
}

/// Toasts: Classic's at the bottom left over the filter sidebar, Tablo's at the right.
#[gpui_kit::test]
fn classic_toasts_stand_at_the_left_and_tablos_at_the_right(cx: &mut TestAppContext) {
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        w.update_model(|m, cx| {
            m.toast("A note", ToastTone::Info, Some(0), None, cx);
        });
        w.frames(3);
        let b = w.bounds("toast");
        let vp = w.cx.update(|window, _| window.viewport_size());
        assert!(b.bottom() < vp.height && b.top() > vp.height / 2., "{look:?}: {b:?}");
        match look {
            // The sidebar's width out of the box.
            Look::Classic => assert!(
                b.left() > px(0.) && b.right() <= px(crate::layout::SIDE_W),
                "inside the sidebar: {b:?}"
            ),
            Look::Tablo => assert!(b.left() > vp.width / 3., "at the right: {b:?}"),
        }
    }
}

/// «Контур» and «Спокойно»: the awards and Statistics are drawn in flat colours.
#[test]
fn awards_and_statistics_have_no_gradients() {
    let views = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views");
    for dir in ["achievements", "stats"] {
        let mut seen = 0;
        for f in std::fs::read_dir(views.join(dir)).unwrap() {
            let f = f.unwrap().path();
            if f.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&f).unwrap();
                assert!(!text.contains("linear_gradient("), "{}", f.display());
                seen += 1;
            }
        }
        assert!(seen > 0, "{dir} moved");
    }
}

/// Settings → General: «Подтверждения» holds the three questions, «Окно» the title's speeds and
/// the lock. A word of one group's «что здесь» line brings that group and not the other.
#[gpui_kit::test]
fn confirmations_and_the_window_are_two_groups(cx: &mut TestAppContext) {
    const ASK: [&str; 3] = ["set-confirm-remove", "set-confirm-exit", "set-confirm-recheck"];
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.open_settings(true, None, cx));
    let ru = crate::i18n::lang() == crate::i18n::Lang::Ru;
    let find = w.find(&["Find a setting", "Найти настройку"]);
    w.click(&find);
    w.type_text(if ru { "переспрашивает" } else { "before it acts" });
    for id in ASK {
        assert!(w.drawn(id), "{id} is a confirmation");
    }
    assert!(!w.drawn("set-speed-title"), "the title's speeds are not");
    assert!(!w.drawn("set-lock-row"), "nor is the lock");
    w.keys("ctrl-a");
    let mac = cfg!(target_os = "macos");
    w.type_text(match (ru, mac) {
        (true, false) => "что видно в заголовке",
        (false, false) => "what the title bar shows",
        (true, true) => "что видно в строке меню",
        (false, true) => "what the menu bar shows",
    });
    assert!(w.drawn("set-speed-title"), "«Окно» has the title's speeds");
    assert!(w.drawn("set-lock-row"), "and the lock");
    for id in ASK {
        assert!(!w.drawn(id), "{id} is not about the window");
    }
}
