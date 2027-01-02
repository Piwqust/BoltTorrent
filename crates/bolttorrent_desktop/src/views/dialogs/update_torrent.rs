//! "Update the torrent…" / «Обновить раздачу…» (issue #196): a tracker put out a new .torrent of the same release. It is
//! chosen here, or its link pasted; then the dialog says in a few lines what stays, what is new, what is no longer in it and
//! what is read, and one button puts it into the place of the old one.

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, AsyncApp, Context, Div, Entity, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, PathPromptOptions, Render, StatefulInteractiveElement as _,
    Styled as _, Subscription, WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

use crate::theme::Words as _;
use crate::{
    api::{Kind, Source, Torrent, UpdateFile, UpdatePlan},
    format::bytes,
    i18n::{L, Lf, count},
    model::{AppModel, ToastTone, UpdateAsk},
    present::engine_text,
    theme::{self, Palette, glyph},
    views::{
        dialogs::{self, Btn, DialogFocus, Frame, Shown, Size, btn, dialog, enter, field_err, input_frame, links, note, wait},
        have,
    },
};

/// The command, in the menus and the palette.
pub fn label() -> &'static str {
    L("Update the torrent…", "Обновить раздачу…")
}

/// Air seeds files as they are, a file from a link has no torrent, and one that asks about its files waits for the answer.
pub fn can(t: &Torrent) -> bool {
    t.kind == Kind::Intake && t.direct.is_none() && !t.is_coming() && t.found_part.is_none()
}

/// Text longer than this that came into the box at once was pasted.
const PASTED: usize = 12;

/// The names of so many files are shown at once; the rest are under the wheel.
const NAMES_H: f32 = 84.;

/// No torrent has so many files that somebody reads all their names here.
const NAMES: usize = 300;

/// Where the dialog stands with the new torrent.
#[derive(Default)]
enum Step {
    #[default]
    Asks,
    Looks(Source),
    Knows(Source, Rc<UpdatePlan>),
    /// It cannot be this one: why.
    Refused(Source, String),
}

pub struct UpdateTorrentView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    shown: Shown<Torrent>,
    link: Option<Entity<InputState>>,
    _sub: Option<Subscription>,
    /// What the dialog was opened for: another one starts over.
    ask: Option<UpdateAsk>,
    step: Step,
    /// What is wrong with the link typed.
    error: Option<String>,
    link_len: usize,
    /// Drops a late answer to an older question.
    turn: u64,
    /// The update is on its way.
    busy: bool,
}

impl UpdateTorrentView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            shown: Shown::default(),
            link: None,
            _sub: None,
            ask: None,
            step: Step::Asks,
            error: None,
            link_len: 0,
            turn: 0,
            busy: false,
        }
    }

    fn ensure_link(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(link) = &self.link {
            return link.clone();
        }
        let link = cx.new(|cx| InputState::new(window, cx).placeholder("magnet:?xt=urn:btih:…"));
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
        let (mut found, words) = links::parse_links(&link.read(cx).value());
        if found.len() == 1 && words.is_empty() {
            return self.look(found.remove(0), cx);
        }
        if says {
            self.error = Some(
                L(
                    "Paste one link that starts with magnet:? or with http:// / https:// and points to a .torrent.",
                    "Вставьте одну ссылку, которая начинается с magnet:? или с http:// / https:// и ведёт на .torrent.",
                )
                .to_owned(),
            );
            cx.notify();
        }
    }

    fn choose(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let picked = rx.await;
            let _ = this.update(cx, |this, cx| match picked {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.first() {
                        this.look(Source::File(path.to_string_lossy().into_owned()), cx);
                    }
                }
                Ok(Err(e)) => {
                    let what = L("Couldn't open the file picker", "Не удалось открыть выбор файла");
                    this.model.update(cx, |m, cx| m.failed(what, &e, cx));
                }
                _ => {}
            });
        })
        .detach();
    }

    /// What this one would change.
    fn look(&mut self, source: Source, cx: &mut Context<Self>) {
        let Some(hash) = self.ask.as_ref().map(|a| a.hash.clone()).filter(|_| !self.busy) else { return };
        self.turn += 1;
        let turn = self.turn;
        self.step = Step::Looks(source.clone());
        self.error = None;
        let call = self.model.read(cx).backend().torrents().update_plan(&hash, source.clone());
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let plan = call.await;
            let _ = this.update(cx, |this, cx| {
                if this.turn != turn {
                    return;
                }
                this.step = match plan {
                    Ok(plan) => Step::Knows(source, Rc::new(plan)),
                    Err(e) => Step::Refused(source, why(&e)),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Back to the question which one it is.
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
        self.model.update(cx, |m, cx| m.ask_update(None, cx));
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let Step::Knows(source, _) = &self.step else { return };
        let Some(ask) = self.ask.clone().filter(|_| !self.busy) else { return };
        let source = source.clone();
        self.busy = true;
        cx.notify();
        let model = self.model.clone();
        let call = model.read(cx).backend().torrents().update_torrent(&ask.hash, source.clone());
        // Who looks at the old one in the list looks at the new one after that.
        let looked_at = model.read(cx).list.selected.get(Kind::Intake).as_deref() == Some(ask.hash.as_str());
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let done = call.await;
            let is_open = this
                .update(cx, |this, cx| {
                    this.busy = false;
                    let is_open = this.ask.as_ref() == Some(&ask);
                    if let (true, Err(e)) = (is_open, &done) {
                        this.step = Step::Refused(source.clone(), why(e));
                    }
                    cx.notify();
                    is_open
                })
                .unwrap_or(false);
            model.update(cx, |m, cx| match done {
                Ok(plan) => {
                    if m.dialogs.updating.as_ref().is_some_and(|u| u.hash == ask.hash) {
                        m.ask_update(None, cx);
                    }
                    have::added(m, &source, &plan.info_hash);
                    if looked_at {
                        m.select(Some(plan.info_hash.clone()), cx);
                    }
                    m.say(done_words(&plan), ToastTone::Ok, cx);
                }
                // The dialog says it, while it is there.
                Err(_) if is_open => {}
                Err(e) => m.failed(L("Couldn't update the torrent", "Не удалось обновить раздачу"), &e, cx),
            });
        })
        .detach();
    }

    /// The page that asks for it: a link, or a file.
    fn render_ask(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let link = self.ensure_link(window, cx);
        let focused = link.focus_handle(cx).is_focused(window);
        let boxed = input_frame(focused, self.error.is_some(), p).font_family(theme::font_mono()).child(
            Input::new(&link).appearance(false).bordered(false).h(px(32.)).px(px(10.)).text_size(theme::fs(13.)),
        );
        div()
            .col()
            .child(div().text_color(p.text_2).line_height(theme::fs(19.)).child(L(
                "Choose the new .torrent of the same release, or paste its link. The files you have stay where they are and are not downloaded again.",
                "Выберите новый .torrent той же раздачи или вставьте ссылку на него. Файлы, которые у вас уже есть, останутся на месте и заново качаться не будут.",
            )))
            .child(
                div()
                    .mt(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().child(boxed))
                    .child(
                        btn("ut-choose", Btn::Ghost, Size::Md, Some(glyph::FOLDER_OPEN), L("Choose .torrent…", "Выбрать .torrent…"), false, p)
                            .on_click(cx.listener(|this, _, _, cx| this.choose(cx))),
                    ),
            )
            .children(self.error.clone().map(|e| field_err(e, p)))
    }

    /// Which one it is, with the way to another.
    fn render_source(&self, source: &Source, name: Option<&str>, p: &Palette, cx: &mut Context<Self>) -> Div {
        let name = name.map_or_else(|| links::name_of(source), str::to_owned);
        let other = btn("ut-other", Btn::Ghost, Size::Sm, None, L("Another…", "Другой…"), self.busy, p)
            .when(!self.busy, |b| b.on_click(cx.listener(|this, _, window, cx| this.another(window, cx))));
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .py(px(10.))
            .mb(px(12.))
            .rounded(theme::r(8.))
            .border_1()
            .border_color(p.line_2)
            .child(theme::icon(glyph::DOCUMENT, 20., p.text_2))
            .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(name))
            .child(other)
    }
}

/// Why it cannot be done, as a sentence.
fn why(e: &anyhow::Error) -> String {
    if links::gave_a_page(e) {
        return links::page_words().to_owned();
    }
    let text = engine_text(&format!("{e:#}"));
    match text.ends_with(crate::i18n::STOPS) {
        true => text,
        false => format!("{text}{}", crate::i18n::stop()),
    }
}

fn files_n(n: usize) -> String {
    count(n as u64, ["file", "files"], ["файл", "файла", "файлов"])
}

/// What the note says once it is done.
fn done_words(plan: &UpdatePlan) -> String {
    let name = &plan.name;
    match plan.new.len() + plan.changed.len() {
        0 => Lf!("“{name}” is updated.", "«{name}» обновлена."),
        n => Lf!(
            "“{name}” is updated: {files} to download.",
            "«{name}» обновлена, докачать {files}.",
            files = files_n(n),
        ),
    }
}

/// The lines of the plan: a sign, what is said, and the files it is said of.
fn lines(plan: &UpdatePlan) -> Vec<(&'static str, char, String, Option<&[UpdateFile]>)> {
    let size = |files: &[UpdateFile]| bytes(files.iter().map(|f| f.length).sum());
    let mut out = Vec::new();
    if !plan.stays.is_empty() {
        let files = count(plan.stays.len() as u64, ["file stays", "files stay"], ["файл остаётся", "файла остаются", "файлов остаются"]);
        let text = Lf!("{files}, {size}", "{files}, {size}", size = size(&plan.stays));
        out.push(("ut-stays", glyph::CHECK, text, None));
    }
    if !plan.new.is_empty() {
        let files = count(plan.new.len() as u64, ["new file", "new files"], ["новый файл", "новых файла", "новых файлов"]);
        let text = Lf!("{files}, {size}", "{files}, {size}", size = size(&plan.new));
        out.push(("ut-new", glyph::ADD, text, Some(plan.new.as_slice())));
    }
    if !plan.changed.is_empty() {
        let text = Lf!(
            "{files} with other content, {size}. Downloaded again in place of yours",
            "{files} с другим содержимым, {size}. Скачается заново вместо вашего",
            files = files_n(plan.changed.len()),
            size = size(&plan.changed),
        );
        out.push(("ut-changed", glyph::REPLACE, text, Some(plan.changed.as_slice())));
    }
    if !plan.gone.is_empty() {
        let text = Lf!(
            "{files} no longer in the torrent. Left on your disk",
            "{files} больше нет в раздаче. На диске всё останется",
            files = count(plan.gone.len() as u64, ["file", "files"], ["файла", "файлов", "файлов"]),
        );
        out.push(("ut-gone", glyph::DOCUMENT, text, Some(plan.gone.as_slice())));
    }
    if plan.leaves_none {
        let text = L(
            "None of the files you download is in it any more. Choose others on the Files tab",
            "Файлов, которые вы качали, в раздаче больше нет. Отметьте другие на вкладке «Файлы»",
        );
        out.push(("ut-none", glyph::PAUSE, text.to_owned(), None));
        return out;
    }
    let text = match plan.read_bytes {
        0 => L("Nothing has to be read again", "Перечитывать ничего не нужно").to_owned(),
        n => Lf!(
            "{size} on the disk will be read to check it. Only what doesn't match is downloaded",
            "{size} на диске прочитаем и сверим. Скачается только то, что не совпало",
            size = bytes(n),
        ),
    };
    out.push(("ut-read", glyph::RECHECK, text, None));
    out
}

fn render_plan(plan: &UpdatePlan, p: &Palette) -> Div {
    let names = |id: &'static str, files: &[UpdateFile]| {
        let more = files.len().saturating_sub(NAMES);
        div()
            .id(id)
            .mt(px(3.))
            .max_h(px(NAMES_H))
            .overflow_y_scroll()
            .text_size(theme::fs(12.))
            .line_height(theme::fs(17.))
            .text_color(p.text_3)
            .children(files.iter().take(NAMES).map(|f| div().overflow_hidden().whitespace_nowrap().text_ellipsis_middle().child(f.path.clone())))
            .children((more > 0).then(|| div().child(Lf!("and {more} more", "и ещё {more}"))))
    };
    div().col().gap(px(10.)).children(lines(plan).into_iter().map(|(id, sign, text, files)| {
        div()
            .debug_selector(move || id.to_owned())
            .flex()
            .gap(px(10.))
            .child(div().flex_shrink_0().pt(px(2.)).child(theme::icon(sign, 16., p.text_3)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_color(p.text).line_height(theme::fs(19.)).font_features(theme::tnum()).child(text))
                    .children(files.map(|files| names(id, files))),
            )
    }))
}

impl Render for UpdateTorrentView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let ask = m.dialogs.updating.clone();
        let target = ask.as_ref().and_then(|a| m.torrent(&a.hash)).cloned();
        let open = target.is_some();
        let opened = self.focus.sync(open, window, cx);
        if open && (opened || ask != self.ask) {
            self.ask = ask;
            self.busy = false;
            self.another(window, cx);
            if let Some(source) = self.ask.as_ref().and_then(|a| a.source.clone()) {
                self.look(source, cx);
            }
        }
        // With no box on the page the keys are the card's, or Enter and Esc go nowhere.
        if open
            && !matches!(self.step, Step::Asks)
            && self.link.as_ref().is_some_and(|l| l.focus_handle(cx).is_focused(window))
        {
            dialogs::focus_later(self.focus.handle.clone(), window, cx);
        }
        let Some((target, at)) = self.shown.tick(target, window, cx) else {
            self.ask = None;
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
            Step::Looks(source) => {
                let text = match source {
                    Source::File(_) => L("Comparing the two torrents…", "Сравниваем раздачи…"),
                    _ => L("Looking for the list of files…", "Ищем список файлов…"),
                };
                div().child(self.render_source(source, None, &p, cx)).child(wait("ut-wait", text, &p)).into_any_element()
            }
            Step::Refused(source, why) => div()
                .child(self.render_source(source, None, &p, cx))
                .child(note(false, why.clone(), &p).mb(px(0.)).debug_selector(|| "ut-refused".into()))
                .into_any_element(),
            Step::Knows(source, plan) => div()
                .child(self.render_source(source, Some(&plan.name), &p, cx))
                .child(render_plan(plan, &p))
                .into_any_element(),
        };
        let ready = matches!(step, Step::Knows(..)) && !self.busy;
        self.step = step;
        let go = if self.busy { L("Updating…", "Обновляем…") } else { L("Update", "Обновить") };
        let footer = vec![
            btn("ut-cancel", Btn::Ghost, Size::Md, None, L("Cancel", "Отмена"), false, &p)
                .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                .into_any_element(),
            btn("ut-go", Btn::Primary, Size::Md, Some(glyph::REFRESH), go, !ready, &p)
                .when(ready, |b| b.on_click(cx.listener(|this, _, _, cx| this.submit(cx))))
                .into_any_element(),
        ];
        let card = dialog(
            Frame {
                id: "update-torrent",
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
            .when(ready, |d| {
                d.capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                    if enter::presses(e, &this.focus.handle, false, window) {
                        cx.stop_propagation();
                        this.submit(cx);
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

    #[test]
    fn the_plan_reads_in_both_languages() {
        let _g = own_lang();
        let file = |path: &str, length| UpdateFile { path: path.into(), length };
        let plan = UpdatePlan {
            old: "a".into(),
            old_name: "Show".into(),
            info_hash: "b".into(),
            name: "Show [1-3]".into(),
            stays: vec![file("1", 1), file("2", 1)],
            new: vec![file("3", 1)],
            changed: Vec::new(),
            gone: vec![file("0", 1)],
            known_bytes: 2,
            read_bytes: 0,
            fetch_bytes: 1,
            leaves_none: false,
        };
        let said = |plan: &UpdatePlan| lines(plan).into_iter().map(|(id, _, text, _)| (id, text)).collect::<Vec<_>>();
        set_lang(Lang::En);
        let en = said(&plan);
        assert_eq!(en.iter().map(|(id, _)| *id).collect::<Vec<_>>(), ["ut-stays", "ut-new", "ut-gone", "ut-read"]);
        assert!(en[0].1.starts_with("2 files stay") && en[1].1.starts_with("1 new file,"), "{en:?}");
        assert!(en[2].1.starts_with("1 file no longer"), "{en:?}");
        assert_eq!(done_words(&plan), "“Show [1-3]” is updated: 1 file to download.");
        set_lang(Lang::Ru);
        let ru = said(&plan);
        assert!(ru[0].1.starts_with("2 файла остаются") && ru[2].1.starts_with("1 файла больше нет"), "{ru:?}");
        assert_eq!(done_words(&plan), "«Show [1-3]» обновлена, докачать 1 файл.");
        set_lang(Lang::En);
    }
}
