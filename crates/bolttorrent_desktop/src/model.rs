//! The window's state: ui/src/app/store.ts as one GPUI entity. It holds what the engine said
//! (snapshot, history, events, daily totals, app settings, log lines) and the state of the UI
//! (tab, selection, filters, open dialogs, toasts). Views read it and change it through its
//! methods; engine calls go through `act`, which turns a failure into a toast.
//!
//! `AppModel` is a few things everybody asks for and a struct for each subject, which lives in the file
//! of its subject with what is done to it: `charts`, `journal`, `list`, `dialogs`, … Here: its start and
//! the engine's news (`on_event`: snapshots, log, events). What the window does with the state is in
//! `model/`, a file for a subject: `types` (tabs, filters, toasts as types), `tabs` (lists and what is
//! selected in them), `details`, `dialogs` (what is open and what Esc closes), `adding` (what the add
//! dialog is about), `under_way` (what the engine has not answered yet), `look` (language, theme, layout), `settings` (changes on their way to the engine),
//! `saved` (window.json), `journal`, `air`, `folders`, `start` (`--open` and the like), `handed` (what is
//! open, for the next BoltTorrent after an update). Beside it: `model_toasts`, `model_chart`,
//! `model_undo`, `model_update`, `model_gate`, `model_folders`.

mod types;
mod start;
mod tabs;
mod details;
mod dialogs;
mod look;
mod saved;
mod settings;
mod journal;
mod air;
mod folders;
mod handed;
mod server_add;
mod adding;
mod under_way;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use futures::channel::oneshot;
use gpui_kit::{AsyncApp, Context, EventEmitter, Task, WeakEntity};

use crate::{
    api::{
        AfterDone, AppSettings, Award, Backend, BackendEvent, Call, ChartSpan, DailyHistory,
        EngineEvent, EngineOptions, EngineSettings, EventKind, History, Kind, Link, LogLine, Snapshot,
        Source, SpeedMode, StateName, ThemePref, Torrent,
    },
    appearance::Appearance,
    format::{duration, speed},
    i18n::{L, Lf, Lang, count, lang},
    layout::{Column, Layout, Panel},
    miles::{Grown, Rank},
    model_chart::ChartsState,
    model_toasts::Toaster,
    model_update::UpdatesState,
    prefs::{JournalCleared, JournalKey, LastOpen, Look, Prefs},
    tabs::{TabId, Tabs},
    views::{
        achievements::{AwardsState, When, line::Cup},
        update::news::NewsOf,
    },
};

use adding::Adding;
use details::DetailsPanes;
use dialogs::{Dialogs, FixesList};
pub use dialogs::UpdateAsk;
use folders::FoldersSeen;
use handed::Resume;
pub use server_add::{MainServer, ServerAdd, plain_file};
use journal::{JournalState, RanksState};
use saved::PrefsFile;
use settings::SettingsSaves;
use tabs::ListState;
use types::{PerKind, cleared_text, power_message};
pub use types::{
    Brush, DetailsTab, Filter, Gate, LikeFrom, NewFeed, Order, PaneTab, RaisePanel, SettingsFile,
    RenameFiles, SettingsSection, SortKey, SpeedAsk, SpeedList, Toast, ToastAction, ToastRun, ToastTone, UiEvent, ViewMode, failed_text,
};
pub use start::{OpensWith, StartOptions};
pub use settings::{Lane, Saving};
pub use under_way::QUICK;
#[cfg(test)]
pub use under_way::WALKS;
pub use adding::source_of;
pub use air::{ADAPTER_ROW, AIR_ROW};
pub use folders::QB_ROW;

/// Seconds of history the hero shows: half an hour.
pub const SPAN: usize = 1800;

pub struct AppModel {
    backend: Arc<dyn Backend>,

    // ---- what the engine said ----
    pub snap: Option<Arc<Snapshot>>,
    /// The app's settings, with the changes made here on top (`saves`).
    pub app: Option<AppSettings>,
    pub charts: ChartsState,
    pub journal: JournalState,
    pub awards: AwardsState,
    /// What the status bar tells of them.
    pub cup: Cup,
    /// New versions of BoltTorrent.
    pub updates: UpdatesState,
    /// Bumped when feeds or their items change: the RSS window reloads them.
    pub rss_rev: u64,
    /// The torrent that was asked about last, and whether its files have other names than it gives them (issue #170).
    pub other_names: Option<(String, bool)>,
    /// A remote server is saved: Tablo's bar shows the way to it.
    pub remote_saved: bool,
    /// The main one of them, and what waits to be sent to it (issue #224).
    pub main: MainServer,
    folders: FoldersSeen,

    // ---- what is on screen ----
    /// The network of the open list, and whether Statistics stand in its place.
    pub mode: Kind,
    pub stats_open: bool,
    pub list: ListState,
    pub panes: DetailsPanes,
    pub dialogs: Dialogs,
    /// The add dialog and what waits for it.
    pub adding: Adding,
    /// The list «Что починить».
    pub fixes: FixesList,
    /// What the disk is doing (issue #181).
    pub disk: crate::views::disk::DiskWatch,
    pub toaster: Toaster,
    ranks: RanksState,
    /// The main window is on screen (not hidden in the tray, minimized or covered): the views'
    /// own loads (piece maps, peers, files) wait while it is not.
    pub shown: bool,
    /// The window is low (`theme::size::low_window`): Tablo's tiles fold.
    pub low: bool,
    /// The lock, the open question and the refresh interval (`views::session_ctl`).
    pub win: crate::views::session_ctl::WindowState,

    // ---- what comes from before and goes on after ----
    /// Language, theme, layout and the like; saved in window.json unless this is the demo.
    pub prefs: Prefs,
    prefs_file: PrefsFile,
    /// The settings changed here that are not saved yet.
    pub saves: SettingsSaves,
    /// What a page or a dialog begins with when it next shows.
    pub opens: OpensWith,
    pub resume: Resume,
}

impl EventEmitter<UiEvent> for AppModel {}
impl EventEmitter<RaisePanel> for AppModel {}

impl AppModel {
    pub fn new_with_prefs(
        backend: Arc<dyn Backend>,
        prefs: Prefs,
        prefs_path: Option<PathBuf>,
        start: StartOptions,
        cx: &mut Context<Self>,
    ) -> Self {
        let remote_saved = !backend.remote().servers().0.is_empty();
        let main = MainServer { server: backend.remote().main(), ..Default::default() };
        let asked = start != StartOptions::default();
        let mut prefs = prefs;
        if backend.is_demo() && prefs.recent_folders.is_empty() {
            prefs.recent_folders = crate::api::demo::recent_folders();
        }
        let mut m = AppModel {
            backend,
            snap: None,
            charts: Default::default(),
            journal: Default::default(),
            app: None,
            saves: Default::default(),
            rss_rev: 0,
            other_names: None,
            opens: Default::default(),
            mode: start.mode.or(prefs.last.tab).unwrap_or(Kind::Intake),
            stats_open: false,
            list: ListState { view: start.view.unwrap_or(prefs.layout.tablo.view), ..Default::default() },
            panes: DetailsPanes { pane_tab: prefs.layout.classic.pane_tab, ..Default::default() },
            adding: Default::default(),
            prefs_file: PrefsFile::at(prefs_path),
            dialogs: Default::default(),
            remote_saved,
            main,
            fixes: Default::default(),
            disk: crate::views::disk::DiskWatch::new(cx),
            low: false,
            toaster: Default::default(),
            awards: Default::default(),
            cup: Default::default(),
            prefs,
            resume: Resume::with(start),
            shown: true,
            ranks: Default::default(),
            win: Default::default(),
            updates: Default::default(),
            folders: Default::default(),
        };
        m.win.locked = m.prefs.locked;
        m.begin_on_main(asked);
        m.check_add_folder(cx);
        // A change still waiting for its save is written before the app goes.
        cx.on_app_quit(|m: &mut AppModel, cx| {
            m.save_what_waits(cx);
            std::future::ready(())
        })
        .detach();
        // Whatever changes the tab or the selection tells the model's watchers.
        cx.observe_self(Self::note_open).detach();
        m.connect(cx);
        m.watch_disk(cx);
        m
    }

    /// The engine, for calls: `model.act(what, model.backend().set_paused(h, true), cx)`.
    pub fn backend(&self) -> Arc<dyn Backend> {
        self.backend.clone()
    }

    pub fn is_demo(&self) -> bool {
        self.backend.is_demo()
    }

    // ---- reading ---------------------------------------------------------------------------

    /// The torrents of a tab, in the engine's order.
    pub fn torrents_of(&self, kind: Kind) -> Vec<&Torrent> {
        self.snap
            .as_deref()
            .map(|s| s.torrents.iter().filter(|t| t.kind == kind).collect())
            .unwrap_or_default()
    }

    pub fn torrent(&self, hash: &str) -> Option<&Torrent> {
        self.snap
            .as_deref()?
            .torrents
            .iter()
            .find(|t| t.info_hash == hash)
    }

    /// The tab a torrent is in, for `present::event_for`.
    pub fn kind_of(&self, hash: &str) -> Option<Kind> {
        self.torrent(hash).map(|t| t.kind)
    }

    /// The torrent of the open drawer.
    pub fn details_torrent(&self) -> Option<&Torrent> {
        self.torrent(self.panes.drawer.as_deref()?)
    }

    // ---- engine calls ---------------------------------------------------------------------

    /// Runs an engine call; a failure becomes the toast "`what`: reason." (like `act` of
    /// store.ts). `what` reads like "Couldn't pause": pass `L(..)`. Detach the task unless
    /// you await its answer.
    pub fn act<T: Send + 'static>(
        &mut self,
        what: impl Into<String>,
        call: Call<T>,
        cx: &mut Context<Self>,
    ) -> Task<Option<T>> {
        let what = what.into();
        cx.spawn(
            async move |this: WeakEntity<Self>, cx: &mut AsyncApp| match call.await {
                Ok(v) => Some(v),
                Err(e) => {
                    let _ = this.update(cx, |m, cx| m.failed(&what, &e, cx));
                    None
                }
            },
        )
    }

    /// The toast of a failed call: "Couldn't …: reason." and, where the reason is known, what
    /// to do about it.
    pub fn failed(&mut self, what: &str, e: &anyhow::Error, cx: &mut Context<Self>) {
        // Behind the picture there is no engine to answer any more.
        if self.win.leaving == crate::views::session_ctl::Leaving::Standing {
            return;
        }
        self.toast(failed_text(what, e), ToastTone::Error, None, None, cx);
    }

    fn connect(&mut self, cx: &mut Context<Self>) {
        let b = self.backend.clone();
        let rx = b.events();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let first =
                futures::future::try_join4(
                    b.snapshot(),
                    b.stats().history(ChartSpan::HalfHour),
                    b.settings().app_settings(),
                    b.journal().logs(),
                )
                .await;
            let ok = this.update(cx, |m, cx| match first {
                Ok((snap, history, app, logs)) => m.connected(snap, history, app, logs, cx),
                Err(e) => {
                    let why = crate::present::after_colon(&crate::present::engine_text(&format!(
                        "{e:#}"
                    )));
                    let text = Lf!("The engine did not answer: {why}", "Движок не ответил: {why}");
                    m.toast(text, ToastTone::Error, Some(0), None, cx);
                }
            });
            if ok.is_err() {
                return;
            }
            while let Ok(ev) = rx.recv().await {
                if this.update(cx, |m, cx| m.on_event(ev, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // Daily totals change slowly: once a minute is enough.
        let b = self.backend.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
                let Ok(daily) = b.stats().daily().await else { continue };
                let told = this.update(cx, |m, cx| {
                    m.set_daily(daily, cx);
                    m.load_trends(cx);
                });
                if told.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn connected(
        &mut self,
        snap: Snapshot,
        history: History,
        app: AppSettings,
        logs: Vec<LogLine>,
        cx: &mut Context<Self>,
    ) {
        let rev = snap.events_rev;
        if snap.link.is_up() {
            self.note_air_worked();
        }
        self.snap = Some(Arc::new(snap));
        self.settle_mode();
        self.charts.history = Some(history);
        self.load_trends(cx);
        self.app = Some(app.clone());
        // Locked when it last closed, and there is no password any more: nothing to ask for.
        if self.prefs.locked && app.behaviour.lock_hash.is_none() {
            crate::views::session_ctl::set_locked(self, false, cx);
        }
        self.saves.confirmed_app = Some(app);
        self.journal.log_lines = logs;
        if let Some(copy) = self.backend.settings().damaged_settings() {
            self.tell_damaged(copy, cx);
        }
        self.refresh_events(rev, cx);
        let daily = self.backend.stats().daily();
        let what = L(
            "Couldn't load the daily history",
            "Не удалось загрузить историю по дням",
        );
        let task = self.act(what, daily, cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Some(daily) = task.await {
                let _ = this.update(cx, |m, cx| m.set_daily(daily, cx));
            }
        })
        .detach();
        self.load_achievements(cx);
        let update = self.backend.updates().view();
        self.take_update(update, cx);
        if let Some(start) = self.resume.start.take() {
            // What the command line asks to show comes before what was open last time.
            let plain = start == StartOptions::default() || self.win.locked;
            // Nothing opens under the lock.
            if !self.win.locked {
                self.apply_start(start, cx);
            }
            if plain {
                self.restore_selected();
                match self.resume.handed.take() {
                    Some(open) => self.reopen(open, cx),
                    None => self.reopen_after_update(cx),
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn on_event(&mut self, ev: BackendEvent, cx: &mut Context<Self>) {
        // The engine closes behind the picture that this window is by now: it goes on showing what was.
        if self.win.leaving == crate::views::session_ctl::Leaving::Standing {
            return;
        }
        match ev {
            BackendEvent::Snapshot(s) => {
                self.tell_watched(cx);
                let s = self.with_under_way(s);
                if s.link.is_up() {
                    self.note_air_worked();
                }
                // A refresh interval longer than the engine's (Advanced): the graph keeps
                // every second, the figures of the window wait. What a command changed does
                // not: a switch would stand still under the pointer, and the next edit would
                // be built on the old settings and put them back.
                let every = self.app.as_ref().map_or(
                    bolttorrent_services::behaviour::DEFAULT_REFRESH_MS,
                    |a| a.behaviour.refresh_ms,
                );
                let news = self
                    .snap
                    .as_deref()
                    .is_none_or(|old| crate::views::session_ctl::tells_news(old, &s));
                let due = crate::views::session_ctl::take_snapshot(
                    &mut self.win.snap_at,
                    every,
                    std::time::Instant::now(),
                );
                if !news && !due {
                    self.settle_engine_edits();
                    self.note_trends(&s, cx);
                    self.charts.history = with_sample(self.charts.history.take(), &s);
                    return;
                }
                self.note_trends(&s, cx);
                self.charts.history = with_sample(self.charts.history.take(), &s);
                if let Some(tray) = cx.try_global::<crate::tray::Tray>() {
                    tray.set_speeds(s.down_bps, s.up_bps);
                    tray.set_snapshot(&s);
                }
                if self.journal.is_behind(s.events_rev) {
                    self.refresh_events(s.events_rev, cx);
                }
                // The adapter went while the window watched: say so, and where another one is
                // chosen if it does not come back by itself.
                if self.snap.as_deref().is_some_and(|o| o.link.is_up())
                    && matches!(s.link, Link::Waiting { .. })
                {
                    self.adapter_lost(s.link.adapter().to_owned(), cx);
                } else if s.link.is_up()
                    && let Some(id) = self.toaster.lost_toast.take()
                {
                    // It is back: the word of its loss is not true any more.
                    self.dismiss(id, cx);
                }
                self.tell_parts_gone(&s, cx);
                let renaming = self.dialogs.rename_files.is_some();
                self.drop_missing_targets(&s);
                if renaming && self.dialogs.rename_files.is_none() {
                    let text = L(
                        "The torrent whose files you were renaming was removed",
                        "Раздачу, файлы которой вы переименовывали, убрали",
                    );
                    self.say(text.to_owned(), ToastTone::Info, cx);
                }
                let was = self.merged();
                if let Some(old) = self.snap.as_deref() {
                    self.ranks.waiting.extend(crate::miles::grown(old, &s));
                }
                self.snap = Some(s);
                self.settle_hidden_fixes();
                self.tell_grown(cx);
                self.settle_mode();
                self.relist(was);
                self.settle_engine_edits();
                self.update_alone(cx);
            }
            BackendEvent::Log(lines) => self.journal.add_log(lines),
            BackendEvent::RssChanged => self.rss_rev += 1,
            BackendEvent::Opened(items) => self.opened_with(&items, cx),
            BackendEvent::DiskGuardPaused(volume) => {
                let text = Lf!(
                    "Low disk space. Downloads paused on {volume}",
                    "Мало места. Приостановлены загрузки на диске {volume}",
                );
                let disk = crate::views::fixes::disk_of(&volume);
                let free = ToastAction {
                    label: L("Free up space", "Освободить место").to_owned(),
                    run: Rc::new(move |m: &mut AppModel, cx: &mut Context<AppModel>| {
                        m.open_space(Some(disk.clone()), cx)
                    }),
                };
                self.toast(text, ToastTone::Error, None, Some(free), cx);
            }
            BackendEvent::AfterDone { action, seconds } => self.countdown(action, seconds, cx),
            BackendEvent::AfterDoneOver => {
                if let Some(id) = self.toaster.countdown.take() {
                    self.dismiss(id, cx);
                }
                // The saved ones too: the same choice made again differs from them.
                for app in [&mut self.app, &mut self.saves.confirmed_app].into_iter().flatten() {
                    app.after_done = AfterDone::Nothing;
                }
                cx.notify();
            }
            BackendEvent::AfterDoneCancelled => {
                let mut was = None;
                if let Some(id) = self.toaster.countdown.take() {
                    was = self.toaster.get(id).and_then(|t| t.power);
                    self.dismiss(id, cx);
                }
                self.toast(
                    if was == Some(AfterDone::Quit) {
                        L(
                            "Countdown cancelled. BoltTorrent stays open.",
                            "Отсчёт отменён. BoltTorrent останется открытым.",
                        )
                    } else {
                        L(
                            "Countdown cancelled. The computer will stay on.",
                            "Отсчёт отменён. Компьютер останется включённым.",
                        )
                    },
                    ToastTone::Info,
                    None,
                    None,
                    cx,
                );
            }
            BackendEvent::Achievements(list) => self.set_achievements(list, cx),
            BackendEvent::Update(v) => self.take_update(*v, cx),
        }
        cx.notify();
    }

    /// A torrent can disappear while a question is open. An empty dialog draws nothing,
    /// but would keep blocking shortcuts and could even reopen on a later add of the hash.
    fn drop_missing_targets(&mut self, s: &Snapshot) {
        let here = |h: &String| s.torrents.iter().any(|t| &t.info_hash == h);
        if self.panes.drawer.as_ref().is_some_and(|h| !here(h)) {
            self.panes.drawer = None;
            self.panes.drawer_tab = None;
        }
        if self.dialogs.add_peers_for.as_ref().is_some_and(|h| !here(h)) {
            self.dialogs.add_peers_for = None;
        }
        if self.dialogs.updating.as_ref().is_some_and(|u| !here(&u.hash)) {
            self.dialogs.updating = None;
        }
        if self.dialogs.new_link.as_ref().is_some_and(|u| !here(&u.hash)) {
            self.dialogs.new_link = None;
        }
        if self.dialogs.extras.as_ref().is_some_and(|e| !here(&e.hash)) {
            self.dialogs.extras = None;
        }
        if self.dialogs.rename_files.as_ref().is_some_and(|r| !here(&r.hash)) {
            self.dialogs.rename_files = None;
        }
        if !self.list.picked.is_empty()
            || self.dialogs.removing.is_some()
            || self.dialogs.editing.is_some()
            || self.dialogs.replacing_trackers.is_some()
        {
            let live: HashSet<_> = s.torrents.iter().map(|t| &t.info_hash).collect();
            self.list.picked.retain(|h| live.contains(h));
            for dialog in [&mut self.dialogs.removing, &mut self.dialogs.editing, &mut self.dialogs.replacing_trackers] {
                if let Some(hashes) = dialog {
                    hashes.retain(|h| live.contains(h));
                    if hashes.is_empty() {
                        *dialog = None;
                    }
                }
            }
        }
        // A newly added torrent may be selected before its first snapshot arrives.
        for kind in [Kind::Air, Kind::Intake] {
            if self
                .list
                .selected
                .get(kind)
                .as_ref()
                .is_some_and(|h| !here(h) && self.torrent(h).is_some())
            {
                *self.list.selected.get_mut(kind) = if self.merged() || kind == self.mode {
                    self.list.picked.first().cloned()
                } else {
                    None
                };
            }
        }
        if self.list.anchor.as_ref().is_some_and(|h| !here(h)) {
            self.list.anchor = None;
        }
    }

    fn countdown(&mut self, action: AfterDone, seconds: u64, cx: &mut Context<Self>) {
        let text = power_message(action, seconds);
        let cancel = ToastAction {
            label: L("Cancel", "Отменить").to_owned(),
            run: Rc::new(|m: &mut AppModel, cx: &mut Context<AppModel>| {
                let call = m.backend.cancel_after_done();
                m.act(L("Couldn't cancel", "Не удалось отменить"), call, cx)
                    .detach();
            }),
        };
        if let Some(id) = self.toaster.countdown.take() {
            self.dismiss(id, cx);
        }
        let id = self.toast(
            text,
            ToastTone::Info,
            Some(seconds.min(u32::MAX as u64) as u32),
            Some(cancel),
            cx,
        );
        self.toaster.countdown = Some(id);
        if let Some(t) = self.toaster.get_mut(id) {
            t.power = Some(action);
        }
    }

    // ---- UI state (store.ts setters) -----------------------------------------------------

    fn set_daily(&mut self, daily: DailyHistory, cx: &mut Context<Self>) {
        self.charts.take_daily(daily);
        cx.notify();
    }

    /// The main window came on screen or left it. Back on screen, the views draw what came
    /// in meanwhile.
    pub fn set_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        if self.shown != shown {
            self.shown = shown;
            self.tell_watched(cx);
            self.set_toast_clock(cx);
            if shown {
                // What was earned meanwhile is greeted now.
                let list = std::mem::take(&mut self.awards.states);
                self.take_achievements(list, When::Back, cx);
                self.tell_grown(cx);
                // Nothing was asked meanwhile.
                self.watch_disk(cx);
                cx.notify();
                return;
            }
            let waiting = self.cup.hush();
            self.ranks.waiting.splice(0..0, waiting);
            if !self.disk.places.is_empty() {
                // Nobody asks from now on, and a details window of its own would go on saying them.
                self.disk.places = Default::default();
                cx.notify();
            }
        }
    }

    fn open_network_at(&mut self, row: &str, cx: &mut Context<Self>) {
        self.open_settings_at(SettingsSection::Network, row, cx);
    }
}

/// Now, in unix seconds.
pub fn unix_now() -> u64 {
    crate::clock::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Appends the snapshot's one-second sample to the local copy of the history.
pub fn with_sample(h: Option<History>, s: &Snapshot) -> Option<History> {
    let Some(smp) = s.sample else { return h };
    let mut h = h?;
    // The clock was set back: the engine moved what it has along, and so does this copy.
    if smp.at_unix + 5 < h.end_unix {
        h.end_unix = smp.at_unix.saturating_sub(1);
    }
    if smp.at_unix <= h.end_unix {
        return Some(h);
    }
    // No history yet: start from this second instead of padding half an hour with zeros.
    if h.up.is_empty() {
        return Some(History {
            end_unix: smp.at_unix,
            step: 1,
            secs: vec![1],
            up: vec![smp.up],
            air_up: vec![smp.air_up],
            down: vec![smp.down],
            disk: vec![smp.disk],
            ..History::default()
        });
    }
    let gap = ((smp.at_unix - h.end_unix) as usize).min(SPAN);
    // The engine's look was late, and each of its seconds has this one's share.
    let shared = gap as u64 <= bolttorrent_core::SHARED_SECS;
    let grow = |a: &mut Vec<u64>, v: u64| {
        a.extend(std::iter::repeat_n(if shared { v } else { 0 }, gap - 1));
        a.push(v);
        if a.len() > SPAN {
            a.drain(..a.len() - SPAN);
        }
    };
    // Seconds without news for over a minute: the computer slept through them.
    let ran = u32::from(gap <= 60);
    h.secs.extend(std::iter::repeat_n(ran, gap - 1));
    h.secs.push(1);
    let over = h.secs.len().saturating_sub(SPAN);
    h.secs.drain(..over);
    grow(&mut h.up, smp.up);
    grow(&mut h.air_up, smp.air_up);
    grow(&mut h.down, smp.down);
    grow(&mut h.disk, smp.disk);
    h.end_unix = smp.at_unix;
    Some(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{Backend, demo::DemoBackend};

    #[test]
    fn samples_extend_the_history() {
        let demo = DemoBackend::without_clock(Default::default());
        let h = futures::executor::block_on(demo.stats().history(ChartSpan::HalfHour)).unwrap();
        demo.tick();
        demo.tick();
        let s = futures::executor::block_on(demo.snapshot()).unwrap();
        let h2 = with_sample(Some(h.clone()), &s).unwrap();
        assert_eq!(h2.end_unix, h.end_unix + 2);
        assert_eq!((h2.up.len(), h2.secs.len()), (SPAN, SPAN));
        // The skipped second has the share of the new one, the sample: no hole in a steady transfer.
        assert!(s.sample.unwrap().up > 0);
        assert_eq!(h2.up[SPAN - 2..], [s.sample.unwrap().up; 2]);
        // A real pause is one.
        let paused = History { end_unix: h.end_unix - 10, ..h.clone() };
        let paused = with_sample(Some(paused), &s).unwrap();
        assert_eq!(paused.up[SPAN - 12..SPAN - 1], [0; 11]);
        assert_eq!(paused.up[SPAN - 1], s.sample.unwrap().up);
        assert_eq!(h2.air_up[SPAN - 1], s.sample.unwrap().air_up);
        assert!(h2.air_up[SPAN - 1] < h2.up[SPAN - 1], "Intake seeds too");

        // The clock was three hours fast and was corrected: the graph goes on.
        let fast = History {
            end_unix: h2.end_unix + 3 * 3600,
            ..h2.clone()
        };
        let h3 = with_sample(Some(fast), &s).unwrap();
        assert_eq!(h3.end_unix, h2.end_unix);
        assert_eq!(h3.up[..SPAN - 1], h2.up[1..]);
        // An old sample changes nothing.
        assert_eq!(with_sample(Some(h2.clone()), &s), Some(h2));
    }
}
