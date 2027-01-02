//! Issue #46: a link to a file that is no torrent goes through the add dialog into the list, and
//! there it has the commands that mean something for it and no others.

use gpui_kit::TestAppContext;

use super::{Win, open_with};
use crate::{
    api::{PauseReason, StateName, Torrent, demo::Scenario},
    model::StartOptions,
    prefs::{Look, Prefs},
    views::list::menu::{Pick, RowAct, row_menu},
};

const FILE: &str = "https://download.example.com/releases/studio%20setup.zip?key=1";

fn demo(cx: &mut TestAppContext, look: Look) -> Win {
    open_with(cx, look, Scenario::Links, Prefs::default(), StartOptions::default())
}

fn named(w: &mut Win, name: &'static str) -> Torrent {
    w.read(move |m| {
        let all = &m.snap.as_ref().unwrap().torrents;
        all.iter().find(|t| t.name.starts_with(name)).cloned()
    })
    .unwrap_or_else(|| panic!("no {name} in the list"))
}

fn select(w: &mut Win, t: &Torrent) {
    let h = t.info_hash.clone();
    w.update_model(|m, cx| m.select(Some(h), cx));
    w.frames(2);
}

fn acts(t: &Torrent) -> Vec<RowAct> {
    let picks = row_menu(t, t.kind).into_iter().filter_map(|e| match e.item()?.pick {
        Pick::Row(act) => Some(act),
        _ => None,
    });
    picks.collect()
}

/// Pasted, looked at, downloaded; the same link again leads to the row that is there.
#[gpui_kit::test]
fn a_pasted_link_to_a_file_is_downloaded(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = demo(cx, look);
        w.clip(FILE);
        w.keys("ctrl-v");
        w.frames(2);
        w.keys("enter");
        assert!(w.read(|m| m.adding.gate.is_some()), "nothing goes before the address has answered");
        w.tick_until("the folder can be chosen", |w| w.drawn("g-more"));
        w.tick_until("it is known", |w| {
            w.keys("enter");
            w.read(|m| m.adding.gate.is_none())
        });
        w.tick_until("it is in the list", |w| {
            w.read(|m| m.snap.as_ref().unwrap().torrents.iter().any(|t| t.name.contains("setup.zip") && !t.is_coming()))
        });
        let t = named(&mut w, "studio");
        assert_eq!(t.direct.as_ref().map(|d| d.host.as_str()), Some("download.example.com"));
        w.clip(FILE);
        w.keys("ctrl-v");
        w.tick_until("the dialog leads to it", |w| {
            w.keys("enter");
            w.read(|m| m.adding.gate.is_none())
        });
        let same = w.read(|m| m.snap.as_ref().unwrap().torrents.iter().filter(|t| t.name.contains("setup.zip")).count());
        assert_eq!(same, 1);
    }
}

/// What it has no use for is not in its menu, and by its key it is told so.
#[gpui_kit::test]
fn a_file_has_only_the_commands_that_fit_it(cx: &mut TestAppContext) {
    let mut w = demo(cx, Look::Tablo);
    let running = named(&mut w, "ubuntu-26");
    let has = acts(&running);
    for act in [RowAct::Pause, RowAct::OpenFolder, RowAct::CopyMagnet, RowAct::Edit, RowAct::Remove] {
        assert!(has.contains(&act), "{act:?}");
    }
    for act in [RowAct::Check, RowAct::MoveFiles, RowAct::MoreMenu, RowAct::QueueMenu] {
        assert!(!has.contains(&act), "{act:?}");
    }
    let done = named(&mut w, "field-guide");
    assert!(!acts(&done).iter().any(|a| matches!(a, RowAct::Pause | RowAct::Resume)), "it is here");

    select(&mut w, &running);
    let toasts = w.read(|m| m.toaster.toasts.len());
    w.keys("ctrl-shift-r");
    assert_eq!(w.read(|m| m.toaster.toasts.len()), toasts + 1, "a check is for torrents, and says so");
    assert_eq!(named(&mut w, "ubuntu-26").state, StateName::Downloading);
}

/// Issue #226: a fresh link for a file that stands, from its menu and from its error in both looks. The same file goes on at
/// Enter; another one says so, and Enter does not throw away what is here.
#[gpui_kit::test]
fn a_new_link_goes_on_or_asks(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = demo(cx, look);
        w.cx.simulate_resize(gpui_kit::size(gpui_kit::px(1300.), gpui_kit::px(900.)));
        w.cx.update(|window, _| window.activate_window());
        assert!(!acts(&named(&mut w, "ubuntu-26")).contains(&RowAct::NewLink), "it downloads");
        assert!(!acts(&named(&mut w, "field-guide")).contains(&RowAct::NewLink), "it is whole");
        for name in ["maps-europe", "old-drivers", "blender"] {
            assert!(acts(&named(&mut w, name)).contains(&RowAct::NewLink), "{name}");
        }
        let t = named(&mut w, "old-drivers");
        select(&mut w, &t);
        w.click_at("file-new-link");
        assert_eq!(w.read(|m| m.dialogs.new_link.clone()).map(|a| a.hash), Some(t.info_hash.clone()), "{look:?}");
        w.keys("enter");
        assert!(!w.drawn("nl-says") && !w.drawn("nl-wait"), "no link yet");

        w.clip("https://mirror.example.com/other/drivers.zip?sign=2");
        w.keys("ctrl-v");
        w.tick_until("it is known", |w| w.drawn("nl-says"));
        assert!(w.drawn("nl-over") && !w.drawn("nl-go"));
        w.frames(2);
        w.keys("enter");
        w.frames(3);
        let now = named(&mut w, "old-drivers");
        assert_eq!((now.state, now.progress_bytes), (StateName::Error, t.progress_bytes), "Enter throws nothing away");

        // The same size with another date may be the same file: both ways are offered, and Enter takes neither.
        w.click_at("nl-other");
        w.clip("https://mirror.example.com/date/drivers.zip?sign=4");
        w.keys("ctrl-v");
        w.tick_until("it is known", |w| w.drawn("nl-says"));
        assert!(w.drawn("nl-over") && w.drawn("nl-go"));
        w.frames(2);
        w.keys("enter");
        w.frames(3);
        assert!(w.drawn("nl-says") && named(&mut w, "old-drivers").state == StateName::Error, "Enter is not sure");

        w.click_at("nl-other");
        w.clip("https://mirror.example.com/drivers.zip?sign=3");
        w.keys("ctrl-v");
        w.tick_until("it is known", |w| w.drawn("nl-says"));
        assert!(w.drawn("nl-go") && !w.drawn("nl-over"));
        w.frames(2);
        w.keys("enter");
        w.tick_until("it goes on", |w| named(w, "old-drivers").state == StateName::Downloading);
        let now = named(&mut w, "old-drivers");
        assert!(now.progress_bytes >= t.progress_bytes);
        assert_eq!(now.direct.map(|d| d.host).as_deref(), Some("mirror.example.com"));
        assert!(w.read(|m| m.dialogs.new_link.is_none()));
    }
}

/// As a browser copies it, for bash and for cmd.
const COPIED: &str = "curl 'https://members.example.com/files/field%20notes.zip?id=7' \\\n  -H 'accept: */*' \\\n  -b 'sid=geheim'";
const COPIED_CMD: &str = "curl ^\"https://members.example.com/drivers.zip?id=7^\" ^\r\n  -b ^\"sid=geheim^\"";

/// Issue #226: a request copied in a browser is one link with somebody's sign-in. The dialog says that it goes along, and
/// keeps nothing of it; what is no such request says why.
#[gpui_kit::test]
fn a_copied_request_brings_its_sign_in(cx: &mut TestAppContext) {
    use crate::api::Source;
    let source = |w: &mut Win| w.read(|m| m.adding.gate.as_ref().and_then(|g| g.source.clone()));
    for look in [Look::Tablo, Look::Classic] {
        let mut w = demo(cx, look);
        // Ctrl+V over the list, and into the box of the dialog that asks for a link.
        for box_first in [false, true] {
            if box_first {
                w.update_model(|m, cx| m.open_links(Some(String::new()), cx));
                w.frames(3);
            }
            w.clip(COPIED);
            w.keys("ctrl-v");
            w.tick_until("the sign-in is told", |w| w.drawn("g-sign-in"));
            let got = source(&mut w).unwrap();
            assert!(matches!(&got, Source::Signed(l) if l.sign_in.is_secret()), "{got:?}");
            assert!(!format!("{got:?}").contains("geheim"));
            assert_eq!(got.signed_in_at().as_deref(), Some("members.example.com"));
            let note = w.read(|m| format!("{:?}", m.open_now()));
            assert!(!note.contains("geheim"), "what the next start reads: {note}");
            if !box_first {
                w.keys("escape");
                w.tick_until("it closed", |w| w.read(|m| m.adding.gate.is_none()));
                w.frames(3);
            }
        }
        w.tick_until("it is known", |w| {
            w.keys("enter");
            w.read(|m| m.adding.gate.is_none())
        });
        w.tick_until("it is in the list", |w| {
            w.read(|m| m.snap.as_ref().unwrap().torrents.iter().any(|t| t.name.contains("notes.zip") && !t.is_coming()))
        });

        // One that cannot be used says so, and nothing opens.
        let toasts = w.read(|m| m.toaster.toasts.len());
        w.clip("Invoke-WebRequest -Uri \"https://members.example.com/a.zip\"");
        w.keys("ctrl-v");
        w.frames(2);
        assert!(w.read(|m| m.toaster.toasts.len()) > toasts && source(&mut w).is_none());

        // A stopped one goes on with it.
        let t = named(&mut w, "old-drivers");
        w.update_model(|m, cx| m.ask_new_link(Some(t.info_hash.clone()), cx));
        w.frames(3);
        w.clip(COPIED_CMD);
        w.keys("ctrl-v");
        w.tick_until("it is known", |w| w.drawn("nl-says"));
        assert!(w.drawn("nl-sign-in") && w.drawn("nl-go"));
        w.frames(2);
        w.keys("enter");
        w.tick_until("it goes on", |w| named(w, "old-drivers").state == StateName::Downloading);
    }
}

/// Issue #226: what was pasted and refused, and a link that was looked at, are gone with their dialogs. The host that is
/// shown is the one that is asked.
#[gpui_kit::test]
fn a_closed_dialog_keeps_no_sign_in(cx: &mut TestAppContext) {
    const CUT: &str = "curl 'https://members.example.com/a.zip' -b 'sid=geheim";
    let mut w = demo(cx, Look::Tablo);
    let view = w.cx.update(|window, cx| {
        let root = window.root::<gpui_kit::base::Root>().flatten().expect("the root");
        root.read(cx).view().clone().downcast::<crate::app::AppView>().expect("the app").read(cx).new_link_view()
    });
    w.update_model(|m, cx| m.open_links(Some(String::new()), cx));
    w.frames(3);
    w.clip(CUT);
    w.keys("ctrl-v");
    w.frames(2);
    let boxed = w.box_in_focus().expect("it stays to be put right");
    assert!(boxed.value(&mut w.cx).contains("geheim"));
    w.update_model(|m, cx| m.open_gate(None, cx));
    w.tick_until("the box is empty", |w| boxed.value(&mut w.cx).is_empty());

    let t = named(&mut w, "old-drivers");
    for (pasted, host) in [
        (CUT, None),
        ("https://me:geheim@mirror.example.com/drivers.zip", Some("nl-host-mirror.example.com")),
        ("https://mirror.example.com\\@good.example/drivers.zip", Some("nl-host-mirror.example.com")),
    ] {
        w.update_model(|m, cx| m.ask_new_link(Some(t.info_hash.clone()), cx));
        w.frames(3);
        w.clip(pasted);
        w.keys("ctrl-v");
        if let Some(host) = host {
            w.tick_until("it is known", |w| w.drawn("nl-says"));
            assert!(w.drawn(host), "{pasted}");
            assert_eq!(w.drawn("nl-sign-in"), pasted.contains("geheim"));
        }
        w.frames(2);
        assert!(w.cx.update(|_, cx| view.read(cx).holds_a_link(cx)));
        w.update_model(|m, cx| m.ask_new_link(None, cx));
        w.tick_until("nothing is left of it", |w| w.cx.update(|_, cx| !view.read(cx).holds_a_link(cx)));
    }
}

/// Issue #226: the details say how many connections bring a file, and their number is set among the settings of the queue.
#[gpui_kit::test]
fn several_connections_are_chosen_and_told(cx: &mut TestAppContext) {
    let mut w = demo(cx, Look::Tablo);
    w.cx.simulate_resize(gpui_kit::size(gpui_kit::px(1300.), gpui_kit::px(1100.)));
    let t = named(&mut w, "ubuntu-26");
    select(&mut w, &t);
    assert!(w.drawn("file-connections"));
    let t = named(&mut w, "backup");
    select(&mut w, &t);
    assert!(!w.drawn("file-connections"), "one goes without saying");

    let set = |w: &mut Win| w.read(|m| m.engine_now().unwrap().behaviour.direct_connections);
    assert_eq!(set(&mut w), 1);
    w.update_model(|m, cx| m.open_settings_at(crate::model::SettingsSection::Connections, "set-num-DirectConns", cx));
    w.tick_until("the row is in sight", |w| w.drawn("set-num-DirectConns"));
    for (typed, is) in [("8", 8), ("17", 8), ("16", 16)] {
        w.click_at("set-num-DirectConns");
        w.keys("ctrl-a");
        w.cx.simulate_input(typed);
        w.keys("enter");
        w.frames(3);
        assert_eq!(set(&mut w), is, "{typed}");
    }
}

/// Pause and going on, and another try after an error, from the wide button of the panel.
#[gpui_kit::test]
fn a_file_is_paused_resumed_and_tried_again(cx: &mut TestAppContext) {
    let mut w = demo(cx, Look::Tablo);
    w.cx.simulate_resize(gpui_kit::size(gpui_kit::px(1300.), gpui_kit::px(900.)));
    let t = named(&mut w, "ubuntu-26");
    select(&mut w, &t);
    w.click_at("panel-pause");
    w.tick_until("it stands", |w| {
        let t = named(w, "ubuntu-26");
        t.state == StateName::Paused && t.pause_reason == Some(PauseReason::Manual)
    });
    w.click_at("panel-pause");
    w.tick_until("it goes on", |w| named(w, "ubuntu-26").state == StateName::Downloading);

    let t = named(&mut w, "old-drivers");
    select(&mut w, &t);
    assert!(w.drawn("file-trouble"));
    w.click_at("panel-mend");
    w.tick_until("it is asked again", |w| named(w, "old-drivers").state != StateName::Error);
}

/// Issue #227: from a page to its video in both looks: the button, the choice of quality, the row; with a page that has none,
/// and with one that comes only as a file without ffmpeg.
#[gpui_kit::test]
fn the_video_of_a_page_is_found_and_downloaded(cx: &mut TestAppContext) {
    use crate::api::Source;
    for look in [Look::Tablo, Look::Classic] {
        let mut w = demo(cx, look);
        w.cx.simulate_resize(gpui_kit::size(gpui_kit::px(1300.), gpui_kit::px(900.)));
        w.clip("https://films.example.com/watch?v=7");
        w.keys("ctrl-v");
        w.tick_until("it is a page", |w| w.drawn("g-error"));
        assert!(!w.drawn("g-quality-row"));
        w.click_at("g-video");
        w.tick_until("its video is found", |w| w.drawn("g-quality-row"));
        assert!(!w.drawn("g-wants-ffmpeg"));
        let note = w.read(|m| format!("{:?}", m.open_now()));
        assert!(note.contains("films.example.com/watch?v=7"), "what comes back after a restart is the page: {note}");
        // The third of them: 720p.
        w.click_on("g-quality-sel");
        w.frames(2);
        w.keys("down down enter");
        w.frames(2);
        w.tick_until("it goes", |w| {
            w.keys("enter");
            w.read(|m| m.adding.gate.is_none())
        });
        w.tick_until("it is in the list", |w| {
            w.read(|m| m.snap.as_ref().unwrap().torrents.iter().any(|t| t.name == "How a lighthouse works.mp4" && !t.is_coming()))
        });
        let t = named(&mut w, "How a lighthouse");
        assert!(t.direct.as_ref().unwrap().video && t.total_bytes == (214. * 1024. * 1024.) as u64, "{t:?}");
        if look == Look::Tablo {
            select(&mut w, &t);
            w.click_at("panel-pause");
            w.tick_until("it stands", |w| named(w, "How a lighthouse").state == StateName::Paused);
            assert!(!acts(&named(&mut w, "How a lighthouse")).contains(&RowAct::NewLink), "the page is added again instead");
        }

        w.clip("https://films.example.com/nothing");
        w.keys("ctrl-v");
        w.tick_until("it is a page", |w| w.drawn("g-video"));
        w.click_at("g-video");
        w.tick_until("it says that there is none", |w| w.drawn("g-error") && !w.drawn("g-video"));
        assert!(matches!(w.read(|m| m.adding.gate.as_ref().and_then(|g| g.source.clone())), Some(Source::Video(_))));
        w.keys("escape");
        w.tick_until("it closed", |w| w.read(|m| m.adding.gate.is_none()));

        w.clip("https://films.example.com/few");
        w.keys("ctrl-v");
        w.tick_until("it is a page", |w| w.drawn("g-video"));
        w.click_at("g-video");
        w.tick_until("there is more with ffmpeg", |w| w.drawn("g-wants-ffmpeg"));
        w.keys("escape");
        w.tick_until("it closed", |w| w.read(|m| m.adding.gate.is_none()));

        // A list of the parts of a video is a file, and the video is one press away.
        w.clip("https://films.example.com/one/index.m3u8?key=1");
        w.keys("ctrl-v");
        w.tick_until("it says what it is", |w| w.drawn("g-parts-list"));
        w.click_at("g-video");
        w.tick_until("the video instead", |w| w.drawn("g-quality-row") && !w.drawn("g-parts-list"));
    }
}

/// Without a yt-dlp nothing speaks of videos but the setting. There one is chosen, what it is stands beside it, and one press
/// goes back to finding it.
#[gpui_kit::test]
fn without_ytdlp_only_the_setting_speaks_of_it(cx: &mut TestAppContext) {
    for look in [Look::Classic, Look::Tablo] {
        let mut w = super::open(cx, look);
        w.clip("https://films.example.com/watch?v=7");
        w.keys("ctrl-v");
        w.tick_until("it is a page", |w| w.drawn("g-error"));
        assert!(!w.drawn("g-video"));
        w.keys("escape");
        w.tick_until("it closed", |w| w.read(|m| m.adding.gate.is_none()));

        w.update_model(|m, cx| m.open_settings(true, Some(crate::model::SettingsSection::Downloads), cx));
        w.frames(3);
        w.scroll_to("set-video-ytdlp-pick");
        assert!(!w.drawn("set-video-ytdlp-back"));
        let dir = std::env::temp_dir().join(format!("bt-video-{}-{look:?}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
        std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        w.click_at("set-video-ytdlp-pick");
        let picked = exe.clone();
        w.cx.simulate_path_prompt_response(move |_| Some(vec![picked]));
        let works = |w: &mut Win| w.read(|m| m.backend().settings().video_tools().ytdlp.works());
        w.tick_until("it is there", works);
        w.scroll_to("set-video-ytdlp-back");
        w.click_at("set-video-ytdlp-back");
        w.tick_until("there is none again", |w| !works(w));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
