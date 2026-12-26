//! Settings, VPN (issue #75): one press lets the torrents through a VPN of this computer, a file or a
//! proxy; what does not answer changes nothing; what is gone is told of everywhere the downloads are.

use std::path::PathBuf;

use gpui_kit::TestAppContext;

use super::{Win, air_on, open_with};
use crate::{
    api::{Kind, demo::{DemoBackend, DemoOptions, ON_HOLD, Scenario}},
    i18n::{Lang, own_lang, set_lang},
    model::{SettingsSection, StartOptions},
    prefs::{Look, Prefs},
    theme,
    views::{fixes, title_bar},
};

fn page(cx: &mut TestAppContext, scenario: Scenario, prefs: Prefs) -> Win {
    let mut w = open_with(cx, Look::Tablo, scenario, prefs, StartOptions::default());
    w.section(SettingsSection::Vpn);
    for _ in 0..200 {
        w.frames(1);
        if w.drawn("set-vpn-file-go") && w.drawn("set-vpn-now") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    w
}

fn through(w: &mut Win) -> (Option<String>, Option<String>) {
    w.read(|m| {
        let s = &m.snap.as_ref().unwrap().settings;
        (s.intake_adapter.clone(), s.air_adapter.clone())
    })
}

/// Until the demo has done what was asked, a second at most.
fn until(w: &mut Win, what: &str, is: impl Fn(&mut Win) -> bool) {
    for _ in 0..400 {
        w.frames(1);
        if is(w) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("{what}: not in time");
}

#[gpui_kit::test]
fn one_press_lets_the_torrents_through_and_one_takes_them_back(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::Vpns, Prefs::default());
    assert_eq!(through(&mut w), (None, None));
    assert!(!w.drawn("set-vpn-off") && !w.drawn("set-vpn-kill"));
    w.click_at("set-vpn-use-0");
    until(&mut w, "through Proton", |w| through(w).0.as_deref() == Some("ProtonVPN"));
    assert_eq!(through(&mut w).1, None, "Air is off here, and stays out of it");
    assert!(w.read(|m| !m.air_on()));
    until(&mut w, "the page says so", |w| w.drawn("set-vpn-off") && w.drawn("set-vpn-kill"));
    let words = w.read(title_bar::pill_words);
    assert!(words.iter().any(|x| x.contains("ProtonVPN")), "{words:?}");
    // It asks first: others see the usual address at once.
    w.click_at("set-vpn-off");
    until(&mut w, "the question", |w| w.drawn("confirm-ok"));
    w.keys("escape");
    until(&mut w, "no question", |w| !w.drawn("confirm-ok"));
    assert_eq!(through(&mut w).0.as_deref(), Some("ProtonVPN"));
    w.click_at("set-vpn-off");
    until(&mut w, "the question", |w| w.drawn("confirm-ok"));
    w.click_at("confirm-ok");
    until(&mut w, "straight again", |w| through(w).0.is_none());
    until(&mut w, "the page says so", |w| !w.drawn("set-vpn-kill"));
    // Turned off by mistake.
    until(&mut w, "the toast", |w| w.drawn("set-saved-undo"));
    w.click_at("set-saved-undo");
    until(&mut w, "through it again", |w| through(w).0.as_deref() == Some("ProtonVPN"));
}

/// «Отменить» after a change of the VPN gives back the one before it, not the straight way.
#[gpui_kit::test]
fn undo_gives_back_the_vpn_that_was_there(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnOn, Prefs::default());
    assert_eq!(through(&mut w).0.as_deref(), Some("vpn:nl-ams"));
    until(&mut w, "the others", |w| w.drawn("set-vpn-use-1"));
    ON_HOLD.set(true);
    press(&mut w, "set-vpn-use-1");
    // While it is tried the block on top says so, and offers to stop.
    until(&mut w, "trying", |w| w.drawn("set-vpn-stop"));
    assert!(!w.drawn("set-vpn-off"));
    ON_HOLD.set(false);
    until(&mut w, "the other one", |w| through(w).0.as_deref() == Some("ProtonVPN"));
    until(&mut w, "the toast", |w| w.drawn("set-saved-undo"));
    w.click_at("set-saved-undo");
    until(&mut w, "the first one", |w| through(w).0.as_deref() == Some("vpn:nl-ams"));
}

#[gpui_kit::test]
fn a_try_is_stopped(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnOn, Prefs::default());
    until(&mut w, "the others", |w| w.drawn("set-vpn-use-1"));
    ON_HOLD.set(true);
    press(&mut w, "set-vpn-use-1");
    until(&mut w, "trying", |w| w.drawn("set-vpn-stop"));
    w.scroll_to("set-vpn-stop");
    w.click_at("set-vpn-stop");
    ON_HOLD.set(false);
    until(&mut w, "as it was", |w| w.drawn("set-vpn-off"));
    assert_eq!(through(&mut w).0.as_deref(), Some("vpn:nl-ams"));
    assert!(!w.drawn("set-saved-undo") && !w.drawn("set-vpn-way-1-error"));
}

/// One that is removed goes with its key, and comes back with it.
#[gpui_kit::test]
fn a_removed_vpn_comes_back(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnOn, Prefs::default());
    w.update_model(|m, _| drop(m.backend().vpn().add_file(PathBuf::from("/tmp/spare.conf"))));
    until(&mut w, "the spare one", |w| w.drawn("set-vpn-del-1"));
    press(&mut w, "set-vpn-del-1");
    until(&mut w, "it is gone", |w| !w.drawn("set-vpn-del-1"));
    until(&mut w, "the toast", |w| w.drawn("set-saved-undo"));
    w.click_at("set-saved-undo");
    until(&mut w, "it is back", |w| w.drawn("set-vpn-del-1"));
}

/// What the page says of the address is what is known of it.
#[gpui_kit::test]
fn an_address_that_is_not_hidden_is_told_of(cx: &mut TestAppContext) {
    for (file, says) in [("se-sto", "set-vpn-how-hidden"), ("same", "set-vpn-how-same"), ("mute", "set-vpn-how-unsaid")] {
        let mut w = page(cx, Scenario::Vpns, Prefs::default());
        assert!(w.drawn("set-vpn-how-straight"));
        w.update_model(|m, cx| m.take_vpn_file(PathBuf::from(format!("/tmp/{file}.conf")), cx));
        until(&mut w, says, |w| w.drawn(says));
        assert!(w.drawn("set-vpn-kill"), "it is in use all the same");
    }
    // Peers see the usual one: the page, the title and the list of what to mend tell of it.
    let mut w = page(cx, Scenario::VpnPast, Prefs::default());
    assert!(w.drawn("set-vpn-how-past") && !w.drawn("set-vpn-program"));
    let words = w.read(title_bar::pill_words);
    assert!(words.iter().any(|x| x.contains("lets torrents past")), "{words:?}");
    assert!(w.read(fixes::of).iter().any(|f| f.key == "vpn-past"));
}

/// The VPN that was chosen is in no list any more: no row without a name, and a way out.
#[gpui_kit::test]
fn a_vpn_that_was_removed_is_told_of(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnGone, Prefs::default());
    assert!(w.drawn("set-vpn-how-gone") && w.drawn("set-vpn-off") && !w.drawn("set-vpn-kill"));
    assert!(w.drawn("set-vpn-use-0"), "the first row is one that can be used");
    let words = w.read(title_bar::pill_words);
    assert!(words.iter().any(|x| x.contains("torrents wait")), "{words:?}");
}

/// «Вернуть всё» does not send the torrents straight.
#[gpui_kit::test]
fn a_vpn_is_not_among_the_changes(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnOn, Prefs::default());
    w.section(SettingsSection::Network);
    w.frames(3);
    assert!(w.drawn("set-in-adapter") && !w.drawn("set-in-adapter-reset"));
}

/// Each state has its own sentence, and none of them says more than is known.
#[gpui_kit::test]
fn every_state_has_its_own_sentence(cx: &mut TestAppContext) {
    for (scenario, how) in [
        (Scenario::Plain, "set-vpn-how-straight"),
        (Scenario::VpnUsed, "set-vpn-how-straight"),
        (Scenario::VpnSystem, "set-vpn-how-straight"),
        (Scenario::VpnProxy, "set-vpn-how-straight"),
        (Scenario::VpnOn, "set-vpn-how-hidden"),
        (Scenario::VpnWait, "set-vpn-how-connects"),
        (Scenario::VpnSame, "set-vpn-how-same"),
        (Scenario::VpnMute, "set-vpn-how-unsaid"),
        (Scenario::VpnSeeds, "set-vpn-how-seeds"),
        (Scenario::VpnTwo, "set-vpn-how-hidden"),
        // Air's own adapter is gone.
        (Scenario::Lost, "set-vpn-how-lost"),
    ] {
        let mut w = page(cx, scenario, Prefs::default());
        until(&mut w, how, |w| w.drawn(how));
        let used = how != "set-vpn-how-straight";
        assert_eq!(w.drawn("set-vpn-kill"), used, "{scenario:?}");
        assert_eq!(w.drawn("set-vpn-on"), !used, "{scenario:?}");
    }
}

/// The switch turns on the one that was used last, with what was chosen for it meanwhile, and is neither on nor off
/// until that one answers.
#[gpui_kit::test]
fn the_switch_turns_on_the_last_one(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnUsed, Prefs::default());
    assert_eq!(through(&mut w), (None, None));
    assert!(w.drawn("set-vpn-scope-1") && w.drawn("set-vpn-week-last"));
    ON_HOLD.set(true);
    w.click_at("set-vpn-on");
    until(&mut w, "trying", |w| w.drawn("set-vpn-stop"));
    assert!(w.drawn("set-vpn-how-tried") && !w.drawn("set-vpn-on") && !w.drawn("set-vpn-off"));
    ON_HOLD.set(false);
    until(&mut w, "through it", |w| through(w).0.as_deref() == Some("vpn:nl-ams") && w.drawn("set-vpn-off"));

    // Only the seeds: chosen while none is on, and nothing is sent anywhere by the choice alone.
    let mut w = page(cx, Scenario::VpnUsed, Prefs::default());
    w.click_at("set-vpn-scope-1");
    w.frames(3);
    assert_eq!(through(&mut w), (None, None));
    w.click_at("set-vpn-on");
    until(&mut w, "the seeds", |w| through(w) == (None, Some("vpn:nl-ams".into())));
    assert!(w.read(|m| m.air_on()));
}

/// With none to turn on it leads to where one is chosen, and says what is wrong with the last one.
#[gpui_kit::test]
fn a_switch_with_nothing_to_turn_on_leads_on(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::Vpns, Prefs::default());
    w.click_at("set-vpn-on");
    w.frames(3);
    assert_eq!(through(&mut w), (None, None));
    assert!(w.drawn("set-vpn-use-0") && !w.drawn("set-vpn-way-0-error"), "nobody chose one yet");

    // The last one is a program that is off now.
    w.update_model(|m, _| drop(m.backend().network().set_intake_adapter(Some("work".into()))));
    until(&mut w, "through it, and it is off", |w| w.drawn("set-vpn-how-lost"));
    w.click_at("set-vpn-off");
    until(&mut w, "the question", |w| w.drawn("confirm-ok"));
    w.click_at("confirm-ok");
    until(&mut w, "off", |w| through(w).0.is_none() && w.drawn("set-vpn-on"));
    w.click_at("set-vpn-on");
    until(&mut w, "why not", |w| ["set-vpn-way-0-error", "set-vpn-way-1-error", "set-vpn-way-2-error"].iter().any(|e| w.drawn(e)));
    assert_eq!(through(&mut w).0, None);
    // «Добавить» leads to the file and the proxy.
    press(&mut w, "set-vpn-add");
    w.frames(3);
    assert!(w.drawn("set-vpn-file-go"));
}

/// Air's adapter was given to it by hand: there is nothing to switch off, and no switch says so.
#[gpui_kit::test]
fn airs_own_way_has_no_switch(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnSeeds, Prefs::default());
    assert!(w.drawn("set-vpn-always") && !w.drawn("set-vpn-off") && !w.drawn("set-vpn-on"));
    // The downloads through it too: that can be turned off again, and asks.
    w.click_at("set-vpn-scope-0");
    until(&mut w, "both", |w| through(w).0.as_deref() == Some("ProtonVPN") && w.drawn("set-vpn-off"));
    assert!(!w.drawn("set-vpn-always"));
}

/// Air's VPN works, and it is another one than before: Air waits for the answer, and the page does not call it hidden.
#[gpui_kit::test]
fn another_vpn_under_airs_name_hides_nothing(cx: &mut TestAppContext) {
    let demo = std::sync::Arc::new(DemoBackend::without_clock(DemoOptions { scenario: Scenario::VpnSeeds, ..Default::default() }));
    let mut w = super::open_on(cx, Look::Tablo, demo.clone(), Prefs::default(), StartOptions::default());
    w.section(SettingsSection::Vpn);
    until(&mut w, "it works", |w| w.drawn("set-vpn-how-seeds"));
    let vpn = |connection: &str| crate::api::KnownVpn {
        name: "ProtonVPN".into(),
        ipv4: None,
        ipv6: None,
        wireguard: false,
        connection: Some(connection.into()),
    };
    demo.ask_about_vpn(crate::api::VpnQuestion { was: vpn("Mullvad"), now: vpn("Work") });
    until(&mut w, "it waits", |w| w.drawn("set-vpn-how-lost"));
}

/// The downloads and Air each through their own: neither choice is what is so, and «все» brings them together.
#[gpui_kit::test]
fn two_ways_are_told_apart(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnTwo, Prefs::default());
    assert_eq!(through(&mut w), (Some("vpn:nl-ams".into()), Some("ProtonVPN".into())));
    w.click_at("set-vpn-scope-0");
    until(&mut w, "one for both", |w| through(w) == (Some("vpn:nl-ams".into()), Some("vpn:nl-ams".into())));
}

/// The strip says of what is under the pointer when it was and for how long. It is there once a VPN was used.
#[gpui_kit::test]
fn the_week_tells_what_is_pointed_at(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::VpnOn, Prefs::default());
    w.scroll_to("set-vpn-week");
    assert!(w.drawn("set-vpn-week-last") && !w.drawn("set-vpn-week-at"));
    let b = w.cx.debug_bounds("set-vpn-week").unwrap();
    w.cx.simulate_mouse_move(b.center(), None, gpui_kit::Modifiers::none());
    w.frames(2);
    let page_h = |w: &mut Win| w.cx.debug_bounds("set-vpn-use-1").map(|b| b.top());
    let (at, below) = (w.drawn("set-vpn-week-at"), page_h(&mut w));
    assert!(at);
    w.cx.simulate_mouse_move(gpui_kit::point(b.left() + gpui_kit::px(4.), b.center().y), None, gpui_kit::Modifiers::none());
    w.frames(2);
    assert_eq!(page_h(&mut w), below, "what is under it stays where it is");
    w.cx.simulate_mouse_move(gpui_kit::point(b.left(), b.top() - gpui_kit::px(60.)), None, gpui_kit::Modifiers::none());
    w.frames(2);
    assert!(!w.drawn("set-vpn-week-at"));

    let mut w = page(cx, Scenario::Vpns, Prefs::default());
    assert!(!w.drawn("set-vpn-week") && !w.drawn("set-vpn-scope-0"), "nobody used one yet");
    w.click_at("set-vpn-use-0");
    until(&mut w, "it begins", |w| w.drawn("set-vpn-week"));
}

/// Presses what can be below the window's edge.
fn press(w: &mut Win, what: &'static str) {
    w.scroll_to(what);
    w.click_at(what);
}

/// Goes with Tab until the focus is on `what`.
fn walk_to(w: &mut Win, what: &'static str) {
    for _ in 0..120 {
        theme::key_spot_take();
        w.press("tab");
        w.frames(2);
        let at = w.cx.debug_bounds(what);
        if theme::key_spot_take().is_some_and(|spot| at.is_some_and(|b| b.contains(&spot.center()))) {
            return;
        }
    }
    panic!("Tab does not come to {what}");
}

/// The whole of it without a mouse: the VPN is turned on, turned off and brought back.
#[gpui_kit::test]
fn the_page_goes_by_keyboard(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::Vpns, Prefs::default());
    walk_to(&mut w, "set-vpn-use-0");
    w.press("enter");
    until(&mut w, "through Proton", |w| through(w).0.as_deref() == Some("ProtonVPN") && w.drawn("set-vpn-off"));
    walk_to(&mut w, "set-vpn-off");
    w.press("enter");
    until(&mut w, "the question", |w| w.drawn("confirm-ok"));
    walk_to(&mut w, "confirm-ok");
    w.press("enter");
    until(&mut w, "straight again", |w| through(w).0.is_none());
}

/// With Air on, «все торренты» are its torrents too, and «только мои раздачи» are its alone.
#[gpui_kit::test]
fn with_air_on_it_goes_there_too(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::Vpns, air_on());
    w.click_at("set-vpn-use-0");
    let way = Some("ProtonVPN".to_owned());
    until(&mut w, "both", |w| through(w) == (Some("ProtonVPN".into()), Some("ProtonVPN".into())));
    until(&mut w, "the choice", |w| w.drawn("set-vpn-scope-1"));
    press(&mut w, "set-vpn-scope-1");
    until(&mut w, "the seeds alone", |w| through(w) == (None, Some("ProtonVPN".into())));
    until(&mut w, "the choice", |w| w.drawn("set-vpn-scope-0"));
    press(&mut w, "set-vpn-scope-0");
    until(&mut w, "both again", |w| through(w) == (way.clone(), way.clone()));
}

#[gpui_kit::test]
fn a_file_is_used_at_once_and_a_wrong_one_is_told_of(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::Vpns, Prefs::default());
    // As dropped on the window, wherever it is.
    w.update_model(|m, cx| m.open_settings(false, None, cx));
    w.update_model(|m, cx| m.take_vpn_file(PathBuf::from("/tmp/wrong.conf"), cx));
    until(&mut w, "what is wrong with it", |w| w.drawn("set-vpn-file-error"));
    assert_eq!(w.read(|m| m.dialogs.settings_section), SettingsSection::Vpn);
    assert_eq!(through(&mut w), (None, None));
    w.update_model(|m, cx| m.take_vpn_file(PathBuf::from("/tmp/se-sto.conf"), cx));
    until(&mut w, "through it", |w| w.read(|m| m.snap.as_ref().unwrap().through.as_deref() == Some("se-sto")));
    assert!(!w.drawn("set-vpn-file-error"));
    // One in use is not removed; it can get another name.
    until(&mut w, "its row", |w| w.drawn("set-vpn-name-0") && w.drawn("set-vpn-off"));
    assert!(!w.drawn("set-vpn-del-0"));
}

#[gpui_kit::test]
fn a_proxy_is_typed_in(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::Vpns, Prefs::default());
    let b = w.find(&["127.0.0.1:1080"]);
    w.click(&b);
    w.type_text("127.0.0.1:1");
    w.press("enter");
    until(&mut w, "nobody is there", |w| w.drawn("set-vpn-proxy-error"));
    let b = w.find(&["127.0.0.1:1080"]);
    w.click(&b);
    w.keys("ctrl-a");
    w.type_text("127.0.0.1:9050");
    w.press("enter");
    until(&mut w, "through it", |w| through(w).0.is_some());
    assert!(!w.drawn("set-vpn-proxy-error"));
}

/// Downloads bound to Wi-Fi go past the VPN: nothing says that their address is hidden.
#[gpui_kit::test]
fn downloads_over_wifi_are_not_called_hidden(cx: &mut TestAppContext) {
    let mut w = page(cx, Scenario::Vpns, Prefs::default());
    w.update_model(|m, _| drop(m.backend().network().set_intake_adapter(Some("Wi-Fi".into()))));
    until(&mut w, "bound", |w| through(w).0.as_deref() == Some("Wi-Fi"));
    w.frames(3);
    assert!(!w.drawn("set-vpn-off") && !w.drawn("set-vpn-kill"));
    assert!(w.read(|m| m.snap.as_ref().unwrap().through.is_none()));
    let words = w.read(title_bar::pill_words);
    assert!(!words.iter().any(|x| x.contains("Wi-Fi")), "{words:?}");
}

/// Issue #83: who is asked for the names of trackers can be chosen for downloads bound to an ordinary
/// adapter. Unbound the system is asked anyway, through a VPN never.
#[gpui_kit::test]
fn the_system_can_be_asked_for_names_only_past_an_ordinary_adapter(cx: &mut TestAppContext) {
    let mut w = open_with(cx, Look::Tablo, Scenario::Vpns, Prefs::default(), StartOptions::default());
    w.section(SettingsSection::Network);
    until(&mut w, "the page", |w| w.drawn("set-intake-adapter-sel"));
    let system = |w: &mut Win| {
        w.read(|m| futures::executor::block_on(m.backend().network().net_extras())).unwrap().settings.system_dns
    };
    assert!(!w.drawn("set-net-sysdns") && !system(&mut w));
    w.update_model(|m, _| drop(m.backend().network().set_intake_adapter(Some("Wi-Fi".into()))));
    until(&mut w, "the switch", |w| w.drawn("set-net-sysdns"));
    w.click_at("set-net-sysdns");
    until(&mut w, "the engine has it", system);
    // A VPN's adapter, and one that is not there now.
    for name in ["Tailscale", "Wi-Fi", "work"] {
        w.update_model(|m, _| drop(m.backend().network().set_intake_adapter(Some(name.into()))));
        until(&mut w, name, |w| w.drawn("set-net-sysdns") == (name == "Wi-Fi"));
    }
}

/// The VPN is gone: the title, the list of what to mend and the page say that the torrents wait for it.
#[gpui_kit::test]
fn a_vpn_that_is_gone_is_told_of_by_name(cx: &mut TestAppContext) {
    let _g = own_lang();
    set_lang(Lang::Ru);
    let mut w = page(cx, Scenario::VpnLost, Prefs::default());
    assert!(w.drawn("set-vpn-how-lost") && w.drawn("set-vpn-off") && w.drawn("set-vpn-kill"));
    assert!(!w.drawn("set-vpn-scope-1") && !w.drawn("set-vpn-port"), "nothing can be tried through it, nothing is known of its port");
    assert!(w.drawn("set-vpn-week-last"));
    let words = w.read(title_bar::pill_words);
    assert!(words.iter().any(|x| x.contains("nl-ams не подключён")), "{words:?}");
    let list = w.read(fixes::of);
    let f = list.iter().find(|f| f.key == "intake-vpn").expect("in the list");
    assert!(f.net == Kind::Intake && f.title.contains("nl-ams"));
    w.update_model(|m, cx| m.open_settings(false, None, cx));
    w.update_model(|m, cx| m.open_connection(cx));
    assert_eq!(w.read(|m| m.dialogs.settings_section), SettingsSection::Vpn, "the title leads there");
    set_lang(Lang::En);
}
