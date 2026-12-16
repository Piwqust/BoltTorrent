//! Privacy (the IP blocklist, banned peers and bans by range, Intake's SOCKS5 proxy and
//! anonymous mode), and the watched folders and categories of Downloads (in the «Группы» rows).

use gpui_kit::{
    AsyncWindowContext, Context, Div, Focusable as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};

use super::{Key, SettingsView, defaults, fmt_num, help::Term, same_path, tr, ui};
use crate::{
    api::{AppSettings, Category, EngineSettings},
    i18n::{L, plural},
    theme::Palette,
    views::dialogs::leaf,
};

impl SettingsView {
    pub(super) fn privacy(
        &mut self,
        s: &EngineSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let d = defaults::engine();

        // ---- IP blocklist ---------------------------------------------------------------------
        let n = s.blocklist_count;
        let mut list_warn = None;
        let list_hint = if s.blocklist.is_none() {
            L(
                "A link or a file of IP ranges (.p2p, .dat, .txt). BoltTorrent doesn't connect to addresses in it, in Air or Intake. Empty: off.",
                "Ссылка или файл с\u{a0}диапазонами IP (.p2p, .dat, .txt). С\u{a0}адресами из него BoltTorrent не соединяется ни в\u{a0}Эфире, ни в\u{a0}Приёмной. Пусто\u{a0}— выключено.",
            )
            .to_owned()
        } else if n > 0 {
            let word = plural(
                n,
                ["range", "ranges"],
                ["диапазон", "диапазона", "диапазонов"],
            );
            tr(
                format!(
                    "{} {word} loaded. BoltTorrent doesn't connect to peers in them.",
                    fmt_num(n)
                ),
                format!(
                    "Загружено: {} {word}. BoltTorrent не соединяется с\u{a0}пирами из них",
                    fmt_num(n)
                ),
            )
        } else {
            list_warn = Some(L(
                "No ranges loaded from it yet. If this stays, check that the address opens or the file exists.",
                "Из него пока ничего не загружено. Если так и останется, проверьте, что адрес открывается или файл на месте",
            ));
            L(
                "An address or a file of IP ranges.",
                "Адрес или файл с\u{a0}диапазонами IP",
            )
            .to_owned()
        };
        let list_title = L("Blocked address list", "Список заблокированных адресов");
        let list_state = self.field(
            Key::Blocklist,
            Some(s.blocklist.clone().unwrap_or_default()),
            L(
                "https://… or C:\\Lists\\blocklist.p2p",
                "https://… или C:\\Lists\\blocklist.p2p",
            ),
            window,
            cx,
        );
        self.titles.insert(Key::Blocklist, list_title.into());
        let list_focus = list_state.read(cx).focus_handle(cx);
        let list_error = self.fields.get(&Key::Blocklist).and_then(|f| f.error.clone());
        let file_btn = ui::button("set-list-file", Some("file"), L("File…", "Файл…"), p)
            .on_click(cx.listener(|this, _, _, cx| {
                this.pick_path(false, cx, |this, f, cx| {
                    this.save_engine(
                        L(
                            "Couldn't change the blocklist",
                            "Не удалось сменить чёрный список",
                        ),
                        cx,
                        |o| o.blocklist = Some(f),
                    )
                });
            }));
        let blocklist = ui::Row::new("set-blocklist", list_title)
            .hint(list_hint)
            .warn(list_warn)
            .error(list_error.clone())
            .keywords("blocklist ip filter p2p dat чёрный список фильтр")
            .help(Term::Blocklist)
            .focus_on_label(list_focus.clone())
            .wide()
            .control(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(ui::text_box(
                        &list_state,
                        list_focus.clone(),
                        list_focus.is_focused(window),
                        list_error.is_some(),
                        None,
                        p,
                    ))
                    .child(file_btn),
            )
            .changed(
                s.blocklist != d.blocklist,
                cx.listener(|this, _, _, cx| {
                    this.save_engine(
                        L(
                            "Couldn't change the blocklist",
                            "Не удалось сменить чёрный список",
                        ),
                        cx,
                        |o| o.blocklist = None,
                    )
                }),
            );
        let lists = ui::Group::new(L("IP blocklist", "Чёрный список IP"))
            .icon("shield-x")
            .about(L(
                "BoltTorrent never connects to the addresses on this list, in Air or in Intake",
                "BoltTorrent не соединяется с адресами из этого списка ни в Эфире, ни в Приёмной",
            ))
            .row(blocklist);

        // ---- banned peers ---------------------------------------------------------------------
        let words = "ban banned unban блокировка заблокированные разблокировать";
        let mut banned = ui::Group::new(L("Banned peers", "Заблокированные пиры"))
            .icon("ban")
            .about(L(
                "Addresses you banned yourself, here or in a torrent's peers",
                "Адреса, которые вы заблокировали сами: здесь или в пирах раздачи",
            ));
        if s.banned.is_empty() {
            banned = banned.row(
                ui::Row::new("set-banned-none", L("No one is banned", "Заблокированных нет"))
                    .hint(L(
                        "Ban a peer below, or in a torrent's details on the Peers tab.",
                        "Заблокировать можно ниже или в\u{a0}подробностях раздачи, на вкладке «Пиры»",
                    ))
                    .keywords(words),
            );
        }
        for (i, ip) in s.banned.iter().enumerate() {
            let ip_c = ip.clone();
            banned = banned.row(
                ui::Row::new(SharedString::from(format!("set-banned-{i}")), ip.clone())
                    .mono()
                    .keywords(words)
                    .control(
                        ui::x_btn(
                            SharedString::from(format!("set-unban-{i}")),
                            "x",
                            tr(format!("Unban {ip}"), format!("Разблокировать {ip}")),
                            p,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.unban(ip_c.clone(), cx))),
                    ),
            );
        }
        let banned = banned.row(self.ban_row(p, window, cx));

        // ---- Intake: proxy and anonymous mode -------------------------------------------------
        let proxy_title = L("SOCKS5 proxy", "Прокси SOCKS5");
        let proxy_state = self.field(
            Key::Proxy,
            Some(s.intake_proxy.clone().unwrap_or_default()),
            "socks5h://127.0.0.1:1080",
            window,
            cx,
        );
        self.titles.insert(Key::Proxy, proxy_title.into());
        let proxy_focus = proxy_state.read(cx).focus_handle(cx);
        let proxy_error = self.fields.get(&Key::Proxy).and_then(|f| f.error.clone());
        let proxy = ui::Row::new("set-proxy", proxy_title)
            .hint(L(
                "Intake's peers and HTTP trackers go through it; with socks5h:// name lookups do too. While it is set, DHT, LSD, UPnP, uTP and UDP trackers are off for Intake. Air never uses it. Empty: off.",
                "Пиры и HTTP-трекеры Приёмной идут через прокси; с\u{a0}socks5h:// через него идут и запросы имён. Пока прокси задан, у\u{a0}Приёмной выключены DHT, LSD, UPnP, uTP и UDP-трекеры. Эфир прокси не использует. Пусто\u{a0}— выключено.",
            ))
            .error(proxy_error.clone())
            .keywords("proxy socks socks5 socks5h прокси")
            .help(Term::Proxy)
            .focus_on_label(proxy_focus.clone())
            .wide()
            .control(div().w_full().flex().child(ui::text_box(
                &proxy_state,
                proxy_focus.clone(),
                proxy_focus.is_focused(window),
                proxy_error.is_some(),
                None,
                p,
            )))
            .changed(
                s.intake_proxy != d.intake_proxy,
                cx.listener(|this, _, _, cx| {
                    this.save_engine(
                        L("Couldn't change the proxy", "Не удалось сменить прокси"),
                        cx,
                        |o| o.intake_proxy = None,
                    )
                }),
            );
        let anon = self.anon_row(p, window, cx);
        let intake = ui::Group::new(L("Proxy and anonymity", "Прокси и анонимность"))
            .intake()
            .icon("glasses")
            .about(L(
                "How to hide where Intake's downloads come from",
                "Как скрыть, откуда идут загрузки Приёмной",
            ))
            .row(proxy)
            .row(anon);

        // By how often people need them: the proxy first.
        div()
            .flex()
            .flex_col()
            .child(intake.build(p))
            .child(lists.build(p))
            .child(banned.build(p))
    }

    /// «Папки слежения» (↓ Intake) of Downloads. The app keeps the folders in `watch_dirs` with
    /// the first also in `watch_dir` (the demo keeps the first apart): the list is both, without
    /// repeats, and a change saves the whole list both ways. The folders, their options and what
    /// happens to the .torrent file depend on the switch: dimmed and inert while it is off.
    pub(super) fn watch_folders(
        &mut self,
        app: &AppSettings,
        s: &EngineSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Group {
        let dirs = watched(app);
        let on = app.watch_enabled;
        let words = "watch watched folder folders слежение папка папки";
        let switch = ui::switch_row(
            "set-watch-on",
            on,
            L(
                "Watch folders",
                "Следить за папками",
            ),
            p,
            window,
            cx,
        )
        .hint(L(
            "A new .torrent in one of these folders is added to Intake and starts downloading, to the download folder or as that folder says.",
            "Новый .torrent, появившийся в\u{a0}такой папке, сам добавится в\u{a0}Приёмную и начнёт качаться в\u{a0}папку загрузок или туда, куда задано у\u{a0}папки",
        ))
        .keywords(words)
        .help(Term::Watch)
        .on_click(cx.listener(|this, _, _, cx| {
            this.edit_app(cx, |a| a.watch_enabled = !a.watch_enabled)
        }))
        .changed(
            on != defaults::WATCH_ENABLED,
            cx.listener(|this, _, _, cx| {
                this.edit_app(cx, |a| a.watch_enabled = defaults::WATCH_ENABLED)
            }),
        );
        let count = dirs.len() as u64;
        let list = ui::Row::new("set-watch-list", L("Folders", "Папки"))
            .hint(if dirs.is_empty() {
                L("No folders yet.", "Папок пока нет").to_owned()
            } else {
                tr(
                    format!(
                        "{count} {}. Each can have options of its own: where to download, a category, the layout, paused.",
                        plural(count, ["folder", "folders"], ["", "", ""])
                    ),
                    format!(
                        "{count} {}. У\u{a0}каждой могут быть свои настройки: куда качать, категория, раскладка, пауза",
                        plural(count, ["", ""], ["папка", "папки", "папок"])
                    ),
                )
            })
            .keywords(words)
            .sub(on)
            .control(
                ui::button("set-watch-add", Some("folder-plus"), L("Add folder…", "Добавить папку…"), p)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pick_path(true, cx, |this, f, cx| {
                            let Some(app) = this.app(cx) else { return };
                            let mut dirs = watched(&app);
                            if dirs.iter().any(|d| same_path(d, &f)) {
                                this.toast_info(
                                    L("This folder is already watched", "За этой папкой уже следим"),
                                    cx,
                                );
                                return;
                            }
                            dirs.push(f);
                            this.edit_app(cx, |a| set_watched(a, dirs));
                        });
                    })),
            );
        let mut g = ui::Group::new(L("Watched folders", "Папки слежения"))
            .intake()
            .row(switch)
            .row(list);
        for (i, d) in dirs.iter().enumerate() {
            let label = tr(
                format!("Stop watching {d}"),
                format!("Перестать следить за {d}"),
            );
            // The folder, then its own options under it (`watch_opts.rs`).
            let options = self.watch_options(i, d, s, p, window, cx);
            g = g.row(
                ui::Row::new(SharedString::from(format!("set-watch-{i}")), d.clone())
                    .mono()
                    .keywords(words)
                    .below(options)
                    .sub(on)
                    .control(
                        ui::x_btn(
                            SharedString::from(format!("set-watch-del-{i}")),
                            "trash",
                            label,
                            p,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_app(cx, |a| {
                                let mut dirs = watched(a);
                                if i < dirs.len() {
                                    dirs.remove(i);
                                }
                                set_watched(a, dirs);
                            })
                        })),
                    ),
            );
        }
        g.row(self.watch_after(s, on, p, cx))
    }

    /// «Категории» (↓ Intake) of Downloads: a row for each category with its folder, and a row
    /// to add one.
    pub(super) fn categories(
        &mut self,
        list: &[Category],
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Group {
        let words = "category categories категория категории";
        let mut g = ui::Group::new(L("Categories", "Категории")).intake();
        for (i, c) in list.iter().enumerate() {
            let name = c.name.clone();
            let folder_line: SharedString = c
                .folder
                .clone()
                .unwrap_or_else(|| L("Saved to the download folder", "В\u{a0}папку загрузок").to_owned())
                .into();
            let mut acts = div().flex().items_center().gap(px(2.)).child(
                ui::x_btn(
                    SharedString::from(format!("set-cat-dir-{i}")),
                    "folder",
                    tr(
                        format!("Choose a folder for {name}"),
                        format!("Выбрать папку для «{name}»"),
                    ),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.pick_path(true, cx, move |this, f, cx| {
                        this.edit_categories(cx, |l| {
                            if let Some(c) = l.get_mut(i) {
                                c.folder = Some(f);
                            }
                        })
                    });
                })),
            );
            if c.folder.is_some() {
                acts = acts.child(
                    ui::x_btn(
                        SharedString::from(format!("set-cat-nodir-{i}")),
                        "x",
                        tr(
                            format!("Save {name} to the download folder"),
                            format!("Сохранять «{name}» в папку загрузок"),
                        ),
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_categories(cx, |l| {
                            if let Some(c) = l.get_mut(i) {
                                c.folder = None;
                            }
                        })
                    })),
                );
            }
            acts = acts.child(
                ui::x_btn(
                    SharedString::from(format!("set-cat-del-{i}")),
                    "trash",
                    tr(
                        format!("Remove category {name}"),
                        format!("Удалить категорию «{name}»"),
                    ),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit_categories(cx, |l| {
                        if i < l.len() {
                            l.remove(i);
                        }
                    })
                })),
            );
            g = g.row(
                ui::Row::new(SharedString::from(format!("set-cat-{i}")), c.name.clone())
                    .hint(folder_line)
                    .keywords(words)
                    .control(acts),
            );
        }

        let state = self.field(Key::CatName, None, L("New category", "Новая категория"), window, cx);
        let focus = state.read(cx).focus_handle(cx);
        let name_box = ui::text_box(
            &state,
            focus.clone(),
            focus.is_focused(window),
            self.cat_error.is_some(),
            Some(170.),
            p,
        );
        let folder_label = match &self.cat_folder {
            Some(f) => leaf(f).to_owned(),
            None => L("Folder…", "Папка…").to_owned(),
        };
        let folder_tip = self.cat_folder.clone().unwrap_or_else(|| {
            L(
                "Optional: where its downloads go",
                "Необязательно: куда сохранять её загрузки",
            )
            .to_owned()
        });
        let mut add = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(name_box)
            .child(
                ui::button("set-cat-folder", Some("folder"), folder_label, p)
                    .max_w(px(180.))
                    .overflow_hidden()
                    .tooltip(crate::views::dialogs::tip(folder_tip))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.pick_path(true, cx, |this, f, cx| {
                            this.cat_folder = Some(f);
                            cx.notify();
                        });
                    })),
            );
        if self.cat_folder.is_some() {
            add = add.child(
                ui::x_btn(
                    "set-cat-folder-off",
                    "x",
                    L("Don't use a folder of its own", "Без своей папки"),
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.cat_folder = None;
                    cx.notify();
                })),
            );
        }
        add = add.child(
            ui::button("set-cat-add", Some("plus"), L("Add", "Добавить"), p)
                .on_click(cx.listener(|this, _, window, cx| this.add_category(window, cx))),
        );
        g.row(
            ui::Row::new("set-cat-new", L("New category", "Новая категория"))
                .hint(L(
                    "Categories sort Intake downloads into folders: a category with a folder saves its new downloads there.",
                    "Категории раскладывают загрузки Приёмной по папкам: у\u{a0}категории с\u{a0}папкой новые загрузки сохраняются туда",
                ))
                .error(self.cat_error.clone())
                .keywords(words)
                .focus_on_label(focus)
                .control(add),
        )
    }

    /// The categories as they are now, with some changed («Отменить» puts the old list back).
    fn edit_categories(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Vec<Category>)) {
        let Some(s) = self.engine(cx) else { return };
        let mut next = s.categories.clone();
        edit(&mut next);
        self.send_categories(s.categories, next, cx);
    }

    fn send_categories(&mut self, old: Vec<Category>, new: Vec<Category>, cx: &mut Context<Self>) {
        self.call(
            L(
                "Couldn't save the categories",
                "Не удалось сохранить категории",
            ),
            cx,
            move |b| b.set_categories(new),
        );
        self.saved(move |this, cx| this.edit_categories(cx, move |l| *l = old), cx);
    }

    /// Adds the typed category; the line empties when the engine took it.
    pub(super) fn add_category(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(s) = self.engine(cx) else { return };
        let n = self.text_of(Key::CatName, cx).trim().to_owned();
        if n.is_empty() {
            self.cat_error = Some(
                L(
                    "Type a name for the new category.",
                    "Введите название новой категории.",
                )
                .to_owned(),
            );
            cx.notify();
            return;
        }
        if s.categories
            .iter()
            .any(|c| c.name.to_lowercase() == n.to_lowercase())
        {
            self.cat_error = Some(tr(
                format!("There is already a category “{n}”."),
                format!("Категория «{n}» уже есть."),
            ));
            cx.notify();
            return;
        }
        self.cat_error = None;
        let mut next = s.categories.clone();
        next.push(Category {
            name: n,
            folder: self.cat_folder.clone(),
        });
        let old = s.categories.clone();
        ui::touch(L("New category", "Новая категория").into());
        self.saved(move |this, cx| this.edit_categories(cx, move |l| *l = old), cx);
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().set_categories(next);
            m.act(
                L(
                    "Couldn't save the categories",
                    "Не удалось сохранить категории",
                ),
                call,
                cx,
            )
        });
        cx.spawn_in(
            window,
            async move |this: WeakEntity<Self>, cx: &mut AsyncWindowContext| {
                if task.await.is_none() {
                    return;
                }
                let _ = this.update_in(cx, |this, window, cx| {
                    this.cat_folder = None;
                    if let Some(f) = this.fields.get(&Key::CatName) {
                        f.state.update(cx, |s, cx| s.set_value("", window, cx));
                    }
                    cx.notify();
                });
            },
        )
        .detach();
        cx.notify();
    }
}

/// The watched folders: `watch_dir` first, then `watch_dirs`, without empties or repeats.
fn watched(app: &AppSettings) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in std::iter::once(&app.watch_dir).chain(app.watch_dirs.iter()) {
        if !d.is_empty() && !out.iter().any(|x| same_path(x, d)) {
            out.push(d.clone());
        }
    }
    out
}

/// Stores the list both ways: the first in `watch_dir`, all of them in `watch_dirs`.
fn set_watched(app: &mut AppSettings, dirs: Vec<String>) {
    app.watch_dir = dirs.first().cloned().unwrap_or_default();
    app.watch_dirs = dirs;
}
