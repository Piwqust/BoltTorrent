//! "Use a new link…" / «Взять новую ссылку…» (issue #226): the link of a file expired half way. A fresh one is pasted here
//! and looked at; the dialog says whether the download can go on with what is on the disk, and when it cannot, that it would
//! start over. Nothing is thrown away before that is pressed.

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, AsyncApp, Context, Div, Entity, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription,
    WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

use bolttorrent_core::SignedLink;

use crate::theme::Words as _;
use crate::{
    api::{Fits, NewLink, Source, StateName, Torrent},
    format::bytes,
    i18n::{L, Lf},
    model::AppModel,
    present::engine_text,
    theme::{self, Palette, glyph},
    views::dialogs::{self, Btn, DialogFocus, Frame, Shown, Size, btn, dialog, enter, field_err, input_frame, links, note, wait},
};

/// The command, in the menus, the palette and beside the error.
pub fn label() -> &'static str {
    L("Use a new link…", "Взять новую ссылку…")
}

/// A file from a link that stands, or whose server does not give it now.
pub fn can(t: &Torrent) -> bool {
    !t.finished
        && !t.is_coming()
        && t.direct.as_ref().is_some_and(|d| {
            !d.video && (d.retry.is_some() || matches!(t.state, StateName::Error | StateName::Paused))
        })
}

/// Text longer than this that came into the box at once was pasted.
const PASTED: usize = 12;

/// Where the dialog stands with the new link.
#[derive(Default)]
enum Step {
    #[default]
    Asks,
    Looks(SignedLink),
    Knows(SignedLink, NewLink),
    /// It gives no file: why.
    Refused(SignedLink, String),
}

pub struct NewLinkView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    shown: Shown<Torrent>,
    link: Option<Entity<InputState>>,
    _sub: Option<Subscription>,
    /// The download the dialog was opened for: another one starts over.
    of: Option<String>,
    step: Step,
    /// What is wrong with the link typed.
    error: Option<String>,
    link_len: usize,
    /// Drops a late answer to an older question.
    turn: u64,
    busy: bool,
}

impl NewLinkView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            shown: Shown::default(),
            link: None,
            _sub: None,
            of: None,
            step: Step::Asks,
            error: None,
            link_len: 0,
            turn: 0,
            busy: false,
        }
    }

    /// Whether it holds a link, in its box or in what it shows.
    #[cfg(test)]
    pub(crate) fn holds_a_link(&self, cx: &gpui_kit::App) -> bool {
        !matches!(self.step, Step::Asks) || self.link.as_ref().is_some_and(|l| !l.read(cx).value().is_empty())
    }

    fn ensure_link(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(link) = &self.link {
            return link.clone();
        }
        let link = cx.new(|cx| InputState::new(window, cx).placeholder("https://…"));
        self._sub = Some(cx.subscribe(&link, |this, link, ev: &InputEvent, cx| match ev {
            InputEvent::Change => {
                let len = link.read(cx).value().chars().count();
                let pasted = len >= this.link_len + PASTED;
                this.link_len = len;
                this.error = None;
                if pasted {
                    this.open_link(false, cx);
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.open_link(true, cx),
            _ => {}
        }));
        self.link = Some(link.clone());
        link
    }

    /// `says`: that it is no link is told, too.
    fn open_link(&mut self, says: bool, cx: &mut Context<Self>) {
        let Some(link) = &self.link else { return };
        let text = link.read(cx).value().trim().to_owned();
        let (found, words) = links::parse_links(&text);
        match (found.as_slice(), words.is_empty()) {
            ([Source::Url(url)], true) => return self.look(url.into(), cx),
            ([Source::Signed(link)], true) => return self.look(link.clone(), cx),
            _ => {}
        }
        if let Some(Err(why)) = links::copied(&text) {
            self.error = Some(why.to_owned());
            return cx.notify();
        }
        if says {
            self.error = Some(
                L(
                    "Paste one link that starts with http:// or https://.",
                    "Вставьте одну ссылку, которая начинается с\u{a0}http:// или https://.",
                )
                .to_owned(),
            );
            cx.notify();
        }
    }

    fn look(&mut self, link: SignedLink, cx: &mut Context<Self>) {
        let Some(id) = self.of.clone().filter(|_| !self.busy) else { return };
        self.turn += 1;
        let turn = self.turn;
        self.step = Step::Looks(link.clone());
        self.error = None;
        let call = self.model.read(cx).backend().torrents().look_at_new_link(&id, link.clone());
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let look = call.await;
            let _ = this.update(cx, |this, cx| {
                if this.turn != turn {
                    return;
                }
                this.step = match look {
                    Ok(look) => Step::Knows(link, look),
                    Err(e) => Step::Refused(link, why(&e)),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Back to the question which link it is.
    fn another(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.turn += 1;
        self.step = Step::Asks;
        let link = self.ensure_link(window, cx);
        self.link_len = 0;
        link.update(cx, |s, cx| s.set_value("", window, cx));
        dialogs::focus_later(link.focus_handle(cx), window, cx);
        cx.notify();
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.ask_new_link(None, cx));
    }

    fn submit(&mut self, start_over: bool, cx: &mut Context<Self>) {
        let Step::Knows(link, look) = &self.step else { return };
        let seen = look.fits;
        let Some(id) = self.of.clone().filter(|_| !self.busy) else { return };
        let link = link.clone();
        self.busy = true;
        cx.notify();
        let model = self.model.clone();
        let call = model.read(cx).backend().torrents().use_new_link(&id, link.clone(), seen, start_over);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let done = call.await;
            let is_open = this
                .update(cx, |this, cx| {
                    this.busy = false;
                    let is_open = this.of.as_ref() == Some(&id);
                    if let (true, Err(e)) = (is_open, &done) {
                        this.step = Step::Refused(link, why(e));
                    }
                    cx.notify();
                    is_open
                })
                .unwrap_or(false);
            model.update(cx, |m, cx| match done {
                Ok(()) => {
                    if m.dialogs.new_link.as_ref().is_some_and(|a| a.hash == id) {
                        m.ask_new_link(None, cx);
                    }
                }
                // The dialog says it, while it is there.
                Err(_) if is_open => {}
                Err(e) => m.failed(L("Couldn't use the new link", "Не удалось взять новую ссылку"), &e, cx),
            });
        })
        .detach();
    }

    fn render_ask(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let link = self.ensure_link(window, cx);
        let focused = link.focus_handle(cx).is_focused(window);
        let boxed = input_frame(focused, self.error.is_some(), p).font_family(theme::font_mono()).child(
            Input::new(&link).appearance(false).bordered(false).h(px(32.)).px(px(10.)).text_size(theme::fs(13.)),
        );
        div()
            .col()
            .child(div().text_color(p.text_2).line_height(theme::fs(19.)).child(L(
                "Paste a fresh link to the same file. What is already on your disk stays, and the download goes on from there.",
                "Вставьте свежую ссылку на тот же файл. Всё, что уже скачано, останется, и загрузка продолжится с\u{a0}этого места.",
            )))
            .child(div().mt(px(14.)).child(boxed))
            .children(self.error.clone().map(|e| field_err(e, p)))
            .child(div().mt(px(10.)).text(12.5, 17.).text_color(p.text_3).child(L(
                "For a file that needs a sign-in, paste its request, copied in the browser with “Copy as cURL”.",
                "Если файл отдают только после входа на сайт, вставьте его запрос, скопированный в\u{a0}браузере через «Копировать как cURL».",
            )))
    }

    /// Whose link it is, with the way to another.
    fn render_source(&self, link: &SignedLink, size: Option<u64>, p: &Palette, cx: &mut Context<Self>) -> Div {
        let said = Source::Signed(link.clone()).signed_in_at().map(|host| note(true, links::sign_in_words(&host), p).mb(px(12.)).debug_selector(|| "nl-sign-in".into()));
        // The one that is asked, by the same reading of the address; of one that cannot be read nothing is shown.
        let host = Some(link.host()).filter(|h| !h.is_empty()).unwrap_or_else(|| "https://…".to_owned());
        let other = btn("nl-other", Btn::Ghost, Size::Sm, None, L("Another…", "Другая…"), self.busy, p)
            .when(!self.busy, |b| b.on_click(cx.listener(|this, _, window, cx| this.another(window, cx))));
        let source = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .py(px(10.))
            .mb(px(12.))
            .rounded(theme::r(8.))
            .border_1()
            .border_color(p.line_2)
            .child(theme::icon(glyph::LINK, 20., p.text_2))
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.text).debug_selector({
                let host = host.clone();
                move || format!("nl-host-{host}")
            }).child(host))
            .children(size.map(|n| div().flex_shrink_0().text_color(p.text_3).font_features(theme::tnum()).child(bytes(n))))
            .child(other);
        div().child(source).children(said)
    }
}

/// Why it gives no file, as a sentence.
fn why(e: &anyhow::Error) -> String {
    let text = engine_text(&format!("{e:#}"));
    match text.ends_with(crate::i18n::STOPS) {
        true => text,
        false => format!("{text}{}", crate::i18n::stop()),
    }
}

/// What comes of this link.
fn says(look: &NewLink) -> String {
    let here = bytes(look.here);
    match look.fits {
        Fits::Fresh => L(
            "Nothing of the file is on your disk yet, so it will be downloaded from this link.",
            "На диске пока ничего нет, файл скачается по этой ссылке.",
        )
        .to_owned(),
        Fits::Same => Lf!(
            "The file has the same size. The {here} you have stays, and the rest comes from this link.",
            "Размер файла тот же. Скачанное ({here}) останется, остальное докачается по этой ссылке.",
        ),
        Fits::Unknown => Lf!(
            "The size of the file is not known, so BoltTorrent can't check that it is the same one. Go on only if you are sure: with another file, the end of a different one would be joined to the {here} you have.",
            "Размер файла неизвестен, поэтому проверить, тот ли это файл, нельзя. Продолжайте, только если уверены: иначе к\u{a0}скачанному ({here}) приклеится конец чужого файла.",
        ),
        Fits::OtherDate => Lf!(
            "The size is the same, but the file has another date on this server. That is common with mirrors, though it can also mean a different version. Go on only if you are sure: with a different version, its end would be joined to the {here} you have.",
            "Размер тот же, но дата у\u{a0}файла на этом сервере другая. У\u{a0}зеркал так бывает, но это может быть и\u{a0}другая версия. Продолжайте, только если уверены: иначе к\u{a0}скачанному ({here}) приклеится конец другой версии.",
        ),
        Fits::OtherVersion => Lf!(
            "The size is the same, but the server has another version of the file. With this link the download starts over, and the {here} you have is thrown away.",
            "Размер тот же, но на сервере другая версия файла. По этой ссылке загрузка начнётся заново, а\u{a0}скачанное ({here}) пропадёт.",
        ),
        Fits::OtherSize => match (look.total, look.had) {
            (Some(new), Some(had)) if new != had => Lf!(
                "This is another file: {new}, and yours is {had}. With this link the download starts over, and the {here} you have is thrown away.",
                "Это другой файл: {new}, а\u{a0}ваш {had}. По этой ссылке загрузка начнётся заново, а\u{a0}скачанное ({here}) пропадёт.",
                new = exact(new, had),
                had = exact(had, new),
            ),
            _ => Lf!(
                "This is another file: it is smaller than the {here} you have. With this link the download starts over, and that is thrown away.",
                "Это другой файл: он меньше, чем уже скачано ({here}). По этой ссылке загрузка начнётся заново, а\u{a0}скачанное пропадёт.",
            ),
        },
        Fits::OnlyWhole => Lf!(
            "This server sends files only from the beginning. With this link the download starts over, and the {here} you have is thrown away.",
            "Этот сервер отдаёт файлы только с\u{a0}самого начала. По этой ссылке загрузка начнётся заново, а\u{a0}скачанное ({here}) пропадёт.",
        ),
    }
}

/// A size, to the byte when in short it reads like the other one.
fn exact(n: u64, other: u64) -> String {
    if bytes(n) != bytes(other) {
        return bytes(n);
    }
    let n = crate::format::grouped(n);
    Lf!("{n} bytes", "{n} байт")
}

impl Render for NewLinkView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let ask = m.dialogs.new_link.clone();
        let of = ask.as_ref().map(|a| a.hash.clone());
        let target = of.as_ref().and_then(|h| m.torrent(h)).cloned();
        let open = target.is_some();
        let opened = self.focus.sync(open, window, cx);
        if open && (opened || of != self.of) {
            self.of = of;
            self.busy = false;
            self.another(window, cx);
            match ask.and_then(|a| a.source) {
                Some(Source::Url(link)) => self.look((&link).into(), cx),
                Some(Source::Signed(link)) => self.look(link, cx),
                _ => {}
            }
        }
        // With no box on the page the keys are the card's, or Enter and Esc go nowhere.
        if open
            && !matches!(self.step, Step::Asks)
            && self.link.as_ref().is_some_and(|l| l.focus_handle(cx).is_focused(window))
        {
            // The box does not keep somebody's sign-in.
            if let Some(link) = &self.link {
                link.update(cx, |s, cx| s.set_value("", window, cx));
            }
            dialogs::focus_later(self.focus.handle.clone(), window, cx);
        }
        let Some((target, at)) = self.shown.tick(target, window, cx) else {
            self.of = None;
            self.turn += 1;
            // Closed: nobody's sign-in stays behind.
            (self.step, self.error) = (Step::Asks, None);
            if let Some(link) = self.link.as_ref().filter(|l| !l.read(cx).value().is_empty()) {
                link.update(cx, |s, cx| s.set_value("", window, cx));
            }
            return div().into_any_element();
        };
        let step = std::mem::take(&mut self.step);
        let body: AnyElement = match &step {
            Step::Asks => self.render_ask(&p, window, cx).into_any_element(),
            Step::Looks(link) => div()
                .child(self.render_source(link, None, &p, cx))
                .child(wait("nl-wait", L("Asking the server…", "Спрашиваем сервер…"), &p))
                .into_any_element(),
            Step::Refused(link, why) => div()
                .child(self.render_source(link, None, &p, cx))
                .child(note(false, why.clone(), &p).mb(px(0.)).debug_selector(|| "nl-refused".into()))
                .into_any_element(),
            Step::Knows(link, look) => div()
                .child(self.render_source(link, look.total, &p, cx))
                .child(
                    div()
                        .debug_selector(|| "nl-says".into())
                        .text_color(p.text)
                        .line_height(theme::fs(19.))
                        .font_features(theme::tnum())
                        .child(says(look)),
                )
                .into_any_element(),
        };
        let fits = match &step {
            Step::Knows(_, look) => Some(look.fits),
            _ => None,
        };
        self.step = step;
        // Enter does only what loses nothing and is sure.
        let sure = fits.is_some_and(Fits::is_sure) && !self.busy;
        let over = fits.is_some_and(|f| !f.is_sure());
        let on = fits.is_none_or(Fits::goes_on);
        let ready = fits.is_some() && !self.busy;
        let mut footer = vec![
            btn("nl-cancel", Btn::Ghost, Size::Md, None, L("Cancel", "Отмена"), false, &p)
                .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                .into_any_element(),
        ];
        if over {
            footer.push(
                btn("nl-over", if on { Btn::Ghost } else { Btn::Danger }, Size::Md, None, L("Start over", "Начать заново"), !ready, &p)
                    .when(ready, |b| b.on_click(cx.listener(|this, _, _, cx| this.submit(true, cx))))
                    .into_any_element(),
            );
        }
        if on {
            // Of two ways nobody can be sure of, neither is the loud one.
            let (go, look_of_go) = if over {
                (L("Go on anyway", "Всё равно продолжить"), Btn::Ghost)
            } else {
                (L("Use this link", "Взять эту ссылку"), Btn::Primary)
            };
            footer.push(
                btn("nl-go", look_of_go, Size::Md, None, go, !ready, &p)
                    .when(ready, |b| b.on_click(cx.listener(|this, _, _, cx| this.submit(false, cx))))
                    .into_any_element(),
            );
        }
        let card = dialog(
            Frame {
                id: "new-link",
                width: dialogs::FORM_W,
                title: label().trim_end_matches('…').into(),
                sub: Some(target.name.clone().into()),
                body,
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
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .when(sure, |d| {
                d.capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                    if enter::presses(e, &this.focus.handle, false, window) {
                        cx.stop_propagation();
                        this.submit(false, cx);
                    }
                }))
            })
            .child(card)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, own_lang, set_lang};

    /// Two sizes that read the same in short are told to the byte, or "another file" would make no sense.
    #[test]
    fn another_size_can_be_told_apart() {
        let _g = own_lang();
        set_lang(Lang::En);
        let look = |new, had| NewLink { host: "h".into(), total: Some(new), had: Some(had), here: 5, fits: Fits::OtherSize };
        let close = says(&look(4_000_000_001, 4_000_000_000));
        assert!(close.contains("4,000,000,001 bytes") && close.contains("4,000,000,000 bytes"), "{close}");
        assert!(!says(&look(8_000_000_000, 4_000_000_000)).contains("bytes"));
    }
}
