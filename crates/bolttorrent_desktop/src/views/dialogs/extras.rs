//! "Files not in the torrent…" / «Файлы не из раздачи…» (discussion #222): what lies in the folder of a torrent and is not part
//! of it, from the menu or the note after a check. Nothing is ticked beforehand, for some of it may be the person's own.
//! What is ticked goes into a folder beside the torrent's, or is deleted as the settings say for removed torrents; for good
//! only after one more question.

use std::{collections::HashSet, ops::Range, path::Path, rc::Rc};

use gpui_kit::{
    AnyElement, ClickEvent, Context, Entity, FocusHandle, FontWeight, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, Window, div, prelude::FluentBuilder as _, px, uniform_list,
};

use crate::{
    api::{ExtraFiles, ExtraLine, ExtrasDone, ExtrasWay, Kind, RemoveMode, StateName, Torrent},
    format::bytes,
    i18n::{L, Lf, count, has_trash, here},
    model::{AppModel, ToastAction, ToastRun, ToastTone},
    present::engine_text,
    theme::{self, KeyStop as _, Palette, Words as _},
    views::{
        after::After as _,
        classic::SelectAll,
        dialogs::{self, Btn, DialogFocus, Frame, Shown, Size, check, dialog, note, scroll_thumb, svg_btn, tip, wait},
        session_ctl::{self, Confirm},
    },
};

/// How many rows are in sight in a high window.
const ROWS: f32 = 8.5;
/// The note after a check stands so long: it has a button.
const STANDS: u32 = 15;

/// The command, in the menus and the palette.
pub fn label() -> &'static str {
    L("Files not in the torrent…", "Файлы не из раздачи…")
}

fn move_label() -> &'static str {
    L("Move to Extras", "Перенести в\u{a0}Extras")
}

/// Only in a folder made for the torrent can they be told.
pub fn can(t: &Torrent) -> bool {
    t.kind == Kind::Intake && t.direct.is_none() && !t.is_coming() && t.found_part.is_none() && t.own_folder
}

/// The engine leaves the folder of a running download alone.
fn is_busy(t: &Torrent) -> bool {
    matches!(t.state, StateName::Downloading | StateName::Moving)
}

fn files_n(n: u64) -> String {
    count(n, ["file", "files"], ["файл", "файла", "файлов"])
}

/// "Files not in the torrent" of a torrent.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtrasAsk {
    pub hash: String,
    /// What a look just now has found; None: it is looked for.
    pub found: Option<Rc<ExtraFiles>>,
    /// The ticked ones are on their way.
    pub going: Option<ExtrasWay>,
    /// What stayed of the last ones, with the reason.
    pub kept: Rc<Vec<String>>,
}

/// Opens the dialog, and looks when nobody has yet.
pub fn open(m: &mut AppModel, hash: String, found: Option<ExtraFiles>, cx: &mut Context<AppModel>) {
    m.dialogs.extras = Some(ExtrasAsk { hash, found: found.map(Rc::new), going: None, kept: Rc::default() });
    cx.notify();
}

/// "Check files" of one torrent: when it is over and there is something beside its files, the note says so.
pub fn check_and_tell(m: &mut AppModel, hash: String, what: &'static str, cx: &mut Context<AppModel>) {
    let call = m.backend().files().check_and_look(&hash);
    let task = m.act(what, call, cx);
    cx.after_ok(task, move |m, found, cx| {
        let Some(found) = found else { return };
        let Some(t) = m.torrent(&hash).filter(|t| can(t)) else { return };
        let text = said_after_check(&t.name, found.files);
        let show = ToastAction::new(L("Show…", "Показать…"), move |m, cx| open(m, hash.clone(), None, cx));
        m.toast(text, ToastTone::Info, Some(STANDS), Some(show), cx);
    });
}

fn said_after_check(name: &str, n: u64) -> String {
    Lf!(
        "“{name}” is checked. Files in its folder that are not part of the torrent: {n}",
        "«{name}» проверена. В\u{a0}её папке лежат файлы не\u{a0}из раздачи: {n}",
    )
}

/// What is said once it is done.
fn said(done: &ExtrasDone, way: ExtrasWay, to_bin: bool) -> (String, ToastTone) {
    let n = files_n(done.files);
    let went = match way {
        ExtrasWay::Move => {
            let name = |to: &Path| to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let to = done.to.as_deref().map(name).unwrap_or_default();
            Lf!("Moved to “{to}”: {n}", "Перенесено в\u{a0}«{to}»: {n}")
        }
        ExtrasWay::Delete if to_bin && has_trash() => Lf!("Moved to the Trash: {n}", "Убрано в\u{a0}корзину: {n}"),
        ExtrasWay::Delete if to_bin => here(Lf!("Moved to the Recycle Bin: {n}", "Убрано в\u{a0}корзину: {n}")),
        ExtrasWay::Delete => Lf!("Deleted from the disk: {n}", "Удалено с\u{a0}диска: {n}"),
    };
    let Some(stay) = stays(&done.kept) else { return (went, ToastTone::Ok) };
    let text = if done.files > 0 { format!("{went}{stop}{stay}", stop = crate::i18n::stop()) } else { stay };
    (text, ToastTone::Error)
}

/// What stayed, the first by name.
fn stays(kept: &[String]) -> Option<String> {
    let first = engine_text(kept.first()?);
    let first = first.trim_end_matches(crate::i18n::STOPS);
    Some(match kept.len() {
        1 => Lf!("Left where it was: {first}.", "Остался на\u{a0}месте: {first}."),
        n => Lf!("Left where they were: {n}. The first: {first}.", "Остались на\u{a0}месте: {n}. Первый: {first}."),
    })
}

/// The same for the window itself: the first of them by name, each on a line of its own.
fn all_that_stay(kept: &[String]) -> Option<String> {
    const SHOWN: usize = 5;
    if kept.len() < 2 {
        return stays(kept);
    }
    let mut lines = vec![Lf!("Left where they were: {n}", "Остались на\u{a0}месте: {n}", n = kept.len())];
    lines.extend(kept.iter().take(SHOWN).map(|k| engine_text(k)));
    let more = kept.len().saturating_sub(SHOWN);
    if more > 0 {
        lines.push(Lf!("and {more} more", "и ещё {more}"));
    }
    Some(lines.join("\n"))
}

/// Moves or deletes them, and looks again at what is left.
fn clear(m: &mut AppModel, hash: String, lines: Vec<ExtraLine>, way: ExtrasWay, to_bin: bool, cx: &mut Context<AppModel>) {
    let what = match way {
        ExtrasWay::Move => L("Couldn't move the files", "Не удалось перенести файлы"),
        ExtrasWay::Delete => L("Couldn't delete the files", "Не удалось удалить файлы"),
    };
    let Some(ask) = m.dialogs.extras.as_mut().filter(|a| a.hash == hash && a.going.is_none()) else { return };
    ask.going = Some(way);
    let is_all = ask.found.as_ref().is_some_and(|f| f.more == 0 && f.unread.is_empty() && f.lines.len() == lines.len());
    let mode = if to_bin { RemoveMode::RecycleBin } else { RemoveMode::Delete };
    let call = m.backend().files().clear_extras(&hash, lines, way, mode);
    cx.after(call, move |m, done, cx| {
        let of = m.dialogs.extras.as_mut().filter(|a| a.hash == hash);
        match done {
            Ok(done) => {
                let (text, tone) = said(&done, way, to_bin);
                match of {
                    Some(_) if is_all && done.kept.is_empty() => m.dialogs.extras = None,
                    // Looked at once more.
                    Some(ask) => {
                        (ask.found, ask.going, ask.kept) = (None, None, Rc::new(done.kept));
                    }
                    None => {}
                }
                let folder = done.to.map(|to| {
                    let to = to.display().to_string();
                    ToastAction::new(L("Open folder", "Открыть папку"), move |m, cx| m.open_path(to.clone(), cx))
                });
                m.toast(text, tone, None, folder, cx);
            }
            Err(e) => {
                if let Some(ask) = of {
                    (ask.found, ask.going) = (None, None);
                }
                m.failed(what, &e, cx);
            }
        }
        cx.notify();
    });
    cx.notify();
}

/// The question before they go for good.
fn for_good(n: u64, size: u64, run: ToastRun) -> Confirm {
    let (files, size) = (files_n(n), bytes(size));
    Confirm {
        title: Lf!("Delete {files} for good?", "Удалить {files} насовсем?"),
        about: None,
        text: Lf!(
            "This frees {size}. What is deleted this way can't be restored. Make sure that nothing of yours is ticked.",
            "Освободится {size}. Вернуть удалённое будет нельзя. Убедитесь, что среди отмеченного нет ваших файлов.",
        ),
        ok: L("Delete", "Удалить").to_owned(),
        danger: true,
        run,
        other: None,
    }
}

fn row_h() -> f32 {
    theme::ctl(34.).as_f32().round()
}

pub struct ExtrasView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    shown: Shown<(Torrent, ExtrasAsk)>,
    /// What the ticks are of: another list starts over.
    of: Option<(String, Rc<ExtraFiles>)>,
    ticked: HashSet<usize>,
    /// The row the keys stand on, and the one a stretch begins with.
    cursor: usize,
    anchor: usize,
    list_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    /// A look is under way for this torrent.
    looks: Option<String>,
    /// Why there is nothing to show, of this torrent.
    error: Option<String>,
    hash: Option<String>,
    /// Drops a late answer to an older question.
    turn: u64,
}

impl ExtrasView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            shown: Shown::default(),
            of: None,
            ticked: HashSet::new(),
            cursor: 0,
            anchor: 0,
            list_focus: cx.focus_handle().tab_stop(true).tab_index(0),
            scroll: UniformListScrollHandle::new(),
            looks: None,
            error: None,
            hash: None,
            turn: 0,
        }
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| {
            m.dialogs.extras = None;
            cx.notify();
        });
    }

    /// Brings the view up to what the model asks: a look when there is none, no look for a closed dialog.
    fn sync(&mut self, opened: bool, cx: &mut Context<Self>) {
        let ask = self.model.read(cx).dialogs.extras.clone();
        let wanted = ask.as_ref().filter(|a| a.found.is_none() && a.going.is_none()).map(|a| a.hash.clone());
        let hash = ask.as_ref().map(|a| a.hash.clone());
        if opened || hash != self.hash {
            (self.error, self.hash) = (None, hash);
        }
        if self.looks != wanted && let Some(before) = self.looks.take() {
            self.turn += 1;
            let call = self.model.read(cx).backend().files().stop_looking(&before);
            cx.spawn(async move |_, _| drop(call.await)).detach();
        }
        let now = ask.as_ref().and_then(|a| Some((a.hash.clone(), a.found.clone()?)));
        let is_same = match (&self.of, &now) {
            (Some(was), Some(now)) => was.0 == now.0 && Rc::ptr_eq(&was.1, &now.1),
            (None, None) => true,
            _ => false,
        };
        if !is_same {
            self.of = now;
            self.ticked.clear();
            (self.cursor, self.anchor) = (0, 0);
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        if let Some(hash) = wanted.filter(|_| self.looks.is_none() && self.error.is_none()) {
            self.look(hash, cx);
        }
    }

    fn look(&mut self, hash: String, cx: &mut Context<Self>) {
        self.turn += 1;
        let turn = self.turn;
        self.looks = Some(hash.clone());
        let call = self.model.read(cx).backend().files().extra_files(&hash);
        cx.after(call, move |this, found, cx| {
            if this.turn != turn {
                return;
            }
            this.looks = None;
            match found {
                Ok(found) => this.model.update(cx, |m, cx| {
                    if let Some(ask) = m.dialogs.extras.as_mut().filter(|a| a.hash == hash) {
                        ask.found = Some(Rc::new(found));
                        cx.notify();
                    }
                }),
                Err(e) => this.error = Some(engine_text(&format!("{e:#}"))),
            }
            cx.notify();
        });
    }

    fn found(&self) -> Option<&Rc<ExtraFiles>> {
        self.of.as_ref().map(|(_, found)| found)
    }

    fn is_going(&self, cx: &Context<Self>) -> bool {
        self.model.read(cx).dialogs.extras.as_ref().is_some_and(|a| a.going.is_some())
    }

    /// Ticks or unticks the row; with `stretch`, all from the one pressed before to it, as that one is.
    fn tick(&mut self, i: usize, stretch: bool, cx: &mut Context<Self>) {
        let n = self.found().map_or(0, |f| f.lines.len());
        if i >= n || self.is_going(cx) {
            return;
        }
        self.cursor = i;
        if stretch && self.anchor < n && self.anchor != i {
            let on = self.ticked.contains(&self.anchor);
            for at in self.anchor.min(i)..=self.anchor.max(i) {
                if on { self.ticked.insert(at) } else { self.ticked.remove(&at) };
            }
        } else {
            self.anchor = i;
            if !self.ticked.remove(&i) {
                self.ticked.insert(i);
            }
        }
        cx.notify();
    }

    fn tick_all(&mut self, on: bool, cx: &mut Context<Self>) {
        let n = self.found().map_or(0, |f| f.lines.len());
        if !self.is_going(cx) {
            self.ticked = (0..n).filter(|_| on).collect();
            cx.notify();
        }
    }

    fn key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let n = self.found().map_or(0, |f| f.lines.len());
        if k.modifiers.secondary(cx) && k.key == "a" {
            cx.stop_propagation();
            return self.tick_all(true, cx);
        }
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform || n == 0 {
            return;
        }
        let page = ROWS as usize;
        let to = match k.key.as_str() {
            "up" => self.cursor.saturating_sub(1),
            "down" => (self.cursor + 1).min(n - 1),
            "pageup" => self.cursor.saturating_sub(page),
            "pagedown" => (self.cursor + page).min(n - 1),
            "home" => 0,
            "end" => n - 1,
            "space" => {
                cx.stop_propagation();
                return self.tick(self.cursor, k.modifiers.shift, cx);
            }
            _ => return,
        };
        cx.stop_propagation();
        if k.modifiers.shift {
            // At the end of the list there is no further row.
            if to != self.cursor {
                self.tick(to, true, cx);
            }
        } else {
            self.anchor = to;
        }
        self.cursor = to;
        self.scroll.scroll_to_item(to, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// How many files are ticked, and their size.
    fn sum(&self) -> (u64, u64) {
        let lines = self.found().map_or(&[][..], |f| &f.lines);
        let ticked = lines.iter().enumerate().filter(|(i, _)| self.ticked.contains(i));
        ticked.fold((0, 0), |(n, size), (_, l)| (n + l.files(), size + l.bytes))
    }

    fn submit(&mut self, way: ExtrasWay, cx: &mut Context<Self>) {
        let Some((hash, found)) = self.of.clone().filter(|_| !self.ticked.is_empty() && !self.is_going(cx)) else {
            return;
        };
        let lines: Vec<ExtraLine> =
            found.lines.iter().enumerate().filter(|(i, _)| self.ticked.contains(i)).map(|(_, l)| l.clone()).collect();
        let (n, size) = self.sum();
        let to_bin = found.to_bin;
        self.model.update(cx, |m, cx| {
            if way == ExtrasWay::Delete && !to_bin {
                let run: ToastRun =
                    Rc::new(move |m, cx| clear(m, hash.clone(), lines.clone(), way, to_bin, cx));
                return session_ctl::ask(m, for_good(n, size, run), cx);
            }
            clear(m, hash, lines, way, to_bin, cx);
        });
    }

    fn row(&self, i: usize, line: &ExtraLine, has_keys: bool, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let on = self.ticked.contains(&i);
        let hover = p.raise;
        let icon = if line.files_in.is_some() { "folder" } else { "file" };
        div()
            .id(SharedString::from(format!("ex-row-{i}")))
            .debug_selector(move || format!("ex-row-{i}"))
            .relative()
            .w_full()
            .h(px(row_h()))
            .px(px(12.))
            .row(10.)
            .when(i > 0, |d| d.border_t_1().border_color(p.line))
            .when(on, |d| d.bg(p.raise_2))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| this.tick(i, e.modifiers().shift, cx)))
            .child(theme::check_box(on, false, p))
            .child(theme::svg_icon(icon, 16., p.text_3))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_middle()
                    .text(13., 18.)
                    .text_color(p.text)
                    .child(line.path.display().to_string()),
            )
            .children(line.files_in.map(|n| div().flex_shrink_0().text(12., 16.).text_color(p.text_3).child(files_n(n))))
            .child(div().flex_1())
            .child(
                div()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .text(13., 18.)
                    .font_features(theme::tnum())
                    .text_color(p.text_2)
                    .child(bytes(line.bytes)),
            )
            .children(theme::list_wash(self.cursor == i && has_keys))
            .into_any_element()
    }

    fn list(&self, found: &Rc<ExtraFiles>, p: &Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let n = found.lines.len();
        let (pal, lines, has_keys) = (*p, found.clone(), self.list_focus.is_focused(window));
        let rows = uniform_list(
            "ex-list",
            n,
            cx.processor(move |this, range: Range<usize>, _, cx| {
                range.filter_map(|i| Some(this.row(i, lines.lines.get(i)?, has_keys, &pal, cx))).collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        let all = self.ticked.len() == n;
        let (files, size) = (files_n(found.files), bytes(found.bytes));
        let head = check(
            "ex-all",
            all,
            !all && !self.ticked.is_empty(),
            div().text(13., 18.).text_color(p.text_2).child(L("All of them", "Все сразу")),
            p,
        )
        .debug_selector(|| "ex-all".into())
        .on_click(cx.listener(move |this, _, _, cx| this.tick_all(!all, cx)));
        div()
            .flex_shrink(1.)
            .min_h_0()
            .col()
            .child(
                div().mt(px(14.)).mb(px(8.)).px(px(13.)).row(8.).justify_between().child(head).child(
                    div()
                        .flex_shrink_0()
                        .text(12., 16.)
                        .font_features(theme::tnum())
                        .text_color(p.text_3)
                        .child(format!("{files} · {size}")),
                ),
            )
            .child(
                div()
                    .relative()
                    .flex_shrink(1.)
                    .rounded(theme::r(10.))
                    .border_1()
                    .border_color(p.line)
                    .overflow_hidden()
                    .named("ex-rows")
                    .track_focus(&self.list_focus)
                    .key_spot()
                    .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| this.key(e, cx)))
                    // Classic has the keys for its list.
                    .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.tick_all(true, cx)))
                    .h(px(row_h() * (n as f32).min(ROWS) + 2.))
                    .min_h(px(row_h() * (n as f32).min(2.5)))
                    .child(rows)
                    .children(scroll_thumb(&self.scroll.0.borrow().base_handle, p.line_2)),
            )
            .children((found.more > 0).then(|| {
                let text = Lf!(
                    "{more} more lines are not shown. They come once these are gone.",
                    "Ещё строк не\u{a0}показано: {more}. Они появятся, когда уйдут эти.",
                    more = found.more,
                );
                dialogs::hint(text, p).px(px(13.)).debug_selector(|| "ex-more".into())
            }))
            .into_any_element()
    }

    fn body(&self, ask: &ExtrasAsk, t: &Torrent, p: &Palette, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let words = |text: &'static str| div().text(14., 20.).text_color(p.text_2).child(text);
        let col = div().flex_shrink(1.).min_h_0().col().pb(px(10.));
        if let Some(why) = &self.error {
            let why = format!("{}{}", why.trim_end_matches(crate::i18n::STOPS), crate::i18n::stop().trim_end());
            return col.child(note(false, why, p).debug_selector(|| "ex-error".into())).into_any_element();
        }
        let Some(found) = ask.found.as_ref().filter(|_| self.of.is_some()) else {
            let text = L("Looking through the folder…", "Просматриваем папку…");
            return col.child(wait("ex-wait", text, p)).into_any_element();
        };
        let unread = found.unread.first().map(|first| {
            let (n, first) = (found.unread.len(), first.display().to_string());
            let text = Lf!(
                "Not everything could be looked at, so there may be more: {n}. The first is {first}.",
                "Не всё удалось просмотреть, там может быть что-то ещё: {n}. Первое: {first}.",
            );
            note(true, text, p).mt(px(12.)).mb(px(0.)).debug_selector(|| "ex-unread".into())
        });
        let left_out = (found.left_out > 0).then(|| {
            let text = Lf!(
                "Some things here were left out, because they may belong to other torrents, to programs or to the system: {n}.",
                "Кое-что из\u{a0}этой папки сюда не\u{a0}попало: оно может относиться к\u{a0}другим раздачам, к\u{a0}программам или к\u{a0}системе. Всего: {n}.",
                n = found.left_out,
            );
            dialogs::hint(text, p).debug_selector(|| "ex-left-out".into())
        });
        let kept = all_that_stay(&ask.kept).map(|text| note(false, text, p).mb(px(12.)).debug_selector(|| "ex-kept".into()));
        let col = col.children(kept);
        if found.lines.is_empty() {
            let text = match found.unread.is_empty() && found.left_out == 0 {
                true => L(
                    "There is nothing else in the folder: everything is part of the torrent.",
                    "Лишнего нет: всё, что лежит в\u{a0}папке, относится к\u{a0}раздаче.",
                ),
                false => L("Nothing else was found in the folder.", "Ничего лишнего в\u{a0}папке не\u{a0}нашлось."),
            };
            return col
                .child(words(text).debug_selector(|| "ex-none".into()))
                .children(left_out)
                .children(unread)
                .into_any_element();
        }
        let busy = is_busy(t).then(|| {
            let text = L(
                "The torrent is downloading or moving now. Pause it, or come back when it is done.",
                "Раздача сейчас скачивается или переносится. Поставьте её на\u{a0}паузу или вернитесь, когда всё закончится.",
            );
            note(true, text, p).mt(px(12.)).mb(px(0.)).debug_selector(|| "ex-busy".into())
        });
        col.child(words(L(
            "These lie in the torrent's folder, but are not part of it. Some may be yours: subtitles, covers, notes.",
            "Они лежат в\u{a0}папке раздачи, но\u{a0}к\u{a0}ней не\u{a0}относятся. Среди них могут быть и\u{a0}ваши: субтитры, обложки, заметки.",
        )))
        .child(self.list(found, p, window, cx))
        .children(found.to.as_ref().map(|to| {
            let text = Lf!(
                "“{extras}” puts them into {folder}, in the same folders. Nothing there is replaced.",
                "Кнопка «{extras}» складывает их в\u{a0}{folder}, с\u{a0}теми же папками. Там ничего не\u{a0}заменится.",
                extras = move_label(),
                folder = to.display(),
            );
            dialogs::hint(text, p).debug_selector(|| "ex-to".into())
        }))
        .children(left_out)
        .children(unread)
        .children(busy)
        .into_any_element()
    }

    fn foot(&self, ask: &ExtrasAsk, t: &Torrent, p: &Palette, cx: &mut Context<Self>) -> Option<Vec<AnyElement>> {
        let found = ask.found.as_ref().filter(|f| !f.lines.is_empty() && self.error.is_none())?;
        let (n, size) = self.sum();
        let (first, second) = match ask.going {
            Some(ExtrasWay::Move) => (L("Moving…", "Переносим…").to_owned(), String::new()),
            Some(ExtrasWay::Delete) => (L("Deleting…", "Удаляем…").to_owned(), String::new()),
            None if n == 0 => (L("Nothing is ticked", "Ничего не отмечено").to_owned(), String::new()),
            None => (Lf!("Ticked: {files}", "Отмечено: {files}", files = files_n(n)), bytes(size)),
        };
        let words = div()
            .rest()
            .col()
            .child(div().debug_selector(|| "ex-sum".into()).text(14., 20.).font_weight(FontWeight::SEMIBOLD).child(first))
            .children((!second.is_empty()).then(|| {
                div().text(12., 17.).font_features(theme::tnum()).text_color(p.text_3).child(second)
            }));
        let off = n == 0 || ask.going.is_some() || is_busy(t);
        let no_place = found.to.is_none();
        let hint = no_place.then(|| L(
            "There is no place beside the torrent's folder on the same drive",
            "Рядом с\u{a0}папкой раздачи на\u{a0}том же диске для них нет места",
        ));
        let delete_hint = match found.to_bin {
            true if has_trash() => L("To the Trash", "В\u{a0}корзину").to_owned(),
            true => here(L("To the Recycle Bin", "В\u{a0}корзину").to_owned()),
            false => L("For good, as your settings say. You will be asked first", "Насовсем, как задано в\u{a0}настройках. Сначала будет вопрос").to_owned(),
        };
        let delete = if found.to_bin { L("Delete", "Удалить") } else { L("Delete…", "Удалить…") };
        Some(vec![
            words.into_any_element(),
            svg_btn("ex-delete", Btn::Caution, Size::Md, "trash", delete, off, p)
                .tooltip(tip(delete_hint))
                .when(!off, |b| b.on_click(cx.listener(|this, _, _, cx| this.submit(ExtrasWay::Delete, cx))))
                .into_any_element(),
            svg_btn("ex-move", Btn::Primary, Size::Md, "folder-input", move_label(), off || no_place, p)
                .when_some(hint, |b, hint| b.tooltip(tip(hint)))
                .when(!off && !no_place, |b| b.on_click(cx.listener(|this, _, _, cx| this.submit(ExtrasWay::Move, cx))))
                .into_any_element(),
        ])
    }
}

impl Render for ExtrasView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let now = m.dialogs.extras.clone().and_then(|a| Some((m.torrent(&a.hash)?.clone(), a)));
        let opened = self.focus.sync(now.is_some(), window, cx);
        self.sync(opened, cx);
        let now = now.map(|(t, ask)| (t, self.model.read(cx).dialogs.extras.clone().unwrap_or(ask)));
        let Some(((t, ask), at)) = self.shown.tick(now, window, cx) else {
            return div().into_any_element();
        };
        let (body, footer) = (self.body(&ask, &t, &p, window, cx), self.foot(&ask, &t, &p, cx));
        dialog(
            Frame {
                id: "extras",
                width: dialogs::LIST_W,
                title: label().trim_end_matches('…').into(),
                sub: Some(t.name.clone().into()),
                body,
                footer,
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
    use crate::i18n::{Lang, own_lang, set_lang};

    fn plain(text: (String, ToastTone)) -> String {
        text.0.replace('\u{a0}', " ")
    }

    #[test]
    fn what_was_done_reads_in_both_languages() {
        let _g = own_lang();
        let moved = ExtrasDone { files: 3, to: Some("Pack (extras)".into()), ..Default::default() };
        let kept = vec!["a.txt: it changed meanwhile, so it was left alone".to_owned(), "b.txt: it is not there any more".to_owned()];
        let one = ExtrasDone { files: 1, kept: kept[..1].to_vec(), ..Default::default() };
        let none = ExtrasDone { kept, ..Default::default() };
        set_lang(Lang::En);
        assert_eq!(plain(said(&moved, ExtrasWay::Move, true)), "Moved to “Pack (extras)”: 3 files");
        assert_eq!(
            plain(said(&one, ExtrasWay::Delete, false)),
            "Deleted from the disk: 1 file. Left where it was: a.txt: it changed meanwhile, so it was left alone."
        );
        assert!(plain(said(&none, ExtrasWay::Delete, false)).starts_with("Left where they were: 2. The first: a.txt"));
        set_lang(Lang::Ru);
        assert_eq!(plain(said(&moved, ExtrasWay::Move, true)), "Перенесено в «Pack (extras)»: 3 файла");
        let text = plain(said(&one, ExtrasWay::Delete, false));
        assert!(text.contains("Остался на месте: a.txt") && !text.contains("meanwhile"), "{text}");
        assert_eq!(all_that_stay(&none.kept).unwrap().lines().count(), 3);
        assert!(said_after_check("Show", 4).ends_with("не\u{a0}из раздачи: 4"));
        assert!(for_good(2, 5, Rc::new(|_, _| {})).danger);
        set_lang(Lang::En);
    }
}
