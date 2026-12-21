//! The add dialog's queue and "Add links".

use super::*;
use crate::{
    api::Source,
    model::{SettingsSection, ToastTone},
};

fn magnet(n: u8) -> Source {
    Source::Magnet(format!("magnet:?xt=urn:btih:{n:040x}&dn=Torrent+{n}"))
}

impl Win {
    fn texts(&mut self) -> Vec<String> {
        self.read(|m| m.toasts.iter().map(|t| t.text.clone()).collect())
    }

    fn links_box(&mut self) -> String {
        let area = self.find(&[LINKS_PLACEHOLDER]);
        area.value(&mut self.cx)
    }
}

/// The same file opened twice comes into the add dialog once: the second, equal to the first,
/// used to leave the dialog stuck with "Starting…". Several say which one this is, and all can
/// be cancelled at once.
#[gpui_kit::test]
fn a_queue_of_torrents_counts_skips_twins_and_is_cancelled_at_once(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let batch = vec![magnet(1), magnet(1), magnet(2), magnet(3)];
    w.update_model(|m, cx| m.take_sources(Kind::Intake, batch, cx));
    let gate = |w: &mut Win| w.read(|m| m.gate.clone().and_then(|g| g.source));
    assert_eq!(gate(&mut w), Some(magnet(1)));
    assert_eq!(w.read(|m| (m.gate_at, m.inbox.len())), (1, 2));
    w.update_model(|m, cx| m.receive_as(Kind::Intake, vec![magnet(1), magnet(3)], cx));
    assert_eq!(w.read(|m| m.inbox.len()), 2, "both are here already");
    // «Отмена» goes to the next one.
    assert!(w.drawn("g-cancel-all"));
    w.click_at("g-cancel");
    assert_eq!(gate(&mut w), Some(magnet(2)));
    assert_eq!(w.read(|m| (m.gate_at, m.inbox.len())), (2, 1), "2 of 3");
    w.click_at("g-cancel-all");
    assert_eq!(w.read(|m| (m.gate.is_none(), m.inbox.len())), (true, 0));
    // Alone, it has nobody to wait for it.
    w.update_model(|m, cx| m.receive_as(Kind::Intake, vec![magnet(1)], cx));
    assert!(w.drawn("g-cancel") && !w.drawn("g-cancel-all"));
    assert_eq!(w.read(|m| m.gate_at), 1);
}

/// An explicit destination in Add Torrent carries over to Add Links. Cancelling a new
/// choice leaves the previous one alone, and the configured download folder never changes.
#[gpui_kit::test]
fn the_add_dialogs_share_the_last_manual_destination(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let picked = std::env::temp_dir();
    let folder = picked.display().to_string();
    let default = w.read(|m| m.add_folder(true));
    w.update_model(|m, cx| {
        m.receive_as(
            Kind::Intake,
            vec![Source::File("manual.torrent".into())],
            cx,
        );
    });
    w.tick_until("the file preview", |w| w.drawn("g-folder"));
    w.click_at("g-folder");
    w.cx.simulate_path_prompt_response(|_| Some(vec![picked.clone()]));
    w.click_at("g-start");
    w.wait(|m| m.gate.is_none());
    assert_eq!(w.read(|m| m.add_folder(false)), folder);
    assert_eq!(w.read(|m| m.add_folder(true)), default);

    w.update_model(|m, cx| m.open_links(Some(magnet(8).key().to_owned()), cx));
    w.click_at("ln-folder");
    w.cx.simulate_path_prompt_response(|_| Some(vec![picked.join("cancelled")]));
    w.click_at("ln-cancel");
    assert_eq!(
        w.read(|m| m.prefs.last_download.as_ref().unwrap().folder.clone()),
        folder
    );

    w.update_model(|m, cx| m.open_links(Some(magnet(9).key().to_owned()), cx));
    w.click_at("ln-go");
    w.wait(|m| {
        m.links.is_none()
            && m.snap.as_ref().is_some_and(|s| {
                s.torrents
                    .iter()
                    .any(|t| t.name.starts_with("Wikipedia") && t.folder.starts_with(&folder))
            })
    });
}

/// "Add links" closed while it adds and opened again for other links: the old run neither
/// closes the new dialog nor writes over its box, and what it did not add can be had back.
#[gpui_kit::test]
fn add_links_closed_in_the_middle_leaves_the_next_one_alone(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let text = |a: u8, b: u8| {
        let key = |n| magnet(n).key().to_owned();
        format!("{}\n{}", key(a), key(b))
    };
    w.update_model(|m, cx| m.open_links(Some(text(1, 2)), cx));
    assert_eq!(w.links_box(), text(1, 2));
    w.click_at("ln-go");
    w.update_model(|m, cx| m.open_links(None, cx));
    w.frames(1);
    w.update_model(|m, cx| m.open_links(Some(text(3, 4)), cx));
    w.frames(1);
    let en = crate::i18n::lang() == crate::i18n::Lang::En;
    let said = if en { "Not added" } else { "Не добавлено" };
    w.tick_until("the first run ends", |w| w.texts().iter().any(|t| t.starts_with(said)));
    assert!(w.read(|m| m.links.is_some()), "the dialog open now stays open");
    assert_eq!(w.links_box(), text(3, 4));
    // The toast brings the link left back.
    w.update_model(|m, cx| m.open_links(None, cx));
    let run = w.read(|m| m.toasts.iter().find_map(|t| t.action.clone())).expect("a button");
    w.update_model(|m, cx| (run.run)(m, cx));
    assert!(text(1, 2).ends_with(&w.links_box()));
}

/// The window's own settings could not be written: said once, and again only after a good save.
#[gpui_kit::test]
fn an_unsaved_look_is_told_once(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    let errors = |w: &mut Win| {
        w.read(|m| m.toasts.iter().filter(|t| t.tone == ToastTone::Error).count())
    };
    let save = |w: &mut Win, ok: bool| {
        let r = if ok { Ok(()) } else { Err(anyhow::anyhow!("The disk is full")) };
        w.update_model(|m, cx| m.prefs_saved(r, cx));
    };
    save(&mut w, false);
    save(&mut w, false);
    assert_eq!(errors(&mut w), 1);
    save(&mut w, true);
    save(&mut w, false);
    assert_eq!(errors(&mut w), 2);
}

/// The pencil of a category: its name becomes a box, Enter renames, Esc keeps the old name and
/// leaves Settings open, a name that is taken says so.
#[gpui_kit::test]
fn a_category_is_renamed_in_its_row(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::Downloads), cx));
    let names = |w: &mut Win| -> Vec<String> {
        w.read(|m| {
            let s = m.engine_now().expect("settings");
            s.categories.into_iter().map(|c| c.name).collect()
        })
    };
    let before = names(&mut w);
    w.scroll_to("set-cat-ren-0");
    w.click_at("set-cat-ren-0");
    w.type_text("Nope");
    w.keys("escape");
    assert!(w.settings_open(), "Esc is for the box");
    assert_eq!(names(&mut w), before);
    w.click_at("set-cat-ren-0");
    w.type_text(&before[1]);
    w.keys("enter");
    assert_eq!(names(&mut w), before, "taken");
    w.keys("ctrl-a");
    w.type_text("Cinema");
    w.keys("enter");
    assert_eq!(names(&mut w)[0], "Cinema");
    w.undo_until("the old name is back", |w| names(w) == before);
}

/// A value typed into a box and refused as Settings closes, or as another page opens, used to
/// vanish without a word. A good one is saved.
#[gpui_kit::test]
fn a_refused_value_is_told_when_settings_closes(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    // Only in the active window does a box learn that it was left.
    w.cx.update(|window, _| window.activate_window());
    w.settle();
    let up = |w: &mut Win| w.read(|m| m.engine_now().expect("settings").upload_limit_kib);
    let was = up(&mut w);
    let type_in = |w: &mut Win, text: &str| {
        w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::Speed), cx));
        w.frames(2);
        // The first box of the page that may stay empty: the upload limit.
        let no_limit = ["no limit", "без предела"];
        let b = (w.boxes_on_screen().into_iter()).find(|(_, p)| no_limit.contains(&p.as_str()));
        w.click(&b.expect("the upload limit's box").0);
        w.keys("ctrl-a");
        w.type_text(text);
    };
    let en = crate::i18n::lang() == crate::i18n::Lang::En;
    let said = if en { "Not saved: Upload limit" } else { "Не сохранено: Предел отдачи" };
    let told = |w: &mut Win| w.texts().iter().filter(|t| t.starts_with(said)).count();
    type_in(&mut w, "12x");
    w.update_model(|m, cx| m.open_settings(false, None, cx));
    w.frames(3);
    assert_eq!((told(&mut w), up(&mut w)), (1, was));
    // A press on another section takes the caret out of the box first.
    type_in(&mut w, "13x");
    w.cx.update(|window, cx| window.blur(cx));
    w.settle();
    assert_eq!(told(&mut w), 1, "the error under the box says it");
    // Long enough for «Изменено вами» to be counted again as the page changes: that builds every
    // page, also the one with the refused box.
    std::thread::sleep(Duration::from_millis(500));
    w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::General), cx));
    w.frames(3);
    assert_eq!((told(&mut w), up(&mut w)), (2, was));
    type_in(&mut w, "777");
    w.update_model(|m, cx| m.open_settings(false, None, cx));
    w.frames(3);
    assert_eq!((told(&mut w), up(&mut w)), (2, Some(777)));
}

/// Settings closed while «Вернуть всё» is at work: the rest goes back too, and the window's
/// own toast takes all of it back.
#[gpui_kit::test]
fn reset_all_is_finished_and_undone_after_settings_closed(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    let state = |w: &mut Win| {
        w.read(|m| {
            let a = m.app.as_ref().expect("app settings");
            let s = m.engine_now().expect("settings");
            (a.disk_guard, a.eta_seconds, s.preallocate, s.adding.add_to_top)
        })
    };
    let start = state(&mut w);
    w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::Downloads), cx));
    w.scroll_to("set-disk-guard");
    w.click_at("set-disk-guard");
    w.update_model(|m, cx| {
        m.save_app_settings("", |a| a.eta_seconds = !a.eta_seconds, cx);
    });
    let changed = state(&mut w);
    assert_eq!((changed.0, changed.1), (!start.0, !start.1));
    w.click_at("set-nav-changed");
    w.click_at("set-reset-all");
    w.update_model(|m, cx| m.open_settings(false, None, cx));
    w.frames(3);
    w.tick_until("the rows are at their defaults", |w| {
        let s = state(w);
        (s.0, s.1) == (true, false)
    });
    let undo = w
        .read(|m| m.toasts.iter().rev().find_map(|t| t.action.clone()))
        .expect("the window offers to take it back");
    w.update_model(|m, cx| (undo.run)(m, cx));
    w.tick_until("everything is as it was", |w| state(w) == changed);
}

/// A .torrent of a series in `dir`: «Сериал - ТВ3», two files of three bytes in its folder.
fn series_torrent(dir: &std::path::Path) -> String {
    let text = |s: &str| [format!("{}:", s.len()).as_bytes(), s.as_bytes()].concat();
    let mut bytes = b"d4:infod5:filesl".to_vec();
    for file in ["01.mkv", "02.mkv"] {
        bytes.extend(b"d6:lengthi3e4:pathl");
        bytes.extend(text(file));
        bytes.extend(b"ee");
    }
    bytes.extend(b"e4:name");
    bytes.extend(text(SERIES));
    bytes.extend(b"12:piece lengthi16384e6:pieces20:");
    bytes.extend([5u8; 20]);
    bytes.extend(b"ee");
    std::fs::create_dir_all(dir).unwrap();
    let path = dir.join("series.torrent");
    std::fs::write(&path, bytes).unwrap();
    path.display().to_string()
}

const SERIES: &str = "Сериал - ТВ3";

/// «Имя папки» (issue #14), in both looks: filled with the torrent's name, a name Windows
/// refuses said under it with «Скачать» held back, and the name typed is the download's folder.
#[gpui_kit::test]
fn the_folder_name_of_a_download_is_asked_and_checked(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("bolt-root-{}", std::process::id()));
    let file = series_torrent(&dir);
    for look in [Look::Tablo, Look::Classic] {
        let mut w = open(cx, look);
        let source = Source::File(file.clone());
        w.update_model(|m, cx| m.receive_as(Kind::Intake, vec![source], cx));
        w.tick_until("the file preview", |w| w.drawn("g-root"));
        let name = w.find(&[SERIES]);
        assert_eq!(name.value(&mut w.cx), SERIES, "{look:?}");
        assert!(!w.drawn("g-root-err"), "{look:?}");
        // A name Windows keeps for a device: said, and nothing is added.
        w.click(&name);
        w.keys("ctrl-a");
        w.type_text("CON");
        assert!(w.drawn("g-root-err"), "{look:?}");
        w.click_at("g-start");
        assert!(w.read(|m| m.gate.is_some()), "{look:?}: «Download» waits for a good name");
        // Another name: the download's folder is called so.
        w.click(&name);
        w.keys("ctrl-a");
        w.type_text("Мой сериал");
        assert!(!w.drawn("g-root-err"), "{look:?}");
        w.click_at("g-start");
        w.wait(|m| m.gate.is_none());
        w.wait(|m| {
            m.snap.as_ref().is_some_and(|s| {
                s.torrents.iter().any(|t| {
                    t.original_name == SERIES
                        && t.root.as_deref() == Some("Мой сериал")
                        && t.folder.ends_with("\\Мой сериал")
                })
            })
        });
    }
    let _ = std::fs::remove_dir_all(dir);
}

