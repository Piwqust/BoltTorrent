//! «Где искать» (qBittorrent's "Search plugins…" window, grown): every source Search asks, with a
//! switch each: the built-in Internet Archive, the sites added by qBittorrent's search plugins, the
//! owner's Jackett and Prowlarr. Plugins are installed here from files or links, several at once (issue #74), removed and
//! compared with the official ones. A plugin is a program of someone else's: the first install asks
//! the owner to confirm that once. Opened from Search, Settings → Search and the palette
//! (`AppModel::plugins_open`).


use std::path::{Path, PathBuf};

use gpui_kit::component::input::TextareaState;
use gpui_kit::{AsyncApp, Context, Entity, PathPromptOptions, Subscription, WeakEntity, Window};

use crate::views::after::After as _;
use crate::{
    api::{Call, Indexer, PluginSettings, PluginUpdated, PluginsView, PythonState, SearchPlugin},
    i18n::{L, Lf, count},
    model::{AppModel, ToastAction, ToastTone},
    present::engine_text,
    views::{
        dialogs::{DialogFocus, Shown, links::short},
    },
};

/// What waits for the owner's word on running someone else's code.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Pending {
    File,
    Link,
    /// Files let go over the dialog.
    Dropped(Vec<String>),
}

/// Plugins that were not installed: their names by the reason, for one reason may be that of all.
type Refused = Vec<(Vec<String>, String)>;

/// What the open menu is of.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Menu {
    /// The ways to add a site, and what is done with all of them.
    Add,
    /// A site, by its plugin's id.
    Site(String),
}

/// What "Check for updates" came to: the note about what is updated (or that nothing is newer),
/// and the one about what could not be.
fn update_texts(done: &[PluginUpdated], plugins: &[SearchPlugin]) -> (Option<String>, Option<String>) {
    let name = |u: &PluginUpdated| {
        let p = plugins.iter().find(|p| p.id == u.id);
        p.map_or(u.id.clone(), |p| p.display_name().to_owned())
    };
    let (failed, updated): (Vec<_>, Vec<_>) = done.iter().partition(|u| u.error.is_some());
    let list: Vec<String> = updated
        .iter()
        .map(|u| format!("{} {} \u{2192} {}", name(u), u.from, u.to))
        .collect();
    let updated = match (list.is_empty(), failed.is_empty()) {
        (true, true) => Some(L("All plugins are up to date", "Все плагины свежие").to_owned()),
        (true, false) => None,
        _ => {
            let list = list.join(crate::i18n::comma());
            Some(Lf!("Updated: {list}", "Обновлено: {list}"))
        }
    };
    let names: Vec<String> = failed.iter().map(|u| name(u)).collect();
    let failed = failed.first().and_then(|u| u.error.as_deref()).map(|e| {
        let names = names.join(crate::i18n::comma());
        let why = crate::present::engine_text(e);
        Lf!("Not updated: {names}. {why}", "Не обновлено: {names}. {why}")
    });
    (updated, failed)
}

/// Whether a file dragged over the dialog is a plugin by its looks.
pub fn is_plugin(file: &Path) -> bool {
    file.extension().is_some_and(|e| e.eq_ignore_ascii_case("py"))
}

/// The links to plugins in the box, each once and in their order, and the words that are none. Only https: a plugin is a
/// program, and nothing in between may swap it.
fn links_in(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut links, mut others) = (Vec::new(), Vec::new());
    for word in text.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        let path = lower.split(['?', '#']).next().unwrap_or("");
        let to = if lower.starts_with("https://") && path.ends_with(".py") { &mut links } else { &mut others };
        if !to.iter().any(|x| x == word) {
            to.push(word.to_owned());
        }
    }
    (links, others)
}

fn paste_links() -> &'static str {
    L(
        "Paste an https:// link to the plugin's .py file.",
        "Вставьте ссылку https:// на файл плагина .py.",
    )
}

/// What to call a plugin that did not go in: its file's name.
fn file_name(source: &str) -> String {
    let link = source.to_ascii_lowercase().starts_with("https://");
    // A file on the disk may have either of them in its name.
    let path = if link { source.split(['?', '#']).next().unwrap_or(source) } else { source };
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    if name.is_empty() { short(source) } else { name.to_owned() }
}

fn refuse(refused: &mut Refused, name: String, why: String) {
    match refused.iter_mut().find(|(_, x)| *x == why) {
        Some((names, _)) => names.push(name),
        None => refused.push((vec![name], why)),
    }
}

/// What is said of those that were installed; None when there are none.
fn installed_text(done: &[SearchPlugin]) -> Option<String> {
    match done {
        [] => None,
        [p] => {
            let (name, v) = (p.display_name(), &p.version);
            Some(Lf!("\u{201c}{name}\u{201d} {v} installed", "«{name}» {v} установлен"))
        }
        _ => Some(count(
            done.len() as u64,
            ["plugin installed", "plugins installed"],
            ["плагин установлен", "плагина установлено", "плагинов установлено"],
        )),
    }
}

pub struct PluginsDialog {
    model: Entity<AppModel>,
    focus: DialogFocus,
    presence: Shown<()>,
    shown: bool,
    view: Option<PluginsView>,
    failed: bool,
    /// Installing or checking for updates.
    busy: bool,
    /// Which one is being installed, and of how many.
    at: (usize, usize),
    /// Those of the last few that did not go in, until the user closes the note.
    refused: Refused,
    /// The links, one on a line.
    link: Option<Entity<TextareaState>>,
    link_open: bool,
    link_err: Option<String>,
    /// The links were gone through: what stays in the box, put there on the next frame. With nothing left the box goes
    /// and the dialog takes the focus back.
    link_left: Option<String>,
    pending: Option<Pending>,
    /// The owner's Torznab indexers.
    indexers: Option<Vec<Indexer>>,
    _subs: Vec<Subscription>,
    /// A plugin «Удалить» was pressed on: hidden from the list, uninstalled when its toast's
    /// «Вернуть» has had its time (`UNDO_FOR`), and the number of that press.
    going: Option<(SearchPlugin, u64)>,
    goings: u64,
}

/// How long «Вернуть» is offered after a plugin is removed.
const UNDO_FOR: u32 = 6;

impl PluginsDialog {
    /// The window goes with the dialog closed in it (`AppView::leave`), and what was made for it.
    /// Links that were typed and not installed yet wait for the next box.
    pub fn leave_window(&mut self, cx: &mut Context<Self>) {
        if let Some(link) = self.link.take() {
            let left: String = link.read(cx).value().into();
            self.link_left = Some(left).filter(|l| !l.is_empty());
        }
        self._subs.clear();
    }

    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        // A plugin that only waits for its «Undo» to pass goes before the app does.
        cx.on_app_quit(|this, cx| {
            let call = this
                .going
                .take()
                .map(|(plugin, _)| this.model.read(cx).backend().search().uninstall_plugin(&plugin.id));
            async move {
                if let Some(call) = call {
                    let _ = call.await;
                }
            }
        })
        .detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            presence: Shown::default(),
            shown: false,
            view: None,
            failed: false,
            busy: false,
            at: (0, 0),
            refused: Refused::new(),
            link: None,
            link_open: false,
            link_err: None,
            link_left: None,
            pending: None,
            indexers: None,
            _subs: Vec::new(),
            going: None,
            goings: 0,
        }
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.pending.take().is_some() {
            cx.notify();
            return;
        }
        self.model.update(cx, |m, cx| m.open_plugins(false, cx));
    }

    /// The link box goes (Cancel, or Esc in it); the dialog keeps the focus, so the next Esc
    /// reaches it.
    fn close_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.link_open = false;
        self.link_err = None;
        window.focus(&self.focus.handle, cx);
        cx.notify();
    }

    fn load(&mut self, fresh_python: bool, cx: &mut Context<Self>) {
        let api = self.model.read(cx).backend().search();
        let call: Call<(PluginsView, Vec<Indexer>)> =
            Box::pin(futures::future::try_join(api.plugins(fresh_python), api.indexers()));
        let task = self.model.update(cx, |m, cx| {
            m.act(
                L(
                    "Couldn't read where to search",
                    "Не удалось прочитать, где искать",
                ),
                call,
                cx,
            )
        });
        cx.after(task, move |this, v, cx| {
            this.failed = v.is_none();
            if let Some((view, indexers)) = v {
                this.view = Some(view);
                this.indexers = Some(indexers);
            }
            cx.notify();
        });
    }

    fn toast(&self, text: String, tone: ToastTone, cx: &mut Context<Self>) {
        self.model
            .update(cx, |m, cx| m.say(text, tone, cx));
    }

    fn set_enabled(&mut self, id: String, on: bool, cx: &mut Context<Self>) {
        if let Some(p) = self
            .view
            .as_mut()
            .and_then(|v| v.plugins.iter_mut().find(|p| p.id == id))
        {
            p.enabled = on;
        }
        let call = self.model.read(cx).backend().search().set_plugin_enabled(&id, on);
        let task = self.model.update(cx, |m, cx| {
            m.act(
                L("Couldn't change the plugin", "Не удалось изменить плагин"),
                call,
                cx,
            )
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            task.await;
            let _ = this.update(cx, |this, cx| this.load(false, cx));
        })
        .detach();
        cx.notify();
    }

    /// «Удалить»: the plugin leaves the list at once and «Вернуть» is offered in a toast; the
    /// file is deleted when the toast has had its time (a plugin is not easily found again).
    /// One at a time: a second press uninstalls the first now.
    fn remove(&mut self, plugin: SearchPlugin, cx: &mut Context<Self>) {
        if let Some((before, _)) = self.going.take() {
            self.uninstall(before, cx);
        }
        self.goings += 1;
        let n = self.goings;
        let name = plugin.display_name().to_owned();
        self.going = Some((plugin, n));
        let weak = cx.entity().downgrade();
        let back = ToastAction::new(L("Undo", "Вернуть"), move |_, cx| {
            let _ = weak.update(cx, |this, cx| {
                if this.going.as_ref().is_some_and(|(_, k)| *k == n) {
                    this.going = None;
                    cx.notify();
                }
            });
        });
        self.model.update(cx, |m, cx| {
            m.toast(
                Lf!("\u{201c}{name}\u{201d} removed", "«{name}» удалён"),
                ToastTone::Info,
                Some(UNDO_FOR),
                Some(back),
                cx,
            );
        });
        cx.after_time(std::time::Duration::from_secs(u64::from(UNDO_FOR)), move |this, cx| {
            if let Some((plugin, _)) = this.going.take_if(|(_, k)| *k == n) {
                this.uninstall(plugin, cx);
            }
        }).detach();
        cx.notify();
    }

    fn uninstall(&mut self, plugin: SearchPlugin, cx: &mut Context<Self>) {
        let call = self.model.read(cx).backend().search().uninstall_plugin(&plugin.id);
        let task = self.model.update(cx, |m, cx| {
            m.act(
                L("Couldn't uninstall the plugin", "Не удалось удалить плагин"),
                call,
                cx,
            )
        });
        let name = plugin.display_name().to_owned();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            // Said already, with «Вернуть», when it left the list; a failure has its own toast.
            let _ = (task.await, name);
            let _ = this.update(cx, |this, cx| this.load(false, cx));
        })
        .detach();
    }

    /// Files let go over the dialog, a plugin among them (`AppModel::plugins_on_top`).
    pub fn take_files(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            let text = L(
                "Wait until the plugins before these are installed",
                "Дождитесь, пока установятся предыдущие плагины",
            );
            self.toast(text.to_owned(), ToastTone::Info, cx);
            return;
        }
        let files = paths.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        self.ask(Pending::Dropped(files), window, cx);
    }

    /// Install from files or links: the first time, after the warning.
    fn ask(&mut self, what: Pending, window: &mut Window, cx: &mut Context<Self>) {
        let warned = self.view.as_ref().is_some_and(|v| v.settings.warned);
        if !warned {
            self.pending = Some(what);
            cx.notify();
            return;
        }
        self.go(what, window, cx);
    }

    fn accept_warning(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(what) = self.pending.take() else {
            return;
        };
        if let Some(v) = self.view.as_mut() {
            v.settings.warned = true;
            let s: PluginSettings = v.settings.clone();
            let call = self.model.read(cx).backend().search().set_plugin_settings(s);
            self.model
                .update(cx, |m, cx| {
                    m.act(
                        L(
                            "Couldn't save the setting",
                            "Не удалось сохранить настройку",
                        ),
                        call,
                        cx,
                    )
                })
                .detach();
        }
        self.go(what, window, cx);
    }

    fn go(&mut self, what: Pending, window: &mut Window, cx: &mut Context<Self>) {
        match what {
            Pending::File => self.pick_files(cx),
            Pending::Dropped(files) => self.install(files, None, cx),
            Pending::Link => {
                self.link_open = true;
                self.link_err = None;
                if let Some(s) = self.link.clone() {
                    window.defer(cx, move |window, cx| {
                        s.update(cx, |s, cx| s.focus(window, cx))
                    });
                }
                cx.notify();
            }
        }
    }

    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        let model = self.model.clone();
        cx.spawn(
            async move |this: WeakEntity<Self>, cx: &mut AsyncApp| match rx.await {
                Ok(Ok(Some(paths))) => {
                    let files = paths.into_iter().map(|p| p.to_string_lossy().into_owned()).collect();
                    let _ = this.update(cx, |this, cx| this.install(files, None, cx));
                }
                Ok(Err(e)) => model.update(cx, |m, cx| {
                    m.failed(
                        L(
                            "Couldn't open the file picker",
                            "Не удалось открыть выбор файла",
                        ),
                        &e,
                        cx,
                    )
                }),
                _ => {}
            },
        )
        .detach();
    }

    /// Installs files or links one after another; one that fails does not stop the others. `box_rest`: they came from the
    /// box, and these words of it are no links.
    fn install(&mut self, sources: Vec<String>, box_rest: Option<Vec<String>>, cx: &mut Context<Self>) {
        if self.busy || sources.is_empty() {
            return;
        }
        self.busy = true;
        self.at = (1, sources.len());
        self.refused.clear();
        let search = self.model.read(cx).backend().search();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut results = Vec::new();
            for (i, source) in sources.into_iter().enumerate() {
                let here = this.update(cx, |this, cx| {
                    this.at.0 = i + 1;
                    cx.notify();
                });
                if here.is_err() {
                    return;
                }
                let got = search.install_plugin(source.clone()).await;
                results.push((source, got));
            }
            let _ = this.update(cx, |this, cx| this.installed(results, box_rest, cx));
        })
        .detach();
        cx.notify();
    }

    fn installed(
        &mut self,
        results: Vec<(String, anyhow::Result<SearchPlugin>)>,
        box_rest: Option<Vec<String>>,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        let (mut done, mut went, mut failed) = (Vec::new(), Vec::new(), Vec::new());
        for (source, got) in results {
            match got {
                Ok(p) => {
                    done.push(p);
                    went.push(source);
                }
                Err(e) => failed.push((source, e)),
            }
        }
        // Removed a moment ago and installed again: it stays.
        self.going.take_if(|(old, _)| done.iter().any(|p| p.id == old.id));
        if let Some(text) = installed_text(&done) {
            self.toast(text, ToastTone::Ok, cx);
        }
        for word in box_rest.iter().flatten() {
            refuse(&mut self.refused, short(word), paste_links().to_owned());
        }
        match &failed[..] {
            // It was alone: a toast says it all.
            [(_, e)] if done.is_empty() && self.refused.is_empty() => {
                let what = L("Couldn't install the plugin", "Не удалось установить плагин");
                self.model.update(cx, |m, cx| m.failed(what, e, cx));
            }
            _ => {
                for (source, e) in &failed {
                    refuse(&mut self.refused, file_name(source), engine_text(&format!("{e:#}")));
                }
            }
        }
        // What did not go in stays in the box, to be mended there or tried again, and so does what was typed meanwhile.
        if let Some(links) = self.link.as_ref().filter(|_| box_rest.is_some() && self.link_open) {
            let text = links.read(cx).value().to_string();
            let mut left: Vec<&str> = Vec::new();
            for word in text.split_whitespace() {
                if !went.iter().any(|link| link == word) && !left.contains(&word) {
                    left.push(word);
                }
            }
            self.link_left = Some(left.join("\n"));
        }
        self.load(false, cx);
        cx.notify();
    }

    fn install_links(&mut self, cx: &mut Context<Self>) {
        let text = self.link.as_ref().map(|s| s.read(cx).value().to_string()).unwrap_or_default();
        let (links, others) = links_in(&text);
        if links.is_empty() {
            self.link_err = Some(paste_links().to_owned());
            cx.notify();
            return;
        }
        self.link_err = None;
        self.install(links, Some(others), cx);
    }

    fn check_updates(&mut self, cx: &mut Context<Self>) {
        self.busy = true;
        let call = self.model.read(cx).backend().search().update_plugins();
        let task = self.model.update(cx, |m, cx| {
            m.act(
                L(
                    "Couldn't check for updates",
                    "Не удалось проверить обновления",
                ),
                call,
                cx,
            )
        });
        cx.after(task, move |this, done, cx| {
            this.busy = false;
            if let Some(done) = done {
                let plugins = this.view.as_ref().map_or(&[][..], |v| v.plugins.as_slice());
                let (updated, failed) = update_texts(&done, plugins);
                if let Some(text) = updated {
                    this.toast(text, ToastTone::Ok, cx);
                }
                if let Some(text) = failed {
                    this.toast(text, ToastTone::Error, cx);
                }
            }
            this.load(false, cx);
        });
        cx.notify();
    }

    fn choose_python(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let path = path.to_string_lossy().into_owned();
                let _ = this.update(cx, |this, cx| {
                    let Some(v) = this.view.as_ref() else { return };
                    let s = PluginSettings {
                        python_path: path,
                        ..v.settings.clone()
                    };
                    let call = this.model.read(cx).backend().search().set_plugin_settings(s);
                    let task = this.model.update(cx, |m, cx| {
                        m.act(
                            L(
                                "Couldn't save the setting",
                                "Не удалось сохранить настройку",
                            ),
                            call,
                            cx,
                        )
                    });
                    cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                        task.await;
                        let _ = this.update(cx, |this, cx| this.load(true, cx));
                    })
                    .detach();
                });
            }
        })
        .detach();
    }
}

/// The line about Python: found, too old, missing, or a path that doesn't work.
pub fn python_line(v: &PluginsView) -> (String, Option<String>, bool) {
    let py = &v.python;
    let min = &py.min;
    match py.state {
        PythonState::Ok => (
            Lf!("Python {version}", "Python {version}", version = py.version.clone().unwrap_or_default()),
            py.exe.clone(),
            true,
        ),
        PythonState::TooOld => (
            Lf!(
                "Python {version} is too old: plugins need {min} or later",
                "Python {version} слишком старый: плагинам нужен {min} или новее",
                version = py.version.clone().unwrap_or_default(),
            ),
            py.exe.clone(),
            false,
        ),
        PythonState::BadPath => (
            L("The chosen python.exe doesn't run", "Выбранный python.exe не запускается").to_owned(),
            py.exe.clone(),
            false,
        ),
        PythonState::Missing => (
            Lf!(
                "Python isn't installed: plugins need Python {min} or later",
                "Python не установлен: плагинам нужен Python {min} или новее",
            ),
            Some(
                L(
                    "BoltTorrent never installs it. Install it from python.org (tick \u{201c}Add python.exe to PATH\u{201d}), then press \u{201c}Look again\u{201d}.",
                    "BoltTorrent его не ставит. Установите с python.org (отметьте «Add python.exe to PATH») и нажмите «Найти снова».",
                )
                .to_owned(),
            ),
            false,
        ),
    }
}

mod sources;
pub use sources::drop_card;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::PythonStatus;

    /// What was updated is told also when another plugin failed.
    #[test]
    fn updates_and_failures_are_told_apart() {
        let one = |id: &str, error: Option<&str>| PluginUpdated {
            id: id.into(),
            from: "1.0".into(),
            to: "2.0".into(),
            error: error.map(str::to_owned),
        };
        let plugins = [SearchPlugin {
            id: "eztv".into(),
            name: "EZTV".into(),
            ..Default::default()
        }];
        let (updated, failed) = update_texts(&[], &plugins);
        assert!(updated.is_some() && failed.is_none());
        let bad = one("jackett", Some("no answer"));
        let (updated, failed) = update_texts(&[one("eztv", None), bad.clone()], &plugins);
        assert!(updated.unwrap().ends_with("EZTV 1.0 \u{2192} 2.0"));
        let failed = failed.unwrap();
        assert!(failed.contains("jackett") && !failed.contains("EZTV"), "{failed}");
        assert!(update_texts(&[bad], &plugins).0.is_none());
    }

    #[test]
    fn what_did_not_go_in_is_named_by_its_reason() {
        let mut refused = Refused::new();
        for (what, why) in [
            ("C:\\old #1\\eztv.py", "no Python"),
            ("https://a.example/x/jackett.py?raw=1", "no Python"),
            ("https://a.example/", "no name"),
        ] {
            refuse(&mut refused, file_name(what), why.into());
        }
        assert_eq!(refused[0], (vec!["eztv.py".to_owned(), "jackett.py".to_owned()], "no Python".to_owned()));
        assert_eq!(refused[1].0, ["https://a.example/"]);
        let one = SearchPlugin { id: "eztv".into(), name: "EZTV".into(), version: "1.2".into(), ..Default::default() };
        let _g = crate::i18n::own_lang();
        crate::i18n::set_lang(crate::i18n::Lang::En);
        assert_eq!(installed_text(&[]), None);
        assert!(installed_text(std::slice::from_ref(&one)).unwrap().ends_with("1.2 installed"));
        assert_eq!(installed_text(&[one.clone(), one]).unwrap(), "2 plugins installed");
    }

    /// The plugins window in a headless window on the demo engine (`rss::ui_tests`).
    mod ui {
        use gpui_kit::{ClipboardItem, Focusable as _, TestAppContext};

        use super::*;
        use crate::views::rss::ui_tests::open;

        #[gpui_kit::test]
        fn a_pasted_link_goes_in_and_esc_closes_only_its_box(cx: &mut TestAppContext) {
            let ui = open(cx);
            let view = ui.h.read_with(cx, |h, _| h.plugins.clone());
            let model = ui.model(cx);
            ui.act(cx, |_, cx| {
                model.update(cx, |m, cx| m.open_plugins(true, cx))
            });
            assert!(
                view.read_with(cx, |v, _| v.view.is_some()),
                "the plugins were read"
            );
            // «Install from link…» after the warning: the box opens with the caret in it.
            ui.act(cx, |w, cx| {
                view.update(cx, |v, cx| v.go(Pending::Link, w, cx))
            });
            let link = view
                .read_with(cx, |v, _| v.link.clone())
                .expect("the link box");
            let focused = ui.act(cx, |w, cx| link.read(cx).focus_handle(cx).is_focused(w));
            assert!(focused);
            let url = "https://raw.githubusercontent.com/qbittorrent/search-plugins/master/nova3/engines/eztv.py";
            cx.write_to_clipboard(ClipboardItem::new_string(url.into()));
            ui.press(cx, "ctrl-v");
            assert_eq!(link.read_with(cx, |s, _| s.value().to_string()), url);
            assert_eq!(
                ui.pasted_links(cx),
                0,
                "the box took Ctrl+V, not the window"
            );

            ui.press(cx, "escape");
            assert!(
                !view.read_with(cx, |v, _| v.link_open),
                "Esc closed the link box"
            );
            assert!(
                model.read_with(cx, |m, _| m.dialogs.plugins_open),
                "and only the box"
            );
            ui.press(cx, "escape");
            assert!(
                !model.read_with(cx, |m, _| m.dialogs.plugins_open),
                "the next Esc closes the window"
            );
        }

        /// Issue #74: several links go in at once. One that fails and words that are no links stop nothing: they are
        /// named with the reason, and stay in the box alone.
        #[gpui_kit::test]
        fn several_links_go_in_at_once(cx: &mut TestAppContext) {
            let ui = open(cx);
            let view = ui.h.read_with(cx, |h, _| h.plugins.clone());
            let model = ui.model(cx);
            ui.act(cx, |_, cx| model.update(cx, |m, cx| m.open_plugins(true, cx)));
            let ids = |cx: &mut TestAppContext| -> Vec<String> {
                view.read_with(cx, |v, _| v.view.as_ref().unwrap().plugins.iter().map(|p| p.id.clone()).collect())
            };
            let before = ids(cx).len();
            ui.act(cx, |w, cx| view.update(cx, |v, cx| v.go(Pending::Link, w, cx)));
            cx.write_to_clipboard(ClipboardItem::new_string(
                "https://a.example/engines/first_one.py\n\n  http://a.example/plain.py\nhttps://a.example/.py\n\
                 https://a.example/engines/second_one.py\nhttps://a.example/engines/first_one.py"
                    .into(),
            ));
            ui.press(cx, "ctrl-v");
            // Enter begins a new line there; with Ctrl it adds.
            ui.press(cx, "ctrl-enter");
            assert!(view.read_with(cx, |v, _| v.busy && v.at.1 == 3), "each link once");
            // 600 ms for each, by the demo's own clock.
            for _ in 0..100 {
                ui.wait_engine(cx, 100);
                if view.read_with(cx, |v, _| !v.busy) {
                    break;
                }
            }
            ui.settle(cx);
            let now = ids(cx);
            assert_eq!(now.len(), before + 2, "{now:?}");
            assert!(["first_one", "second_one"].iter().all(|id| now.iter().any(|x| x == id)), "{now:?}");
            let refused = view.read_with(cx, |v, _| v.refused.clone());
            assert_eq!(refused.len(), 2, "{refused:?}");
            assert_eq!(refused[0], (vec!["http://a.example/plain.py".to_owned()], paste_links().to_owned()));
            assert_eq!(refused[1].0, [".py"]);
            let left = view.read_with(cx, |v, cx| (v.link_open, v.link.as_ref().unwrap().read(cx).value().to_string()));
            assert_eq!(left, (true, "http://a.example/plain.py\nhttps://a.example/.py".to_owned()));
        }

        /// Audit 15: «Удалить» hides the plugin and offers «Вернуть»; the file goes only when
        /// the toast has had its time.
        #[gpui_kit::test]
        fn a_removed_plugin_can_come_back(cx: &mut TestAppContext) {
            let ui = open(cx);
            let view = ui.h.read_with(cx, |h, _| h.plugins.clone());
            let model = ui.model(cx);
            ui.act(cx, |_, cx| {
                model.update(cx, |m, cx| m.open_plugins(true, cx))
            });
            let installed = |cx: &mut TestAppContext| {
                view.read_with(cx, |v, _| v.view.as_ref().map_or(0, |v| v.plugins.len()))
            };
            let first = view
                .read_with(cx, |v, _| v.view.as_ref().and_then(|v| v.plugins.first().cloned()))
                .expect("the demo has plugins");
            let before = installed(cx);
            ui.act(cx, |_, cx| view.update(cx, |v, cx| v.remove(first.clone(), cx)));
            let toast = model
                .read_with(cx, |m, _| m.toaster.toasts.last().filter(|t| t.action.is_some()).map(|t| t.id))
                .expect("a toast with «Undo»");
            assert!(view.read_with(cx, |v, _| v.going.is_some()), "hidden from the list");
            ui.act(cx, |_, cx| model.update(cx, |m, cx| m.run_toast_action(toast, cx)));
            assert!(view.read_with(cx, |v, _| v.going.is_none()), "back in the list");
            // The toast's time is the executor's clock in a test.
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(u64::from(UNDO_FOR) + 1));
            ui.settle(cx);
            assert_eq!(installed(cx), before, "«Undo» kept the plugin");

            ui.act(cx, |_, cx| view.update(cx, |v, cx| v.remove(first.clone(), cx)));
            // The toast's time is the executor's clock in a test.
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(u64::from(UNDO_FOR) + 1));
            ui.settle(cx);
            assert!(view.read_with(cx, |v, _| v.going.is_none()));
            assert_eq!(installed(cx), before - 1, "uninstalled when the toast was done");
        }

        /// Removed and installed again before the toast is over: it stays. Quitting before
        /// that: it goes, as the toast said.
        #[gpui_kit::test]
        fn a_pending_removal_neither_takes_a_new_copy_nor_gets_lost(cx: &mut TestAppContext) {
            let ui = open(cx);
            let view = ui.h.read_with(cx, |h, _| h.plugins.clone());
            let model = ui.model(cx);
            ui.act(cx, |_, cx| {
                model.update(cx, |m, cx| m.open_plugins(true, cx))
            });
            let plugins = |v: &PluginsDialog| v.view.as_ref().unwrap().plugins.clone();
            let first = view.read_with(cx, |v, _| plugins(v)[0].clone());
            let has = |cx: &mut TestAppContext| {
                view.read_with(cx, |v, _| plugins(v).iter().any(|p| p.id == first.id))
            };
            ui.act(cx, |_, cx| view.update(cx, |v, cx| v.remove(first.clone(), cx)));
            let link = format!("https://example.org/{}.py", first.id);
            ui.act(cx, |_, cx| view.update(cx, |v, cx| v.install(vec![link], None, cx)));
            ui.wait_engine(cx, 1500);
            assert!(view.read_with(cx, |v, _| v.going.is_none() && !v.busy), "shown again");
            cx.executor()
                .advance_clock(std::time::Duration::from_secs(u64::from(UNDO_FOR) + 1));
            ui.settle(cx);
            assert!(has(cx), "the new copy stays");

            ui.act(cx, |_, cx| view.update(cx, |v, cx| v.remove(first.clone(), cx)));
            let search = model.read_with(cx, |m, _| m.backend().search());
            cx.quit();
            let left = futures::executor::block_on(search.plugins(false)).unwrap();
            assert!(left.plugins.iter().all(|p| p.id != first.id), "gone with the app");
        }
    }

    #[test]
    fn python_lines() {
        let mut v = PluginsView {
            python: PythonStatus {
                state: PythonState::Missing,
                exe: None,
                version: None,
                min: "3.9".into(),
            },
            ..Default::default()
        };
        let (line, small, ok) = python_line(&v);
        assert!(!ok && line.contains("3.9") && small.is_some());
        v.python.state = PythonState::Ok;
        v.python.version = Some("3.13.1".into());
        v.python.exe = Some("C:\\Py\\python.exe".into());
        let (line, small, ok) = python_line(&v);
        assert!(ok && line.ends_with("3.13.1"));
        assert_eq!(small.as_deref(), Some("C:\\Py\\python.exe"));
    }
}
