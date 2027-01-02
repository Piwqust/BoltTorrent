//! The window's part of updating BoltTorrent (`bolttorrent_services::update` does the work): what the
//! services tell of new versions, the window of their news, the buttons, and installing a
//! downloaded version when nobody is looking.
//!
//! A newer version is said once, by the pill in the title bar (`views::update`), which stays there: no
//! note comes and goes for it. One press on it puts the version in, and afterwards it leads to what is new. A note
//! comes for what the person has to hear: that BoltTorrent could not be updated, and the answer to «Проверить обновления».

use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{AsyncApp, Context, WeakEntity};

use crate::{
    api::{UpdateFault, UpdateMode, UpdatePhase, UpdateView},
    i18n::{L, Lf},
    model::{AppModel, SettingsSection, ToastAction, ToastTone},
    views::{
        session_ctl::{Confirm, Leaving, leave},
        settings::updates::fault_words,
        update::{
            news::NewsOf,
            say::{Say, Trouble, say},
            wipe::{Place, Places},
        },
    },
};

/// The window must have been out of sight this long before BoltTorrent restarts by itself.
const UNSEEN: Duration = Duration::from_secs(10 * 60);
/// Less than this coming in is no download worth waiting for, bytes a second.
const TRICKLE: u64 = 10 * 1024;
/// The note that answers «Проверить обновления», and the one of an installation that failed.
const CHECK: &str = "update-check";
const FAILED: &str = "update-failed";
/// The pill leads to the news of a version that has just gone in for so long, or until they are read.
const NEW: Duration = Duration::from_secs(24 * 3600);

/// New versions of BoltTorrent.
#[derive(Default)]
pub struct UpdatesState {
    /// How the services say it stands.
    pub view: UpdateView,
    /// Where the buttons stand that the light of an update comes from.
    pub places: Places,
    /// Since when this version is here, while its news have not been looked at.
    new_since: Option<Instant>,
    watch: UpdateWatch,
}

/// What the window remembers about updates besides the services' view.
#[derive(Default)]
struct UpdateWatch {
    /// How things stood before the look that is going on.
    phase: UpdatePhase,
    /// The person asked whether there is a newer version and has no answer yet.
    asked: bool,
    /// Since when the window is out of sight.
    hidden: Option<Instant>,
}

impl AppModel {
    /// What there is to say of a newer version now (`views::update::say`).
    pub fn update_say(&self) -> Say {
        let v = &self.updates.view;
        let phase = match &v.phase {
            UpdatePhase::Checking if v.found.is_some() => &self.updates.watch.phase,
            now => now,
        };
        say(v, phase, self.update_mode())
    }

    /// What the pill says: that, or that this version has just gone in.
    pub fn pill_say(&self) -> Say {
        match self.update_say() {
            Say::Nothing if self.updates.new_since.is_some_and(|s| s.elapsed() < NEW) => {
                Say::New(self.updates.view.current.clone())
            }
            say => say,
        }
    }

    /// The services' news about a version.
    pub(crate) fn take_update(&mut self, v: UpdateView, cx: &mut Context<Self>) {
        let old = std::mem::replace(&mut self.updates.view, v.clone());
        if v.phase != UpdatePhase::Checking {
            self.updates.watch.phase = v.phase.clone();
        }
        if let Some(tray) = cx.try_global::<crate::tray::Tray>() {
            tray.set_update(match self.update_say() {
                Say::Ready(version) => Some(version),
                _ => None,
            });
        }
        // Installed (the demo goes on without a restart), or taken back: nothing to show there.
        if v.found.is_none() && self.dialogs.news == Some(NewsOf::Update) {
            self.dialogs.news = None;
        }
        if v.updated_from.is_some() && old.updated_from.is_none() {
            self.updates.new_since = Some(Instant::now());
        }
        if let Some(f @ (UpdateFault::Install(_) | UpdateFault::NotAllowed)) = &v.fault
            && old.fault.as_ref() != Some(f)
        {
            let text = fault_words(f);
            let more = ToastAction::new(L("What to do", "Что делать"), |m, cx| m.open_news(cx));
            self.toast_instead(FAILED, text, ToastTone::Error, None, Some(more), cx);
        }
        if self.updates.watch.asked && v.phase != UpdatePhase::Checking {
            self.answer_check(&v, cx);
        }
    }

    /// What «Проверить обновления» found: the news, where nothing else is open, or a note.
    fn answer_check(&mut self, v: &UpdateView, cx: &mut Context<Self>) {
        self.updates.watch.asked = false;
        self.dismiss_topic(CHECK, cx);
        if let Some(fault) = &v.fault {
            let again = ToastAction::new(L("Try again", "Повторить"), |m, cx| {
                m.look_for_updates(cx)
            });
            let text = fault_words(fault);
            self.toast_instead(CHECK, text, ToastTone::Error, Some(12), Some(again), cx);
        } else if v.found.is_some() {
            // It was asked for; but what was opened meanwhile is not covered, the pill is there.
            if !self.open_over_main() {
                self.open_news(cx);
            }
        } else {
            let text = Lf!(
                "You have the latest version, {current}",
                "У вас последняя версия, {current}",
                current = v.current,
            );
            let news = self.whats_new_action();
            self.toast_instead(CHECK, text, ToastTone::Ok, Some(8), news, cx);
        }
    }

    pub fn update_mode(&self) -> UpdateMode {
        self.app
            .as_ref()
            .map_or(UpdateMode::default(), |a| a.behaviour.updates)
    }

    // ---- the news ----------------------------------------------------------------------------

    /// A press on the pill. A version that is here goes in at once; over something a restart would lose, and in every
    /// other state, the news open and say what next.
    pub fn press_update(&mut self, cx: &mut Context<Self>) {
        match self.pill_say() {
            Say::Ready(_) if self.updates.view.phase == UpdatePhase::Ready && !self.lost_by_a_restart() => {
                self.install_from(Some(Place::Pill), cx);
            }
            Say::New(_) => self.open_whats_new(cx),
            _ => self.open_news(cx),
        }
    }

    /// The news of the newer version with the button that puts it in. From the disk image there is something to
    /// do first.
    pub fn open_news(&mut self, cx: &mut Context<Self>) {
        match self.update_say() {
            Say::Nothing => self.dialogs.news = Some(NewsOf::Current),
            Say::Trouble(Trouble::Image { can_move }, _) => self.ask_move(can_move),
            _ => self.show_news(cx),
        }
        cx.notify();
    }

    /// The news of the newer version, whatever stands in its way.
    pub fn show_news(&mut self, cx: &mut Context<Self>) {
        // It says at its foot what the note said.
        self.dismiss_topic(FAILED, cx);
        self.dialogs.news = Some(NewsOf::Update);
        cx.notify();
    }

    /// «Что нового»: what the version that runs brought.
    pub fn open_whats_new(&mut self, cx: &mut Context<Self>) {
        // The pill that leads here has done its work.
        self.updates.new_since = None;
        self.dialogs.news = Some(NewsOf::Current);
        cx.notify();
    }

    pub fn close_news(&mut self, cx: &mut Context<Self>) {
        self.dialogs.news = None;
        cx.notify();
    }

    /// The button of a note about the version that runs.
    pub fn whats_new_action(&self) -> Option<ToastAction> {
        Some(ToastAction::new(L("What's new", "Что нового"), |m, cx| m.open_whats_new(cx)))
    }

    /// Settings → General, brought to a row of «Обновления».
    pub fn show_updates(&mut self, row: &str, cx: &mut Context<Self>) {
        self.opens.settings = Some(format!("jump:{row}"));
        self.open_settings(true, Some(SettingsSection::General), cx);
    }

    // ---- a Mac: from the disk image into Applications ----------------------------------------------

    /// The question before BoltTorrent moves itself into Applications, or how to do it by hand.
    fn ask_move(&mut self, can_move: bool) {
        let title = L(
            "BoltTorrent is not installed yet",
            "BoltTorrent ещё не\u{a0}установлен",
        );
        self.win.confirm = Some(if can_move {
            Confirm {
                title: title.to_owned(),
                about: None,
                text: L(
                    "It runs from the disk image and can't update itself there. It will move to Applications, open from there and eject the image. Your torrents and settings stay.",
                    "Он запущен с\u{a0}образа диска и\u{a0}обновляться там не\u{a0}может. BoltTorrent переместит себя в\u{a0}«Программы», откроется оттуда и\u{a0}извлечёт образ. Раздачи и\u{a0}настройки останутся.",
                )
                .to_owned(),
                ok: L("Move to Applications", "Переместить в\u{a0}«Программы»").to_owned(),
                danger: false,
                run: Rc::new(|m: &mut AppModel, cx: &mut Context<AppModel>| m.move_to_applications(cx)),
                other: None,
            }
        } else {
            Confirm {
                title: title.to_owned(),
                about: None,
                text: L(
                    "It runs from the disk image and can't update itself there. Quit it, drag it to Applications in the image's window and open it from there.",
                    "Он запущен с\u{a0}образа диска и\u{a0}обновляться там не\u{a0}может. Завершите его, перетащите в\u{a0}«Программы» в\u{a0}окне образа и\u{a0}откройте оттуда.",
                )
                .to_owned(),
                ok: L("Quit BoltTorrent", "Завершить BoltTorrent").to_owned(),
                danger: false,
                run: Rc::new(crate::views::session_ctl::leave),
                other: None,
            }
        });
    }

    /// BoltTorrent copies itself into Applications and opens from there once this one has quit.
    pub fn move_to_applications(&mut self, cx: &mut Context<Self>) {
        let call = self.backend().updates().move_to_applications();
        let what = L(
            "Couldn't move BoltTorrent",
            "Не удалось переместить BoltTorrent",
        );
        self.then_quit(what, call, cx);
    }

    // ---- looking, downloading, installing -----------------------------------------------------------

    /// «Проверить обновления» of the menus and the palette: the news when there is a newer
    /// version, else a look and its answer where the person is.
    pub fn look_for_updates(&mut self, cx: &mut Context<Self>) {
        if self.update_say() != Say::Nothing {
            return self.open_news(cx);
        }
        self.updates.watch.asked = true;
        self.dismiss_topic(CHECK, cx);
        let text = L("Looking for a newer version…", "Ищем новую версию…");
        self.toast_instead(CHECK, text, ToastTone::Info, Some(60), None, cx);
        if self.updates.view.phase != UpdatePhase::Checking {
            self.check_update(cx);
        }
    }

    pub fn check_update(&mut self, cx: &mut Context<Self>) {
        let call = self.backend().updates().check();
        self.act(
            L("Couldn't check for updates", "Не удалось проверить обновления"),
            call,
            cx,
        )
        .detach();
    }

    pub fn download_update(&mut self, cx: &mut Context<Self>) {
        let call = self.backend().updates().download();
        self.act(
            L("Couldn't download the update", "Не удалось скачать обновление"),
            call,
            cx,
        )
        .detach();
    }

    pub fn cancel_update(&mut self, cx: &mut Context<Self>) {
        let call = self.backend().updates().cancel();
        self.act(L("Couldn't cancel", "Не удалось отменить"), call, cx)
            .detach();
    }

    /// Starts the installer of the downloaded version and quits; it starts BoltTorrent again, in
    /// the tray if that is where it was.
    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        self.install_from(None, cx);
    }

    /// The same; `button`: the one that was pressed for it, which its light gathers in.
    pub fn install_from(&mut self, button: Option<Place>, cx: &mut Context<Self>) {
        if self.updates.view.phase != UpdatePhase::Ready {
            return;
        }
        self.light_gathers(button, cx);
        let call = self.backend().updates().install(!self.shown);
        let what = L("Couldn't start the update", "Не удалось начать обновление");
        self.then_quit(what, call, cx);
    }

    /// The next BoltTorrent is about to come: this one saves everything and closes its engine. Its window
    /// stays until the next one's is there, where the system has a way for that.
    pub fn make_way(&mut self, cx: &mut Context<Self>) {
        if self.win.leaving != Leaving::Standing {
            self.win.makes_way = true;
            leave(self, cx);
        }
    }

    /// The window stands from now on, and nothing is left behind it. False: it cannot, and quits.
    pub(crate) fn stand(&mut self, cx: &mut Context<Self>) -> bool {
        use crate::{handover::MakeWay, sys, tray::Tray};
        /// A restart is over in this time as a rule: nothing need be said of it.
        const A_MOMENT: Duration = Duration::from_millis(1500);
        let Some(way) = cx.try_global::<MakeWay>().cloned() else { return false };
        // With nothing of it to be seen there is nothing to gain by it; Windows has its place in the taskbar to keep.
        #[cfg(unix)]
        if !self.shown || sys::main_stands().is_none() {
            return false;
        }
        self.save_what_waits(cx);
        self.save_main_place();
        crate::later::finish();
        #[cfg(windows)]
        let window = {
            let without = crate::views::mini::out_of_sight(cx);
            sys::main_stands().or(without.then_some(crate::handover::Stood::NOWHERE))
        };
        #[cfg(unix)]
        let window = sys::main_stands();
        // Somebody else puts the new files in (the installer, a new build): it is seen all the same.
        if window.is_some_and(|w| w.how.seen()) {
            self.light_gathers(None, cx);
        }
        self.leave_a_note(window);
        self.save_nothing_more();
        self.win.leaving = Leaving::Standing;
        #[cfg(windows)]
        if window.is_some_and(|w| w.front) {
            sys::let_the_next_in_front();
        }
        #[cfg(target_os = "macos")]
        if let Some(look) = sys::main_target().and_then(sys::look_at) {
            sys::let_the_next_draw();
            let asked = crate::handover::shows_itself(look);
            cx.spawn(async move |_, _: &mut AsyncApp| {
                if let Ok(done) = asked.recv().await {
                    // Not sooner: macOS would let the next one in front before there is anything of it to see.
                    sys::let_the_next_in_front();
                    let _ = done.send(());
                }
            })
            .detach();
        }
        #[cfg(target_os = "linux")]
        self.answers_the_next(cx);
        let ends = way.stand();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(A_MOMENT).await;
            let _ = this.update(cx, |m, cx| {
                m.win.stands_long = true;
                cx.notify();
            });
        })
        .detach();
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            let _ = ends.recv().await;
            // All at once: the windows, the icon, and then the program.
            #[cfg(not(target_os = "linux"))]
            sys::hide_every_window();
            cx.update(|cx| {
                #[cfg(target_os = "linux")]
                sys::remove_every_window(cx);
                cx.set_global(Tray::default());
                cx.quit();
            });
        })
        .detach();
        cx.notify();
        true
    }

    /// The next BoltTorrent asks what this window looks like, and what the desktop calls it (`sys::before_it_is_seen`).
    #[cfg(target_os = "linux")]
    fn answers_the_next(&mut self, cx: &mut Context<Self>) {
        use crate::{handover, sys, views::mini};
        /// The picture is of a frame drawn for it: the window is drawn until there is one.
        const FRAME: Duration = Duration::from_millis(15);
        const FRAMES: usize = 40;
        if let Some(look) = sys::look_at_main_then() {
            let asked = handover::shows_itself(look);
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let Ok(done) = asked.recv().await else { return };
                let light = this.update(cx, |m, _| m.light_needs()).unwrap_or_default();
                cx.background_executor().timer(light).await;
                let _ = done.send(());
                for _ in 0..FRAMES {
                    cx.background_executor().timer(FRAME).await;
                    cx.update(|cx| cx.refresh_windows());
                    if asked.is_closed() {
                        break;
                    }
                }
            })
            .detach();
        }
        let asked = handover::names_itself();
        cx.spawn(async move |_, cx: &mut AsyncApp| {
            while let Ok(now) = asked.recv().await {
                let handover::Name::Tell(answer) = now else {
                    sys::takes_name_back();
                    continue;
                };
                let name = cx.update(|cx| {
                    mini::main_window(cx)?.update(cx, |_, window, _| sys::name_itself(window)).ok().flatten()
                });
                if let Err(e) = answer.send(name) {
                    tracing::debug!("Too late for the window's name: {e}");
                    sys::takes_name_back();
                }
            }
        })
        .detach();
    }

    /// The first start after an update from a version before 2.8.3, which kept one thing alone: that
    /// Statistics were open. What came after it leaves a note (`crate::handover`).
    pub(crate) fn reopen_after_update(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.prefs.reopen_stats) {
            return;
        }
        if let Some(path) = self.prefs_path()
            && let Err(e) = crate::prefs::forget_reopen_stats(&path)
        {
            tracing::warn!("Could not note that the tab is open again: {e:#}");
        }
        self.open_stats(cx);
    }

    /// «Обновить» of the tray. Over something half done the window comes up with the news instead:
    /// a restart would lose it.
    pub fn update_from_the_tray(&mut self, cx: &mut Context<Self>) -> bool {
        let at_once = if self.win.locked {
            self.win.held.is_empty()
        } else {
            !self.half_done()
        };
        if at_once {
            self.install_update(cx);
        } else if !self.win.locked {
            self.open_news(cx);
        }
        at_once
    }

    /// `call` hands BoltTorrent over to its next copy: after an Ok this one quits.
    fn then_quit(
        &mut self,
        what: &'static str,
        call: crate::api::Call<()>,
        cx: &mut Context<Self>,
    ) {
        let task = self.act(what, call, cx);
        let demo = self.is_demo();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let goes = task.await.is_some();
            let Ok(light) = this.update(cx, |m, cx| {
                if !goes {
                    m.light_ebbs(cx);
                }
                m.light_needs()
            }) else {
                return;
            };
            if !goes {
                return;
            }
            if !light.is_zero() {
                cx.background_executor().timer(light).await;
            }
            let _ = this.update(cx, |m, cx| {
                if demo {
                    return m.wipe_in_place(cx);
                }
                m.leave_a_note(None);
                m.make_way(cx);
            });
        })
        .detach();
    }

    // ---- by itself ---------------------------------------------------------------------------

    /// Every snapshot: a downloaded version is installed while nobody is looking.
    pub(crate) fn update_alone(&mut self, cx: &mut Context<Self>) {
        // A locked window keeps what came meanwhile until the password (`Held`): a restart would
        // lose it.
        let unseen = !self.shown
            && !self.prefs.mini.open
            && !self.win.panels_up
            && !self.win.locked;
        if !unseen {
            self.updates.watch.hidden = None;
            return;
        }
        let since = *self.updates.watch.hidden.get_or_insert_with(Instant::now);
        if self.may_update_alone(since.elapsed()) {
            self.updates.watch.hidden = None;
            self.install_update(cx);
        }
    }

    /// Something a restart would lose: any window open over the list (a torrent being added, a page
    /// of Settings, what a search found, a question), things that wait for the password, words
    /// typed into the filter.
    fn half_done(&self) -> bool {
        self.lost_by_a_restart() || !self.list.search.is_empty()
    }

    /// The same for somebody who looks at the window and presses the button: what is in the filter comes along
    /// (`crate::handover`).
    fn lost_by_a_restart(&self) -> bool {
        self.adding.gate.is_some() || self.open_over_main() || !self.main.unsent.is_empty() || !self.win.held.is_empty()
    }

    /// Whether the window, out of sight for `unseen`, may restart to update: nothing comes in,
    /// nothing is being checked, moved or watched, and nothing is left half done.
    pub(crate) fn may_update_alone(&self, unseen: Duration) -> bool {
        let v = &self.updates.view;
        let waits = v.phase == UpdatePhase::Ready
            && v.installed()
            && v.alone
            && self.update_mode() == UpdateMode::Auto;
        waits
            && unseen >= UNSEEN
            && !self.half_done()
            && !self.backend().busy()
            && self.snap.as_deref().is_some_and(|s| {
                s.down_bps < TRICKLE
                    && !s.torrents.iter().any(|t| t.state.on_files())
            })
    }
}
