//! The window's part of qBittorrent's session control and Behaviour: pausing the whole
//! session, the lock (Ctrl+Alt+L), confirmations before quitting and checking, the speeds in
//! the window's title, and how often the window takes the engine's figures. The state lives in
//! `AppModel::win`; the two dialogs are `dialogs::confirm` and `dialogs::lock`.

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{App, Context, Entity, Window};

use crate::{
    api::{StateName, Torrent},
    format,
    i18n::{L, Lang, lang},
    model::{AppModel, SettingsSection, ToastRun, ToastTone},
};

/// A question the window asks before doing something (`dialogs::confirm`).
#[derive(Clone)]
pub struct Confirm {
    pub title: String,
    pub text: String,
    pub ok: String,
    pub danger: bool,
    pub run: ToastRun,
}

#[derive(Default)]
pub struct WindowState {
    /// The lock is on: the window shows only its password box.
    pub locked: bool,
    /// The open question, if any.
    pub confirm: Option<Confirm>,
    /// When the window last took the engine's figures (the refresh interval).
    pub snap_at: Option<Instant>,
    /// The log opens on its Peers page, once (`--open logpeers`).
    pub logs_peers: bool,
}

/// Whether the session of the open tab (either in the merged one) is paused, as the engine
/// keeps it: also when no torrent waits for the pause (paused with nothing running).
pub fn session_paused(m: &AppModel) -> bool {
    m.backend().session_paused(m.scope())
}

/// Torrents that are downloading or seeding now (what "active" means when quitting).
pub fn active(list: &[&Torrent]) -> usize {
    list.iter()
        .filter(|t| matches!(t.state, StateName::Downloading | StateName::Seeding))
        .count()
}

/// Pauses or resumes the session of the open tab (both in the merged one).
pub fn pause<V: 'static>(model: &Entity<AppModel>, paused: bool, cx: &mut Context<V>) {
    model.update(cx, |m, cx| pause_in(m, paused, cx));
}

/// `pause` from inside the model (the palette).
pub fn pause_in(m: &mut AppModel, paused: bool, cx: &mut Context<AppModel>) {
    {
        let scope = m.scope();
        let call = m.backend().pause_session(scope, paused);
        let what = if paused {
            L(
                "Couldn't pause the session",
                "Не удалось приостановить сессию",
            )
        } else {
            L(
                "Couldn't resume the session",
                "Не удалось возобновить сессию",
            )
        };
        let task = m.act(what, call, cx);
        cx.spawn(
            async move |this: gpui_kit::WeakEntity<AppModel>, cx: &mut gpui_kit::AsyncApp| {
                let Some(n) = task.await else { return };
                let text = match (lang(), paused) {
                    (Lang::En, true) => format!("Session paused: {n} stopped"),
                    (Lang::En, false) => format!("Session resumed: {n} started again"),
                    (Lang::Ru, true) => format!("Сессия на паузе: остановлено {n}"),
                    (Lang::Ru, false) => format!("Сессия продолжена: снова запущено {n}"),
                };
                let _ = this.update(cx, |m, cx| {
                    m.toast(text, ToastTone::Ok, None, None, cx);
                });
            },
        )
        .detach();
    }
}

/// Pauses the open tab's session, or resumes it when it is paused.
pub fn toggle<V: 'static>(model: &Entity<AppModel>, cx: &mut Context<V>) {
    let paused = session_paused(model.read(cx));
    pause(model, !paused, cx);
}

/// Ctrl+Alt+L: locks the window, or, without a password yet, opens the page to set one.
pub fn lock<V: 'static>(model: &Entity<AppModel>, cx: &mut Context<V>) {
    model.update(cx, lock_in);
}

/// `lock` from inside the model (the palette).
pub fn lock_in(m: &mut AppModel, cx: &mut Context<AppModel>) {
    {
        let has = m
            .app
            .as_ref()
            .is_some_and(|a| a.behaviour.lock_hash.is_some());
        if has {
            set_locked(m, true, cx);
        } else {
            m.open_settings(true, Some(SettingsSection::General), cx);
            m.toast(
                L(
                    "Set a password for the lock first",
                    "Сначала задайте пароль для блокировки",
                )
                .to_owned(),
                ToastTone::Info,
                None,
                None,
                cx,
            );
        }
    }
}

pub fn set_locked(m: &mut AppModel, locked: bool, cx: &mut Context<AppModel>) {
    if m.win.locked == locked {
        return;
    }
    m.win.locked = locked;
    if locked {
        // Nothing of the window shows over the lock.
        m.close_all_dialogs(cx);
    }
    if let Some(t) = cx.try_global::<crate::tray::Tray>() {
        t.set_locked(locked);
    }
    cx.notify();
}

/// Asks `c` (one question at a time: a new one replaces the old).
pub fn ask(m: &mut AppModel, c: Confirm, cx: &mut Context<AppModel>) {
    m.win.confirm = Some(c);
    cx.notify();
}

/// Whether quitting now should ask first: the option is on and something is active.
pub fn exit_needs_asking(m: &AppModel) -> bool {
    m.app.as_ref().is_some_and(|a| a.behaviour.confirm_exit) && active(&m.list_torrents()) > 0
}

/// The question before quitting with `n` torrents active.
pub fn exit_question(n: usize, run: ToastRun) -> Confirm {
    Confirm {
        title: L("Quit BoltTorrent?", "Закрыть BoltTorrent?").to_owned(),
        text: match lang() {
            Lang::En => format!(
                "Torrents active now: {n}. Downloads and seeding stop until BoltTorrent starts again."
            ),
            Lang::Ru => format!(
                "Сейчас работают раздачи: {n}. Загрузка и раздача остановятся до следующего запуска."
            ),
        },
        ok: L("Quit", "Выйти").to_owned(),
        danger: true,
        run,
    }
}

/// Asks whether to quit; "Quit" quits.
pub fn ask_exit(m: &mut AppModel, cx: &mut Context<AppModel>) {
    let n = active(&m.list_torrents());
    ask(m, exit_question(n, Rc::new(|_, cx| cx.quit())), cx);
}

/// File → Quit and the like: quits, or asks first when the option says so.
pub fn quit<V: 'static>(model: &Entity<AppModel>, cx: &mut Context<V>) {
    if exit_needs_asking(model.read(cx)) {
        model.update(cx, ask_exit);
    } else {
        cx.quit();
    }
}

/// The question before checking files again, when the option asks for it; `go` checks.
pub fn recheck_question(n: usize, go: ToastRun) -> Confirm {
    Confirm {
        title: L("Check the files again?", "Проверить файлы заново?").to_owned(),
        text: match lang() {
            Lang::En => format!(
                "Torrents to check: {n}. Every piece is read and verified; a download stops while it is checked."
            ),
            Lang::Ru => format!(
                "Раздач к проверке: {n}. Каждый кусок будет прочитан и сверен; загрузка на это время встанет."
            ),
        },
        ok: L("Check", "Проверить").to_owned(),
        danger: false,
        run: go,
    }
}

/// The window's title: plain, or with the speeds in front (qBittorrent's "Show speed in
/// title bar").
pub fn title_text(m: &AppModel) -> String {
    let on = m.app.as_ref().is_some_and(|a| a.behaviour.speed_in_title);
    match (&m.snap, on) {
        (Some(s), true) => match lang() {
            Lang::En => format!(
                "[D: {}, U: {}] BoltTorrent",
                format::speed(s.down_bps),
                format::speed(s.up_bps)
            ),
            Lang::Ru => format!(
                "[П: {}, О: {}] BoltTorrent",
                format::speed(s.down_bps),
                format::speed(s.up_bps)
            ),
        },
        _ => "BoltTorrent".to_owned(),
    }
}

/// Gives the window (and its taskbar button) the title of `title_text`, when it changed.
pub fn sync_title(window: &mut Window, model: &Entity<AppModel>, cx: &mut App) {
    let want = title_text(model.read(cx));
    let last = window.use_keyed_state("window-title", cx, |_, _| String::new());
    if *last.read(cx) != want {
        window.set_window_title(&want);
        last.update(cx, |s, _| *s = want);
    }
}

/// Whether a snapshot arriving at `now` is taken, with `every_ms` between two (the engine
/// sends one each 500 ms, so the default takes them all).
pub fn take_snapshot(last: &mut Option<Instant>, every_ms: u32, now: Instant) -> bool {
    // A little slack: the engine's half seconds are not exact.
    let every = Duration::from_millis(u64::from(every_ms).saturating_sub(60));
    if last.is_some_and(|t| now.duration_since(t) < every) {
        return false;
    }
    *last = Some(now);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::Kind, views::list::sort::tests::torrent};

    #[test]
    fn active_counts_downloads_and_seeds() {
        let a = torrent("a", Kind::Air, StateName::Seeding);
        let i = torrent("i", Kind::Intake, StateName::Paused);
        let d = torrent("d", Kind::Intake, StateName::Downloading);
        assert_eq!(active(&[&a, &i, &d]), 2);
    }

    #[test]
    fn a_longer_refresh_skips_snapshots() {
        let t0 = Instant::now();
        let mut last = None;
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // The default takes every one.
        assert!(take_snapshot(&mut last, 500, at(0)));
        assert!(take_snapshot(&mut last, 500, at(495)));
        // Two seconds: one in four.
        let mut last = None;
        let taken: Vec<u64> = (0..9)
            .map(|i| i * 500)
            .filter(|&ms| take_snapshot(&mut last, 2000, at(ms)))
            .collect();
        assert_eq!(taken, [0, 2000, 4000]);
    }
}
