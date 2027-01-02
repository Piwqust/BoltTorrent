//! Issue #16: the page of a qBittorrent on another computer, on the demo's made-up servers
//! (`api::demo::remote`). What goes to a server is read from the demo; what is on screen by the
//! names the page gives its parts.

use std::{path::PathBuf, sync::atomic::Ordering};

use gpui_kit::{ExternalPaths, FileDropEvent, MouseButton, point};

use super::*;
use crate::api::{
    RemoteAct, RemoteFault, RemotePriority, RemoteServerAct, RemoteStatus,
    demo::remote::{DEMO_KEY, DEMO_PASSWORD, DEMO_PRINT, DemoRemote},
};

const ADDRESS: &str = "http://192.168.1.20:8080";

/// The window, and the made-up servers behind its page.
fn far(cx: &mut TestAppContext, look: Look) -> (Win, Arc<DemoRemote>) {
    let backend = DemoBackend::without_clock(DemoOptions {
        scenario: Scenario::Normal,
        reach_none: false,
        awards: None,
        theme: ThemePref::Dark,
        ..Default::default()
    });
    let demo = backend.remote.clone();
    let mut w = open_on(cx, look, Arc::new(backend), Prefs::default(), StartOptions::default());
    w.cx.update(|window, _| window.activate_window());
    (w, demo)
}

/// `far` with the page open: the demo's last server lets us in by itself.
fn inside(cx: &mut TestAppContext, look: Look) -> (Win, Arc<DemoRemote>) {
    let (mut w, demo) = far(cx, look);
    w.page(true);
    assert!(w.drawn("rq-row-0"), "{look:?}: the list of the server that was open last");
    (w, demo)
}

impl Win {
    fn page(&mut self, open: bool) {
        self.update_model(|m, cx| m.open_remote(open, cx));
        self.frames(3);
    }

    /// `secs` of the window's clock, in small steps.
    fn pass(&mut self, secs: u64) {
        for _ in 0..secs * 4 {
            self.cx.executor().advance_clock(Duration::from_millis(250));
            self.settle();
        }
        self.frames(1);
    }

    fn told(&mut self) -> Vec<String> {
        self.read(|m| m.toaster.toasts.iter().map(|t| t.text.clone()).collect())
    }

    fn fill(&mut self, names: &[&str], text: &str) {
        let b = self.find(names);
        self.click(&b);
        self.keys("ctrl-a");
        self.type_text(text);
        self.frames(1);
    }

    /// The password box of the form: the only masked one.
    fn secret(&mut self) -> TextBox {
        let all = self.boxes_on_screen();
        all.into_iter()
            .map(|(b, _)| b)
            .find(|b| self.masked(b))
            .expect("the box of the password")
    }

    fn type_secret(&mut self, text: &str) {
        let b = self.secret();
        self.click(&b);
        self.keys("ctrl-a");
        self.type_text(text);
        self.frames(1);
    }

    fn click_with(&mut self, id: &'static str, m: Modifiers) {
        let at = self.cx.debug_bounds(id).unwrap_or_else(|| panic!("nothing drawn as {id}")).center();
        self.cx.simulate_click(at, m);
        self.settle();
    }

    fn right_click_at(&mut self, id: &'static str) {
        let at = self.cx.debug_bounds(id).unwrap_or_else(|| panic!("nothing drawn as {id}")).center();
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        self.cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        self.frames(2);
    }

    /// The names of this computer's torrents.
    fn own(&mut self) -> Vec<String> {
        self.read(|m| m.snap.as_ref().unwrap().torrents.iter().map(|t| t.name.clone()).collect())
    }
}

fn asked(d: &DemoRemote) -> usize {
    d.refreshed.load(Ordering::SeqCst)
}

fn rows(w: &mut Win) -> usize {
    (0..200).take_while(|i| w.drawn(format!("rq-row-{i}").leak())).count()
}

#[gpui_kit::test]
fn the_page_of_another_computer_takes_the_window_and_gives_it_back(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let (mut w, demo) = far(cx, look);
        let own = w.own();
        assert_eq!(asked(&demo), 0, "nothing is asked before the page is opened");
        w.page(true);
        assert!(w.drawn("remote-page") && w.drawn("rq-back") && w.drawn("rq-server"), "{look:?}");
        assert!(w.drawn("rq-row-0"), "{look:?}: signed in to the last server by itself");
        assert_eq!(w.drawn("rq-side"), look == Look::Classic);
        // The shortcuts of this computer's list rest: Ctrl+N is the server's now.
        w.keys("ctrl-,");
        assert!(!w.settings_open());
        // One press goes back; the session waits, unasked.
        w.click_at("rq-back");
        w.frames(2);
        assert!(!w.drawn("remote-page") && !w.read(|m| m.dialogs.remote_open));
        let before = asked(&demo);
        w.pass(30);
        assert_eq!(asked(&demo), before, "{look:?}: a closed page asks nothing");
        assert_eq!(w.own(), own, "{look:?}: this computer's list is as it was");
        w.page(true);
        assert!(w.drawn("rq-row-0"));
        assert!(asked(&demo) > before, "the list is asked for at once");
    }
}

#[gpui_kit::test]
fn the_list_is_asked_for_only_while_somebody_looks(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    let a = asked(&demo);
    w.pass(6);
    let b = asked(&demo);
    assert!((3..=6).contains(&(b - a)), "every second and a half: {}", b - a);
    // In the tray, minimized or behind the lock.
    w.update_model(|m, _| m.shown = false);
    w.pass(2);
    let hidden = asked(&demo);
    w.pass(20);
    assert_eq!(asked(&demo), hidden);
    w.update_model(|m, _| m.shown = true);
    w.pass(2);
    assert!(asked(&demo) > hidden, "shown again: at once");
}

#[gpui_kit::test]
fn a_server_that_falls_silent_is_asked_ever_rarer(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Classic);
    assert!(!w.drawn("rq-offline"));
    *demo.failing.lock() = Some(RemoteFault::Timeout);
    w.pass(3);
    assert!(w.drawn("rq-offline"), "it says so");
    assert!(w.drawn("rq-row-0"), "over the list as it was");
    let a = asked(&demo);
    w.pass(120);
    let tries = asked(&demo) - a;
    assert!((4..=9).contains(&tries), "2, 4, 8, 16, then every 30 seconds: {tries}");
    *demo.failing.lock() = None;
    w.click_at("rq-try-now");
    w.frames(2);
    assert!(!w.drawn("rq-offline"), "one press asks at once");
}

#[gpui_kit::test]
fn a_session_the_server_ended_leads_back_to_the_form(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    *demo.failing.lock() = Some(RemoteFault::WrongLogin);
    w.pass(3);
    assert!(w.drawn("rq-fault") && w.drawn("rq-connect"), "why, and the form to try again");
    assert!(!w.drawn("rq-row-0"));
    *demo.failing.lock() = None;
    let n = asked(&demo);
    // The page does not try that password again by itself: the server would block us.
    w.page(false);
    w.page(true);
    w.pass(5);
    assert!(w.drawn("rq-connect") && !w.drawn("rq-row-0"));
    assert_eq!(asked(&demo), n);
}

#[gpui_kit::test]
fn a_first_server_is_typed_in_and_kept(cx: &mut TestAppContext) {
    let (mut w, demo) = far(cx, Look::Tablo);
    demo.empty();
    w.page(true);
    assert!(w.drawn("rq-connect") && !w.drawn("rq-new"), "a form, no list of servers yet");
    let url = w.find(&[ADDRESS]);
    assert!(url.focused(&mut w.cx), "the address is asked for first");
    // http to the outside is warned about, https is not; the home network has a quiet word.
    w.fill(&[ADDRESS], "http://seed.example.org:8080");
    assert!(w.drawn("rq-plain"));
    w.fill(&[ADDRESS], "https://seed.example.org");
    assert!(!w.drawn("rq-plain"));
    w.fill(&["admin"], "admin");
    w.type_secret("wrong");
    w.keys("enter");
    w.frames(2);
    assert!(w.drawn("rq-fault"));
    assert!(demo.saved().is_empty(), "what did not work is not kept");
    let secret = w.secret();
    assert_eq!(secret.value(&mut w.cx), "", "the wrong one is taken out of the way");
    assert!(secret.focused(&mut w.cx));
    w.type_secret(DEMO_PASSWORD);
    assert!(!w.drawn("rq-fault"), "a new try");
    w.click_at("rq-connect");
    w.frames(3);
    assert!(w.drawn("rq-empty"), "in: this one has no torrents yet");
    let saved = demo.saved();
    assert_eq!((saved.len(), saved[0].name.as_str()), (1, "seed.example.org"));
    // The way back to it stands in the window's bar now.
    w.click_at("rq-back");
    w.frames(2);
    w.click_at("tb-remote");
    w.frames(3);
    assert!(w.drawn("remote-page"));
}

#[gpui_kit::test]
fn a_certificate_nobody_vouches_for_is_asked_about(cx: &mut TestAppContext) {
    let (mut w, demo) = far(cx, Look::Classic);
    demo.empty();
    w.page(true);
    w.fill(&[ADDRESS], "https://untrusted.example");
    w.fill(&["admin"], "admin");
    w.type_secret(DEMO_PASSWORD);
    w.keys("enter");
    w.frames(3);
    assert!(w.drawn("rq-cert") && !w.drawn("rq-connect"));
    // Enter is no answer to it.
    w.keys("enter");
    w.frames(2);
    assert!(w.drawn("rq-cert") && demo.saved().is_empty());
    w.click_at("rq-cert-no");
    w.frames(2);
    assert!(!w.drawn("rq-cert") && w.drawn("rq-connect") && demo.saved().is_empty());
    w.click_at("rq-connect");
    w.frames(3);
    w.click_at("rq-cert-yes");
    w.frames(3);
    assert!(w.drawn("rq-empty"), "in");
    assert_eq!(demo.saved()[0].pinned.as_deref(), Some(DEMO_PRINT), "that very certificate");
    // Next time it is known; another one in its place is asked about anew.
    demo.pin("00");
    w.page(false);
    drop(crate::api::RemoteApi::disconnect(&*demo));
    w.page(true);
    assert!(w.drawn("rq-cert"), "it changed: asked again, not let in");
}

#[gpui_kit::test]
fn an_api_key_signs_in_too(cx: &mut TestAppContext) {
    let (mut w, demo) = far(cx, Look::Tablo);
    demo.empty();
    w.page(true);
    w.fill(&[ADDRESS], "https://seed.example.org");
    w.click_at("rq-by-key");
    w.frames(2);
    assert!(!w.placeholders().contains(&"admin".to_owned()), "no user name beside a key");
    w.type_secret("qbt_other");
    w.keys("enter");
    w.frames(2);
    assert!(w.drawn("rq-fault"));
    // Pasted with a space around it.
    w.type_secret(&format!(" {DEMO_KEY} "));
    w.keys("enter");
    w.frames(3);
    assert!(w.drawn("rq-empty"));
}

#[gpui_kit::test]
fn the_picked_torrents_are_stopped_started_and_removed(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let (mut w, demo) = inside(cx, look);
        let own = w.own();
        w.click_at("rq-row-0");
        w.frames(2);
        assert!(w.drawn("rq-details"), "{look:?}: its details open");
        let first = demo.find("debian-13.2.0-amd64-DVD-1.iso").unwrap();
        w.keys("space");
        w.frames(2);
        let last = demo.acts.lock().last().cloned().unwrap();
        assert_eq!(last, (vec![first.hash.clone()], RemoteAct::Stop), "{look:?}");
        assert!(demo.find(&first.name).unwrap().status.stopped());
        w.keys("space");
        w.frames(2);
        assert_eq!(demo.acts.lock().last().unwrap().1, RemoteAct::Start, "{look:?}");
        // Shift and the arrows pick more; the button acts on them all.
        w.keys("shift-down shift-down");
        w.click_at("rq-stop");
        w.frames(2);
        assert_eq!(demo.acts.lock().last().unwrap().0.len(), 3, "{look:?}");
        // Ctrl and a click take one out.
        let ctrl = w.cx.update(|_, cx| Modifiers::secondary_key(cx));
        w.click_with("rq-row-1", ctrl);
        // Delete asks first; Esc is no.
        let n = demo.acts.lock().len();
        w.keys("delete");
        w.frames(2);
        assert!(w.drawn("rq-remove-ok"), "{look:?}");
        w.keys("escape");
        w.frames(2);
        assert!(!w.drawn("rq-remove-ok") && w.drawn("remote-page"), "{look:?}: only the question");
        assert_eq!(demo.acts.lock().len(), n);
        // With the files: only after the box was ticked.
        w.keys("delete");
        w.frames(2);
        w.click_at("rq-remove-files");
        w.frames(1);
        w.click_at("rq-remove-ok");
        w.frames(3);
        let (which, act) = demo.acts.lock().last().cloned().unwrap();
        assert_eq!((which.len(), act), (2, RemoteAct::Remove { files: true }), "{look:?}");
        assert!(demo.find(&first.name).is_none());
        assert_eq!(rows(&mut w), 11, "{look:?}");
        assert_eq!(w.own(), own, "{look:?}: nothing of this computer's");
    }
}

#[gpui_kit::test]
fn what_the_filters_hide_is_not_acted_on(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    w.click_at("rq-row-0");
    w.keys("ctrl-a");
    // «Stopped» shows two of them.
    w.click_at("rq-state-4");
    w.frames(3);
    assert_eq!(rows(&mut w), 2);
    w.click_at("rq-start");
    w.frames(2);
    let (which, act) = demo.acts.lock().last().cloned().unwrap();
    assert_eq!((which.len(), act), (2, RemoteAct::Start), "the hidden ones are let go");
    // The search; nothing found says so and offers the whole list.
    w.click_at("rq-state-0");
    w.keys("ctrl-f");
    w.type_text("sintel");
    w.frames(3);
    assert_eq!(rows(&mut w), 1);
    w.type_text("xx");
    w.frames(3);
    assert!(w.drawn("rq-empty"));
    w.click_at("rq-show-all");
    w.frames(3);
    assert_eq!(rows(&mut w), 13);
    // A heading sorts, a second press turns it round.
    w.click_at("rq-col-Name");
    w.click_at("rq-col-Name");
    w.frames(3);
    w.click_at("rq-row-0");
    w.keys("space");
    w.frames(2);
    let hash = demo.acts.lock().last().unwrap().0[0].clone();
    assert_eq!(demo.find("Tears of Steel (2012)").unwrap().hash, hash, "from the end of the alphabet");
}

#[gpui_kit::test]
fn links_and_files_go_to_the_server(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Classic);
    let own = w.own();
    let magnet = "magnet:?xt=urn:btih:00000000000000000000000000000000000000aa&dn=Sent+from+here";
    w.clip(magnet);
    w.keys("ctrl-v");
    w.frames(3);
    assert!(w.drawn("rq-add-ok"), "a pasted link opens «Add»");
    // A .torrent dropped on the page joins it; it never opens this computer's own dialog.
    let at = point(px(600.), px(400.));
    let drop = |w: &mut Win, file: &str| {
        let paths = ExternalPaths([PathBuf::from(file)].into_iter().collect());
        // GPUI hears no drop while the last thing it had was a key.
        w.cx.simulate_mouse_move(at, None, Modifiers::default());
        w.cx.simulate_event(FileDropEvent::Entered { position: at, paths });
        w.frames(1);
        w.cx.simulate_event(FileDropEvent::Pending { position: at });
        w.settle();
        w.cx.simulate_event(FileDropEvent::Submit { position: at });
        w.frames(3);
    };
    drop(&mut w, "D:\\new\\dropped.torrent");
    assert!(w.read(|m| m.adding.gate.is_none() && m.adding.inbox.is_empty()));
    // A folder of the server, tags, paused.
    w.fill(&["The server's own folder"], "/srv/other");
    w.fill(&["e.g. linux, iso"], "new, iso");
    w.click_at("rq-add-stopped");
    w.click_at("rq-add-ok");
    w.frames(3);
    assert!(!w.drawn("rq-add-ok"), "sent: it closes");
    let sent = demo.added.lock().last().cloned().unwrap();
    assert_eq!(sent.links, [magnet]);
    assert_eq!(sent.files, [PathBuf::from("D:\\new\\dropped.torrent")]);
    assert_eq!(sent.save_path.as_deref(), Some("/srv/other"));
    assert_eq!(sent.tags, ["new", "iso"]);
    assert!(sent.stopped);
    assert_eq!(demo.find("Sent from here").unwrap().status, RemoteStatus::Stopped);
    assert_eq!(w.own(), own, "this computer adds nothing");
    // Anything but a .torrent is refused in words.
    drop(&mut w, "D:\\new\\film.mkv");
    assert!(!w.drawn("rq-add-ok"));
    assert!(w.told().iter().any(|t| t.contains(".torrent")), "{:?}", w.told());
    // Words that are no link are said, and nothing is sent.
    let n = demo.added.lock().len();
    w.click_at("rq-add");
    w.frames(3);
    w.type_text("just words");
    w.click_at("rq-add-ok");
    w.frames(2);
    assert!(w.drawn("rq-add-ok"));
    assert_eq!(demo.added.lock().len(), n);
}

#[gpui_kit::test]
fn a_refused_add_stays_open_with_what_was_typed(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    w.keys("ctrl-v");
    w.click_at("rq-add");
    w.frames(3);
    w.type_text("magnet:?xt=urn:btih:00000000000000000000000000000000000000bb");
    *demo.failing.lock() = Some(RemoteFault::NothingAdded);
    w.click_at("rq-add-ok");
    w.frames(2);
    assert!(w.drawn("rq-add-ok"), "still here, with why");
    *demo.failing.lock() = None;
    w.click_at("rq-add-ok");
    w.frames(3);
    assert!(!w.drawn("rq-add-ok"));
    assert_eq!(demo.added.lock().len(), 2);
}

#[gpui_kit::test]
fn limits_categories_and_tags_through_the_menus(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    // The server's own limits, from the foot of the page.
    w.click_at("rq-limits");
    w.keys("down enter");
    w.frames(3);
    let down = w.find(&["no limit"]);
    // The last one made is «Upload»; the first box has the focus.
    assert!(!down.focused(&mut w.cx));
    w.type_text("2048");
    w.keys("enter");
    w.frames(3);
    let up = 20 * 1024 * 1024;
    assert_eq!(demo.server_acts.lock().last(), Some(&RemoteServerAct::Limits { down: 2048 * 1024, up }));
    // A row's menu: Pause, Force start, Category ▸, Tags ▸, Speed limits….
    w.right_click_at("rq-row-1");
    w.keys("down down down down down enter");
    w.frames(3);
    w.type_text("oops");
    w.keys("enter");
    w.frames(1);
    assert!(w.drawn("rq-ask-ok"), "not a number: nothing goes");
    w.keys("ctrl-a");
    w.type_text("100");
    w.click_at("rq-ask-ok");
    w.frames(3);
    let hash = demo.find("Sintel (2010) 4K").unwrap().hash.clone();
    let last = |d: &DemoRemote| d.acts.lock().last().cloned().unwrap();
    assert_eq!(last(&demo), (vec![hash.clone()], RemoteAct::Limits { down: 100 * 1024, up: 0 }));
    // The menu key opens the same menu; the keys are back in the list after a dialog.
    w.keys("shift-f10");
    w.frames(2);
    w.keys("down down down right down enter");
    w.frames(3);
    assert!(matches!(last(&demo).1, RemoteAct::Category(_)), "{:?}", last(&demo));
}

#[gpui_kit::test]
fn a_file_of_the_server_gets_its_priority(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Classic);
    w.click_at("rq-row-0");
    w.pass(1);
    w.click_at("rq-tab-1");
    w.pass(1);
    assert!(w.drawn("rq-prio-0"));
    w.click_at("rq-prio-0");
    w.frames(2);
    // Highest, High, Normal, Don't download.
    w.keys("down down enter");
    w.frames(3);
    let act = demo.acts.lock().last().cloned().unwrap().1;
    assert_eq!(act, RemoteAct::Files { files: vec![0], priority: RemotePriority::High });
}

#[gpui_kit::test]
fn a_server_with_thousands_draws_only_what_is_in_sight(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    demo.fill(6000);
    w.pass(3);
    let n = rows(&mut w);
    assert!((10..60).contains(&n), "{n} rows drawn of 6013");
    w.click_at("rq-row-0");
    w.keys("end");
    w.frames(3);
    assert!(w.drawn("rq-row-6012") && !w.drawn("rq-row-0"));
}

#[gpui_kit::test]
fn leaving_a_server_is_remembered_and_forgetting_one_asks(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    // Seedbox, NAS, Servers and sign-in…, Main server, Disconnect.
    w.click_at("rq-server");
    w.keys("down down down down down enter");
    w.frames(3);
    assert!(w.drawn("rq-connect") && !w.drawn("rq-server"));
    w.page(false);
    w.page(true);
    assert!(w.drawn("rq-connect") && !w.drawn("rq-row-0"), "left: not signed in again by itself");
    w.click_at("rq-forget");
    w.frames(2);
    assert_eq!(demo.saved().len(), 2, "asked first");
    w.keys("enter");
    w.frames(3);
    assert_eq!(demo.saved().len(), 1);
    // The other server, by its row.
    w.click_at("rq-saved-0");
    w.click_at("rq-connect");
    w.frames(3);
    assert!(w.drawn("rq-row-0"));
}

#[gpui_kit::test]
fn giving_up_another_server_keeps_the_open_one(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Classic);
    // Seedbox, NAS, Servers and sign-in….
    w.click_at("rq-server");
    w.keys("down down down enter");
    w.frames(3);
    w.click_at("rq-new");
    w.frames(2);
    w.fill(&[ADDRESS], "https://slow.example");
    w.type_secret(DEMO_PASSWORD);
    w.click_at("rq-connect");
    w.frames(2);
    assert!(w.drawn("rq-connect-cancel") && !w.drawn("rq-connect"));
    w.click_at("rq-connect-cancel");
    w.frames(2);
    assert!(w.drawn("rq-connect") && w.drawn("rq-server"), "the form as it was typed, still in the first one");
    let before = asked(&demo);
    w.keys("escape");
    w.frames(3);
    assert!(w.drawn("rq-row-0") && asked(&demo) > before);
    assert_eq!(demo.saved().len(), 2);
}

// ---- the main server (issue #224) --------------------------------------------------------------

const MAGNET_A: &str = "magnet:?xt=urn:btih:00000000000000000000000000000000000000a1&dn=From+the+browser";
const MAGNET_B: &str = "magnet:?xt=urn:btih:00000000000000000000000000000000000000b2&dn=The+second";

/// A start with the demo's Seedbox as the main server.
fn on_main(cx: &mut TestAppContext, look: Look, prefs: Prefs, set: impl FnOnce(&DemoRemote)) -> (Win, Arc<DemoRemote>) {
    let backend = DemoBackend::without_clock(DemoOptions {
        scenario: Scenario::Normal,
        reach_none: false,
        awards: None,
        theme: ThemePref::Dark,
        ..Default::default()
    });
    let demo = backend.remote.clone();
    crate::api::RemoteApi::set_main(&*demo, Some("demo-box".into())).unwrap();
    set(&demo);
    let mut w = open_on(cx, look, Arc::new(backend), prefs, StartOptions::default());
    w.cx.update(|window, _| window.activate_window());
    w.frames(3);
    (w, demo)
}

impl Win {
    fn opened_outside(&mut self, items: &[&str]) {
        let items: Vec<String> = items.iter().map(|s| (*s).to_owned()).collect();
        self.update_model(|m, cx| m.opened_with(&items, cx));
        self.frames(3);
    }

    /// Nothing is on its way to this computer's list.
    fn nothing_here(&mut self) -> bool {
        self.read(|m| m.adding.gate.is_none() && m.adding.inbox.is_empty() && m.adding.sought.is_empty() && m.adding.under_way.is_empty())
    }
}

#[gpui_kit::test]
fn with_a_main_server_the_window_opens_on_it_and_links_of_the_system_go_there(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let (mut w, demo) = on_main(cx, look, Prefs::default(), |_| {});
        let own = w.own();
        assert!(w.drawn("remote-page") && w.drawn("rq-row-0"), "{look:?}: signed in at the start");
        w.opened_outside(&[MAGNET_A, "D:\\new\\opened.torrent"]);
        assert!(w.drawn("rq-add-ok") && w.nothing_here(), "{look:?}: the server's dialog, not this computer's");
        // A second one joins it.
        w.opened_outside(&[MAGNET_B]);
        w.click_at("rq-add-ok");
        w.frames(3);
        assert!(!w.drawn("rq-add-ok"));
        let sent = demo.added.lock().last().cloned().unwrap();
        assert_eq!(sent.links, [MAGNET_A, MAGNET_B], "{look:?}");
        assert_eq!(sent.files, [PathBuf::from("D:\\new\\opened.torrent")]);
        // The same from this computer's own list: a paste, the button, a drop, a torrent from Search.
        w.click_at("rq-back");
        w.frames(3);
        w.clip(MAGNET_A);
        w.keys("ctrl-v");
        w.frames(3);
        assert!(w.drawn("rq-add-ok") && w.nothing_here(), "{look:?}: pasted");
        w.keys("escape");
        w.frames(2);
        assert!(!w.drawn("rq-add-ok"));
        w.keys("ctrl-n");
        w.frames(3);
        assert!(w.drawn("rq-add-ok") && w.nothing_here(), "{look:?}: the button");
        w.click_at("rq-add-cancel");
        w.frames(2);
        w.update_model(|m, cx| {
            let source = crate::api::Source::Magnet(MAGNET_B.into());
            crate::views::dialogs::quick::add_now(m, vec![source], cx)
        });
        w.frames(3);
        assert!(w.drawn("rq-add-ok") && w.nothing_here(), "{look:?}: at once, without a dialog");
        w.keys("escape");
        w.frames(2);
        assert_eq!(demo.added.lock().len(), 1);
        assert_eq!(w.own(), own, "{look:?}: this computer adds nothing");
    }
}

#[gpui_kit::test]
fn files_dropped_on_this_computers_list_go_to_the_main_server(cx: &mut TestAppContext) {
    let (mut w, _) = on_main(cx, Look::Tablo, air_on(), |_| {});
    w.page(false);
    // Over the right half, which is Air's while there is no main server.
    let at = point(px(1100.), px(400.));
    let paths = ExternalPaths([PathBuf::from("D:\\new\\dropped.torrent")].into_iter().collect());
    w.cx.simulate_mouse_move(at, None, Modifiers::default());
    w.cx.simulate_event(FileDropEvent::Entered { position: at, paths });
    w.frames(1);
    w.cx.simulate_event(FileDropEvent::Pending { position: at });
    w.settle();
    w.cx.simulate_event(FileDropEvent::Submit { position: at });
    w.frames(3);
    assert!(w.drawn("rq-add-ok") && w.nothing_here());
}

#[gpui_kit::test]
fn what_could_not_be_sent_is_still_there_when_the_server_is_back(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let away = RemoteFault::Unreachable("connection refused".into());
        let (mut w, demo) = on_main(cx, look, Prefs::default(), |d| *d.failing.lock() = Some(away.clone()));
        let own = w.own();
        assert!(w.drawn("rq-fault") && w.drawn("rq-connect"), "{look:?}: it says so, with a way to try again");
        w.opened_outside(&[MAGNET_A, "D:\\new\\opened.torrent"]);
        w.fill(&["The server's own folder"], "/srv/other");
        w.click_at("rq-add-ok");
        w.frames(3);
        assert!(w.drawn("rq-add-ok") && w.drawn("rq-add-fault"), "{look:?}: here, with why");
        assert!(w.nothing_here() && w.own() == own, "{look:?}: never to this computer by itself");
        // Given up on while it was being sent, it comes back too: here the answer is there at once, so
        // the lock takes its place.
        w.update_model(|m, cx| crate::views::session_ctl::set_locked(m, true, cx));
        w.frames(2);
        assert!(!w.drawn("rq-add-ok") && !w.drawn("remote-page"), "{look:?}: nothing shows over the lock");
        w.opened_outside(&[MAGNET_B]);
        w.update_model(|m, cx| crate::views::session_ctl::set_locked(m, false, cx));
        w.frames(3);
        assert!(w.drawn("rq-add-ok") && w.drawn("remote-page"), "{look:?}");
        *demo.failing.lock() = None;
        w.click_at("rq-add-ok");
        w.frames(3);
        assert!(!w.drawn("rq-add-ok"));
        let sent = demo.added.lock().last().cloned().unwrap();
        assert_eq!(sent.links, [MAGNET_A, MAGNET_B], "{look:?}");
        assert_eq!(sent.files, [PathBuf::from("D:\\new\\opened.torrent")]);
        assert_eq!(sent.save_path.as_deref(), Some("/srv/other"), "{look:?}: and what was typed");
    }
}

#[gpui_kit::test]
fn a_main_server_that_wants_its_password_gets_it_and_then_the_links(cx: &mut TestAppContext) {
    let (mut w, demo) = on_main(cx, Look::Tablo, Prefs::default(), |d| *d.failing.lock() = Some(RemoteFault::WrongLogin));
    w.page(false);
    w.opened_outside(&[MAGNET_A]);
    w.click_at("rq-add-ok");
    w.frames(3);
    w.click_at("rq-add-sign-in");
    w.frames(3);
    assert!(w.drawn("remote-page") && w.drawn("rq-connect") && !w.drawn("rq-add-ok"));
    assert!(w.drawn("rq-unsent"), "what waits is said");
    *demo.failing.lock() = None;
    w.type_secret(DEMO_PASSWORD);
    w.click_at("rq-connect");
    w.frames(4);
    assert!(w.drawn("rq-add-ok"), "signed in: it comes back by itself");
    w.click_at("rq-add-ok");
    w.frames(3);
    assert_eq!(demo.added.lock().last().unwrap().links, [MAGNET_A]);
    assert!(!w.drawn("rq-unsent") && w.nothing_here());
}

#[gpui_kit::test]
fn this_computer_is_chosen_for_once(cx: &mut TestAppContext) {
    let (mut w, demo) = on_main(cx, Look::Classic, Prefs::default(), |_| {});
    w.opened_outside(&[MAGNET_A]);
    w.click_at("rq-add-here");
    w.frames(3);
    let here = |m: &AppModel| m.adding.gate.as_ref().and_then(|g| g.source.clone());
    assert_eq!(w.read(here), Some(crate::api::Source::Magnet(MAGNET_A.into())), "this computer's own dialog");
    assert!(!w.drawn("rq-add-ok"));
    // What is opened meanwhile is not taken along: it is the server's, after this one.
    w.opened_outside(&[MAGNET_B]);
    assert!(w.read(|m| m.adding.inbox.is_empty()) && !w.drawn("rq-add-ok"));
    w.update_model(|m, cx| m.open_gate(None, cx));
    w.frames(3);
    assert!(w.drawn("rq-add-ok") && w.nothing_here());
    w.click_at("rq-add-ok");
    w.frames(3);
    assert_eq!(demo.added.lock().last().unwrap().links, [MAGNET_B]);
}

#[gpui_kit::test]
fn a_link_to_a_plain_file_is_offered_to_this_computer(cx: &mut TestAppContext) {
    let (mut w, demo) = on_main(cx, Look::Tablo, Prefs::default(), |_| {});
    let iso = "https://releases.example.org/some.iso";
    w.opened_outside(&[iso, MAGNET_A]);
    assert!(w.drawn("rq-add-plain"));
    w.click_at("rq-plain-here");
    w.frames(3);
    let here = |m: &AppModel| m.adding.gate.as_ref().and_then(|g| g.source.clone());
    assert_eq!(w.read(here), Some(crate::api::Source::Url(iso.into())));
    w.update_model(|m, cx| m.open_gate(None, cx));
    w.frames(3);
    assert!(w.drawn("rq-add-ok") && !w.drawn("rq-add-plain"), "the magnet is still asked about");
    w.click_at("rq-add-ok");
    w.frames(3);
    assert_eq!(demo.added.lock().last().unwrap().links, [MAGNET_A]);
}

/// Issue #226: somebody's sign-in never goes to another computer, and its link not without it.
#[gpui_kit::test]
fn a_copied_request_stays_on_this_computer(cx: &mut TestAppContext) {
    let (mut w, demo) = on_main(cx, Look::Tablo, Prefs::default(), |_| {});
    let before = demo.added.lock().len();
    w.clip("curl 'https://members.example.org/a.iso' -b 'sid=geheim'");
    w.keys("ctrl-v");
    w.frames(3);
    let here = |m: &AppModel| m.adding.gate.as_ref().and_then(|g| g.source.clone());
    assert!(matches!(w.read(here), Some(crate::api::Source::Signed(_))), "this computer's own dialog");
    assert!(!w.drawn("rq-add-ok"));
    assert_eq!(demo.added.lock().len(), before);
}

#[gpui_kit::test]
fn the_main_server_is_chosen_on_its_form_and_goes_with_it(cx: &mut TestAppContext) {
    let (mut w, demo) = inside(cx, Look::Tablo);
    let main = |d: &DemoRemote| crate::api::RemoteApi::main(d).map(|s| s.name);
    // Seedbox, NAS, Servers and sign-in….
    w.click_at("rq-server");
    w.keys("down down down enter");
    w.frames(3);
    assert_eq!(main(&demo), None, "off until it is asked for");
    w.click_at("rq-main");
    w.frames(2);
    assert_eq!(main(&demo).as_deref(), Some("Seedbox"));
    w.fill(&["From the address"], "Box");
    w.click_at("rq-save");
    w.frames(3);
    assert_eq!(w.read(|m| m.main.server.as_ref().map(|s| s.name.clone())).as_deref(), Some("Box"), "another name keeps it");
    w.click_at("rq-forget");
    w.frames(2);
    w.keys("enter");
    w.frames(3);
    assert_eq!((main(&demo), w.read(|m| m.main.server.is_none())), (None, true), "gone with the server");
    w.page(false);
    w.opened_outside(&[MAGNET_A]);
    assert!(w.read(|m| m.adding.gate.is_some()) && !w.drawn("rq-add-ok"));
}

#[gpui_kit::test]
fn without_a_main_server_nothing_is_different(cx: &mut TestAppContext) {
    let (mut w, demo) = far(cx, Look::Tablo);
    w.frames(3);
    assert!(!w.drawn("remote-page"), "a saved server alone opens nothing");
    w.opened_outside(&[MAGNET_A]);
    assert!(w.read(|m| m.adding.gate.is_some()) && !w.drawn("rq-add-ok"));
    w.update_model(|m, cx| m.open_gate(None, cx));
    w.page(true);
    // Even while the page is open: what the system opens is this computer's.
    w.opened_outside(&[MAGNET_A]);
    assert!(w.read(|m| m.adding.gate.is_some()) && !w.drawn("rq-add-ok"));
    w.update_model(|m, cx| m.open_gate(None, cx));
    w.frames(2);
    w.click_at("rq-add");
    w.frames(3);
    assert!(w.drawn("rq-add-ok") && !w.drawn("rq-add-here"));
    assert!(demo.added.lock().is_empty());
}

#[gpui_kit::test]
fn a_locked_start_opens_the_main_server_after_the_password(cx: &mut TestAppContext) {
    let prefs = Prefs { locked: true, ..Prefs::default() };
    let (mut w, demo) = on_main(cx, Look::Tablo, prefs, |_| {});
    if w.read(|m| m.win.locked) {
        assert!(!w.drawn("remote-page") && asked(&demo) == 0);
        w.update_model(|m, cx| crate::views::session_ctl::set_locked(m, false, cx));
        w.frames(3);
    }
    assert!(w.drawn("remote-page") && w.drawn("rq-row-0"));
}

/// The page is open for good: an update by itself and the tray, which lets the window go, must not
/// wait for it, and the next BoltTorrent gets what was not sent.
#[gpui_kit::test]
fn the_main_servers_page_holds_nothing_up_and_what_waits_is_handed_over(cx: &mut TestAppContext) {
    let (mut w, _) = on_main(cx, Look::Tablo, Prefs::default(), |_| {});
    assert!(w.read(|m| !m.holds_the_window() && !m.open_over_main()));
    w.click_at("rq-row-0");
    w.keys("delete");
    w.frames(2);
    assert!(w.read(|m| m.holds_the_window()), "a question is open on it");
    w.keys("escape");
    w.opened_outside(&[MAGNET_A]);
    assert!(w.read(|m| m.holds_the_window() && m.open_over_main()));
    let note = w.read(|m| m.open_now());
    assert_eq!((note.adding.len(), note.to_server.len(), note.main_page), (0, 1, Some(true)));
    w.update_model(|m, cx| m.close_server_add(cx));
    w.update_model(|m, cx| m.reopen(note, cx));
    w.frames(3);
    assert!(w.drawn("rq-add-ok") && w.nothing_here(), "asked about again, for the server");
}

#[gpui_kit::test]
fn the_main_servers_page_comes_back_out_of_the_tray(cx: &mut TestAppContext) {
    let mut w = super::add_window::with_windows(cx, Look::Tablo);
    w.update_model(|m, cx| {
        m.set_main_server(Some("demo-box".into()), cx);
        m.open_remote(true, cx);
    });
    w.frames(3);
    assert!(w.drawn("rq-row-0"));
    let mut w = w.through_the_tray();
    assert!(w.drawn("remote-page") && w.drawn("rq-row-0"), "the same page, still signed in");
    w.keys("down");
    w.frames(2);
    assert!(w.drawn("rq-details"), "the keys are the list's");
    // A link that comes while it is there again finds its dialog.
    w.opened_outside(&[MAGNET_A]);
    assert!(w.drawn("rq-add-ok"));
}

/// A link starts the program while the server is away: the page under the dialog fails to sign in, and its
/// form does not take the keys.
#[gpui_kit::test]
fn the_page_under_the_dialog_leaves_it_the_keys(cx: &mut TestAppContext) {
    let (mut w, demo) = on_main(cx, Look::Tablo, Prefs::default(), |d| *d.failing.lock() = Some(RemoteFault::Timeout));
    w.page(false);
    w.update_model(|m, cx| {
        m.open_remote(true, cx);
        m.opened_with(&[MAGNET_A.to_owned()], cx);
    });
    w.frames(4);
    assert!(w.drawn("rq-fault") && w.drawn("rq-add-ok"));
    w.keys("ctrl-enter");
    w.frames(3);
    assert!(w.drawn("rq-add-fault"), "the keys are the dialog's");
    assert_eq!(demo.added.lock().len(), 1);
    *demo.failing.lock() = None;
    w.keys("ctrl-enter");
    w.frames(3);
    assert!(!w.drawn("rq-add-ok"), "and it is sent with the same keys");
}

// ---- what a review of the main server found ----------------------------------------------------

impl DemoRemote {
    /// From now on what is added is answered only when `let_go` says so.
    fn hold(&self) {
        *self.held.lock() = Some(Vec::new());
    }

    /// The first answer that waits goes out.
    fn let_go(&self) {
        let go = self.held.lock().as_mut().expect("nothing is held").remove(0);
        let _ = go.send(());
    }
}

impl Win {
    fn locked(&mut self, on: bool) {
        self.update_model(|m, cx| crate::views::session_ctl::set_locked(m, on, cx));
        self.frames(3);
    }

    /// The answer that waits comes.
    fn answered(&mut self, demo: &DemoRemote) {
        demo.let_go();
        self.settle();
        self.frames(3);
    }

    fn in_dialog(&mut self) -> Vec<String> {
        self.read(|m| m.dialogs.server_add.iter().flat_map(|a| a.items.iter().map(|s| s.key().to_owned())).collect())
    }

    /// All that is meant for the main server and not known to be there.
    fn for_main(&mut self) -> Vec<String> {
        self.read(|m| m.for_main().iter().map(|(_, s)| s.key().to_owned()).collect())
    }
}

#[gpui_kit::test]
fn what_the_server_took_under_the_lock_is_not_asked_about_again(cx: &mut TestAppContext) {
    let (mut w, demo) = on_main(cx, Look::Tablo, Prefs::default(), |_| {});
    demo.hold();
    w.opened_outside(&[MAGNET_A]);
    w.click_at("rq-add-ok");
    w.frames(2);
    w.locked(true);
    w.answered(&demo);
    w.locked(false);
    assert!(!w.drawn("rq-add-ok"), "it is there already");
    assert!(w.for_main().is_empty());
    assert_eq!(demo.added.lock().len(), 1);
}

#[gpui_kit::test]
fn quitting_under_the_lock_asks_about_a_link_for_the_main_server(cx: &mut TestAppContext) {
    use crate::{model_gate::TOLD, views::session_ctl};
    let (mut w, _) = on_main(cx, Look::Tablo, Prefs::default(), |_| {});
    super::lock(&mut w);
    w.opened_outside(&[MAGNET_A]);
    w.update_model(session_ctl::ask_exit);
    // Nothing else is there to ask about.
    w.update_model(|m, cx| {
        m.save_app_settings("", |a| a.behaviour.confirm_exit = false, cx);
    });
    w.locked(false);
    assert!(w.drawn("confirm-ok") && w.drawn("rq-add-ok"), "asked, over the dialog with the link");
    TOLD.take();
    w.update_model(|m, _| crate::views::dialogs::quick::tell_let_go(m));
    let told = TOLD.take();
    assert!(told.len() == 1 && told[0].contains("Seedbox") && told[0].contains("1 torrent "), "{told:?}");
    w.click_at("confirm-cancel");
    w.frames(3);
    assert_eq!(w.in_dialog(), [MAGNET_A]);
}

/// A tracker may name the page that gives the torrent after the film in it: the ending is only a guess.
#[gpui_kit::test]
fn a_link_that_looks_like_a_plain_file_can_be_sent(cx: &mut TestAppContext) {
    let link = "https://tracker.example/download/77/Some.Show.S01.mkv";
    for main in [true, false] {
        let (mut w, demo) = if main { on_main(cx, Look::Tablo, Prefs::default(), |_| {}) } else { inside(cx, Look::Tablo) };
        w.clip(link);
        w.keys("ctrl-v");
        w.frames(3);
        assert!(w.drawn("rq-add-plain") && w.drawn("rq-plain-here"), "still said, with the way out");
        w.click_at("rq-add-ok");
        w.frames(3);
        assert!(!w.drawn("rq-add-ok"), "main: {main}");
        assert_eq!(demo.added.lock().last().unwrap().links, [link]);
    }
}

#[gpui_kit::test]
fn the_answer_of_one_server_leaves_the_dialog_of_another_alone(cx: &mut TestAppContext) {
    let (mut w, demo) = far(cx, Look::Tablo);
    let servers = crate::api::RemoteApi::servers(&*demo).0;
    let ask = |w: &mut Win, i: usize, link: &str| {
        let (server, source) = (servers[i].clone(), crate::api::Source::Magnet(link.into()));
        w.update_model(|m, cx| m.add_to_server(server, Kind::Intake, vec![source], None, cx));
        w.frames(3);
    };
    demo.hold();
    *demo.failing.lock() = Some(RemoteFault::NothingAdded);
    ask(&mut w, 0, MAGNET_A);
    w.click_at("rq-add-ok");
    w.frames(2);
    w.click_at("rq-add-cancel");
    w.frames(3);
    *demo.failing.lock() = None;
    ask(&mut w, 1, MAGNET_B);
    w.click_at("rq-add-ok");
    w.frames(2);
    let before = w.told().len();
    w.answered(&demo);
    assert!(!w.drawn("rq-add-fault"), "the fault is the other server's");
    assert_eq!(w.told().len(), before + 1, "a note says it");
    w.click_at("rq-add-ok");
    w.frames(2);
    assert_eq!(demo.added.lock().len(), 2, "this one is still on its way: not sent twice");
    w.answered(&demo);
    assert!(!w.drawn("rq-add-ok"));
}

#[gpui_kit::test]
fn a_plain_file_is_downloaded_here_whatever_tab_was_open(cx: &mut TestAppContext) {
    let (mut w, _) = on_main(cx, Look::Tablo, air_on(), |_| {});
    w.update_model(|m, cx| m.set_mode(Kind::Air, cx));
    w.opened_outside(&["https://releases.example.org/some.iso"]);
    assert_eq!(w.read(|m| m.dialogs.server_add.as_ref().map(|a| a.kind)), Some(Kind::Air));
    w.click_at("rq-plain-here");
    w.frames(3);
    assert_eq!(w.read(|m| m.adding.gate.as_ref().map(|g| g.kind)), Some(Kind::Intake), "Air cannot take it");
}

#[gpui_kit::test]
fn what_waits_for_a_sign_in_comes_back_when_the_page_is_closed(cx: &mut TestAppContext) {
    for by_key in [false, true] {
        let (mut w, _) = on_main(cx, Look::Tablo, Prefs::default(), |d| *d.failing.lock() = Some(RemoteFault::WrongLogin));
        w.opened_outside(&[MAGNET_A]);
        w.click_at("rq-add-ok");
        w.frames(3);
        w.click_at("rq-add-sign-in");
        w.frames(3);
        assert!(w.drawn("rq-unsent") && !w.drawn("rq-add-ok"));
        if by_key {
            w.update_model(|m, cx| assert!(m.close_top_dialog(cx)));
        } else {
            w.click_at("rq-back");
        }
        w.frames(3);
        assert!(w.drawn("rq-add-ok") && !w.drawn("remote-page"));
        assert_eq!(w.in_dialog(), [MAGNET_A]);
        // Given up, nothing of it holds an update back.
        w.click_at("rq-add-cancel");
        w.frames(3);
        assert!(w.for_main().is_empty() && w.read(|m| m.main.unsent.is_empty() && !m.open_over_main()));
    }
}

/// This computer's dialog stands in a window of its own when a main server is chosen: what is added in the
/// main window goes there, what is dropped on that dialog stays in it.
#[gpui_kit::test]
fn a_dialog_in_its_own_window_keeps_nothing_from_the_main_server(cx: &mut TestAppContext) {
    let mut w = super::add_window::with_windows(cx, Look::Tablo);
    w.work_elsewhere();
    w.launched(&[MAGNET_A]);
    assert!(w.read(|m| m.adding.gate.is_some() && m.adding.apart));
    w.update_model(|m, cx| m.set_main_server(Some("demo-box".into()), cx));
    w.update_model(|m, cx| {
        let found = crate::api::Source::Magnet(MAGNET_B.into());
        crate::views::dialogs::quick::add_now(m, vec![found], cx)
    });
    w.frames(3);
    assert_eq!(w.in_dialog(), [MAGNET_B]);
    assert!(w.read(|m| m.adding.sought.is_empty() && m.adding.inbox.is_empty()), "not to this computer");
    w.update_model(|m, cx| m.take_here(&["D:\\new\\dropped.torrent".to_owned()], cx));
    assert_eq!(w.in_dialog(), [MAGNET_B]);
    assert_eq!(w.read(|m| m.adding.inbox.len()), 1);
}

/// One link through all that can come between: it is in one place at every moment, and is sent once.
#[gpui_kit::test]
fn a_link_for_the_main_server_is_never_lost_and_never_sent_twice(cx: &mut TestAppContext) {
    use crate::model_gate::TOLD;
    for look in [Look::Tablo, Look::Classic] {
        let (mut w, demo) = on_main(cx, look, Prefs::default(), |_| {});
        let places = |w: &mut Win| {
            let (unsent, after) = w.read(|m| (m.main.unsent.len(), m.main.after.iter().map(|a| a.items.len()).sum::<usize>()));
            (w.in_dialog().len(), unsent, after)
        };
        // Opened under the lock, it waits there; then it is in the dialog.
        w.locked(true);
        w.opened_outside(&[MAGNET_A]);
        assert_eq!(places(&mut w), (0, 0, 0), "{look:?}: with what the lock holds");
        w.locked(false);
        assert_eq!(places(&mut w), (1, 0, 0), "{look:?}");
        // Refused; put by for the sign-in, through a lock, and back.
        *demo.failing.lock() = Some(RemoteFault::WrongLogin);
        w.click_at("rq-add-ok");
        w.frames(3);
        w.click_at("rq-add-sign-in");
        w.frames(3);
        assert_eq!(places(&mut w), (0, 1, 0), "{look:?}");
        w.locked(true);
        assert_eq!(places(&mut w), (0, 1, 0), "{look:?}");
        *demo.failing.lock() = None;
        w.locked(false);
        assert_eq!(places(&mut w), (1, 0, 0), "{look:?}");
        // Sent; the lock comes and goes before the answer.
        demo.hold();
        let n = demo.added.lock().len();
        w.click_at("rq-add-ok");
        w.frames(2);
        w.locked(true);
        assert_eq!(places(&mut w), (0, 1, 0), "{look:?}");
        w.locked(false);
        assert_eq!(places(&mut w), (1, 0, 0), "{look:?}");
        w.click_at("rq-add-ok");
        w.frames(2);
        assert_eq!(demo.added.lock().len(), n + 1, "{look:?}: it is on its way");
        // Closed by hand and asked for again: still the same one.
        w.click_at("rq-add-cancel");
        w.frames(3);
        assert_eq!((places(&mut w), w.for_main().len()), ((0, 0, 0), 1), "{look:?}: only being sent");
        TOLD.take();
        w.update_model(|m, _| crate::views::dialogs::quick::tell_let_go(m));
        assert_eq!(TOLD.take().len(), 1, "{look:?}: quitting now says it");
        w.opened_outside(&[MAGNET_A, MAGNET_B]);
        assert_eq!(w.for_main().len(), 2, "{look:?}: each once");
        w.answered(&demo);
        assert_eq!(w.in_dialog(), [MAGNET_B], "{look:?}: what came meanwhile stays");
        w.click_at("rq-add-ok");
        w.frames(2);
        w.answered(&demo);
        assert!(!w.drawn("rq-add-ok") && w.for_main().is_empty(), "{look:?}");
        let sent: Vec<String> = demo.added.lock()[n..].iter().flat_map(|a| a.links.clone()).collect();
        assert_eq!(sent, [MAGNET_A, MAGNET_B], "{look:?}");
        w.update_model(|m, _| crate::views::dialogs::quick::tell_let_go(m));
        assert!(TOLD.take().is_empty(), "{look:?}");
    }
}
