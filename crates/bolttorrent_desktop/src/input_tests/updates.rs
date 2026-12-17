//! Updates of BoltTorrent in the real window: the group in Settings from «Проверить» to the new
//! version, the toasts that tell of one, and when the window may restart by itself.

use std::time::Duration;

use gpui_kit::TestAppContext;

use super::{Win, open, open_with};
use crate::{
    api::{
        BackendEvent, FoundUpdate, UpdateFault, UpdateMode, UpdatePhase, UpdateView,
        demo::Scenario,
    },
    model::{SettingsSection, StartOptions},
    prefs::{Look, Prefs},
};

const LONG: Duration = Duration::from_secs(3600);

fn out(phase: UpdatePhase) -> UpdateView {
    UpdateView {
        installed: true,
        phase,
        found: Some(FoundUpdate {
            version: "9.1.0".into(),
            size: 60_000_000,
            notes: Default::default(),
        }),
        ..UpdateView::default()
    }
}

impl Win {
    fn news(&mut self, v: UpdateView) {
        self.update_model(|m, cx| m.on_event(BackendEvent::Update(Box::new(v)), cx));
    }

    fn mode(&mut self, mode: UpdateMode) {
        self.update_model(|m, cx| {
            m.save_app_settings("", |a| a.behaviour.updates = mode, cx);
        });
    }

    fn toasts(&mut self) -> Vec<(String, bool)> {
        self.read(|m| m.toasts.iter().map(|t| (t.text.clone(), t.action.is_some())).collect())
    }
}

/// Check, download and restart with the one button of the row, in both looks; the new version
/// says it is there.
#[gpui_kit::test]
fn one_button_leads_to_the_new_version(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = open(cx, look);
        w.mode(UpdateMode::Ask);
        w.update_model(|m, cx| m.look_for_updates(cx));
        assert_eq!(w.read(|m| m.settings_section), SettingsSection::General);
        w.wait(|m| m.update.phase == UpdatePhase::Found);
        w.frames(3);
        w.click_at("set-update-go");
        w.wait(|m| m.update.phase == UpdatePhase::Ready);
        w.frames(3);
        assert!(w.toasts().is_empty(), "{look:?}: Settings is open, its row says it");
        let before = w.read(|m| m.update.current.clone());
        w.click_at("set-update-go");
        w.wait(|m| m.update.updated_from.is_some());
        assert_eq!(w.read(|m| m.update.updated_from.clone()), Some(before));
        assert_eq!(w.toasts().len(), 1, "{look:?}: it says that it was updated");
    }
}

/// With «Устанавливать» one press on «Проверить» is enough.
#[gpui_kit::test]
fn a_check_goes_on_to_the_download_by_itself(cx: &mut TestAppContext) {
    let start = StartOptions {
        open: Some("updates".into()),
        ..StartOptions::default()
    };
    let mut w = open_with(cx, Look::Tablo, Scenario::Normal, Prefs::default(), start);
    w.frames(3);
    w.click_at("set-update-go");
    w.wait(|m| m.update.phase == UpdatePhase::Ready);
}

#[gpui_kit::test]
fn a_toast_tells_of_a_version_once(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    // It downloads by itself: nothing to say until it is here.
    w.news(out(UpdatePhase::Found));
    assert!(w.toasts().is_empty());
    w.news(out(UpdatePhase::Downloading { done: 1, total: 2 }));
    w.news(out(UpdatePhase::Ready));
    let toasts = w.toasts();
    assert_eq!(toasts.len(), 1);
    assert!(toasts[0].0.contains("9.1.0") && toasts[0].1, "with a button: {toasts:?}");
    w.news(out(UpdatePhase::Checking));
    w.news(out(UpdatePhase::Ready));
    assert_eq!(w.toasts().len(), 1, "the same news is no news");

    // «Сообщать»: the version being out is the news.
    let mut w = open(cx, Look::Classic);
    w.mode(UpdateMode::Ask);
    w.news(out(UpdatePhase::Found));
    assert_eq!(w.toasts().len(), 1);

    // A failed check is the row's matter, a failed installation is everybody's.
    let mut w = open(cx, Look::Tablo);
    let offline = Some(UpdateFault::Offline("no route".into()));
    w.news(UpdateView { fault: offline, ..UpdateView::default() });
    assert!(w.toasts().is_empty());
    let failed = UpdateView { fault: Some(UpdateFault::Install(Some(8))), ..out(UpdatePhase::Ready) };
    w.news(failed.clone());
    w.news(failed);
    assert_eq!(w.toasts().len(), 1, "once, and no «downloaded» beside it");
}

#[gpui_kit::test]
fn the_window_restarts_alone_only_when_nobody_is_looking(cx: &mut TestAppContext) {
    let mut w = open_with(
        cx,
        Look::Tablo,
        Scenario::Empty,
        Prefs::default(),
        StartOptions::default(),
    );
    let may = |w: &mut Win, unseen: Duration| w.read(|m| m.may_update_alone(unseen));
    assert!(!may(&mut w, LONG), "nothing is downloaded");
    w.news(out(UpdatePhase::Ready));
    assert!(may(&mut w, LONG));
    assert!(!may(&mut w, Duration::from_secs(60)), "a minute in the tray is not long");

    w.mode(UpdateMode::Ask);
    assert!(!may(&mut w, LONG), "the user wanted to be asked");
    w.mode(UpdateMode::Auto);
    w.news(UpdateView { alone: false, ..out(UpdatePhase::Ready) });
    assert!(!may(&mut w, LONG), "it has failed twice already");
    w.news(UpdateView { installed: false, ..out(UpdatePhase::Ready) });
    assert!(!may(&mut w, LONG), "a portable copy");
    w.news(out(UpdatePhase::Ready));

    w.update_model(|m, cx| m.open_create(true, cx));
    assert!(!may(&mut w, LONG), "a form is open");
    w.update_model(|m, cx| m.open_create(false, cx));
    assert!(may(&mut w, LONG));
    w.update_model(|m, _| {
        let mut s = m.snap.as_deref().expect("a snapshot").clone();
        s.down_bps = 3_000_000;
        m.snap = Some(std::sync::Arc::new(s));
    });
    assert!(!may(&mut w, LONG), "something is coming in");

    // In sight, the clock of «out of sight» does not run.
    w.update_model(|m, cx| m.update_alone(cx));
    assert_eq!(w.read(|m| m.update.phase.clone()), UpdatePhase::Ready);
}
