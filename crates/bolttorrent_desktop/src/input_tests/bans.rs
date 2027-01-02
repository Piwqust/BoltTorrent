//! Issue #95: the banned peers of Settings → Privacy as a list that is taken out, and one pasted in.

use futures::executor::block_on;
use gpui_kit::TestAppContext;

use super::*;
use crate::model::SettingsSection;

fn on_privacy(cx: &mut TestAppContext, look: Look) -> Win {
    let mut w = open(cx, look);
    w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::Privacy), cx));
    w.frames(3);
    w
}

fn banned(w: &mut Win) -> Vec<String> {
    w.read(|m| m.snap.as_ref().unwrap().settings.banned.clone())
}

#[gpui_kit::test]
fn banned_peers_are_copied_and_saved_in_order(cx: &mut TestAppContext) {
    for look in [Look::Classic, Look::Tablo] {
        let mut w = on_privacy(cx, look);
        assert!(!w.drawn("set-banned-copy") && !w.drawn("set-banned-save"), "nothing to take out");
        let swarm = w.read(|m| m.backend().swarm());
        let mut all: Vec<String> = (1..=30).rev().map(|i| format!("10.0.0.{i}")).collect();
        all.push("9.8.0.0/16".to_owned());
        block_on(swarm.set_bans(all, Vec::new())).unwrap();
        w.tick_until("they are listed", |w| banned(w).len() == 31 && w.drawn("set-banned-copy"));
        // A few of them, and a line that opens the rest.
        assert!(w.drawn("set-unban-9") && !w.drawn("set-unban-10"), "{look:?}");
        w.scroll_to("set-banned-fold");
        w.click_at("set-banned-fold");
        w.frames(2);
        w.scroll_to("set-banned-fold");
        assert!(w.drawn("set-unban-30") && !w.drawn("set-unban-0"), "only those in sight");
        w.click_at("set-banned-fold");
        w.frames(2);
        assert!(!w.drawn("set-unban-10"));

        w.scroll_to("set-banned-copy");
        w.click_at("set-banned-copy");
        let text = w.clipboard().unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!((lines.len(), &lines[..3]), (31, &["9.8.0.0/16", "10.0.0.1", "10.0.0.2"][..]));

        let dir = std::env::temp_dir().join(format!("bt-bans-{}-{look:?}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("banned-peers.dat");
        w.click_at("set-banned-save");
        let to = file.clone();
        w.cx.simulate_new_path_selection(move |_| Some(to));
        w.tick_until("the file is written", |w| {
            w.read(|m| m.toaster.toasts.iter().any(|t| t.text.contains("banned-peers.dat")))
        });
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with("9.8.0.0 - 9.8.255.255 , 000 , "), "{text}");
        assert_eq!(text.lines().count(), 31);
        std::fs::remove_dir_all(&dir).unwrap();

        // Unbanned by the line as it stands, not by its place in the engine's list.
        w.scroll_to("set-unban-0");
        w.click_at("set-unban-0");
        w.tick_until("the range is let in", |w| !banned(w).contains(&"9.8.0.0/16".to_owned()));
        assert_eq!(banned(&mut w).len(), 30);
    }
}

#[gpui_kit::test]
fn a_pasted_list_is_banned_whole_or_not_at_all(cx: &mut TestAppContext) {
    let mut w = on_privacy(cx, Look::Classic);
    let swarm = w.read(|m| m.backend().swarm());
    block_on(swarm.set_bans(vec!["1.2.3.4".to_owned()], Vec::new())).unwrap();
    w.tick_until("one is banned", |w| banned(w).len() == 1);
    w.scroll_to("set-unban-0");
    let field = w.find(&["1.2.3.4, 10.0.0.0/8 or 1.2.3.4-1.2.3.200"]);
    w.click(&field);
    w.clip("1.2.3.4\n5.6.7.x\n8.8.8.0/24\n");
    w.keys("ctrl-v");
    w.keys("enter");
    w.frames(2);
    assert_eq!(banned(&mut w), ["1.2.3.4"]);
    assert!(field.value(&mut w.cx).contains("5.6.7.x"), "what was pasted stays, to be mended");
    w.keys("ctrl-a");
    w.clip("1.2.3.4\n5.6.7.8 - 5.6.7.9\n8.8.8.0/24\n");
    w.keys("ctrl-v");
    w.keys("enter");
    w.tick_until("all are banned", |w| banned(w) == ["1.2.3.4", "5.6.7.8/31", "8.8.8.0/24"]);
    assert_eq!(field.value(&mut w.cx), "");
    w.undo_until("those that were new are let in again", |w| banned(w) == ["1.2.3.4"]);
}

/// Thousands of them cost no more to look at than a few: only the rows in sight are there, and a search shows those
/// that hold what was typed, as many as anybody reads.
#[gpui_kit::test]
fn a_very_long_list_is_drawn_by_the_screenful(cx: &mut TestAppContext) {
    let rows = |w: &mut Win| {
        let of = (0..5000).filter(|i| w.cx.debug_bounds(format!("set-unban-{i}").leak()).is_some());
        of.collect::<Vec<usize>>()
    };
    for look in [Look::Classic, Look::Tablo] {
        let mut w = on_privacy(cx, look);
        let all = (0..5000u32).map(|i| std::net::Ipv4Addr::from_bits(0x0a00_0000 + i).to_string()).collect();
        block_on(w.read(|m| m.backend().swarm()).set_bans(all, Vec::new())).unwrap();
        w.tick_until("they are listed", |w| banned(w).len() == 5000 && w.drawn("set-banned-fold"));
        w.scroll_to("set-banned-fold");
        w.click_at("set-banned-fold");
        w.frames(3);
        let seen = rows(&mut w);
        assert!((10..60).contains(&seen.len()), "{look:?}: {seen:?}");
        // Further down there are others, and the list goes on under them.
        for _ in 0..10 {
            let at = gpui_kit::point(px(600.), px(400.));
            let delta = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-4000.)));
            w.cx.simulate_event(gpui_kit::ScrollEvent { position: at, delta, ..Default::default() });
            w.frames(2);
        }
        let later = rows(&mut w);
        assert!((10..60).contains(&later.len()) && later[0] > 800 && later[0] < 1100, "{look:?}: {later:?}");

        for (typed, found, more) in [("10.0.19.", 50, true), ("10.0.19.135", 1, false), ("banned", 0, false)] {
            w.update_model(|m, cx| m.open_settings(false, None, cx));
            w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::Privacy), cx));
            w.frames(3);
            let find = w.find(&["Find a setting", "Найти настройку"]);
            w.click(&find);
            w.type_text(typed);
            w.frames(3);
            assert_eq!((rows(&mut w).len(), w.drawn("set-banned-more")), (found, more), "{look:?}: {typed}");
        }
    }
}

/// The file saved here, opened and pasted into the box, bans the same again.
#[gpui_kit::test]
fn a_saved_file_is_pasted_back(cx: &mut TestAppContext) {
    let mut w = on_privacy(cx, Look::Tablo);
    let list = ["1.2.3.4", "5.6.7.8/31", "8.8.8.0/24"].map(str::to_owned);
    let file = bolttorrent_core::netx::bans_file(&list);
    block_on(w.read(|m| m.backend().swarm()).set_bans(vec!["9.9.9.9".to_owned()], Vec::new())).unwrap();
    w.tick_until("one is banned", |w| w.drawn("set-unban-0"));
    w.scroll_to("set-unban-0");
    let field = w.find(&["1.2.3.4, 10.0.0.0/8 or 1.2.3.4-1.2.3.200"]);
    w.click(&field);
    w.clip(&format!("{file}5.6.7.x\n"));
    w.keys("ctrl-v");
    w.keys("enter");
    w.frames(2);
    assert_eq!(banned(&mut w), ["9.9.9.9"]);
    assert!(field.value(&mut w.cx).ends_with(" | 5.6.7.x"), "{}", field.value(&mut w.cx));
    w.keys("ctrl-a");
    w.clip(&file);
    w.keys("ctrl-v");
    w.keys("enter");
    w.tick_until("all are banned", |w| banned(w)[1..] == list);
    assert_eq!(field.value(&mut w.cx), "");
}

/// Issue #199: a long list is let in again in one press, one save, and one press brings it back.
#[gpui_kit::test]
fn all_are_unbanned_at_once_and_back(cx: &mut TestAppContext) {
    for look in [Look::Classic, Look::Tablo] {
        let mut w = on_privacy(cx, look);
        let swarm = w.read(|m| m.backend().swarm());
        block_on(swarm.set_bans(vec!["10.1.0.1".to_owned()], Vec::new())).unwrap();
        w.tick_until("one is banned", |w| w.drawn("set-banned-copy"));
        assert!(!w.drawn("set-unban-all"), "one has its own button");
        let all: Vec<String> = (2..=150).map(|i| format!("10.1.0.{i}")).collect();
        block_on(swarm.set_bans(all, Vec::new())).unwrap();
        w.tick_until("all are banned", |w| banned(w).len() == 150 && w.drawn("set-unban-all"));
        let before = banned(&mut w);
        w.scroll_to("set-unban-all");
        w.click_at("set-unban-all");
        w.tick_until("all are let in", |w| banned(w).is_empty());
        w.frames(2);
        assert!(!w.drawn("set-banned-copy"));
        w.undo_until("all are banned again", |w| banned(w) == before);
    }
}

/// Issue #225: "Load again" beside the blocklist says what came of it; there is none without a list.
#[gpui_kit::test]
fn the_blocklist_is_loaded_again_at_a_press(cx: &mut TestAppContext) {
    for look in [Look::Classic, Look::Tablo] {
        let mut w = on_privacy(cx, look);
        assert!(!w.drawn("set-list-again"), "there is no list");
        for (list, said, count) in [
            ("C:\\Lists\\list.p2p", "312 518 ranges", 312_518),
            ("C:\\Lists\\missing.p2p", "the one from before stays in force", 312_406),
        ] {
            w.update_model(|m, cx| {
                let _ = m.save_engine_options("list", |o| o.blocklist = Some(list.to_owned()), cx);
            });
            w.tick_until("the list is there", |w| {
                w.drawn("set-list-again") && w.read(|m| m.snap.as_ref().unwrap().settings.blocklist.as_deref() == Some(list))
            });
            w.scroll_to("set-list-again");
            w.click_at("set-list-again");
            w.tick_until("it says what came of it", |w| {
                w.read(|m| m.toaster.toasts.iter().any(|t| t.text.replace(['\u{a0}', ','], " ").contains(said)))
            });
            assert_eq!(w.read(|m| m.snap.as_ref().unwrap().settings.blocklist_count), count, "{look:?}");
        }
    }
}

/// Issue #225: those banned for hiding what they took stand apart, are let in again, and leave no ban for good.
#[gpui_kit::test]
fn bans_until_the_end_stand_apart(cx: &mut TestAppContext) {
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open_with(cx, look, Scenario::Bans, Prefs::default(), StartOptions::default());
        w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::Privacy), cx));
        w.frames(3);
        let now = |w: &mut Win| w.read(|m| m.snap.as_ref().unwrap().settings.banned_for_now.len());
        let before = banned(&mut w);
        assert_eq!(now(&mut w), 2);
        w.scroll_to("set-unban-hidden-0");
        w.click_at("set-unban-hidden-0");
        w.tick_until("one is let in", |w| now(w) == 1 && !w.drawn("set-unban-hidden-1"));
        assert!(!w.drawn("set-unban-hidden-all"), "one has its own button");
        w.scroll_to("set-unban-hidden-0");
        w.click_at("set-unban-hidden-0");
        w.tick_until("the other too", |w| now(w) == 0 && !w.drawn("set-hidden-all"));
        assert_eq!(banned(&mut w), before);

        let on = |w: &mut Win| w.read(|m| m.snap.as_ref().unwrap().settings.rules.ban_hidden_progress);
        assert!(on(&mut w));
        w.scroll_to("set-ban-hidden");
        w.click_at("set-ban-hidden");
        w.tick_until("it is off", |w| !on(w));
    }
}
