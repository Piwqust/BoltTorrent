//! Issue #34: single files of a download leave the disk from the menu of their line, of their
//! folder's, or from the bar that comes when they are unticked; the window asks first.

use futures::executor::block_on;
use gpui_kit::{Modifiers, MouseButton, TestAppContext, point, px};

use super::{
    Win,
    details::{bounds, column, pane},
    open,
};
use crate::{
    api::{FileRow, Kind, StateName, Torrent, demo::{FOLDERS_GONE, THESE_GONE}},
    i18n::Lang,
    model::{DetailsTab, PaneTab, ToastTone},
    prefs::Look,
};

fn sintel(t: &Torrent) -> bool {
    t.name.starts_with("Sintel")
}

/// The Files tab of a torrent in `look`: Classic's pane or Tablo's column.
pub(super) fn files_of(w: &mut Win, look: Look, like: impl Fn(&Torrent) -> bool) -> String {
    // Room for the first lines over the bar with Apply.
    w.cx.simulate_resize(gpui_kit::size(px(1200.), px(1000.)));
    w.update_model(|m, _| m.prefs.layout.classic.pane_h = 420.);
    let t = match look {
        Look::Classic => pane(w, PaneTab::Files, like),
        Look::Tablo => column(w, DetailsTab::Files, like),
    };
    w.tick_until("the files are drawn", |w| w.drawn("ft-line-0") || w.drawn("ft-dname-root.0.0"));
    t.info_hash.clone()
}

fn rows(w: &mut Win, hash: &str) -> Vec<FileRow> {
    block_on(w.read(|m| m.backend()).files().rows(hash)).unwrap()
}

/// The files that are not chosen, and those of them that were deleted.
fn skipped(w: &mut Win, hash: &str) -> (Vec<u32>, Vec<u32>) {
    let rows = rows(w, hash);
    let of = |keep: fn(&FileRow) -> bool| rows.iter().filter(|r| keep(r)).map(|r| r.index).collect();
    (of(|r| !r.included), of(|r| r.deleted))
}

fn right_click(w: &mut Win, selector: &str) {
    let at = bounds(w, selector.to_owned()).expect("the line is drawn").center();
    w.cx.simulate_mouse_move(at, None, Modifiers::none());
    w.cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    w.cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    w.frames(2);
}

/// Clicks a file's name: its tick turns.
fn tick(w: &mut Win, file: u32) {
    let line = bounds(w, format!("ft-line-{file}")).expect("the line is drawn");
    w.cx.simulate_click(point(line.left() + px(90.), line.top() + px(15.)), Modifiers::none());
    w.frames(2);
}

fn asked(w: &mut Win) -> String {
    w.tick_until("the window asks", |w| w.read(|m| m.win.confirm.is_some()) && w.drawn("confirm-ok"));
    w.read(|m| m.win.confirm.as_ref().unwrap().title.replace('\u{a0}', " "))
}

fn said(w: &mut Win, tone: ToastTone) -> String {
    w.tick_until("the window says what was done", |w| {
        w.read(|m| m.toaster.toasts.last().is_some_and(|t| t.tone == tone))
    });
    w.read(|m| m.toaster.toasts.last().unwrap().text.replace('\u{a0}', " "))
}

#[gpui_kit::test]
fn a_file_is_deleted_from_its_menu_and_comes_back_when_ticked(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, sintel);
        right_click(&mut w, "ft-line-1");
        assert!(w.drawn("file-menu-rename") && w.drawn("file-menu-copy"), "{look:?}");
        assert!(w.drawn("file-menu-delete") && !w.drawn("file-menu-unticked"), "{look:?}");
        w.keys("escape");
        assert!(!w.drawn("file-menu-delete"), "{look:?}: Esc closes the menu");
        assert!(w.drawn("ft-line-1"), "{look:?}: and nothing else");

        right_click(&mut w, "ft-line-1");
        w.click_at("file-menu-delete");
        assert_eq!(asked(&mut w), "Delete “02 — part 2.mkv” from the disk?", "{look:?}");
        w.click_at("confirm-cancel");
        w.frames(2);
        assert_eq!(skipped(&mut w, &hash), (vec![], vec![]), "{look:?}: nothing without a yes");

        right_click(&mut w, "ft-line-1");
        w.click_at("file-menu-delete");
        asked(&mut w);
        w.click_at("confirm-ok");
        assert_eq!(said(&mut w, ToastTone::Ok), "Deleted from the disk: 1 file", "{look:?}");
        assert_eq!(skipped(&mut w, &hash), (vec![1], vec![1]), "{look:?}");
        if look == Look::Classic {
            w.tick_until("the line says so", |w| w.drawn("ft-gone-1"));
        }
        // Nothing left to delete there; the rest of the menu stays.
        right_click(&mut w, "ft-line-1");
        assert!(w.drawn("file-menu-rename") && !w.drawn("file-menu-delete"), "{look:?}");
        w.keys("escape");

        tick(&mut w, 1);
        w.click_at("dt-apply");
        w.tick_until("it downloads again", |w| skipped(w, &hash) == (vec![], vec![]));
    }
}

#[gpui_kit::test]
fn files_just_unticked_can_leave_the_disk(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, sintel);
        assert!(!w.drawn("dt-delete-files"), "{look:?}");
        tick(&mut w, 0);
        tick(&mut w, 2);
        assert!(w.drawn("dt-delete-files"), "{look:?}: the bar offers it");
        // Another file goes by its menu: the ticks not applied yet wait on.
        right_click(&mut w, "ft-line-1");
        w.click_at("file-menu-delete");
        asked(&mut w);
        w.click_at("confirm-ok");
        said(&mut w, ToastTone::Ok);
        w.frames(2);
        assert_eq!(skipped(&mut w, &hash), (vec![1], vec![1]), "{look:?}");
        assert!(w.drawn("dt-delete-files") && w.drawn("dt-apply"), "{look:?}: still asked");

        w.update_model(|m, _| m.toaster.toasts.clear());
        w.click_at("dt-delete-files");
        assert_eq!(asked(&mut w), "Delete 2 files from the disk?", "{look:?}");
        w.click_at("confirm-ok");
        assert_eq!(said(&mut w, ToastTone::Ok), "Deleted from the disk: 2 files", "{look:?}");
        assert_eq!(skipped(&mut w, &hash), (vec![0, 1, 2], vec![0, 1, 2]), "{look:?}");
        w.tick_until("nothing waits for Apply", |w| !w.drawn("dt-apply"));

        // Unticked and applied: they stay on the disk, and any line's menu deletes them all.
        tick(&mut w, 3);
        tick(&mut w, 4);
        w.click_at("dt-apply");
        w.tick_until("the ticks are applied", |w| skipped(w, &hash).0.len() == 5 && !w.drawn("dt-apply"));
        right_click(&mut w, "ft-line-1");
        w.click_at("file-menu-unticked");
        assert_eq!(asked(&mut w), "Delete 2 files from the disk?", "{look:?}");
        w.click_at("confirm-ok");
        w.tick_until("they are gone", |w| skipped(w, &hash).1 == [0, 1, 2, 3, 4]);
    }
}

#[gpui_kit::test]
fn a_folder_goes_whole(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::Ru);
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, |t| {
            t.kind == Kind::Intake && t.name.starts_with("Freesound")
        });
        let cd1: Vec<u32> = rows(&mut w, &hash)
            .iter()
            .filter(|r| r.path.iter().any(|p| p == "CD1"))
            .map(|r| r.index)
            .collect();
        assert_eq!(cd1.len(), 7);
        right_click(&mut w, "ft-dname-root.0.0");
        w.click_at("file-menu-delete");
        assert_eq!(asked(&mut w), "Удалить 7 файлов с диска?", "{look:?}");
        w.click_at("confirm-ok");
        assert_eq!(said(&mut w, ToastTone::Ok), "Удалено с диска: 7 файлов", "{look:?}");
        assert_eq!(skipped(&mut w, &hash), (cd1.clone(), cd1), "{look:?}");
    }
    crate::i18n::set_lang(Lang::En);
}

fn has_none(w: &mut Win, hash: &str) -> bool {
    w.read(|m| m.torrent(hash).is_some_and(|t| t.no_files && t.state == StateName::Paused))
}

/// Issue #201: all of them can go, and the torrent stays with none chosen.
#[gpui_kit::test]
fn the_last_files_go_and_the_torrent_stays(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, sintel);
        let all: Vec<u32> = rows(&mut w, &hash).iter().map(|r| r.index).collect();
        // Unticked, all but one: applied, and that one goes by its menu.
        w.click_at("ft-all");
        w.frames(2);
        tick(&mut w, 0);
        w.click_at("dt-apply");
        w.tick_until("the ticks are applied", |w| !w.drawn("dt-apply"));
        right_click(&mut w, "ft-line-0");
        w.click_at("file-menu-delete");
        asked(&mut w);
        let text = w.read(|m| m.win.confirm.as_ref().unwrap().text.clone());
        assert!(text.contains("none of them is ticked: the torrent stays in the list"), "{look:?}: {text}");
        w.click_at("confirm-ok");
        said(&mut w, ToastTone::Ok);
        w.tick_until("it stands without files", |w| has_none(w, &hash));

        // With none chosen the others can go too, from the line's menu and from the button.
        w.tick_until("the button is there", |w| w.drawn("dt-delete-unticked"));
        right_click(&mut w, "ft-line-1");
        assert!(w.drawn("file-menu-delete") && w.drawn("file-menu-unticked"), "{look:?}");
        assert!(!w.drawn("file-menu-check"), "{look:?}: none can be checked while none is chosen");
        w.keys("escape");
        w.update_model(|m, _| m.toaster.toasts.clear());
        w.click_at("dt-delete-unticked");
        asked(&mut w);
        let text = w.read(|m| m.win.confirm.as_ref().unwrap().text.clone());
        assert!(text.contains("No file of the torrent will be left on the disk"), "{look:?}: {text}");
        w.click_at("confirm-ok");
        said(&mut w, ToastTone::Ok);
        assert_eq!(skipped(&mut w, &hash), (all.clone(), all), "{look:?}");
        assert!(has_none(&mut w, &hash), "{look:?}: it is still in the list");
        w.tick_until("nothing is left to delete", |w| !w.drawn("dt-delete-unticked"));
        right_click(&mut w, "ft-line-1");
        assert!(!w.drawn("file-menu-delete") && !w.drawn("file-menu-unticked"), "{look:?}");
        w.keys("escape");

        // One is wanted again: a download, not the finished one it was.
        tick(&mut w, 1);
        w.click_at("dt-apply");
        w.wait(|m| m.torrent(&hash).is_some_and(|t| !t.no_files && !t.finished));
    }
}

/// Issue #202: the ticks are applied and the files unticked are deleted in one step, all of them too.
#[gpui_kit::test]
fn ticks_are_applied_and_files_deleted_at_once(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, sintel);
        tick(&mut w, 1);
        w.click_at("dt-apply");
        w.tick_until("applied", |w| !w.drawn("dt-apply"));
        // One more off, that one on again: Apply stands where it stood.
        tick(&mut w, 1);
        let apply = bounds(&mut w, "dt-apply".to_owned()).unwrap();
        assert!(!w.drawn("dt-delete-files"), "{look:?}: nothing to delete");
        tick(&mut w, 2);
        let now = bounds(&mut w, "dt-apply".to_owned()).unwrap();
        assert_eq!((now.right(), now.bottom()), (apply.right(), apply.bottom()), "{look:?}");
        w.click_at("dt-delete-files");
        asked(&mut w);
        w.click_at("confirm-cancel");
        w.frames(2);
        assert!(w.drawn("dt-apply") && skipped(&mut w, &hash).0 == [1], "{look:?}: nothing without a yes");
        w.click_at("dt-delete-files");
        asked(&mut w);
        w.click_at("confirm-ok");
        w.tick_until("both are done", |w| skipped(w, &hash) == (vec![2], vec![2]) && !w.drawn("dt-apply"));

        // It cannot be deleted: it is unticked all the same, and the reason is said.
        w.update_model(|m, _| m.toaster.toasts.clear());
        tick(&mut w, 3);
        FOLDERS_GONE.set(true);
        w.click_at("dt-delete-files");
        asked(&mut w);
        FOLDERS_GONE.set(false);
        w.click_at("confirm-ok");
        said(&mut w, ToastTone::Error);
        w.tick_until("it is unticked", |w| skipped(w, &hash) == (vec![2, 3], vec![2]) && !w.drawn("dt-apply"));

        // Chosen otherwise while the question stands, by the Web API: nothing is done, and that is said.
        w.update_model(|m, _| m.toaster.toasts.clear());
        tick(&mut w, 1);
        w.click_at("dt-delete-files");
        asked(&mut w);
        let b = w.read(|m| m.backend());
        let all_but = |skip: u32| (0..9).filter(|i| ![2, skip].contains(i)).collect::<Vec<u32>>();
        futures::executor::block_on(b.files().set_files(&hash, all_but(4))).unwrap();
        w.click_at("confirm-ok");
        said(&mut w, ToastTone::Error);
        assert_eq!(skipped(&mut w, &hash), (vec![2, 4], vec![2]), "{look:?}");
        w.click_at("dt-discard");
        w.frames(2);

        // All of them.
        w.click_at("ft-all");
        w.frames(2);
        w.click_at("ft-all");
        w.frames(2);
        w.click_at("dt-delete-files");
        asked(&mut w);
        w.click_at("confirm-ok");
        w.tick_until("it stands without files", |w| has_none(w, &hash) && !w.drawn("dt-apply"));
    }
}

/// Issue #216: unticked files that are not on the disk any more: the window says so at once, and the button goes.
#[gpui_kit::test]
fn unticked_files_that_are_not_there_are_told_of(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    for look in [Look::Classic, Look::Tablo] {
        for several in [true, false] {
            let mut w = open(cx, look);
            let hash = files_of(&mut w, look, sintel);
            tick(&mut w, 1);
            if several {
                tick(&mut w, 2);
            }
            w.click_at("dt-apply");
            w.tick_until("the button comes", |w| w.drawn("dt-delete-unticked"));
            THESE_GONE.set(true);
            w.click_at("dt-delete-unticked");
            let text = said(&mut w, ToastTone::Ok);
            THESE_GONE.set(false);
            let one = "Nothing of “02 — part 2.mkv” is on the disk";
            assert_eq!(text, if several { "Nothing of the unticked files is left on the disk" } else { one }, "{look:?}");
            assert!(w.read(|m| m.win.confirm.is_none()), "{look:?}: nothing to ask");
            let gone = if several { vec![1, 2] } else { vec![1] };
            assert_eq!(skipped(&mut w, &hash), (gone.clone(), gone), "{look:?}");
            w.tick_until("there is nothing to offer any more", |w| !w.drawn("dt-delete-unticked"));
        }
    }
}

/// Nor is any other file of the torrent there: they may only be away, so nothing is done without a yes, and that is for
/// good only then.
#[gpui_kit::test]
fn unticked_files_that_may_be_away_are_asked_about(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    for (look, lang) in [(Look::Classic, Lang::En), (Look::Tablo, Lang::Ru)] {
        crate::i18n::set_lang(lang);
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, sintel);
        tick(&mut w, 1);
        tick(&mut w, 2);
        w.click_at("dt-apply");
        w.tick_until("the button comes", |w| w.drawn("dt-delete-unticked"));
        FOLDERS_GONE.set(true);
        let ask = |w: &mut Win| {
            w.click_at("dt-delete-unticked");
            assert_eq!(asked(w), if lang == Lang::En { "Not found: 2 files" } else { "Не найдено: 2 файла" }, "{look:?}");
        };
        ask(&mut w);
        w.click_at("confirm-cancel");
        w.frames(2);
        assert_eq!(skipped(&mut w, &hash).1, Vec::<u32>::new(), "{look:?}: nothing without a yes");
        ask(&mut w);
        w.click_at("confirm-ok");
        said(&mut w, ToastTone::Ok);
        FOLDERS_GONE.set(false);
        assert_eq!(skipped(&mut w, &hash), (vec![1, 2], vec![1, 2]), "{look:?}");
    }
    crate::i18n::set_lang(Lang::En);
}

/// One that is ticked again, and not applied yet, is wanted: its menu asks.
#[gpui_kit::test]
fn a_tick_that_waits_for_apply_counts(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    let mut w = open(cx, Look::Classic);
    let hash = files_of(&mut w, Look::Classic, sintel);
    tick(&mut w, 1);
    w.click_at("dt-apply");
    w.tick_until("applied", |w| !w.drawn("dt-apply"));
    tick(&mut w, 1);
    THESE_GONE.set(true);
    right_click(&mut w, "ft-line-1");
    w.click_at("file-menu-delete");
    assert_eq!(asked(&mut w), "“02 — part 2.mkv” is not on the disk");
    w.click_at("confirm-cancel");
    THESE_GONE.set(false);
    assert_eq!(skipped(&mut w, &hash).1, Vec::<u32>::new());
}

/// Issue #217: an unticked file says how much of it is on the disk, until it is deleted.
#[gpui_kit::test]
fn an_unticked_file_says_what_is_on_the_disk(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    files_of(&mut w, Look::Classic, sintel);
    assert!(!w.drawn("ft-kept-1"));
    tick(&mut w, 1);
    assert!(w.drawn("ft-kept-1"), "as soon as the tick is off");
    w.click_at("dt-apply");
    w.tick_until("applied", |w| !w.drawn("dt-apply") && w.drawn("ft-kept-1"));
    w.click_at("dt-delete-unticked");
    asked(&mut w);
    w.click_at("confirm-ok");
    w.tick_until("the line says so", |w| w.drawn("ft-gone-1") && !w.drawn("ft-kept-1"));
}

/// Issue #191: when none of the files is on the disk the window says so, and a yes only marks them. Ticked ones are
/// asked about: they are not downloaded after it.
#[gpui_kit::test]
fn files_that_are_not_there_are_only_marked(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, sintel);
        let ask = |w: &mut Win| {
            right_click(w, "ft-line-1");
            w.click_at("file-menu-delete");
            assert_eq!(asked(w), "“02 — part 2.mkv” is not on the disk", "{look:?}");
        };
        // It comes back while the question stands open: a yes to marking it deletes nothing.
        THESE_GONE.set(true);
        ask(&mut w);
        THESE_GONE.set(false);
        w.click_at("confirm-ok");
        assert!(said(&mut w, ToastTone::Error).contains("changed meanwhile"), "{look:?}");
        assert_eq!(skipped(&mut w, &hash).1, Vec::<u32>::new(), "{look:?}");
        THESE_GONE.set(true);
        ask(&mut w);
        assert!(w.read(|m| !m.win.confirm.as_ref().unwrap().danger), "nothing is lost by it");
        w.click_at("confirm-ok");
        assert_eq!(said(&mut w, ToastTone::Ok), "Marked as deleted: 1 file", "{look:?}");
        THESE_GONE.set(false);
        assert_eq!(skipped(&mut w, &hash), (vec![1], vec![1]), "{look:?}");
        w.tick_until("there is nothing to offer", |w| !w.drawn("dt-delete-unticked"));
    }
}

#[gpui_kit::test]
fn a_seeds_files_are_never_offered_for_deletion(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Classic);
    files_of(&mut w, Look::Classic, |t| t.kind == Kind::Air && t.name.starts_with("Blender"));
    right_click(&mut w, "ft-line-0");
    assert!(w.drawn("file-menu-copy"));
    assert!(!w.drawn("file-menu-delete") && !w.drawn("file-menu-rename"));
}

/// Issue #111: unticked files still on the disk have a button over the list, not only a line of a
/// menu. While the bar with Apply asks about those unticked just now it is not there, and the lines
/// under it stay where they are.
#[gpui_kit::test]
fn unticked_files_have_a_button_over_the_list(cx: &mut TestAppContext) {
    let _lang = crate::i18n::own_lang();
    crate::i18n::set_lang(Lang::En);
    for look in [Look::Classic, Look::Tablo] {
        let mut w = open(cx, look);
        let hash = files_of(&mut w, look, sintel);
        const BUTTON: &str = "dt-delete-unticked";
        assert!(!w.drawn(BUTTON), "{look:?}: nothing is unticked");
        tick(&mut w, 1);
        assert!(w.drawn("dt-delete-files") && !w.drawn(BUTTON), "{look:?}: the bar asks already");
        w.click_at("dt-apply");
        w.tick_until("the button comes", |w| w.drawn(BUTTON) && !w.drawn("dt-apply"));

        // Another one unticked, and back.
        let line = |w: &mut Win| bounds(w, "ft-line-0".to_owned()).unwrap().top();
        let stood = line(&mut w);
        tick(&mut w, 2);
        assert!(w.drawn("dt-delete-files") && !w.drawn(BUTTON), "{look:?}");
        assert_eq!(line(&mut w), stood, "{look:?}: the lines stay");
        tick(&mut w, 2);
        assert!(w.drawn(BUTTON), "{look:?}");
        // Ticked again, there is nothing to delete.
        tick(&mut w, 1);
        assert!(!w.drawn(BUTTON), "{look:?}");
        assert_eq!(line(&mut w), stood, "{look:?}: the lines stay");
        tick(&mut w, 1);

        w.click_at(BUTTON);
        assert_eq!(asked(&mut w), "Delete “02 — part 2.mkv” from the disk?", "{look:?}");
        w.click_at("confirm-ok");
        assert_eq!(said(&mut w, ToastTone::Ok), "Deleted from the disk: 1 file", "{look:?}");
        assert_eq!(skipped(&mut w, &hash), (vec![1], vec![1]), "{look:?}");
        w.tick_until("nothing is left to delete", |w| !w.drawn(BUTTON));
    }
}
