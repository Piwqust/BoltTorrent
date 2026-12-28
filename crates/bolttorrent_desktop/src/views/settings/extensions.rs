//! «Плагины» (Plugins): the marketplace page of Settings. A search box, a card per extension
//! on offer (name, version, what it does, the events it hears and what it may do, and the
//! Install or Uninstall button), and the installed ones that came from a folder or a link.
//! A card's switch starts or stops the extension's process at once.

use gpui_kit::{
    AnyElement, AppContext as _, AsyncApp, Context, Div, Entity, Focusable as _,
    FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _, PathPromptOptions,
    StatefulInteractiveElement as _, Styled as _, Window, WeakEntity,
    component::input::{Input, InputEvent, InputState}, div, px,
};

use super::{Load, SettingsView, ui};
use crate::{
    api::{CatalogEntry, ExtensionRow},
    i18n::{L, Lf},
    theme::{Palette, Words as _, fs, r as radius},
};

/// Whether a card answers what was typed in the marketplace's search: every word in its name,
/// what it does, its author, its events or its permissions.
fn card_answers(card: &CatalogEntry, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let perms: Vec<&str> = card.permissions.iter().map(|p| p.as_str()).collect();
    let hay = format!(
        "{} {} {} {} {}",
        card.name,
        card.description,
        card.author,
        card.events.join(" "),
        perms.join(" ")
    )
    .to_lowercase();
    q.split_whitespace().all(|w| hay.contains(w))
}

impl SettingsView {
    pub(super) fn load_plugins(&mut self, cx: &mut Context<Self>) {
        self.ext = Some(Load::Loading);
        self.catalog = Some(Load::Loading);
        let gen_ = self.load_gen;
        let (installed, catalog) = self.model.update(cx, |m, _| {
            let api = m.backend().extensions();
            (api.extensions(), api.catalog())
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let got_installed = installed.await;
            let got_catalog = catalog.await;
            let _ = this.update(cx, |this, cx| {
                if this.load_gen != gen_ {
                    return;
                }
                this.ext = Some(match got_installed {
                    Ok(list) => Load::Ready(list),
                    Err(_) => Load::Failed,
                });
                this.catalog = Some(match got_catalog {
                    Ok(list) => Load::Ready(list),
                    Err(_) => Load::Failed,
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn ensure_market_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(s) = &self.market_input {
            return s.clone();
        }
        let placeholder = L("Search plugins", "Поиск плагинов");
        let s = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        self._market_sub = Some(cx.subscribe_in(
            &s,
            window,
            |this: &mut Self, st, ev: &InputEvent, _window, cx| {
                if let InputEvent::Change = ev {
                    this.market_query = st.read(cx).value().to_string();
                    cx.notify();
                }
            },
        ));
        self.market_input = Some(s.clone());
        s
    }

    fn toggle_extension(&mut self, id: String, on: bool, cx: &mut Context<Self>) {
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().extensions().set_extension_enabled(&id, on);
            m.act(
                L(
                    "Couldn't switch the plugin",
                    "Не удалось переключить плагин",
                ),
                call,
                cx,
            )
        });
        cx.spawn(async move |this, cx| {
            let saved = task.await;
            let _ = this.update(cx, |this, cx| {
                if saved.is_some() {
                    this.load_plugins(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn install_catalog(&mut self, id: String, cx: &mut Context<Self>) {
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().extensions().install_catalog(id);
            m.act(
                L("Couldn't install the plugin", "Не удалось установить плагин"),
                call,
                cx,
            )
        });
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                if done.is_some() {
                    this.load_plugins(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn install_extension(&mut self, source: String, cx: &mut Context<Self>) {
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().extensions().install_extension(source);
            m.act(
                L("Couldn't install the plugin", "Не удалось установить плагин"),
                call,
                cx,
            )
        });
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |this, cx| {
                if done.is_some() {
                    this.load_plugins(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn uninstall_extension(&mut self, id: String, cx: &mut Context<Self>) {
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().extensions().uninstall_extension(id);
            m.act(
                L("Couldn't remove the plugin", "Не удалось удалить плагин"),
                call,
                cx,
            )
        });
        cx.spawn(async move |this, cx| {
            let gone = task.await;
            let _ = this.update(cx, |this, cx| {
                if gone.is_some() {
                    this.load_plugins(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn pick_extension_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(path) = paths.into_iter().next()
            {
                let path = path.to_string_lossy().into_owned();
                let _ = this.update(cx, |this, cx| this.install_extension(path, cx));
            }
        })
        .detach();
    }

    /// The search box of the Plugins market.
    fn market_search(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let input = self.ensure_market_search(window, cx);
        div()
            .flex()
            .items_center()
            .w_full()
            .px(px(12.))
            .h(px(36.))
            .rounded(radius(9.))
            .border_1()
            .border_color(p.line)
            .bg(ui::field_bg(p))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&input)
                        .appearance(false)
                        .bordered(false)
                        .h(px(28.))
                        .px_0()
                        .text_size(fs(13.)),
                ),
            )
    }

    /// The column beside the Plugins page: the search at the top, then installing your own.
    pub(super) fn plugins_aside(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let search = self.market_search(p, window, cx);
        let own = self.own_group(p, window, cx);
        div()
            .debug_selector(|| "set-plugins-aside".to_owned())
            .size_full()
            .pt(px(ui::GROUP_GAP))
            .col()
            .gap(px(12.))
            .child(search)
            .child(own)
    }

    /// The card for installing a plugin from a folder or a link.
    fn own_group(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let link = self.ensure_market_link(window, cx);
        let focus = link.read(cx).focus_handle(cx);
        let boxed = ui::text_box(&link, focus, false, false, None, p);
        let install_link = ui::button(
            "set-market-install-link",
            Some("download"),
            L("Install plugin", "Установить плагин"),
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            let source = this
                .market_link
                .as_ref()
                .map(|s| s.read(cx).value().to_string())
                .unwrap_or_default();
            let source = source.trim().to_owned();
            if !source.is_empty() {
                this.install_extension(source, cx);
            }
        }));
        let from_link = ui::Row::new("set-market-link", L("Install from a link", "Установить по ссылке"))
            .hint(L(
                "An https link to a .zip with extension.json inside — a repository packed by GitHub, for one.",
                "Ссылка https на\u{a0}.zip с\u{a0}extension.json внутри — например, упакованный репозиторий GitHub.",
            ))
            .keywords("install link url zip установить ссылка")
            .wide()
            .control(
                div()
                    .flex()
                    .flex_col()
                    .items_start()
                    .gap(px(8.))
                    .w_full()
                    .child(div().w_full().min_w_0().child(boxed))
                    .child(install_link),
            );
        let from_folder = ui::Row::new(
            "set-market-folder",
            L("Install from a folder", "Установить из папки"),
        )
        .hint(L(
            "Pick a folder that holds extension.json and the program it starts.",
            "Выберите папку с\u{a0}extension.json и\u{a0}программой, которую он запускает.",
        ))
        .keywords("install folder local установить папка")
        .wide()
        .control(
            ui::button(
                "set-market-pick",
                Some("folder"),
                L("Choose folder…", "Выбрать папку…"),
                p,
            )
            .on_click(cx.listener(|this, _, _, cx| this.pick_extension_folder(cx))),
        );
        ui::Group::new(L("Install your own", "Установить своё"))
            .icon("download")
            .about(L(
                "From this computer, or from a link",
                "С\u{a0}этого компьютера или по\u{a0}ссылке",
            ))
            .row(from_folder)
            .row(from_link)
            .build(p)
    }

    /// The Plugins page: the cards, and the search and install block when there is no room beside it.
    pub(super) fn plugins_page(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let query = self.market_query.trim().to_owned();
        let (cards, state_row) = match (&self.ext, &self.catalog) {
            (Some(Load::Ready(installed)), Some(Load::Ready(catalog))) => {
                let mut all: Vec<CatalogEntry> = catalog.clone();
                for row in installed {
                    if !all.iter().any(|c| c.id == row.manifest.id) {
                        all.push(CatalogEntry {
                            id: row.manifest.id.clone(),
                            name: row.manifest.name.clone(),
                            version: row.manifest.version.clone(),
                            description: L(
                                "Installed from a folder or a link",
                                "Установлен из папки или по ссылке",
                            )
                            .to_owned(),
                            author: String::new(),
                            events: row.manifest.events.clone(),
                            permissions: row.manifest.permissions.clone(),
                            bundled: false,
                            url: None,
                        });
                    }
                }
                all.retain(|c| card_answers(c, &query));
                all.sort_by_key(|c| c.name.to_lowercase());
                let mut made: Vec<AnyElement> = Vec::new();
                let raw = self.market_query.trim().to_owned();
                for card in all {
                    let installed = self.ext.as_ref().and_then(|l| match l {
                        Load::Ready(list) => list
                            .iter()
                            .find(|r| r.manifest.id == card.id)
                            .cloned(),
                        _ => None,
                    });
                    made.push(self.plugin_card(card, installed, p, window, cx));
                }
                if made.is_empty() && !raw.is_empty() {
                    let none = ui::Row::new(
                        "set-market-none",
                        Lf!("Nothing matches “{q}”", "Ничего не найдено по запросу «{q}»", q = raw),
                    )
                    .hint(L(
                        "Try a shorter word, or install from a link below.",
                        "Попробуйте поискать короче или установите по ссылке ниже.",
                    ));
                    (Vec::new(), Some(ui::Group::new("").row(none).build(p)))
                } else {
                    (made, None)
                }
            }
            (Some(Load::Failed), _) | (_, Some(Load::Failed)) => {
                let retry = self.retry_row(
                    "set-market-retry",
                    L("Couldn't read the plugins", "Не удалось прочитать плагины"),
                    p,
                    cx,
                    |this, cx| this.load_plugins(cx),
                );
                (Vec::new(), Some(ui::Group::new("").row(retry).build(p)))
            }
            _ => (
                Vec::new(),
                Some(ui::Group::new("").row(Self::loading_row("set-market-loading")).build(p)),
            ),
        };

        let grid = div()
            .flex()
            .flex_wrap()
            .items_stretch()
            .gap(px(12.))
            .w_full()
            .children(cards);

        let mut body = div().col().gap(px(14.)).w_full();
        if self.aside.is_none() {
            let search = self.market_search(p, window, cx);
            let own = self.own_group(p, window, cx);
            body = body.child(search).child(own);
        }
        if let Some(row) = state_row {
            body = body.child(row);
        }
        body.child(grid)
    }

    fn ensure_market_link(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(s) = &self.market_link {
            return s.clone();
        }
        let placeholder = L("https://…/extension.zip", "https://…/extension.zip");
        let s = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        self.market_link = Some(s.clone());
        s
    }

    fn plugin_card(
        &mut self,
        card: CatalogEntry,
        installed: Option<ExtensionRow>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = card.id.clone();
        let title = div()
            .text_size(fs(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .child(card.name.clone());
        let mut byline = card.version.clone();
        if !card.author.is_empty() {
            byline = format!("{} · {}", card.author, card.version);
        }
        let sub = div().text_size(fs(11.5)).text_color(p.text_3).child(byline);
        let description = match card.id.as_str() {
            "auto-sort" => L(
                "Files a finished download under Linux, Films or Books by what its name says, and tells you where it went.",
                "Раскладывает готовую загрузку по\u{a0}папкам Linux, Films или Books по\u{a0}её названию и\u{a0}говорит, куда положила.",
            ),
            "notify-done" => L(
                "A desktop notification whenever a download finishes.",
                "Уведомление на\u{a0}экране, когда загрузка готова.",
            ),
            _ => card.description.as_str(),
        };
        let desc = div()
            .text_size(fs(12.5))
            .text_color(p.text_2)
            .child(description.to_owned());
        let mut info = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(title)
            .child(sub)
            .child(desc);
        if !card.events.is_empty() {
            info = info.child(
                div()
                    .text_size(fs(11.5))
                    .text_color(p.text_3)
                    .child(format!(
                        "{}: {}",
                        L("Events", "События"),
                        card.events.join(", ")
                    )),
            );
        }
        if !card.permissions.is_empty() {
            let perms: Vec<&str> = card.permissions.iter().map(|p| p.as_str()).collect();
            info = info.child(
                div()
                    .text_size(fs(11.5))
                    .text_color(p.text_3)
                    .child(format!(
                        "{}: {}",
                        L("Permissions", "Права"),
                        perms.join(", ")
                    )),
            );
        }
        if let Some(e) = installed.as_ref().and_then(|r| r.error.clone()) {
            info = info.child(div().text_size(fs(12.)).text_color(p.red).child(e));
        }

        let foot = if let Some(row) = &installed {
            let on = row.enabled;
            let switch = ui::switch_at(format!("set-market-sw-{}", id), on, p, window, cx);
            let toggle_id = id.clone();
            let toggle = div()
                .id(gpui_kit::SharedString::from(format!(
                    "set-market-toggle-{}",
                    id
                )))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_extension(toggle_id.clone(), !on, cx);
                }))
                .child(switch);
            let remove_id = id.clone();
            let remove = ui::button(
                format!("set-market-remove-{}", id),
                Some("x"),
                L("Uninstall", "Удалить"),
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.uninstall_extension(remove_id.clone(), cx);
            }));
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(toggle)
                .child(remove)
        } else {
            let install_id = id.clone();
            let install = ui::button(
                format!("set-market-install-{}", id),
                Some("download"),
                L("Install plugin", "Установить плагин"),
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.install_catalog(install_id.clone(), cx);
            }));
            div().flex().items_center().justify_end().child(install)
        };

        div()
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(12.))
            .flex_1()
            .min_w(px(260.))
            .max_w(px(460.))
            .p(px(16.))
            .rounded(radius(12.))
            .border_1()
            .border_color(p.line)
            .bg(p.raise)
            .child(info)
            .child(foot)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bolttorrent_services::ExtensionPermission as Permission;

    fn card(name: &str, description: &str) -> CatalogEntry {
        CatalogEntry {
            id: name.to_lowercase().replace(' ', "-"),
            name: name.to_owned(),
            version: "0.1.0".to_owned(),
            description: description.to_owned(),
            author: "BoltTorrent".to_owned(),
            events: vec!["torrent.completed".to_owned()],
            permissions: vec![Permission::Notify],
            bundled: true,
            url: None,
        }
    }

    #[test]
    fn the_search_finds_cards_by_words() {
        let sort = card("Auto Sort", "Files a finished download under a category");
        let note = card("Notify on complete", "A desktop notification when a download finishes");
        assert!(card_answers(&sort, ""));
        assert!(card_answers(&sort, "sort"));
        assert!(card_answers(&sort, "category"));
        assert!(card_answers(&sort, "AUTO  category"));
        assert!(!card_answers(&sort, "notification"));
        assert!(card_answers(&note, "notify"));
        assert!(card_answers(&note, "torrent.completed"));
        assert!(card_answers(&sort, "notify"), "permissions are searched too");
        assert!(!card_answers(&note, "sort"));
    }
}
