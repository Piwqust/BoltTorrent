//! «Add to the server»: links and .torrent files of this computer go to a qBittorrent on another
//! one, which downloads them into a folder of its own. That folder is typed, never picked:
//! this computer's folders mean nothing there. The dialog stands over whatever page is open: what it is about
//! is `Dialogs::server_add` (`model::server_add` says what comes here), and it stays there until the server took it.

use std::{path::PathBuf, rc::Rc, sync::Arc};

use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::{
    AnyElement, AppContext as _, AsyncApp, Context, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, PathPromptOptions, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::views::after::After as _;
use crate::theme::Words as _;
use crate::{
    api::{RemoteAdd, RemoteAdded, RemoteFault, RemoteView, Source},
    i18n::{L, Lf},
    model::{AppModel, ServerAdd, ToastTone, plain_file},
    theme::{self, Palette},
    views::{
        classic::ui::quoted,
        dialogs::{
            At, Btn, DialogFocus, Frame, Menus, Shown, Size, btn, check, dialog, enter, field, field_err, focus_later,
            hint, input_frame, links::{name_of, parse_links}, select, svg_btn,
        },
        list::ui::quiet_icon,
    },
};

use super::{page_palette, servers::text_box, torrents, words::said};

const PLACEHOLDER: &str = "magnet:?xt=urn:btih:…\nhttps://example.org/release.torrent";

pub struct ServerAddView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    shown: Shown<ServerAdd>,
    menus: Menus,
    /// Made anew for each opening, unless it only made way for a moment (`AppModel::put_by_server_add`).
    boxes: Option<Boxes>,
    /// The server the boxes were made for.
    of: String,
    was_open: bool,
    /// What the server has, while a session with it is open: its categories.
    known: Option<Arc<RemoteView>>,
    category: Option<String>,
    stopped: bool,
    sequential: bool,
    /// The number of the last sending from this dialog (`AppModel::server_sends`), 0 before it: an answer to another
    /// one has nothing to say here.
    sending: u64,
    /// What is wrong with the links, before anything is sent.
    bad: Option<String>,
    fault: Option<RemoteFault>,
}

struct Boxes {
    links: Entity<TextareaState>,
    folder: Entity<InputState>,
    tags: Entity<InputState>,
    /// The links of the box, as the model has them: what it has besides came from elsewhere.
    seen: Vec<Source>,
    _subs: Vec<Subscription>,
}

/// «iso, keep , » as its tags.
pub fn tags_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !out.iter().any(|x| x == t) {
            out.push(t.to_owned());
        }
    }
    out
}

fn is_file(s: &Source) -> bool {
    matches!(s, Source::File(_))
}

/// Faults that may be mended in the server's form, with its address and password: all but those of what was sent.
fn wants_form(f: &RemoteFault) -> bool {
    !matches!(
        f,
        RemoteFault::TorrentFile(_)
            | RemoteFault::NothingAdded
            | RemoteFault::Refused(..)
            | RemoteFault::BadAnswer
            | RemoteFault::Unsupported
            | RemoteFault::Gone
    )
}

impl ServerAddView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |this, m, cx| {
            let open = m.read(cx).dialogs.server_add.as_ref();
            if open.is_some() || this.was_open {
                cx.notify();
            }
        })
        .detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            shown: Shown::default(),
            menus: Menus::default(),
            boxes: None,
            of: String::new(),
            was_open: false,
            known: None,
            category: None,
            stopped: false,
            sequential: false,
            sending: 0,
            bad: None,
            fault: None,
        }
    }

    /// The window goes with the dialog closed in it (`AppView::leave`), and what was made for it.
    pub fn leave_window(&mut self) {
        self.boxes = None;
        self.sending = 0;
        self.menus.close();
    }

    /// Follows the model: opened, closed, or something joined it.
    fn sync(&mut self, now: Option<&ServerAdd>, window: &mut Window, cx: &mut Context<Self>) {
        let opens = now.is_some() && !self.was_open;
        if now.is_none() && self.was_open {
            self.menus.close();
            let m = self.model.read(cx);
            let waits = m.win.locked || !m.main.unsent.is_empty() || m.main.after.is_some();
            if !waits && !m.still_sends(self.sending) {
                self.boxes = None;
            }
        }
        self.was_open = now.is_some();
        if let Some(a) = now {
            if opens && (self.boxes.is_none() || self.of != a.server.id) {
                self.begin(a, window, cx);
            }
            self.take_links(a, window, cx);
        }
        // After the card took the focus, so that the box wins.
        if self.focus.sync(now.is_some(), window, cx)
            && let Some(h) = self.links_focus(cx)
        {
            focus_later(h, window, cx);
        }
    }

    fn links_focus(&self, cx: &Context<Self>) -> Option<FocusHandle> {
        self.boxes.as_ref().map(|b| b.links.read(cx).focus_handle(cx))
    }

    fn begin(&mut self, a: &ServerAdd, window: &mut Window, cx: &mut Context<Self>) {
        let links = cx.new(|cx| {
            TextareaState::new(window, cx).rows(4).soft_wrap(false).placeholder(PLACEHOLDER)
        });
        let folder = cx.new(|cx| InputState::new(window, cx));
        let tags = cx.new(|cx| {
            InputState::new(window, cx).placeholder(L("e.g. linux, iso", "например, linux, iso"))
        });
        let mut subs = vec![cx.subscribe(&links, |this: &mut Self, _, ev: &InputEvent, cx| match ev {
            InputEvent::Change => this.typed(cx),
            InputEvent::PressEnter { secondary: true, .. } => this.submit(cx),
            _ => {}
        })];
        for b in [&folder, &tags] {
            subs.push(cx.subscribe(b, |this: &mut Self, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit(cx);
                }
            }));
        }
        self.boxes = Some(Boxes { links, folder, tags, seen: Vec::new(), _subs: subs });
        self.of.clone_from(&a.server.id);
        self.category.clone_from(&a.category);
        (self.bad, self.fault, self.known, self.sending) = (None, None, None, 0);
        // Its categories, from the session that is open anyway; nobody is signed in to for them.
        let api = self.model.read(cx).backend().remote();
        if api.connected().is_some_and(|s| s.id == a.server.id) {
            let of = self.of.clone();
            cx.after_ok(api.refresh(of.clone()), move |this, v, cx| {
                if this.of == of {
                    this.known = Some(Arc::new(v));
                    cx.notify();
                }
            });
        }
    }

    /// Links that came from elsewhere go into the box, those that went out of the dialog leave it.
    fn take_links(&mut self, a: &ServerAdd, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = &mut self.boxes else { return };
        let all: Vec<Source> = a.items.iter().filter(|s| !is_file(s)).cloned().collect();
        if b.seen == all {
            return;
        }
        // What is being typed there and is no link yet stays.
        let (_, rest) = parse_links(&b.links.read(cx).value());
        let lines: Vec<&str> = all.iter().map(Source::key).chain(rest.iter().map(String::as_str)).collect();
        let text = lines.join("\n");
        b.seen = all;
        b.links.clone().update(cx, |s, cx| s.set_value(text, window, cx));
        (self.bad, self.fault) = (None, None);
    }

    /// The box of the links changed.
    fn typed(&mut self, cx: &mut Context<Self>) {
        let Some(b) = &mut self.boxes else { return };
        let (mut links, _) = parse_links(&b.links.read(cx).value());
        links.retain(|s| !matches!(s, Source::Signed(_)));
        if links != b.seen {
            b.seen.clone_from(&links);
            self.model.update(cx, |m, cx| {
                let Some(a) = &m.dialogs.server_add else { return };
                let items = a.items.iter().filter(|s| is_file(s)).cloned().chain(links).collect();
                m.set_server_items(items, cx);
            });
        }
        (self.bad, self.fault) = (None, None);
        cx.notify();
    }

    fn add_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| {
            if let Some((server, kind)) = m.dialogs.server_add.as_ref().map(|a| (a.server.clone(), a.kind)) {
                let files = paths.into_iter().map(|p| Source::File(p.to_string_lossy().into_owned())).collect();
                m.add_to_server(server, kind, files, None, cx);
            }
        });
        (self.bad, self.fault) = (None, None);
        cx.notify();
    }

    fn pick_files(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: None,
        });
        let model = self.model.clone();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| match rx.await {
            Ok(Ok(Some(paths))) => {
                let _ = this.update(cx, |this, cx| this.add_files(paths, cx));
            }
            Ok(Err(e)) => {
                let what = L("Couldn't open the file picker", "Не удалось открыть выбор файла");
                model.update(cx, |m, cx| m.failed(what, &e, cx));
            }
            _ => {}
        })
        .detach();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let (Some(b), Some(a)) = (&self.boxes, self.model.read(cx).dialogs.server_add.clone()) else {
            return;
        };
        if self.model.read(cx).on_its_way(&a) {
            return;
        }
        let (links, bad) = parse_links(&b.links.read(cx).value());
        if links.iter().any(|s| matches!(s, Source::Signed(_))) {
            self.bad = Some(
                L(
                    "A sign-in copied from the browser is not sent to another computer. Add this link to this computer.",
                    "Вход на сайт, скопированный из браузера, на другой компьютер не отправляется. Добавьте эту ссылку на этот компьютер.",
                )
                .to_owned(),
            );
            return cx.notify();
        }
        if !bad.is_empty() {
            let few = bad.iter().take(3).cloned().collect::<Vec<_>>().join(crate::i18n::comma());
            self.bad = Some(Lf!(
                "Not a link: {few}. It has to begin with magnet:? or http(s)://.",
                "Не ссылка: {few}. Она начинается с magnet:? или http(s)://.",
            ));
            return cx.notify();
        }
        if a.items.is_empty() {
            self.bad = Some(
                L(
                    "Paste a link or choose a .torrent file.",
                    "Вставьте ссылку или выберите .torrent-файл.",
                )
                .to_owned(),
            );
            return cx.notify();
        }
        let folder = b.folder.read(cx).value().trim().to_owned();
        let (files, links): (Vec<&Source>, Vec<&Source>) = a.items.iter().partition(|s| is_file(s));
        let req = RemoteAdd {
            links: links.iter().map(|s| s.key().to_owned()).collect(),
            files: files.iter().map(|s| PathBuf::from(s.key())).collect(),
            stopped: self.stopped,
            save_path: (!folder.is_empty()).then_some(folder),
            category: self.category.clone(),
            tags: tags_in(&b.tags.read(cx).value()),
            sequential: self.sequential,
        };
        let no = self.model.update(cx, |m, _| m.server_sends(&a));
        self.sending = no;
        self.fault = None;
        let call = self.model.read(cx).backend().remote().add(a.server.id.clone(), req);
        cx.after(call, move |this, got, cx| {
            let (m, mine) = (this.model.clone(), this.sending == no);
            match got {
                Ok(n) => {
                    m.update(cx, |m, cx| {
                        said_added(m, n, &a.server.name, cx);
                        m.server_took(no, cx);
                    });
                    if mine && !this.was_open {
                        this.boxes = None;
                    }
                }
                Err(f) => m.update(cx, |m, cx| {
                    m.server_refused(no, cx);
                    let here = mine && m.dialogs.server_add.as_ref().is_some_and(|x| x.server.id == a.server.id);
                    let main = m.main.server.as_ref().is_some_and(|x| x.id == a.server.id);
                    if mine && (here || main) {
                        this.fault = Some(f);
                    } else {
                        // Closed meanwhile, or another dialog is open: the word goes to a note.
                        m.say(super::fault_text(&f), ToastTone::Error, cx);
                    }
                    if !here && !main {
                        if mine {
                            this.boxes = None;
                        }
                        return;
                    }
                    // The main server's comes back with what was not sent, and says why.
                    m.add_to_server(a.server, a.kind, a.items, a.category, cx)
                }),
            }
            cx.notify();
        });
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        // An open list goes first.
        if !self.menus.close() {
            self.model.update(cx, |m, cx| m.close_server_add(cx));
        }
        cx.notify();
    }

    fn draw(&mut self, a: &ServerAdd, at: At, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(b) = &self.boxes else {
            return div().into_any_element();
        };
        let (links, folder, tags) = (b.links.clone(), b.folder.clone(), b.tags.clone());
        let main = self.model.read(cx).main.server.as_ref().is_some_and(|m| m.id == a.server.id);
        let categories = self.known.as_ref().map(|v| v.categories.clone()).unwrap_or_default();
        let has_tags = self.known.as_ref().is_none_or(|v| v.can.tags);
        let plain: Vec<Source> = a.items.iter().filter(|s| plain_file(s)).cloned().collect();
        // The folder box says where the torrent goes when it stays empty.
        let own = self
            .category
            .as_ref()
            .and_then(|c| categories.iter().find(|x| x.name == *c))
            .map(|c| c.save_path.clone())
            .filter(|s| !s.is_empty());
        let want: SharedString = own
            .unwrap_or_else(|| L("The server's own folder", "Обычная папка сервера").to_owned())
            .into();
        if *folder.read(cx).presentation().placeholder() != want {
            folder.update(cx, |s, cx| s.set_placeholder(want, window, cx));
        }
        let focused = links.read(cx).focus_handle(cx).is_focused(window);
        let paper = input_frame(focused, self.bad.is_some(), p)
            .w_full()
            .pr(px(10.))
            .font_family(theme::font_mono())
            .child(
                Textarea::new(&links)
                    .appearance(false)
                    .bordered(false)
                    .font_family(theme::font_mono())
                    .text(12.5, 19.)
                    .h(px(4. * 19. + 16.)),
            );
        let named: Vec<(usize, &Source)> = a.items.iter().enumerate().filter(|(_, s)| is_file(s)).collect();
        let mut files = div().mt(px(10.)).col().gap(px(4.));
        for (i, f) in named.iter().take(40) {
            let (i, path) = (*i, PathBuf::from(f.key()));
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let out = (*f).clone();
            files = files.child(
                div()
                    .h(px(30.))
                    .pl(px(10.))
                    .pr(px(2.))
                    .row(8.)
                    .rounded(theme::r(8.))
                    .bg(p.raise_2)
                    .text_size(theme::fs(12.5))
                    .child(theme::svg_icon("file", 16., p.text_3))
                    .child(div().rest().truncate().child(name))
                    .child(
                        quiet_icon(SharedString::from(format!("rq-file-out-{i}")), theme::glyph::CLOSE, p)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.fault = None;
                                this.model.update(cx, |m, cx| {
                                    let Some(a) = &m.dialogs.server_add else { return };
                                    let items = a.items.iter().filter(|s| **s != out).cloned().collect();
                                    m.set_server_items(items, cx);
                                });
                            })),
                    ),
            );
        }
        if named.len() > 40 {
            let n = named.len() - 40;
            files = files.child(hint(
                Lf!("and {n} more", "и ещё {n}"),
                p,
            ));
        }
        let some_files = !named.is_empty();
        let choose = svg_btn(
            "rq-choose-files",
            Btn::Ghost,
            Size::Sm,
            "file-plus",
            L("Choose .torrent files…", "Выбрать .torrent-файлы…"),
            false,
            p,
        )
        .on_click(cx.listener(|this, _, _, cx| this.pick_files(cx)));
        let mut names = vec![L("No category", "Без категории").to_owned()];
        names.extend(categories.iter().map(|c| c.name.clone()));
        let chosen = self
            .category
            .as_ref()
            .and_then(|c| categories.iter().position(|x| x.name == *c))
            .map_or(0, |i| i + 1);
        let cats = categories.clone();
        let category = select(
            "rq-add-category",
            &names,
            chosen,
            32.,
            p,
            window,
            cx,
            |this: &mut Self| &mut this.menus,
            Rc::new(move |this: &mut Self, i, _, cx| {
                this.category = i.checked_sub(1).and_then(|i| cats.get(i)).map(|c| c.name.clone());
                cx.notify();
            }),
            self.menus.open == Some("rq-add-category"),
        );
        let busy = self.model.read(cx).on_its_way(a);
        let lead = if plain.is_empty() { None } else { Some(render_plain(&plain, busy, p, cx)) };
        let fault = self.render_fault(main, p, cx);
        let tick = |id: &'static str, on: bool, label: &'static str, flip: fn(&mut Self)| {
            check(id, on, false, label, p)
                .debug_selector(move || id.into())
                .on_click(cx.listener(move |this, _, _, cx| {
                    flip(this);
                    cx.notify();
                }))
        };
        let half = || div().flex_1().min_w(px(200.));
        let body = div()
            .on_action(cx.listener(|this, _: &enter::PressMain, _, cx| {
                this.submit(cx);
            }))
            .col()
            .pb(px(12.))
            // On top: in a low window the foot of the form is out of sight.
            .children(fault)
            .child(field(L("Links, one per line", "Ссылки, по одной в строке"), paper, p))
            .when_some(self.bad.clone(), |d, e| d.child(field_err(e, p)))
            .when(some_files, |d| d.child(files))
            .children(lead)
            .child(div().mt(px(10.)).flex().child(choose))
            .child(field(
                L("Folder on the server", "Папка на сервере"),
                text_box(&folder, false, false, window, cx, p),
                p,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .when(!categories.is_empty(), |d| {
                        d.child(half().child(field(L("Category", "Категория"), div().flex().child(category), p)))
                    })
                    .when(has_tags, |d| {
                        d.child(half().child(field(
                            L("Tags, separated by commas", "Метки через запятую"),
                            text_box(&tags, false, false, window, cx, p),
                            p,
                        )))
                    }),
            )
            .child(
                div()
                    .mt(px(14.))
                    .col()
                    .items_start()
                    .gap(px(8.))
                    .child(tick(
                        "rq-add-stopped",
                        self.stopped,
                        L("Add paused", "Добавить на паузе"),
                        |f| f.stopped = !f.stopped,
                    ))
                    .child(tick(
                        "rq-add-order",
                        self.sequential,
                        L("Download in sequential order", "Качать по порядку"),
                        |f| f.sequential = !f.sequential,
                    )),
            )
            .when(some_files, |d| {
                d.child(hint(
                    L(
                        "The .torrent files are read here and sent to the server; they stay where they are.",
                        "Файлы .torrent читаются здесь и отправляются на сервер; сами они остаются на месте.",
                    ),
                    p,
                ))
            });
        let label = if busy {
            L("Sending…", "Отправляем…")
        } else if self.fault.is_some() {
            L("Try again", "Попробовать снова")
        } else {
            L("Add", "Добавить")
        };
        let items = a.items.clone();
        let mut footer = Vec::new();
        if main {
            // For once: the next one goes to the server again.
            footer.push(
                btn("rq-add-here", Btn::Quiet, Size::Md, None, L("Add to this computer", "На этот компьютер"), busy, p)
                    .when(!busy, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.model.update(cx, |m, cx| m.add_here(items.clone(), cx));
                        }))
                    })
                    .into_any_element(),
            );
            footer.push(div().flex_1().into_any_element());
        }
        footer.push(
            btn("rq-add-cancel", Btn::Ghost, Size::Md, None, L("Cancel", "Отмена"), false, p)
                .on_click(cx.listener(|this, _, _, cx| this.close(cx)))
                .into_any_element(),
        );
        footer.push(
            btn("rq-add-ok", Btn::Primary, Size::Md, None, label, busy, p)
                .when(!busy, |d| d.on_click(cx.listener(|this, _, _, cx| this.submit(cx))))
                .into_any_element(),
        );
        let sub = Lf!(
            "{server} downloads them, not this computer",
            "Качать будет {server}, а не этот компьютер",
            server = quoted(&a.server.name),
        );
        dialog(
            Frame {
                id: "rq-add",
                width: crate::views::dialogs::FORM_W,
                title: L("Add to the server", "Добавить на сервер").into(),
                sub: Some(sub.into()),
                body: body.into_any_element(),
                footer: Some(footer),
                at,
                body_scrolls: false,
            },
            &self.focus.handle,
            p,
            window,
            cx,
            Rc::new(|this: &mut Self, _, cx| this.close(cx)),
        )
    }

    /// Why it was not sent. Nothing is lost: it is all still in the dialog.
    fn render_fault(&self, main: bool, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let f = self.fault.as_ref()?;
        let s = said(f, Default::default());
        let form = main && wants_form(f);
        Some(
            notice("rq-add-fault", "circle-alert", p.red)
                .child(
                    div()
                        .rest()
                        .col()
                        .gap(px(2.))
                        .child(div().text_color(p.text).font_weight(gpui_kit::FontWeight::MEDIUM).child(s.head))
                        .when(!s.todo.is_empty(), |d| d.child(div().text_color(p.text_2).child(s.todo)))
                        .when(!s.detail.is_empty(), |d| {
                            d.child(div().text_size(theme::fs(12.)).text_color(p.text_3).child(s.detail))
                        })
                        .when(form, |d| {
                            d.child(div().mt(px(8.)).flex().child(
                                btn("rq-add-sign-in", Btn::Ghost, Size::Sm, None, L("Address and sign-in…", "Адрес и вход…"), false, p)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.fault = None;
                                        this.model.update(cx, |m, cx| m.sign_in_to_main(cx));
                                    })),
                            ))
                        }),
                )
                .into_any_element(),
        )
    }
}

/// A box with an icon that says something about what is being added.
fn notice(id: &'static str, icon: &'static str, tone: gpui_kit::Hsla) -> gpui_kit::Div {
    div()
        .debug_selector(move || id.into())
        .mt(px(14.))
        .flex()
        .items_start()
        .gap(px(10.))
        .px(px(12.))
        .py(px(10.))
        .rounded(theme::r(10.))
        .bg(tone.opacity(0.1))
        .border_1()
        .border_color(tone.opacity(0.35))
        .text(13., 19.)
        .child(theme::svg_icon(icon, 16., tone).mt(px(1.5)))
}

/// Links that look like plain files (issue #46): qBittorrent does not download those. It may be wrong, so they
/// can be sent all the same.
fn render_plain(plain: &[Source], busy: bool, p: &Palette, cx: &mut Context<ServerAddView>) -> AnyElement {
    let text = match plain {
        [one] => Lf!(
            "“{name}” looks like a file, not a torrent. qBittorrent can't download plain files; this computer can.",
            "Похоже, «{name}» не торрент, а обычный файл. qBittorrent такие не скачивает, а этот компьютер может.",
            name = name_of(one),
        ),
        _ => Lf!(
            "{n} of the links look like files, not torrents. qBittorrent can't download plain files; this computer can.",
            "Похоже, не все ссылки ведут на торренты. Обычных файлов: {n}. qBittorrent такие не скачивает, а этот компьютер может.",
            n = plain.len(),
        ),
    };
    let some = plain.to_vec();
    notice("rq-add-plain", "info", p.amber)
        .child(
            div().rest().col().gap(px(8.)).child(div().text_color(p.text).child(text)).child(
                div().flex().child(
                    btn(
                        "rq-plain-here",
                        Btn::Ghost,
                        Size::Sm,
                        None,
                        L("Download on this computer", "Скачать на этот компьютер"),
                        busy,
                        p,
                    )
                    .when(!busy, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.model.update(cx, |m, cx| m.add_here(some.clone(), cx));
                        }))
                    }),
                ),
            ),
        )
        .into_any_element()
}

fn said_added(m: &mut AppModel, n: RemoteAdded, server: &str, cx: &mut Context<AppModel>) {
    let (some, to) = (torrents(n.added as usize), quoted(server));
    let text = match n.failed {
        0 => Lf!("Sent to {to}: {some}", "Отправлено на {to}: {some}"),
        f => Lf!(
            "Sent to {to}: {some}. Not taken: {f}, maybe they are there already",
            "Отправлено на {to}: {some}. Не принято: {f}, возможно, они там уже есть",
        ),
    };
    m.say(text, if n.failed == 0 { ToastTone::Ok } else { ToastTone::Info }, cx);
}

impl Render for ServerAddView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.model.read(cx).dialogs.server_add.clone();
        self.sync(now.as_ref(), window, cx);
        let Some((a, at)) = self.shown.tick(now, window, cx) else {
            return div().into_any_element();
        };
        let p = page_palette(cx);
        self.draw(&a, at, &p, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_add_reads_tags() {
        assert_eq!(tags_in(" iso, keep ,, iso"), ["iso", "keep"]);
        assert!(tags_in(" , ").is_empty());
    }
}
