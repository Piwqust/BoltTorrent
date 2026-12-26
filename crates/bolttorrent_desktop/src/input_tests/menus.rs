//! The menus of round 44: lists open beside their line and the pointer may cross other lines on its
//! way into them, in our own menus and in gpui-kit's.

use std::time::Duration;

use gpui_kit::{Bounds, Modifiers, MouseButton, Pixels, Point, TestAppContext, point, px};

use super::{Win, open};
use crate::{
    api::Kind,
    prefs::Look,
    views::popup::{aim, kit},
};

impl Win {
    /// The right button on what is drawn as `name`.
    pub(super) fn right_click(&mut self, name: &str) {
        let at = self.area_named(name).center();
        self.right_press(at);
    }

    pub(super) fn right_press(&mut self, at: Point<Pixels>) {
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        self.cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        self.frames(2);
    }

    pub(super) fn area_named(&mut self, name: &str) -> Bounds<Pixels> {
        self.cx.debug_bounds(name.to_owned().leak()).unwrap_or_else(|| panic!("{name} is drawn"))
    }

    pub(super) fn is_there(&mut self, name: &str) -> bool {
        self.drawn(name.to_owned().leak())
    }

    /// The hand takes the pointer there in `steps`, eight milliseconds each.
    fn glide(&mut self, from: Point<Pixels>, to: Point<Pixels>, steps: usize) {
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            self.cx.simulate_mouse_move(from + (to - from) * t, None, Modifiers::none());
            self.wait_ms(8);
        }
    }

    fn wait_ms(&mut self, ms: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(ms));
        self.frames(1);
    }

    fn window_size(&mut self) -> gpui_kit::Size<Pixels> {
        self.cx.update(|window, _| window.viewport_size())
    }
}

/// Tablo with the menu of a download open, the pointer on its first line.
fn menu(cx: &mut TestAppContext) -> (Win, String) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
    let hash = w.download("Kdenlive");
    w.right_click(&format!("torrent-row-{hash}"));
    (w, hash)
}

#[gpui_kit::test]
fn a_list_opens_beside_its_line_after_a_rest(cx: &mut TestAppContext) {
    let (mut w, _) = menu(cx);
    for shown in ["menu-Pause", "menu-OpenFolder", "menu-QueueMenu", "menu-MoreMenu"] {
        assert!(w.is_there(shown), "{shown}");
    }
    for gone in ["menu-QueueUp", "menu-Announce", "menu-SaveTorrent", "menu-list"] {
        assert!(!w.is_there(gone), "{gone} waits in its list");
    }
    let (first, line) = (w.area_named("menu-Pause").center(), w.area_named("menu-CopyMenu"));
    // Down over «Queue ›» without a stop, and onto «Copy ›».
    w.glide(first, line.center(), 24);
    assert!(!w.is_there("menu-QueueUp") && !w.is_there("menu-list"), "passing by opens nothing");
    w.wait_ms(120);
    let (list, copy) = (w.area_named("menu-list"), w.area_named("menu-CopyName"));
    let card = w.area_named("row-menu");
    assert!(w.is_there("menu-Pause"), "the menu stays");
    assert!(list.left() >= card.right() || list.right() <= card.left(), "{list:?} is not on {card:?}");
    let window = w.window_size();
    assert!(list.top() >= px(0.) && list.bottom() <= window.height);
    // Its first line is level with the one that opened it, unless the window's edge lifted it.
    let level = (copy.top() - line.top()).as_f32().abs() < 1.;
    assert!(level || (window.height - list.bottom()).as_f32() < 10., "{copy:?}, {line:?}");
}

#[gpui_kit::test]
fn the_way_into_a_list_is_a_diagonal(cx: &mut TestAppContext) {
    let (mut w, hash) = menu(cx);
    let line = w.area_named("menu-CopyMenu").center();
    let first = w.area_named("menu-Pause").center();
    w.glide(first, line, 20);
    w.wait_ms(120);
    // To its last line, over «More ›», the rule and «Remove…» of the menu.
    let last = w.area_named("menu-CopyPath");
    let card = w.area_named("row-menu");
    let to = point(if last.left() > card.right() { last.left() + px(6.) } else { last.right() - px(6.) }, last.center().y);
    let from = point(card.center().x, line.y);
    w.glide(line, from, 4);
    w.glide(from, to, 24);
    assert!(w.is_there("menu-CopyPath") && !w.is_there("menu-Announce"), "the lines it crossed took nothing over");
    // The hand is in the list: a press takes its line, and the menu goes.
    w.wait_ms(400);
    assert!(w.is_there("menu-CopyPath"));
    w.click_at("menu-CopyName");
    w.frames(2);
    let name = w.read(|m| m.torrent(&hash).unwrap().name.clone());
    assert_eq!(w.clipboard(), Some(name));
    assert!(!w.is_there("row-menu") && !w.is_there("menu-list"));
}

#[gpui_kit::test]
fn who_stops_or_turns_away_gets_the_line_under_the_pointer(cx: &mut TestAppContext) {
    let (mut w, _) = menu(cx);
    let (copy, more) = (w.area_named("menu-CopyMenu").center(), w.area_named("menu-MoreMenu").center());
    let first = w.area_named("menu-Pause").center();
    w.glide(first, copy, 20);
    w.wait_ms(120);
    assert!(w.is_there("menu-CopyName"));
    // Towards the list, and a stop on «More ›».
    let right = w.area_named("menu-list").left() > w.area_named("row-menu").left();
    let stop = more + point(px(if right { 40. } else { -40. }), px(0.));
    w.glide(copy, stop, 8);
    assert!(w.is_there("menu-CopyName"), "still on its way");
    w.wait_ms(aim::RESTS.as_millis() as u64 + 20);
    assert!(w.is_there("menu-Announce") && !w.is_there("menu-CopyName"), "it stopped: the list of this line");
    // Straight up the menu: the line has the light, and the list goes a little later.
    let check = w.area_named("menu-Check").center();
    w.glide(stop, point(stop.x, check.y), 12);
    w.wait_ms(aim::STAYS.as_millis() as u64 + 20);
    assert!(!w.is_there("menu-list") && w.is_there("row-menu"));
}

#[gpui_kit::test]
fn the_keys_go_into_a_list_and_out_of_it(cx: &mut TestAppContext) {
    let (mut w, hash) = menu(cx);
    // By its first letter, → into the list, ← and Esc out of it, Esc once more out of the menu.
    w.keys("m m right");
    assert!(w.is_there("menu-Announce") && w.is_there("menu-Pause"));
    w.keys("left");
    assert!(!w.is_there("menu-list") && w.is_there("row-menu"));
    w.keys("up enter");
    assert!(w.is_there("menu-CopyMagnet"), "Enter goes in as well");
    w.keys("escape");
    assert!(!w.is_there("menu-list") && w.is_there("row-menu"));
    // The first choice has the light when the list opens with the keys.
    w.keys("right enter");
    w.frames(2);
    let name = w.read(|m| m.torrent(&hash).unwrap().name.clone());
    assert_eq!(w.clipboard(), Some(name));
    assert!(!w.is_there("row-menu"));
    w.right_click(&format!("torrent-row-{hash}"));
    w.keys("escape");
    assert!(!w.is_there("row-menu"));
    // The rows have the keys again.
    w.keys("shift-f10");
    w.frames(2);
    assert!(w.is_there("row-menu"));
}

/// A finger has no way to rest on a line: a press opens the list, and another one picks in it.
#[gpui_kit::test]
fn a_press_opens_a_list_at_once(cx: &mut TestAppContext) {
    let (mut w, _) = menu(cx);
    w.click_at("menu-MoreMenu");
    assert!(w.is_there("menu-Announce") && w.is_there("row-menu"));
    w.click_at("menu-MoreMenu");
    assert!(w.is_there("menu-Announce"), "a second press leaves it open");
    // Beside both the press closes the menu.
    w.cx.simulate_click(point(px(6.), px(300.)), Modifiers::none());
    w.frames(2);
    assert!(!w.is_there("row-menu"));
}

/// Wherever the menu opens and however low the window is, the menu and its list are inside.
#[gpui_kit::test]
fn a_menu_and_its_lists_never_leave_the_window(cx: &mut TestAppContext) {
    for (width, height) in [(1430., 766.), (960., 640.), (960., 380.)] {
        let mut w = open(cx, Look::Tablo);
        w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
        w.cx.simulate_resize(gpui_kit::size(px(width), px(height)));
        w.frames(3);
        let hash = w.read(|m| m.list_torrents()[0].info_hash.clone());
        for x in [30., width / 2., width - 40.] {
            let (h, at) = (hash.clone(), point(px(x), px(height - 60.)));
            w.update_model(move |_, cx| cx.emit(crate::model::UiEvent::RowMenu(h, at)));
            w.frames(3);
            for line in ["menu-CopyMenu", "menu-MoreMenu"] {
                // Scrolled out of sight in a low window: the keys bring it back.
                w.keys(if line == "menu-CopyMenu" { "c c" } else { "m m m" });
                w.frames(2);
                w.keys("right");
                w.frames(2);
                for card in ["row-menu", "menu-list"] {
                    if !w.is_there(card) {
                        continue;
                    }
                    let b = w.area_named(card);
                    let inside = b.left() >= px(0.) && b.top() >= px(0.) && b.right() <= px(width) && b.bottom() <= px(height);
                    assert!(inside, "{card} of {line} at {x} in {width} × {height}: {b:?}");
                }
                w.keys("left");
            }
            w.keys("escape");
        }
    }
}

/// Classic's menus are gpui-kit's: the same way into their lists.
#[gpui_kit::test]
fn the_diagonal_holds_in_classics_menus_too(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    let hash = w.download("Kdenlive");
    w.right_click(&format!("torrent-row-{hash}"));
    let card = w.area_named("row-menu");
    let words = |w: &mut Win| {
        w.frames(1);
        kit::drawn()
    };
    let menu = words(&mut w);
    // «Copy ›» and «More ›» stand between the last two lines that do something.
    let (above, below) = (menu[menu.len() - 2], menu[menu.len() - 1]);
    let high = above.size.height + px(2.);
    let more = point(card.center().x, below.top() - high * 0.75 - px(9.));
    let copy = point(more.x, more.y - high);
    // Past them, without a stop.
    w.glide(point(copy.x, above.center().y), point(copy.x, below.center().y), 16);
    assert_eq!(words(&mut w).len(), menu.len(), "passing by opens nothing");
    w.glide(point(copy.x, below.center().y), copy, 12);
    w.wait_ms(120);
    w.frames(2);
    let all = words(&mut w);
    let list = all[menu.len()..].to_vec();
    assert_eq!(list.len(), 6, "the list of «Copy»");
    // To its last line, over «More ›» and «Remove…».
    let last = list[5];
    let to = point(if last.left() > card.right() { last.left() } else { last.right() - px(4.) }, last.center().y);
    w.glide(copy, to, 24);
    let after = words(&mut w)[menu.len()..].to_vec();
    assert_eq!(after, list, "the lines it crossed took nothing over");
    w.wait_ms(400);
    assert_eq!(words(&mut w)[menu.len()..].to_vec(), list);
    // And a stop on the way gives the line under the pointer its own.
    w.glide(to, copy, 12);
    w.wait_ms(120);
    let on = point(more.x + px(if last.left() > card.right() { 30. } else { -30. }), more.y);
    w.glide(copy, on, 6);
    assert_eq!(words(&mut w)[menu.len()..].to_vec(), list, "still on its way");
    w.wait_ms(aim::RESTS.as_millis() as u64 + 20);
    w.frames(2);
    let now = words(&mut w)[menu.len()..].to_vec();
    assert!(!now.is_empty() && now != list, "the list of «More»");
}

// ---- the right button -----------------------------------------------------------------------------

/// Everywhere a person would press the right button there is a menu, with something in it to press;
/// `then` is one of its lines.
#[gpui_kit::test]
fn the_right_button_opens_a_menu_wherever_one_is_looked_for(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
    w.cx.simulate_resize(gpui_kit::size(px(1430.), px(766.)));
    let hash = w.download("Arch");
    let h = hash.clone();
    w.update_model(move |m, cx| m.open_details(Some(h), None, cx));
    w.frames(4);
    for (on, then) in [
        ("tb-pill", "r-vpn"),
        ("tb-speed", "r-no-limits"),
        ("tb-settings", "r-page-speed"),
        ("tb-palette", "r-keys"),
        ("fix-badge", "r-fixes"),
        ("tile-slot-Upload", "r-quiet"),
        ("tile-slot-Queue", "r-after"),
        ("tile-slot-Today", "r-stats"),
        ("sb-peers", "r-copy"),
        ("sb-session", "r-stats"),
        ("sb-free", "r-space"),
        ("sb-log", "r-events"),
        ("status-bar", "r-pause-all"),
        ("chip-All", "r-pick"),
        ("list-cat", "r-pick"),
        ("panel-name", "menu-CopyMenu"),
    ] {
        let at = w.area_named(on).center();
        w.right_press(at);
        assert!(w.is_there(then), "{on}: {then} is in its menu");
        w.keys("escape");
        w.frames(2);
        assert!(!w.is_there(then), "{on}: Esc puts it away");
    }
    // Anywhere on the details, the torrent's; not over what has its own.
    let panel = w.area_named("panel-name");
    w.right_press(point(panel.left() + px(4.), panel.bottom() + px(20.)));
    assert!(w.is_there("menu-CopyMenu"));
    w.keys("escape");
    w.frames(2);
    assert!(w.is_there("panel-name"), "Esc went to the menu alone: the torrent is still picked");
    // Under the card of the rows, which is as high as they are, the list itself.
    w.cx.simulate_resize(gpui_kit::size(px(1430.), px(1300.)));
    w.frames(3);
    w.right_click("panel-folder-path");
    assert!(w.is_there("r-folder") && !w.is_there("menu-CopyMenu"));
    w.keys("escape");
    let list = w.area_named("list-scroll");
    w.right_press(point(list.center().x, list.bottom() + px(30.)));
    assert!(w.is_there("r-add") && !w.is_there("menu-CopyMenu"));
    w.keys("escape");
    // On a row its own, and only its own.
    w.right_click(&format!("torrent-row-{hash}"));
    assert!(w.is_there("menu-CopyMenu") && !w.is_there("r-add"));
}

#[gpui_kit::test]
fn a_text_is_copied_by_its_menu(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
    let hash = w.download("Arch");
    let h = hash.clone();
    w.update_model(move |m, cx| m.open_details(Some(h), None, cx));
    w.frames(4);
    // The folder in the details: its path, and the way to it.
    let at = w.area_named("panel-folder-path").center();
    w.right_press(at);
    assert!(w.is_there("r-folder"));
    w.click_at("r-copy");
    w.frames(2);
    let folder = w.read(|m| m.torrent(&hash).unwrap().folder.clone());
    assert_eq!(w.clipboard(), Some(folder));
    // The figures of the status bar.
    w.right_click("sb-session");
    w.click_at("r-copy");
    w.frames(2);
    assert!(w.clipboard().is_some_and(|t| t.contains('↓')));
}

/// A filter's torrents are picked and paused by its chip.
#[gpui_kit::test]
fn a_chips_menu_works_on_what_it_shows(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
    w.frames(3);
    w.right_click("chip-Active");
    w.click_at("r-pick");
    w.frames(2);
    let (picked, all) = w.read(|m| {
        let these = m.list_torrents().into_iter().filter(|t| crate::views::list::sort::passes_in(m.scope(), crate::model::Filter::Active, t));
        (m.list.picked.clone(), these.map(|t| t.info_hash.clone()).collect::<Vec<_>>())
    });
    assert!(!picked.is_empty() && picked.len() == all.len() && picked.iter().all(|h| all.contains(h)));
}

#[gpui_kit::test]
fn a_line_of_the_log_leads_to_its_torrent(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.open_events(cx));
    w.frames(4);
    let i = (0..20).find(|i| {
        w.right_click(&format!("ev-{i}"));
        assert!(w.is_there("r-copy"), "line {i}");
        let there = w.is_there("r-only");
        if !there {
            w.keys("escape");
            w.frames(2);
        }
        there
    });
    assert!(i.is_some(), "a line of a torrent");
    w.click_at("r-only");
    w.frames(4);
    assert_eq!(w.read(|m| (m.dialogs.logs_open, m.panes.panel_tab)), (false, crate::model::DetailsTab::Journal));
}

#[gpui_kit::test]
fn a_row_of_settings_is_put_back_by_its_menu(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    w.update_model(|m, cx| m.set_after_done(crate::api::AfterDone::Sleep, cx));
    w.update_model(|m, cx| m.open_settings_at(crate::model::SettingsSection::Connections, "set-num-Downloads", cx));
    w.tick_until("the row is in sight", |w| w.drawn("set-num-Downloads"));
    let row = w.area_named("set-num-Downloads");
    w.right_press(point(row.left() + px(40.), row.center().y));
    assert!(w.is_there("r-copy") && !w.is_there("r-reset"), "as installed: nothing to put back");
    w.click_at("r-copy");
    w.frames(2);
    assert!(w.clipboard().is_some_and(|t| !t.is_empty()));
    // A text box in a row keeps the menu of a text box.
    w.click_at("set-num-Downloads");
    let row = w.area_named("set-num-Downloads");
    w.right_press(point(row.right() - px(60.), row.center().y));
    assert!(!w.is_there("r-copy"));
}
