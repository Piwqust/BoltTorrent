//! BoltTorrent in the tray: a while after the main window went there it goes altogether
//! (`mini::let_go`), and what comes out of the tray is another window with all that was in the first.

use gpui_kit::{WindowVisibility, WeakEntity};

use super::{add_window::with_windows, *};
use crate::views::{mini, popout};

impl Win {
    /// The main window went into the tray: hidden, and still there.
    fn hide(&mut self) {
        mini::IN_TRAY.set(true);
        self.cx.simulate_visibility_change(WindowVisibility::Hidden);
        self.settle();
    }

    /// Waits as long as the window stays ready there.
    fn stay(&mut self) {
        self.cx.executor().advance_clock(mini::READY + Duration::from_secs(1));
        self.cx.run_until_parked();
    }

    fn gone(&mut self) -> bool {
        let app: &mut TestAppContext = &mut self.cx;
        app.update(|cx| mini::out_of_sight(cx))
    }

    /// The window that is there now, on the same model.
    fn next(mut self) -> Win {
        mini::IN_TRAY.set(false);
        let app: &mut TestAppContext = &mut self.cx;
        // Two calls at once (the icon and a link) make one window.
        app.update(|cx| {
            mini::show_main(cx);
            mini::show_main(cx);
        });
        app.run_until_parked();
        assert!(!app.update(|cx| mini::out_of_sight(cx)));
        let main = app.update(|cx| mini::main_window(cx)).expect("the main window is back");
        let cx = VisualTestContext::from_window(main, app);
        let mut w = Win { cx, model: self.model, boxes: self.boxes };
        w.frames(3);
        w
    }

    /// The main window goes in the tray and comes out of it. No text box may be left of the first
    /// one: it would hear nothing of the window it is drawn in then.
    pub(super) fn through_the_tray(mut self) -> Win {
        let lines: Vec<WeakEntity<InputState>> =
            self.boxes.lines.take().iter().map(Entity::downgrade).collect();
        let areas: Vec<WeakEntity<TextareaState>> =
            self.boxes.areas.take().iter().map(Entity::downgrade).collect();
        self.hide();
        self.stay();
        assert!(self.gone(), "something holds the window");
        // The tests' platform holds a box that had the keys until another window has them.
        let mut next = self.next();
        let left: Vec<String> = next.cx.update(|_, cx| {
            let lines = lines.iter().filter_map(WeakEntity::upgrade);
            let lines = lines.map(|b| b.read(cx).presentation().placeholder().to_string());
            let areas = areas.iter().filter_map(WeakEntity::upgrade);
            lines.chain(areas.map(|b| b.read(cx).presentation().placeholder().to_string())).collect()
        });
        assert!(left.is_empty(), "boxes of a window that is gone: {left:#?}");
        next
    }

    fn view(&mut self) -> Entity<AppView> {
        self.cx.update(|window, cx| crate::app::view_in(window, cx)).unwrap()
    }
}

/// What the user had there is there again: the torrent, the filter, the words of the search, the tab
/// of the details; the keys go where they went.
#[gpui_kit::test]
fn the_next_window_has_what_was_in_the_first(cx: &mut TestAppContext) {
    back_as_it_was(cx, Look::Tablo);
}

#[gpui_kit::test]
fn so_it_is_in_the_other_look(cx: &mut TestAppContext) {
    back_as_it_was(cx, Look::Classic);
}

fn back_as_it_was(cx: &mut TestAppContext, look: Look) {
    let mut w = with_windows(cx, look);
    let names = ["Find in the list", "Найти в списке", "Filter torrents", "Фильтр раздач"];
    let find = w.find(&names);
    w.click(&find);
    drop(find);
    w.type_text("li");
    w.keys("enter");
    w.keys("down");
    let picked = w.read(|m| m.list.selected.get(m.mode).clone());
    assert!(picked.is_some(), "{look:?}");
    let had = w.cx.update(|window, cx| window.focused(cx)).unwrap();
    let (view, first) = (w.view(), w.cx.update(|window, _| window.window_handle()));

    let mut w = w.through_the_tray();
    assert_ne!(w.cx.update(|window, _| window.window_handle()), first);
    assert_eq!(w.view(), view, "{look:?}: the same view in another window");
    assert_eq!(w.read(|m| (m.list.search.clone(), m.shown)), ("li".into(), true));
    let find = w.find(&names);
    assert_eq!(find.value(&mut w.cx), "li", "{look:?}");
    assert_eq!(w.read(|m| m.list.selected.get(m.mode).clone()), picked);
    assert_eq!(w.cx.update(|window, cx| window.focused(cx)), Some(had), "{look:?}");
    w.keys("down");
    assert_ne!(w.read(|m| m.list.selected.get(m.mode).clone()), picked, "{look:?}: the keys work");
    w.click(&find);
    w.keys("ctrl-a");
    w.type_text("a");
    assert_eq!(w.read(|m| m.list.search.clone()), "a", "{look:?}: typing filters the list");
    w.keys("escape ctrl-k");
    assert!(w.read(|m| m.dialogs.search_open), "{look:?}: and the window has its shortcuts");
    w.keys("escape");

    // Half a word as it goes there: the rest goes into the same box, where the caret was.
    w.click(&find);
    drop(find);
    w.type_text("a");
    w.keys("left");
    let mut w = w.through_the_tray();
    w.type_text("r");
    assert_eq!(w.read(|m| m.list.search.clone()), "ra", "{look:?}");
}

/// So does an address half typed in the details.
#[gpui_kit::test]
fn what_is_half_typed_in_the_details_goes_on(cx: &mut TestAppContext) {
    let mut w = with_windows(cx, Look::Tablo);
    let hash = w.read(|m| {
        let all = &m.snap.as_ref().unwrap().torrents;
        all.iter().find(|t| t.kind == Kind::Intake).unwrap().info_hash.clone()
    });
    let trackers = crate::model::DetailsTab::Trackers;
    w.update_model(|m, cx| m.open_details(Some(hash), Some(trackers), cx));
    w.tick_until("the trackers are drawn", |w| w.drawn("dt-new-trackers"));
    w.scroll_to("dt-new-trackers");
    w.click_at("dt-new-trackers");
    w.frames(1);
    w.type_text("udp://x.example");
    let mut w = w.through_the_tray();
    w.type_text(":1/announce");
    let typed = w.find(&["udp://tracker.example.org:1337/announce"]).value(&mut w.cx);
    assert_eq!(typed, "udp://x.example:1/announce");
}

/// Called back at once, it is the window that was put there.
#[gpui_kit::test]
fn the_window_stays_ready_for_a_while(cx: &mut TestAppContext) {
    let mut w = with_windows(cx, Look::Tablo);
    let first = w.cx.update(|window, _| window.window_handle());
    w.hide();
    w.cx.executor().advance_clock(mini::READY - Duration::from_secs(1));
    w.cx.run_until_parked();
    assert!(!w.gone());
    mini::IN_TRAY.set(false);
    w.cx.simulate_visibility_change(WindowVisibility::Visible);
    w.stay();
    assert!(!w.gone(), "it came out in time");
    w.hide();
    w.stay();
    assert!(w.gone(), "its time begins anew");
    assert!(w.model.read_with(&w.cx.cx, |m, _| !m.shown));
    let mut w = w.next();
    assert_ne!(w.cx.update(|window, _| window.window_handle()), first);
}

/// A dialog keeps the window: what was typed into it would be lost. Under the lock there is none.
#[gpui_kit::test]
fn an_open_dialog_keeps_the_window(cx: &mut TestAppContext) {
    let mut w = with_windows(cx, Look::Tablo);
    w.update_model(|m, cx| m.open_links(Some(String::new()), cx));
    let link = w.find(&LINK_PLACEHOLDERS);
    w.click(&link);
    w.type_text("magnet:?xt=");
    w.hide();
    (0..5).for_each(|_| w.stay());
    assert!(!w.gone());
    assert_eq!(link.value(&mut w.cx), "magnet:?xt=");
    w.keys("escape");
    w.stay();
    assert!(w.gone(), "nothing holds it any more");

    let mut w = w.next();
    lock(&mut w);
    w.hide();
    w.stay();
    assert!(w.gone(), "a locked window has nothing to lose");
    let mut w = w.next();
    let pass = w.find(&["Password", "Пароль"]);
    assert!(w.read(|m| m.win.locked));
    w.click(&pass);
    w.type_text(PASS);
    w.keys("enter");
    assert!(w.read(|m| !m.win.locked));
}

/// The panels in windows of their own go and come with it, as they were.
#[gpui_kit::test]
fn the_panels_windows_go_with_it(cx: &mut TestAppContext) {
    use crate::layout::Panel;
    let mut w = with_windows(cx, Look::Tablo);
    let hash = first_hash(&mut w);
    w.update_model(|m, cx| m.select(Some(hash), cx));
    w.cx.update(|_, cx| popout::take_out(cx, Panel::Details));
    w.settle();
    let up = |w: &mut Win| w.cx.update(|_, cx| (popout::is_open(cx, Panel::Details), cx.windows().len()));
    assert_eq!(up(&mut w), (true, 2));
    w.hide();
    w.stay();
    assert!(w.gone());
    let app: &mut TestAppContext = &mut w.cx;
    assert_eq!(app.windows().len(), 0);
    let mut w = w.next();
    w.settle();
    assert_eq!(up(&mut w), (true, 2));
    assert!(w.read(|m| m.prefs.layout.windows.details.open));
}

/// The mini window stays without the main one, and somebody looks at it.
#[gpui_kit::test]
fn the_mini_window_stays_without_it(cx: &mut TestAppContext) {
    let mut w = with_windows(cx, Look::Tablo);
    w.cx.update(|_, cx| mini::toggle(cx));
    w.settle();
    w.hide();
    w.stay();
    assert!(w.gone());
    let app: &mut TestAppContext = &mut w.cx;
    assert_eq!(app.windows().len(), 1, "the mini window alone");
    let mut w = w.next();
    assert_eq!(w.cx.update(|_, cx| cx.windows().len()), 2);
}

/// What a menu asks of the main window waits until there is one.
#[gpui_kit::test]
fn what_is_asked_of_it_meanwhile_is_done_in_the_next(cx: &mut TestAppContext) {
    let mut w = with_windows(cx, Look::Tablo);
    w.hide();
    w.stay();
    let app: &mut TestAppContext = &mut w.cx;
    app.update(|cx| mini::in_main(cx, |window, cx| {
        window.dispatch_action(Box::new(crate::app::OpenSettings), cx);
    }));
    app.run_until_parked();
    let mut w = w.next();
    w.settle();
    assert!(w.read(|m| m.dialogs.settings_open));
}
