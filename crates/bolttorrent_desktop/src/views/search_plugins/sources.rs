//! «Где искать» as it is drawn: three groups of sources, each with what it is in plain words.

use std::rc::Rc;

use bolttorrent_services::archive_on;
use gpui_kit::component::input::{Escape, InputEvent, Textarea, TextareaState};
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point,
    Render, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{Menu, Pending, PluginsDialog, python_line};
use crate::{
    api::{Kind, PluginSettings, PluginsView, PythonState},
    app::CloseTop,
    i18n::{L, Lf, comma, count},
    model::SettingsSection,
    present::engine_text,
    theme::{self, KeyStop as _, Words as _, Palette, glyph},
    views::{
        dialogs::{
            Btn, Frame, Size, btn, dialog, field_err, glyph_el, hint, input_frame, tinted, wait,
        },
        popup::{self, Item},
        rss::{empty_state, ibtn, is_web, open_web},
        search::PYTHON_DOWNLOAD,
        settings::ui::switch_at,
    },
};

/// qBittorrent's own page about plugins, with the lists of them.
const PLUGIN_LIST: &str = "https://github.com/qbittorrent/search-plugins/wiki/Unofficial-search-plugins";

/// A source in the list.
struct Source {
    id: SharedString,
    name: String,
    on: bool,
    /// What it is, where it is, or what is wrong with it.
    line: String,
    broken: bool,
}

/// The host of an address: a key in it stays unseen.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.rsplit_once('@').map_or(host, |(_, h)| h)
}

impl PluginsDialog {
    fn save_settings(&mut self, s: PluginSettings, cx: &mut Context<Self>) {
        if let Some(v) = self.view.as_mut() {
            v.settings = s.clone();
        }
        let call = self.model.read(cx).backend().search().set_plugin_settings(s);
        self.model
            .update(cx, |m, cx| {
                m.act(L("Couldn't save the setting", "Не удалось сохранить настройку"), call, cx)
            })
            .detach();
        cx.notify();
    }

    fn set_indexer(&mut self, i: usize, on: bool, cx: &mut Context<Self>) {
        let Some(list) = self.indexers.as_mut() else { return };
        let Some(x) = list.get_mut(i) else { return };
        x.enabled = on;
        let call = self.model.read(cx).backend().search().set_indexers(list.clone());
        self.model
            .update(cx, |m, cx| {
                m.act(L("Couldn't change the source", "Не удалось изменить место поиска"), call, cx)
            })
            .detach();
        cx.notify();
    }

    /// A source of the owner's own answers: then the Archive is asked only when it was chosen.
    fn others_on(&self) -> bool {
        let runs = self.view.as_ref().is_some_and(|v| {
            v.python.state == PythonState::Ok && v.plugins.iter().any(|p| p.enabled && p.error.is_none())
        });
        runs || self.indexers.iter().flatten().any(|i| i.enabled)
    }

    fn row(
        &self,
        s: Source,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
        turn: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Stateful<Div> {
        let hover = p.raise;
        let name = s.id.clone();
        div()
            .id(s.id.clone())
            .debug_selector(move || name.to_string())
            .flex_shrink_0()
            .row(14.)
            .px(px(12.))
            .py(px(8.))
            .border_t_1()
            .border_color(p.line)
            .cursor_pointer()
            .key_stop()
            .hover(move |x| x.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| turn(this, cx)))
            .child(switch_at(format!("src-{}", s.id), s.on, p, window, cx))
            .child(
                div()
                    .rest()
                    .col()
                    .child(
                        div()
                            .truncate()
                            .text(13., 18.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if s.on { p.text } else { p.text_2 })
                            .child(s.name),
                    )
                    .child(
                        div()
                            .text(12., 16.)
                            .text_color(if s.broken { p.amber } else { p.text_3 })
                            .child(s.line),
                    ),
            )
    }

    /// A group: its name, what it is, and its button at the right.
    fn group(&self, name: &str, about: &str, act: Option<AnyElement>, rows: Vec<AnyElement>, p: &Palette) -> Div {
        div()
            .flex_shrink_0()
            .mb(px(12.))
            .rounded(theme::r(10.))
            .border_1()
            .border_color(p.line)
            .overflow_hidden()
            .child(
                div()
                    .row(12.)
                    .px(px(12.))
                    .py(px(10.))
                    .child(
                        div()
                            .rest()
                            .child(
                                div()
                                    .text(13., 18.)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text)
                                    .child(name.to_owned()),
                            )
                            .child(
                                div()
                                    .text(12., 17.)
                                    .text_color(p.text_2)
                                    .child(about.to_owned()),
                            ),
                    )
                    .children(act),
            )
            .children(rows)
    }

    fn sources(&mut self, v: &PluginsView, window: &mut Window, p: &Palette, cx: &mut Context<Self>) -> Div {
        // ---- built in
        let others = self.others_on();
        let on = archive_on(v.settings.archive, others);
        let archive = Source {
            id: "src-archive".into(),
            name: L("Internet Archive", "Архив Интернета").into(),
            on,
            line: {
                let what = L(
                    "Old films, music, books and programs. Nothing to install.",
                    "Старое кино, музыка, книги и программы. Ставить ничего не нужно.",
                );
                let when = match v.settings.archive {
                    None if on => L(" Asked while you have no other source.", " Спрашиваем, пока других мест нет."),
                    None => L(
                        " Not asked while you have other sources. You can switch it on.",
                        " Пока есть другие места, его не спрашиваем. Можно включить.",
                    ),
                    Some(_) => "",
                };
                format!("{what}{when}")
            },
            broken: false,
        };
        let row = self.row(archive, window, p, cx, move |this, cx| {
            let Some(s) = this.view.as_ref().map(|v| v.settings.clone()) else { return };
            this.save_settings(PluginSettings { archive: Some(!on), ..s }, cx)
        });
        let built = div()
            .flex_shrink_0()
            .mb(px(12.))
            .rounded(theme::r(10.))
            .border_1()
            .border_color(p.line)
            .overflow_hidden()
            .child(row.border_t_0().py(px(10.)));

        // ---- the sites of plugins
        let runs = v.python.state == PythonState::Ok;
        let mut rows = Vec::new();
        if !runs && !v.plugins.is_empty() {
            rows.push(self.no_python(v, p, cx).into_any_element());
        }
        let going = self.going.as_ref().map(|(g, _)| g.id.clone());
        for (i, x) in v.plugins.iter().enumerate() {
            // Removed a moment ago: gone from the list while «Вернуть» is offered.
            if going.as_ref() == Some(&x.id) {
                continue;
            }
            let (id, on) = (x.id.clone(), x.enabled);
            let (a, b) = (x.id.clone(), x.id.clone());
            let mut facts = vec![host(&x.url).to_owned()];
            if !x.version.is_empty() {
                facts.push(Lf!("version {version}", "версия {version}", version = x.version));
            }
            facts.retain(|f| !f.is_empty());
            let s = Source {
                id: format!("src-p-{i}").into(),
                name: x.display_name().to_owned(),
                on,
                line: match &x.error {
                    Some(_) => L(
                        "Its plugin doesn't start. Look for a newer one.",
                        "Его плагин не запускается. Поищите версию новее.",
                    )
                    .to_owned(),
                    None => facts.join(" \u{b7} "),
                },
                broken: x.error.is_some(),
            };
            let row = self
                .row(s, window, p, cx, move |this, cx| this.set_enabled(id.clone(), !on, cx))
                .when_some(x.error.clone(), |d, e| {
                    d.tooltip(crate::views::dialogs::tip(format!("{}.py: {}", x.id, engine_text(&e))))
                })
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                        this.open_menu(Menu::Site(a.clone()), e.position, window, cx);
                    }),
                )
                .child(
                    ibtn(SharedString::from(format!("src-m-{i}")), glyph::MORE, 28., L("More", "Ещё"), false, p)
                        .debug_selector(move || format!("src-m-{i}"))
                        .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            if !popup::pressed_again(e, window, cx) {
                                this.open_menu(Menu::Site(b.clone()), e.position(), window, cx);
                            }
                        })),
                );
            rows.push(row.into_any_element());
        }
        let add = btn(
            "src-add",
            Btn::Ghost,
            Size::Sm,
            Some(glyph::ADD),
            match self.at {
                (n, total) if self.busy && total > 1 => {
                    Lf!("Adding {n} of {total}\u{2026}", "Ставим {n} из {total}\u{2026}")
                }
                _ if self.busy => L("Working\u{2026}", "Выполняем\u{2026}").to_owned(),
                _ => L("Add a site", "Добавить сайт").to_owned(),
            },
            self.busy,
            p,
        )
        .when(!self.busy, |b| {
            b.on_click(cx.listener(|this, e: &ClickEvent, window, cx| {
                if !popup::pressed_again(e, window, cx) {
                    this.open_menu(Menu::Add, e.position(), window, cx);
                }
            }))
        });
        let sites = self.group(
            L("Sites", "Сайты"),
            L(
                "A plugin teaches Search one more site. It is a small program, the same as in qBittorrent, and needs Python.",
                "Плагин учит поиск ещё одному сайту. Это небольшая программа, такая же, как у qBittorrent. Ей нужен Python.",
            ),
            Some(add.into_any_element()),
            rows,
            p,
        );

        // ---- Jackett and Prowlarr
        let list = self.indexers.clone().unwrap_or_default();
        let mut rows = Vec::new();
        for (i, x) in list.iter().enumerate() {
            let on = x.enabled;
            let s = Source {
                id: format!("src-i-{i}").into(),
                name: x.name.clone(),
                on,
                line: host(&x.url).to_owned(),
                broken: false,
            };
            rows.push(self.row(s, window, p, cx, move |this, cx| this.set_indexer(i, !on, cx)).into_any_element());
        }
        let set = btn(
            "src-indexers",
            Btn::Ghost,
            Size::Sm,
            Some(if list.is_empty() { glyph::ADD } else { glyph::SETTINGS }),
            if list.is_empty() { L("Connect\u{2026}", "Подключить\u{2026}") } else { L("Set up\u{2026}", "Настроить\u{2026}") },
            false,
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.model.update(cx, |m, cx| {
                m.open_plugins(false, cx);
                m.open_search(false, cx);
                m.open_settings(true, Some(SettingsSection::Search), cx);
            })
        }));
        let own = self.group(
            L("Jackett and Prowlarr", "Jackett и Prowlarr"),
            L(
                "Programs that search many trackers at once. If you have one on this computer or at home, connect it.",
                "Программы, которые ищут сразу на многих трекерах. Если такая есть на этом компьютере или дома, подключите её.",
            ),
            Some(set.into_any_element()),
            rows,
            p,
        );
        div().col().child(built).child(sites).child(own)
    }

    /// Sites were added and nothing can run their plugins.
    fn no_python(&self, v: &PluginsView, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (line, small, _) = python_line(v);
        div()
            .debug_selector(|| "src-no-python".into())
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .bg(p.amber.opacity(0.12))
            .text(12., 17.)
            .text_color(p.amber)
            .child(glyph_el(glyph::WARNING, 16.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(240.))
                    .text_color(p.text)
                    .child(line)
                    .when(v.python.state == PythonState::Missing, |d| d.children(small.map(|s| div().text_color(p.text_2).child(s)))),
            )
            .child(
                btn("src-py-get", Btn::Ghost, Size::Sm, None, L("Get Python", "Скачать Python"), false, p)
                    .on_click(|_, _, cx| cx.open_url(PYTHON_DOWNLOAD)),
            )
            .child(
                btn("src-py-again", Btn::Quiet, Size::Sm, None, L("Look again", "Найти снова"), false, p)
                    .on_click(cx.listener(|this, _, _, cx| this.load(true, cx))),
            )
            .child(
                btn("src-py-pick", Btn::Quiet, Size::Sm, None, L("Choose python.exe\u{2026}", "Выбрать python.exe\u{2026}"), false, p)
                    .on_click(cx.listener(|this, _, _, cx| this.choose_python(cx))),
            )
    }

    fn warning(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "src-warning".into())
            .flex_shrink_0()
            .col()
            .gap(px(10.))
            .px(px(14.))
            .py(px(12.))
            .mb(px(12.))
            .rounded(theme::r(10.))
            .bg(p.amber.opacity(0.12))
            .child(
                div()
                    .row(8.)
                    .text_color(p.amber)
                    .child(glyph_el(glyph::WARNING, 16.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(L(
                        "A plugin runs on this computer with your rights",
                        "Плагин работает на этом компьютере с вашими правами",
                    ))),
            )
            .child(
                div()
                    .text(13., 19.)
                    .text_color(p.text_2)
                    .child(L(
                        "Someone else wrote it. BoltTorrent runs it as it is: like any program it can read and change your files and go online. Install plugins only from people you trust.",
                        "Его написал другой человек. BoltTorrent запускает его как есть: как любая программа, он может читать и менять ваши файлы и выходить в интернет. Ставьте плагины только от тех, кому доверяете.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        btn("pl-warn-ok", Btn::Primary, Size::Sm, None, L("I understand, continue", "Понятно, продолжить"), false, p)
                            .on_click(cx.listener(|this, _, window, cx| this.accept_warning(window, cx))),
                    )
                    .child(btn("pl-warn-no", Btn::Ghost, Size::Sm, None, L("Cancel", "Отмена"), false, p).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.pending = None;
                            cx.notify();
                        }),
                    )),
            )
    }

    /// Those of several that did not go in, and why: until it is closed or the next ones are installed.
    fn not_added(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let n: u64 = self.refused.iter().map(|(names, _)| names.len() as u64).sum();
        let title = count(
            n,
            ["plugin was not added", "plugins were not added"],
            ["плагин не добавлен", "плагина не добавлено", "плагинов не добавлено"],
        );
        let reasons = self.refused.iter().map(|(names, why)| {
            div()
                .col()
                .text(13., 19.)
                .child(div().text_color(p.text).child(names.join(comma())))
                .child(div().text_color(p.text_2).child(why.clone()))
        });
        div()
            .debug_selector(|| "src-refused".into())
            .flex_shrink_0()
            .col()
            .gap(px(8.))
            .px(px(14.))
            .py(px(12.))
            .mb(px(12.))
            .rounded(theme::r(10.))
            .bg(p.amber.opacity(0.12))
            .child(
                div()
                    .row(8.)
                    .text_color(p.amber)
                    .child(glyph_el(glyph::WARNING, 16.))
                    .child(div().rest().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(title))
                    .child(
                        ibtn("src-refused-x", glyph::CLOSE, 24., L("Close", "Закрыть"), false, p)
                            .debug_selector(|| "src-refused-x".into())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refused.clear();
                                cx.notify();
                            })),
                    ),
            )
            .children(reasons)
    }

    fn link_row(&self, window: &Window, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(s) = self.link.clone() else {
            return div();
        };
        let focused = s.read(cx).focus_handle(cx).is_focused(window);
        div()
            .flex_shrink_0()
            .col()
            .mb(px(12.))
            // Esc in the box gives up the link, not the whole window (whichever of the box's Esc
            // and the window's comes first).
            .on_action(cx.listener(|this, _: &Escape, window, cx| this.close_link(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTop, window, cx| this.close_link(window, cx)))
            .child(
                input_frame(focused, self.link_err.is_some(), p)
                    .w_full()
                    .pr(px(10.))
                    .font_family(theme::font_mono())
                    .child(
                        Textarea::new(&s)
                            .appearance(false)
                            .bordered(false)
                            .font_family(theme::font_mono())
                            .text(12., 18.)
                            .h(px(4. * 18. + 16.)),
                    ),
            )
            .child(
                div()
                    .mt(px(8.))
                    .row(8.)
                    .child(hint(L("One link on each line", "По одной ссылке в строке"), p).mt_0().rest())
                    .child(
                        btn("pl-link-go", Btn::Primary, Size::Md, None, L("Add", "Добавить"), self.busy, p)
                            .when(!self.busy, |b| b.on_click(cx.listener(|this, _, _, cx| this.install_links(cx)))),
                    )
                    .child(
                        btn("pl-link-no", Btn::Ghost, Size::Md, None, L("Cancel", "Отмена"), false, p)
                            .on_click(cx.listener(|this, _, window, cx| this.close_link(window, cx))),
                    ),
            )
            .when_some(self.link_err.clone(), |d, e| d.child(field_err(e, p)))
    }

    fn open_menu(&mut self, of: Menu, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        popup::Menu::new(at, popup::lines(&cx.entity(), self.menu_lines(&of))).open(window, cx);
    }

    fn menu_lines(&self, of: &Menu) -> Vec<Option<Item<Self>>> {
        let Some(v) = self.view.as_ref() else {
            return Vec::new();
        };
        match of {
            Menu::Add => vec![
                Some(popup::item("src-m-link", glyph::LINK, L("By a link to its plugin\u{2026}", "По ссылке на плагин\u{2026}"), |t: &mut Self, window, cx| {
                    t.ask(Pending::Link, window, cx)
                })),
                Some(popup::item("src-m-file", glyph::FOLDER_OPEN, L("From a plugin's .py file\u{2026}", "Из файла плагина .py\u{2026}"), |t: &mut Self, window, cx| {
                    t.ask(Pending::File, window, cx)
                })),
                Some(popup::item("src-m-list", glyph::OPEN, L("Where to find plugins", "Где взять плагины"), |_: &mut Self, _, cx| {
                    open_web(PLUGIN_LIST, cx)
                })),
                None,
                Some(popup::item("src-m-update", glyph::REFRESH, L("Look for newer versions", "Проверить новые версии"), |t: &mut Self, _, cx| {
                    t.check_updates(cx)
                })
                .off(v.plugins.is_empty())),
            ],
            Menu::Site(id) => {
                let Some(x) = v.plugins.iter().find(|x| &x.id == id).cloned() else {
                    return Vec::new();
                };
                let url = x.url.clone();
                let mut out = Vec::new();
                if is_web(&url) {
                    out.push(Some(popup::item("src-m-open", glyph::OPEN, L("Open the site", "Открыть сайт"), move |_: &mut Self, _, cx| {
                        open_web(&url, cx)
                    })));
                    out.push(None);
                }
                out.push(Some(popup::item("src-m-del", glyph::DELETE, L("Remove", "Удалить"), move |t: &mut Self, _, cx| {
                    t.remove(x.clone(), cx)
                })
                .danger()));
                out
            }
        }
    }
}

/// Over the window while plugins' files are dragged over this dialog.
pub fn drop_card(p: &Palette) -> Div {
    div().absolute().inset_0().bg(p.smoke).middle().child(
        div()
            .debug_selector(|| "src-drop".into())
            .row(12.)
            .px(px(24.))
            .py(px(18.))
            .rounded(theme::r(14.))
            .bg(p.surface)
            .border_2()
            .border_color(p.k)
            .text(15., 21.)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text)
            .child(div().text_color(p.k).child(glyph_el(glyph::ADD, 20.)))
            .child(L("Add these search plugins", "Добавить эти поисковые плагины")),
    )
}

impl Render for PluginsDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.model.read(cx).dialogs.plugins_open;
        let opened = self.focus.sync(open, window, cx);
        if !open && self.shown {
            self.shown = false;
            self.pending = None;
            self.link_open = false;
            self.refused.clear();
        }
        let Some(at) = self.presence.tick_open(open, window, cx) else {
            return div().into_any_element();
        };
        if self.link.is_none() {
            let s = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(4)
                    .soft_wrap(false)
                    .placeholder("https://raw.githubusercontent.com/\u{2026}/engines/name.py")
            });
            self._subs.push(cx.subscribe(&s, |this, _, ev: &InputEvent, cx| match ev {
                // Enter begins a new line; Ctrl+Enter adds, as the button does.
                InputEvent::PressEnter { secondary: true, .. } => this.install_links(cx),
                InputEvent::Change => {
                    this.link_err = None;
                    cx.notify();
                }
                _ => {}
            }));
            self.link = Some(s);
        }
        if let Some(left) = self.link_left.take()
            && let Some(s) = &self.link
        {
            let done = left.is_empty();
            s.update(cx, |s, cx| s.set_value(left, window, cx));
            if done {
                self.link_open = false;
            }
            if done && open {
                let h = self.focus.handle.clone();
                window.defer(cx, move |window, cx| window.focus(&h, cx));
            }
        }
        if open && (opened || !self.shown) {
            self.shown = true;
            self.load(false, cx);
        }
        let p = tinted(&theme::colors(cx), Kind::Intake);
        let body: AnyElement = match self.view.clone() {
            None if self.failed => empty_state(
                glyph::WARNING,
                L("Couldn't read where to search", "Не удалось прочитать, где искать"),
                L(
                    "BoltTorrent's engine didn't answer. Try again in a moment.",
                    "Движок BoltTorrent не ответил. Повторите через минуту.",
                ),
                None,
                &p,
            )
            .into_any_element(),
            None => wait("pl-wait", L("One moment\u{2026}", "Минуту\u{2026}"), &p).into_any_element(),
            Some(v) => {
                let list = self.sources(&v, window, &p, cx);
                div()
                    .col()
                    .when(self.pending.is_some(), |d| d.child(self.warning(&p, cx)))
                    .when(!self.refused.is_empty(), |d| d.child(self.not_added(&p, cx)))
                    .when(self.link_open, |d| d.child(self.link_row(window, &p, cx)))
                    .child(list)
                    .into_any_element()
            }
        };
        dialog(
            Frame {
                id: "plugins",
                width: crate::views::dialogs::LIST_W,
                title: L("Where to search", "Где искать").into(),
                sub: Some(
                    L(
                        "Everything switched on is asked at the same time.",
                        "Всё, что включено, спрашиваем одновременно.",
                    )
                    .into(),
                ),
                // As high as its list; the dialog scrolls it when the window is lower.
                body: div().col().child(body).into_any_element(),
                footer: None,
                at,
                body_scrolls: false,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| this.close(window, cx)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_shows_its_host_and_never_its_key() {
        assert_eq!(host("http://127.0.0.1:9117/api/v2.0/indexers?apikey=secret"), "127.0.0.1:9117");
        assert_eq!(host("https://me:word@tracker.example/x"), "tracker.example");
        assert_eq!(host("archive.org"), "archive.org");
    }
}
