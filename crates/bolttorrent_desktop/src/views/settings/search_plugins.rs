//! Settings → Search, before the Torznab indexers: the search plugins (their dialog), the
//! Python that runs them, the query history's length and what the search tabs keep between
//! restarts, as the rows of two groups (`ui`). The values come from `Backend::search_plugins`
//! when the section opens (or a search starts) and go back with `set_plugin_settings`; the
//! toast's «Отменить» puts the fields that changed back.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, AsyncApp, Context, Entity, Focusable as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window, div, px,
};

use super::{SettingsView, carry, help::Term, tr, ui};
use crate::{
    api::{PluginSettings, PluginsView},
    i18n::L,
    model::SettingsSection,
    theme::Palette,
    views::{search::PYTHON_DOWNLOAD, search_plugins::python_line},
};

#[derive(Default)]
pub(super) struct Page {
    view: Option<PluginsView>,
    gen_: u64,
    history: Option<Entity<InputState>>,
    /// The saved value the history box showed last.
    synced: Option<String>,
    history_err: Option<String>,
    subs: Vec<Subscription>,
}

impl Page {
    /// The section opens again: the box shows the saved value again, without an error.
    pub(super) fn forget(&mut self) {
        self.synced = None;
        self.history_err = None;
    }
}

/// The history box's text as a length: 0 to 500.
fn history_len(t: &str) -> Result<u32, String> {
    match t.trim().parse::<u32>() {
        Ok(n) if n <= 500 => Ok(n),
        _ => Err(tr(
            "A whole number from 0 to 500".into(),
            "Нужно целое число от 0 до 500".into(),
            "Um número inteiro de 0 a 500".into(),
        )),
    }
}

/// The title of the history row (the toast names it).
fn history_title() -> &'static str {
    L("Queries to remember", "Сколько запросов помнить")
}

impl SettingsView {
    pub(super) fn load_plugin_settings(&mut self, cx: &mut Context<Self>) {
        self.read_plugins(false, cx);
    }

    /// Reads the plugins and Python's state; `again`: looks for Python anew (a path was set,
    /// or Python was installed meanwhile), not the answer kept from the last time.
    fn read_plugins(&mut self, again: bool, cx: &mut Context<Self>) {
        self.plug.gen_ += 1;
        let gen_ = self.plug.gen_;
        let call = self.model.read(cx).backend().search_plugins(again);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(v) = call.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.plug.gen_ == gen_ {
                    this.plug.view = Some(v);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn save_plugin_settings(
        &mut self,
        cx: &mut Context<Self>,
        edit: impl FnOnce(&mut PluginSettings),
    ) {
        let Some(v) = &self.plug.view else { return };
        let old = v.settings.clone();
        let mut next = old.clone();
        edit(&mut next);
        if next == old {
            return;
        }
        self.plugin_settings_changed(old, next, cx);
    }

    /// Sends `next` over `old` (a new Python is tried at once); «Отменить» puts the fields
    /// that changed back.
    fn plugin_settings_changed(
        &mut self,
        old: PluginSettings,
        next: PluginSettings,
        cx: &mut Context<Self>,
    ) {
        let python_changed = next.python_path != old.python_path;
        if let Some(v) = self.plug.view.as_mut() {
            v.settings = next.clone();
        }
        let b = self.model.read(cx).backend();
        let send = next.clone();
        let task = self.model.update(cx, |m, cx| {
            m.act(
                L(
                    "Couldn't save the search settings",
                    "Не удалось сохранить настройки поиска",
                ),
                b.set_plugin_settings(send),
                cx,
            )
        });
        let this = cx.weak_entity();
        let mut app = cx.to_async();
        self.saved_when(
            async move {
                let ok = task.await.is_some();
                let _ = this.update(&mut app, |this, cx| this.read_plugins(python_changed, cx));
                ok
            },
            move |this, cx| {
                this.save_plugin_settings(cx, move |s| *s = carry(s, &next, &old))
            },
            cx,
        );
        cx.notify();
    }

    /// The history box: saved when it is left or Enter is pressed.
    fn history_box(
        &mut self,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let state = match &self.plug.history {
            Some(s) => s.clone(),
            None => {
                let s = cx.new(|cx| InputState::new(window, cx).placeholder("50"));
                self.plug.subs.push(cx.subscribe_in(
                    &s,
                    window,
                    move |this, st: &Entity<InputState>, ev: &InputEvent, _, cx| match ev {
                        InputEvent::Blur | InputEvent::PressEnter { .. } => {
                            let t = st.read(cx).value().to_string();
                            match history_len(&t) {
                                Ok(n) => {
                                    this.plug.history_err = None;
                                    // Named after its row; the row pressed to leave the box
                                    // keeps its name for its own change.
                                    let pressed = ui::take_touched();
                                    ui::touch(history_title().into());
                                    this.save_plugin_settings(cx, |s| s.history_len = n);
                                    ui::untouch();
                                    if let Some(t) = pressed {
                                        ui::touch(t);
                                    }
                                }
                                Err(e) => {
                                    this.plug.history_err = Some(e);
                                    cx.notify();
                                }
                            }
                        }
                        InputEvent::Change => {
                            if this.plug.history_err.is_some() {
                                let t = st.read(cx).value().to_string();
                                if history_len(&t).is_ok() {
                                    this.plug.history_err = None;
                                }
                            }
                            cx.notify();
                        }
                        _ => {}
                    },
                ));
                self.plug.history = Some(s.clone());
                s
            }
        };
        let focused = state.read(cx).focus_handle(cx).is_focused(window);
        if !focused && self.plug.synced.as_deref() != Some(value.as_str()) {
            state.update(cx, |s, cx| s.set_value(value.clone(), window, cx));
            self.plug.synced = Some(value);
        }
        state
    }

    /// A switch of the search settings, with its changed mark (`parent`: a dependent row).
    #[allow(clippy::too_many_arguments)]
    fn plug_switch(
        &mut self,
        id: &'static str,
        title: &str,
        hint: &str,
        s: &PluginSettings,
        flag: fn(&mut PluginSettings) -> &mut bool,
        parent: Option<bool>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let on = *flag(&mut s.clone());
        let default = *flag(&mut PluginSettings::default());
        let row = ui::switch_row(id, on, title.to_owned(), p, window, cx)
            .hint(hint.to_owned())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.save_plugin_settings(cx, |s| {
                    let f = flag(s);
                    *f = !*f;
                })
            }))
            .changed(
                on != default,
                cx.listener(move |this, _, _, cx| {
                    this.save_plugin_settings(cx, move |s| *flag(s) = default)
                }),
            );
        match parent {
            Some(on) => row.sub(on),
            None => row,
        }
    }

    /// «Поисковые плагины» (the dialog, Python) and «Вкладки поиска»; None while they are read.
    pub(super) fn plugin_groups(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(ui::Group, ui::Group)> {
        let v = self.plug.view.clone()?;
        let s = v.settings.clone();
        let d = PluginSettings::default();

        // ---- the plugins and their Python ---------------------------------------------------
        let n = v.plugins.len();
        let on = v.plugins.iter().filter(|x| x.enabled).count();
        let installed = ui::Row::new("set-plug-row", L("Installed plugins", "Установленные плагины"))
            .help(Term::Plugins)
            .hint(if n == 0 {
                L(
                    "None yet. qBittorrent's search plugins work here unchanged.",
                    "Пока нет. Поисковые плагины qBittorrent работают здесь без изменений",
                )
                .to_owned()
            } else {
                tr(
                    format!("{on} of {n} on."),
                    format!("Включено {on} из {n}."),
                    if on == 1 {
                        format!("1 de {n} ativado.")
                    } else {
                        format!("{on} de {n} ativados.")
                    },
                )
            })
            .keywords("nova qbittorrent")
            .control(
                ui::button("set-plug-open", Some("puzzle"), L("Open…", "Открыть…"), p).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| {
                            m.open_settings(false, Some(SettingsSection::Search), cx);
                            m.open_plugins(true, cx);
                        })
                    }),
                ),
            );

        let (py_line, py_small, py_ok) = python_line(&v);
        let path = (!s.python_path.is_empty()).then(|| s.python_path.clone());
        // With Python, its version: where it is, the field says.
        let mut found = L("Found by itself", "Находится сам").to_owned();
        let py_text = match py_small {
            Some(sm) if py_ok => {
                found = sm;
                match path {
                    Some(_) => py_line,
                    None => tr(
                        format!("{py_line}, found by itself"),
                        format!("{py_line}, нашёлся сам"),
                        format!("{py_line}, encontrado automaticamente"),
                    ),
                }
            }
            Some(sm) => format!("{py_line}. {sm}"),
            None => py_line,
        };
        let browse: ui::OnClick = Box::new(cx.listener(|this, _, _, cx| {
            this.pick_path(false, cx, |this, f, cx| {
                this.save_plugin_settings(cx, move |s| s.python_path = f)
            })
        }));
        let clear: ui::OnClick = Box::new(cx.listener(|this, _, _, cx| {
            this.save_plugin_settings(cx, |s| s.python_path.clear())
        }));
        let file = ui::file_control(
            "set-plug-py",
            path.as_deref(),
            &found,
            browse,
            Some((clear, L("Find it by itself", "Искать самому"))),
            p,
        );
        let python = ui::Row::new("set-plug-py-row", L("Python for plugins", "Python для плагинов"))
            .keywords("python.exe py interpreter интерпретатор")
            .changed(
                path.is_some(),
                cx.listener(|this, _, _, cx| {
                    this.save_plugin_settings(cx, |s| s.python_path.clear())
                }),
            );
        let python = if py_ok {
            python.hint(py_text).control(file)
        } else {
            // Without Python: the path and both ways out under the line (its text says to
            // press «Найти снова» once Python is installed: that is here).
            python.warn(Some(py_text)).wide().control(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(file)
                    .child(
                        ui::button(
                            "set-plug-py-again",
                            Some("refresh-cw"),
                            L("Look again", "Найти снова"),
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.read_plugins(true, cx))),
                    )
                    .child(
                        ui::button(
                            "set-plug-py",
                            Some("download"),
                            L("Install Python", "Установить Python"),
                            p,
                        )
                        .on_click(|_, _, cx| cx.open_url(PYTHON_DOWNLOAD)),
                    ),
            )
        };
        let plugins = ui::Group::new(L("Search plugins", "Поисковые плагины"))
            .row(installed)
            .row(python);

        // ---- the search tabs ----------------------------------------------------------------
        let h_state = self.history_box(s.history_len.to_string(), window, cx);
        let h_focus = h_state.read(cx).focus_handle(cx);
        let h_focused = h_focus.is_focused(window);
        let h_err = self.plug.history_err.clone();
        let history = ui::Row::new("set-plug-history", history_title())
            .hint(L(
                "Recent queries under the search box; 0 keeps none.",
                "Недавние запросы под строкой поиска; 0\u{a0}— не запоминать",
            ))
            .keywords("history история")
            .error(h_err.clone())
            .focus_on_label(h_focus.clone())
            .control(ui::num_box(
                &h_state,
                h_focus,
                h_focused,
                h_err.is_some(),
                "",
                false,
                p,
            ))
            .changed(
                s.history_len != d.history_len,
                cx.listener(move |this, _, _, cx| {
                    this.save_plugin_settings(cx, move |s| s.history_len = d.history_len)
                }),
            );
        let keep_tabs = self.plug_switch(
            "set-plug-tabs",
            L(
                "Reopen search tabs after a restart",
                "Возвращать вкладки поиска после перезапуска",
            ),
            L(
                "With their queries and filters.",
                "С\u{a0}их запросами и\u{a0}фильтрами",
            ),
            &s,
            |s| &mut s.keep_tabs,
            None,
            p,
            window,
            cx,
        );
        let keep_results = self.plug_switch(
            "set-plug-results",
            L("…with their results", "…вместе с\u{a0}результатами"),
            L(
                "Up to 500 results a tab are kept; otherwise a tab offers to search again.",
                "Хранится до 500 результатов на вкладку; иначе вкладка предложит искать снова",
            ),
            &s,
            |s| &mut s.keep_results,
            Some(s.keep_tabs),
            p,
            window,
            cx,
        );
        let middle = self.plug_switch(
            "set-plug-middle",
            L(
                "Close a search tab with a middle click",
                "Закрывать вкладку поиска средней кнопкой мыши",
            ),
            "",
            &s,
            |s| &mut s.middle_click_closes,
            None,
            p,
            window,
            cx,
        );
        let tabs = ui::Group::new(L("Search tabs", "Вкладки поиска"))
            .row(keep_tabs)
            .row(keep_results)
            .row(history)
            .row(middle);
        Some((plugins, tabs))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_box_takes_0_to_500() {
        assert_eq!(history_len(" 50 "), Ok(50));
        assert_eq!(history_len("0"), Ok(0));
        assert!(history_len("501").is_err() && history_len("x").is_err());
    }
}
