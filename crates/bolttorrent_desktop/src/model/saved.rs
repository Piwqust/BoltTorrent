//! What the window keeps in its window.json by itself.

use super::*;
use std::path::Path;
use crate::views::after::After as _;

/// Where the window's own settings (`AppModel::prefs`) are written, and what of them waits for its
/// save.
#[derive(Default)]
pub struct PrefsFile {
    /// window.json; none for the demo and for tests.
    pub(super) path: Option<PathBuf>,
    /// The last save failed, and the user knows.
    unsaved: bool,
    /// The layout's save, waiting for a drag to rest (`set_layout`).
    pub(super) layout_save: Option<Task<()>>,
    /// The open tab's and torrent's save, waiting for the clicks to rest (`note_open`).
    last_save: Option<Task<()>>,
}

impl PrefsFile {
    pub(super) fn at(path: Option<PathBuf>) -> PrefsFile {
        PrefsFile { path, ..Default::default() }
    }
}

impl AppModel {
    /// A change still waiting for its save is written now.
    pub(crate) fn save_what_waits(&mut self, cx: &mut Context<Self>) {
        if self.prefs_file.layout_save.take().is_some() {
            self.save_prefs(cx);
        }
        if self.prefs_file.last_save.take().is_some() {
            self.save_last_open();
        }
        crate::later::finish();
    }

    /// The data folder is the next BoltTorrent's from here on: this window writes nothing there any more.
    #[cfg(windows)]
    pub(crate) fn save_nothing_more(&mut self) {
        self.prefs_file.path = None;
    }

    pub(super) fn save_prefs(&mut self, cx: &mut Context<Self>) {
        if self.is_demo() || self.win.leaving == crate::views::session_ctl::Leaving::Standing {
            return;
        }
        let saved = self.prefs.save_to(self.prefs_file.path.as_deref());
        self.prefs_saved(saved, cx);
    }

    /// Says that the window's own settings (the look, the theme, the layout) were not saved:
    /// once, until they are saved again.
    pub fn prefs_saved(&mut self, saved: anyhow::Result<()>, cx: &mut Context<Self>) {
        let told = std::mem::replace(&mut self.prefs_file.unsaved, saved.is_err());
        if let Err(e) = saved
            && !told
        {
            self.failed(
                L(
                    "Couldn't save the window's settings",
                    "Не удалось сохранить настройки окна",
                ),
                &e,
                cx,
            );
        }
    }

    /// Saves a part of window.json, where there is one (the demo has none); a failure is told once
    /// (`prefs_saved`).
    pub(crate) fn keep(
        &mut self,
        save: impl FnOnce(&Path) -> anyhow::Result<()>,
        cx: &mut Context<Self>,
    ) {
        if let Some(path) = &self.prefs_file.path {
            let saved = save(path);
            self.prefs_saved(saved, cx);
        }
    }

    /// `keep` for what nobody waits for: written in a thread of its own (`later`), and a failure is a line in the console.
    pub(crate) fn keep_quietly(
        &self,
        what: &'static str,
        save: impl FnOnce(&Path) -> anyhow::Result<()> + Send + 'static,
    ) {
        if let Some(path) = self.prefs_file.path.clone() {
            crate::later::later(move || {
                if let Err(e) = save(&path) {
                    eprintln!("Could not save {what}: {e:#}");
                }
            });
        }
    }

    /// The main window's place, for the next start (`sys::place_main`).
    pub fn save_main_place(&self) {
        if let Some(place) = self.prefs.main.clone() {
            self.keep_quietly("the window's place", move |path| place.save_to(path));
        }
    }

    /// The troubles the user hid, for the next start; not in the demo.
    pub(crate) fn write_hidden_fixes(&self) -> anyhow::Result<()> {
        match &self.prefs_file.path {
            Some(path) if !self.is_demo() => {
                crate::prefs::save_hidden_fixes(path, &self.prefs.hidden_fixes)
            }
            _ => Ok(()),
        }
    }

    /// Whether the window is locked, for the next start.
    pub fn save_locked(&mut self, locked: bool) {
        self.prefs.locked = locked;
        self.keep_quietly("the window's lock", move |path| crate::prefs::save_locked(path, locked));
    }

    /// Keeps the open tab and the selected torrent for the next start, once the clicks (or a
    /// held arrow key) rest for a moment. Runs at every change of the model: cheap when
    /// neither moved.
    pub(super) fn note_open(&mut self, cx: &mut Context<Self>) {
        // Before the first snapshot the selection is not restored yet.
        if self.resume.start.is_some() {
            return;
        }
        let torrent = self.list.selected.get(self.mode);
        if self.resume.remembered.is_some() && self.resume.remembered != *torrent {
            self.resume.remembered = None;
        }
        if self.prefs.last.tab == Some(self.mode) && self.prefs.last.torrent == *torrent {
            return;
        }
        self.prefs.last = LastOpen {
            tab: Some(self.mode),
            torrent: torrent.clone(),
        };
        if self.prefs_file.path.is_none() {
            return;
        }
        self.prefs_file.last_save = Some(
            cx.after_time(Duration::from_millis(400), move |m, _| {
                m.prefs_file.last_save = None;
                m.save_last_open();
            }),
        );
    }

    /// The window's own window.json, where it has one.
    pub(crate) fn prefs_path(&self) -> Option<PathBuf> {
        self.prefs_file.path.clone()
    }

    /// A window.json of a test's own, for what the window saves by itself.
    #[cfg(test)]
    pub fn keep_prefs_in(&mut self, path: PathBuf) {
        self.prefs_file.path = Some(path);
    }

    pub(super) fn save_last_open(&self) {
        let last = self.prefs.last.clone();
        self.keep_quietly("the open tab", move |path| last.save_to(path));
    }

    /// Selects the torrent that was selected at the last exit, if the open list still has it;
    /// else the choice of a first start stays.
    pub(super) fn restore_selected(&mut self) {
        let Some(hash) = self.prefs.last.torrent.clone() else {
            return;
        };
        let here = self
            .kind_of(&hash)
            .is_some_and(|k| self.merged() || k == self.mode);
        if here {
            self.set_selected(Some(hash.clone()));
            self.resume.remembered = Some(hash);
        }
    }

    pub fn save_mini_prefs(&self) {
        let mini = self.prefs.mini;
        self.keep_quietly("the mini window's settings", move |path| mini.save_to(path));
    }

    /// Some of window.json could not be read at this start; `copy` is the file as it was.
    pub(super) fn tell_damaged(&mut self, copy: String, cx: &mut Context<Self>) {
        let text = L(
            "Some saved settings could not be read and are back to their defaults. The file as it was is kept.",
            "Часть сохранённых настроек не прочиталась: вместо них стандартные. Прежний файл сохранён",
        );
        let show = ToastAction::new(L("Show", "Показать"), move |m, cx| {
            let call = m.backend.disks().reveal(&copy);
            let what = L("Couldn't open the folder", "Не удалось открыть папку");
            m.act(what, call, cx).detach();
        });
        self.toast(text, ToastTone::Error, None, Some(show), cx);
    }

    /// The settings of a file were brought in: the window's own part of them is read from
    /// window.json again. What is of this window alone (its place, the open torrent, the lock, what
    /// was cleared or hidden) stays.
    pub fn settings_imported(&mut self, cx: &mut Context<Self>) {
        self.saves.imported += 1;
        if !self.is_demo() {
            // A change of the layout still waiting for its save is older than what came.
            self.prefs_file.layout_save = None;
            match Prefs::read(self.prefs_file.path.as_deref()) {
                Ok(came) => self.take_prefs(came, cx),
                Err(e) => eprintln!("Could not read the window's settings again: {e:#}"),
            }
        }
        // The button of «Remote qBittorrent», when its first server came.
        self.remote_saved = !self.backend.remote().servers().0.is_empty();
        self.refresh_app_settings(cx);
        cx.notify();
    }

    pub(crate) fn take_prefs(&mut self, came: Prefs, cx: &mut Context<Self>) {
        let was = self.merged();
        let now = std::mem::take(&mut self.prefs);
        let mut layout = came.layout;
        // Which panels stand in windows of their own, and where.
        layout.windows = now.layout.windows;
        let (lang, look) = (came.lang, came.look.or(now.look));
        self.prefs = Prefs {
            layout,
            look,
            mini: now.mini,
            main: now.main,
            air_worked: now.air_worked,
            qb_declined: now.qb_declined,
            last: now.last,
            last_download: now.last_download.filter(|_| came.remember_download_folder != Some(false)),
            recent_folders: match came.remember_download_folder {
                Some(false) => Vec::new(),
                _ => now.recent_folders,
            },
            create_for_tracker: came.create_for_tracker.or(now.create_for_tracker),
            locked: now.locked,
            hidden_fixes: now.hidden_fixes,
            journal_cleared: now.journal_cleared,
            ..came
        };
        self.list.view = self.prefs.layout.tablo.view;
        self.panes.pane_tab = self.prefs.layout.classic.pane_tab;
        self.settle_mode();
        self.relist(was);
        self.load_trends(cx);
        self.set_lang(lang, cx);
        if let Some(look) = look {
            self.set_look(look, cx);
        }
    }
}
