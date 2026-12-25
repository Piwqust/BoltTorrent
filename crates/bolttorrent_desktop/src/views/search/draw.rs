//! The window itself: what is drawn in each state, and the footer that says who was asked.

use crate::theme::Words as _;
use std::rc::Rc;

use gpui_kit::component::input::InputState;
use gpui_kit::{
    AnyElement, Context, Div, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};
use bolttorrent_services::{ARCHIVE, plugins::meta};

use super::{PYTHON_DOWNLOAD, SearchView, source_name, waiting_text};
use crate::{
    api::{Kind, PythonState, SearchScope},
    app::FindTorrent,
    i18n::{L, Lf, count},
    theme::{self, KeyStop as _, Palette, glyph},
    views::{
        dialogs::{
            Btn, DIALOG_EDGE, Frame, Size, WINDOW_W, btn, dialog, dialog_top, focus_later, glyph_el, tinted,
            tip, wait,
        },
        have::Have,
        rss::{empty_state, source_error},
        search_filter as sf,
    },
};

impl Render for SearchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, plugins_open) = {
            let m = self.model.read(cx);
            (m.search_open, m.plugins_open)
        };
        if self.plugins_was_open && !plugins_open {
            self.load_plugins(cx);
        }
        self.plugins_was_open = plugins_open;
        let opened = self.focus.sync(open, window, cx);
        if !open && self.shown {
            self.shown = false;
            self.era += 1;
            self.menus.close();
        }
        // The results stay as they were while the dialog leaves.
        let Some(at) = self.presence.tick_open(open, window, cx) else {
            self.have = Have::default();
            return div().into_any_element();
        };
        let query = self.ensure_query(window, cx);
        self.ensure_boxes(window, cx);
        if open && (opened || !self.shown) {
            self.shown = true;
            self.failed = false;
            self.load(cx);
        }
        // Words from elsewhere (`AppModel::search_for`) wait until it is known whom to ask.
        if open
            && self.session_loaded
            && self.indexers.is_some()
            && self.model.read(cx).search_words.is_some()
            && let Some(words) = self.model.update(cx, |m, _| m.search_words.take())
        {
            self.pending_text = Some(words.clone());
            self.focus_query = true;
            self.run(Some(words), cx);
        }
        self.sync_boxes(window, cx);
        if let Some(t) = self.pending_text.take() {
            query.update(cx, |s, cx| s.set_value(t, window, cx));
        }
        if open && std::mem::take(&mut self.focus_query) {
            let (h, whole) = (query.clone(), std::mem::take(&mut self.select_query));
            window.defer(cx, move |window, cx| {
                h.update(cx, |s, cx| {
                    s.focus(window, cx);
                    if whole {
                        s.select_all(window, cx);
                    }
                })
            });
        }
        if std::mem::take(&mut self.reveal_tab) {
            self.tabs_scroll.scroll_to_item(self.current);
        }
        self.have.follow(self.model.read(cx));

        let p = tinted(&theme::colors(cx), Kind::Intake);
        // The window's height less the dialog's header, footer and its room around it.
        let body_h = (crate::chrome::room(window).height.as_f32() - 184. - dialog_top() - DIALOG_EDGE)
            .clamp(340., 640.);
        let body = self.body(&query, window, &p, cx);
        let footer = self.footer(&p, cx);
        let find = query.clone();
        let card = dialog(
            Frame {
                id: "search",
                width: WINDOW_W,
                title: L("Search", "Поиск").into(),
                sub: None,
                body: div()
                    .h(px(body_h))
                    .col()
                    .child(body)
                    .into_any_element(),
                footer: Some(footer),
                at,
                body_scrolls: false,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| this.close(window, cx)),
        );
        // Around the card, so they are heard wherever the focus is in it.
        div()
            .absolute()
            .inset_0()
            // Ctrl+F: back to the box, its words chosen whole.
            .on_action(cx.listener(move |_, _: &FindTorrent, window, cx| {
                find.update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                })
            }))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if k.key == "tab" && k.modifiers.control {
                    cx.stop_propagation();
                    this.turn_tab(k.modifiers.shift, cx);
                }
            }))
            .child(card)
            .into_any_element()
    }
}

/// Caps how many source names are listed in full.
pub(super) fn summarize_sources(names: &[String], max_shown: usize) -> String {
    if names.len() <= max_shown {
        return names.join(crate::i18n::comma());
    }
    let shown = names[..max_shown].join(crate::i18n::comma());
    let left = names.len() - max_shown;
    Lf!("{shown} and {left} more", "{shown} и ещё {left}")
}

impl SearchView {
    fn body(
        &mut self,
        query: &Entity<InputState>,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.indexers.is_some() {
            return self.main(query, window, p, cx);
        }
        if !self.failed {
            return wait("sx-wait", L("Opening Search\u{2026}", "Открываем поиск\u{2026}"), p)
                .into_any_element();
        }
        let retry = btn("sx-retry", Btn::Primary, Size::Md, Some(glyph::REFRESH), L("Try again", "Повторить"), false, p)
            .on_click(cx.listener(|this, _, _, cx| {
                this.failed = false;
                this.load(cx);
                cx.notify();
            }));
        empty_state(
            glyph::WARNING,
            L("Search didn't open", "Поиск не открылся"),
            L(
                "BoltTorrent's engine didn't answer. Try again in a moment.",
                "Движок BoltTorrent не ответил. Повторите через минуту.",
            ),
            Some(retry.into_any_element()),
            p,
        )
        .into_any_element()
    }

    /// The query bar, the tabs, the filters, then the results or what stands in their place.
    fn main(
        &mut self,
        query: &Entity<InputState>,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut out = div().flex_1().min_h_0().col();
        let plugin_needs_python =
            matches!(self.effective_scope(), SearchScope::Plugin(_)) && !self.python_ok();
        if !(plugin_needs_python && self.tabs.is_empty())
            && let Some(n) = self.python_note(p)
        {
            out = out.child(n);
        }
        out = out.child(self.query_bar(query, window, p, cx));
        // Searches from last time are shown, but nothing would answer a new one: say why
        // «Найти» is grey, and how to get something to search with.
        if !self.can_search() && !self.tabs.is_empty() && !plugin_needs_python {
            out = out.child(self.no_sources_note(p, cx));
        }
        out = out.children(self.tab_strip(p, cx));
        let Some(tab) = self.tabs.get(self.current) else {
            return out.child(self.start_hint(p, cx)).into_any_element();
        };
        if tab.results.is_empty() {
            return out.child(self.nothing(query, p, cx)).into_any_element();
        }
        out = out.child(self.filters(window, p, cx));
        let (rows, keys) = self.order();
        if rows.is_empty() {
            return out
                .child(empty_state(
                    glyph::FILTER,
                    L("Every result is filtered out", "Фильтры скрыли все результаты"),
                    L("Loosen the filters above to see them.", "Ослабьте фильтры выше, чтобы их увидеть."),
                    None,
                    p,
                ))
                .into_any_element();
        }
        // The card's width less its padding.
        let body_w = (crate::chrome::room(window).width.as_f32() - 2. * DIALOG_EDGE).min(WINDOW_W) - 2. * 24.;
        out.child(self.table(&rows, &keys, body_w, window, p, cx)).into_any_element()
    }

    /// The open tab has no results: it searches, or why there are none and what to do.
    fn nothing(&self, query: &Entity<InputState>, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(t) = self.tabs.get(self.current) else {
            return div().into_any_element();
        };
        let (tid, q) = (t.id, t.query.clone());
        if t.busy() {
            return wait("sx-searching", waiting_text(&t.waiting, t.asked), p).into_any_element();
        }
        let again = |id: &'static str, g: char, cx: &mut Context<Self>| {
            let can = self.can_search();
            btn(id, Btn::Primary, Size::Md, Some(g), L("Search again", "Искать снова"), !can, p)
                .when(can, |b| b.on_click(cx.listener(move |this, _, _, cx| this.again(tid, cx))))
                .when(!can, |b| {
                    b.tooltip(tip(L("Nothing to search with now", "Сейчас искать негде")))
                })
                .into_any_element()
        };
        if t.restored {
            return empty_state(
                glyph::REFRESH,
                Lf!("\u{201c}{q}\u{201d} from last time", "«{q}» с прошлого раза"),
                L(
                    "Its results weren't kept. Search again to see what there is now.",
                    "Результаты не сохранялись. Повторите поиск, чтобы увидеть, что есть сейчас.",
                ),
                Some(again("sx-again-tab", glyph::SEARCH, cx)),
                p,
            )
            .into_any_element();
        }
        if t.unasked {
            let cat = meta::CATEGORIES
                .iter()
                .position(|c| *c == t.category)
                .and_then(|i| sf::category_labels().into_iter().nth(i))
                .unwrap_or_default();
            let all = btn(
                "sx-everywhere",
                Btn::Primary,
                Size::Md,
                Some(glyph::SEARCH),
                L("Search all categories", "Искать во всех категориях"),
                false,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(i) = this.tab_index(tid) {
                    this.tabs[i].category = "all".to_owned();
                    this.category = 0;
                    this.again(tid, cx);
                }
            }));
            return empty_state(
                glyph::SEARCH,
                Lf!("Nobody to ask about \u{201c}{cat}\u{201d}", "В категории «{cat}» искать негде"),
                L(
                    "None of your sources has this category, so none was asked.",
                    "Ни в одном из ваших мест поиска такой категории нет, поэтому никого не спрашивали.",
                ),
                Some(all.into_any_element()),
                p,
            )
            .debug_selector(|| "sx-unasked".into())
            .into_any_element();
        }
        // Nobody answered at all: that is not «nothing found» yet.
        if t.failed || !t.errors.is_empty() && t.errors.len() as u32 >= t.asked {
            let mut why: Vec<String> = t
                .errors
                .iter()
                .map(|e| format!("{}{colon}{}", source_name(&e.indexer), source_error(&e.error), colon = crate::i18n::colon()))
                .collect();
            let text = if why.is_empty() {
                L("Try again in a moment.", "Повторите поиск чуть позже.").to_owned()
            } else {
                const MAX_ERRORS: usize = 6;
                if why.len() > MAX_ERRORS {
                    let left = why.len() - MAX_ERRORS;
                    why.truncate(MAX_ERRORS);
                    let tail = if left == 1 {
                        L("and 1 more error", "и ещё 1 ошибка").to_owned()
                    } else {
                        Lf!("and {left} more errors", "и ещё ошибок: {left}")
                    };
                    why.push(tail);
                }
                why.join("\n")
            };
            return empty_state(
                glyph::WARNING,
                L("Nobody answered", "Никто не ответил"),
                text,
                Some(again("sx-retry-tab", glyph::REFRESH, cx)),
                p,
            )
            .into_any_element();
        }
        let q2 = query.clone();
        let change = btn("sx-again", Btn::Ghost, Size::Md, Some(glyph::EDIT), L("Change the words", "Изменить запрос"), false, p)
            .on_click(cx.listener(move |_, _, window, cx| {
                q2.update(cx, |s, cx| {
                    s.focus(window, cx);
                    s.select_all(window, cx);
                });
            }));
        empty_state(
            glyph::SEARCH,
            Lf!("Nothing found for \u{201c}{q}\u{201d}", "По запросу «{q}» ничего нет"),
            L("Try fewer words, or the original title.", "Попробуйте меньше слов или название на другом языке."),
            Some(change.into_any_element()),
            p,
        )
        .into_any_element()
    }

    /// Who was asked and what came: on the left; the way to the sources on the right.
    fn footer(&self, p: &Palette, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tab = self.tabs.get(self.current);
        let text = tab.map(|t| {
            let total = t.results.len();
            let shown = self.order.rows.len();
            let n = count(total as u64, ["result", "results"], ["результат", "результата", "результатов"]);
            if t.busy() {
                match total {
                    0 => String::new(),
                    _ => format!("{n}{stop}{}", waiting_text(&t.waiting, t.asked), stop = crate::i18n::stop()),
                }
            } else if total == 0 {
                String::new()
            } else if shown != total {
                Lf!("{shown} of {n}", "Показано {shown} из {total}")
            } else {
                n
            }
        });
        let failed = tab.filter(|t| !t.errors.is_empty()).map(|t| {
            let names: Vec<&str> = t.errors.iter().map(|e| source_name(&e.indexer)).collect();
            let said = match names[..] {
                [one] => Lf!("{one} didn't answer", "Нет ответа: {one}"),
                _ => Lf!("{names} didn't answer", "Нет ответа: {names}", names = names.len()),
            };
            let why: Vec<String> = t
                .errors
                .iter()
                .map(|e| format!("{}{colon}{}", source_name(&e.indexer), source_error(&e.error), colon = crate::i18n::colon()))
                .collect();
            div()
                .named("sx-failed")
                .min_w_0()
                .cursor_pointer()
                .key_stop()
                .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx)))
                .row(6.)
                .text_color(p.amber)
                .child(glyph_el(glyph::WARNING, 16.))
                .child(div().min_w_0().truncate().child(said))
                .tooltip(tip(why.join("\n")))
        });
        let left = div()
            .flex_1()
            // Gives way to the buttons (960 px, larger text): it wraps instead of running off the
            // card's left edge.
            .min_w_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(14.))
            .text_size(theme::fs(13.))
            .font_features(theme::tnum())
            .text_color(p.text_2)
            .children(text.filter(|t| !t.is_empty()))
            .children(failed);
        let mut out = vec![left.into_any_element()];
        out.push(
            btn("sx-where", Btn::Quiet, Size::Md, Some(glyph::GLOBE), L("Where to search\u{2026}", "Где искать\u{2026}"), false, p)
                .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx)))
                .into_any_element(),
        );
        out
    }

    /// Nothing to search with: the plugins or the indexers, and a button for each.
    fn no_sources_note(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "sx-none".into())
            .flex_shrink_0()
            .row(10.)
            .px(px(12.))
            .py(px(8.))
            .mb(px(10.))
            .rounded(theme::r(8.))
            .bg(p.raise_2)
            .text(12., 17.)
            .text_color(p.text_2)
            .child(glyph_el(glyph::INFO, 16.))
            .child(div().rest().text_color(p.text).child(L(
                "Every source is off, so there is nowhere to search. Switch one on, or add your own.",
                "Все места поиска выключены, искать негде. Включите что-нибудь или добавьте своё.",
            )))
            .child(
                btn("sx-none-where", Btn::Ghost, Size::Sm, None, L("Where to search\u{2026}", "Где искать\u{2026}"), false, p)
                    .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx))),
            )
    }

    /// Plugins in the chosen scope can't run because Python isn't available.
    fn python_note(&self, p: &Palette) -> Option<Div> {
        let v = self.plugins.as_ref()?;
        let needs_python = match self.effective_scope() {
            SearchScope::Enabled => !self.enabled_plugins().is_empty(),
            SearchScope::All => !self.loadable_plugins().is_empty(),
            SearchScope::Plugin(_) => true,
            SearchScope::Archive | SearchScope::Indexer(_) => false,
        };
        if !needs_python || v.python.state == PythonState::Ok {
            return None;
        }
        let min = &v.python.min;
        let has = v.python.version.clone().unwrap_or_default();
        let text = match v.python.state {
            PythonState::TooOld => Lf!(
                "The sites you added need Python {min} or later; this computer has {has}. Until it's updated they aren't asked.",
                "Добавленным сайтам нужен Python {min} или новее, а здесь {has}. Пока он не обновлён, их не спрашиваем.",
            ),
            PythonState::BadPath => Lf!(
                "The Python chosen in Settings \u{2192} Search doesn't start. The sites you added need Python {min} and aren't asked until it's fixed.",
                "Python, выбранный в настройках поиска, не запускается. Добавленным сайтам нужен Python {min}: пока путь не исправлен, их не спрашиваем.",
            ),
            _ => Lf!(
                "The sites you added need Python {min} or later, and it isn't installed. Get it from python.org, then search again.",
                "Добавленным сайтам нужен Python {min} или новее, а он не установлен. Скачайте его с python.org и повторите поиск.",
            ),
        };
        Some(
            div()
                .flex_shrink_0()
                .row(10.)
                .px(px(12.))
                .py(px(8.))
                .mb(px(10.))
                .rounded(theme::r(8.))
                .bg(p.amber.opacity(0.12))
                .text(12., 17.)
                .text_color(p.amber)
                .child(glyph_el(glyph::WARNING, 16.))
                .child(div().rest().text_color(p.text).child(text))
                .child(
                    btn("sx-py-get", Btn::Ghost, Size::Sm, Some(glyph::DOWNLOAD), L("Get Python", "Скачать Python"), false, p)
                        .on_click(|_, _, cx| cx.open_url(PYTHON_DOWNLOAD)),
                ),
        )
    }

    /// Before the first search: who will be asked, a way to more of them, and what was looked for
    /// before.
    fn start_hint(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let scope = self.effective_scope();
        let (names, alone) = match &scope {
            SearchScope::Enabled => {
                let mut names = self.enabled_indexers();
                if self.python_ok() {
                    names.extend(self.enabled_plugins());
                }
                let alone = names.is_empty() && self.archive();
                if self.archive() {
                    names.push(source_name(ARCHIVE).to_owned());
                }
                (names, alone)
            }
            SearchScope::All => {
                let mut names = self.enabled_indexers();
                if self.python_ok() {
                    names.extend(
                        self.loadable_plugins()
                            .into_iter()
                            .map(|p| p.display_name().to_owned()),
                    );
                }
                let alone = names.is_empty();
                names.push(source_name(ARCHIVE).to_owned());
                (names, alone)
            }
            SearchScope::Archive => (vec![source_name(ARCHIVE).to_owned()], true),
            SearchScope::Indexer(name) => (vec![name.clone()], false),
            SearchScope::Plugin(id) => {
                if !self.python_ok() {
                    let get = btn(
                        "sx-start-py",
                        Btn::Primary,
                        Size::Md,
                        Some(glyph::DOWNLOAD),
                        L("Get Python", "Скачать Python"),
                        false,
                        p,
                    )
                    .on_click(|_, _, cx| cx.open_url(PYTHON_DOWNLOAD));
                    return empty_state(
                        glyph::WARNING,
                        L("Python is needed", "Нужен Python"),
                        L(
                            "This search plugin runs on Python. Install it from python.org, then search again.",
                            "Этот плагин работает на Python. Установите его с python.org и повторите поиск.",
                        ),
                        Some(get.into_any_element()),
                        p,
                    )
                    .debug_selector(|| "sx-start-python".into())
                    .into_any_element();
                }
                let name = self
                    .loadable_plugins()
                    .into_iter()
                    .find(|p| p.id == *id)
                    .map(|p| p.display_name().to_owned())
                    .unwrap_or_else(|| id.clone());
                (vec![name], false)
            }
        };
        if names.is_empty() {
            let on = btn("sx-start-on", Btn::Primary, Size::Md, Some(glyph::GLOBE), L("Where to search\u{2026}", "Где искать\u{2026}"), false, p)
                .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx)));
            return empty_state(
                glyph::FIND,
                L("Nowhere to search", "Искать негде"),
                L("Every source is off. Switch one on, or add your own.", "Все места поиска выключены. Включите что-нибудь или добавьте своё."),
                Some(on.into_any_element()),
                p,
            )
            .debug_selector(|| "sx-start-none".into())
            .into_any_element();
        }
        let text = if alone {
            L(
                "Type a name and press Enter. We'll look in the Internet Archive: old films, music, books and programs.",
                "Введите название и нажмите Enter. Поищем в Архиве Интернета: старое кино, музыка, книги и программы.",
            )
            .to_owned()
        } else {
            let names = summarize_sources(&names, 4);
            Lf!(
                "Type a name and press Enter. We'll look in: {names}.",
                "Введите название и нажмите Enter. Поищем здесь: {names}.",
            )
        };
        let under = alone.then(|| {
            btn(
                "sx-start-add",
                Btn::Ghost,
                Size::Md,
                Some(glyph::ADD),
                L("Add your own sites\u{2026}", "Добавить свои сайты\u{2026}"),
                false,
                p,
            )
            .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx)))
            .into_any_element()
        });
        empty_state(glyph::FIND, L("What are you looking for?", "Что ищем?"), text, under, p)
            .debug_selector(move || if alone { "sx-start-archive".into() } else { "sx-start".into() })
            .into_any_element()
    }

    /// The caret goes into the box; the results keep their chosen row.
    pub(super) fn focus_query(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(q) = &self.query {
            let h = gpui_kit::Focusable::focus_handle(q.read(cx), cx);
            focus_later(h, window, cx);
        }
        cx.notify();
    }
}
