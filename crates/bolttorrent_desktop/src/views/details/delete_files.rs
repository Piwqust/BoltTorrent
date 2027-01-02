//! "Delete from disk…" of single files of a download (issue #34): the menu a right click opens on
//! a file or a folder of the Files tab, the line over Apply for files just unticked, the question
//! before the files go and what is said once they are gone.

use std::{cell::Cell, collections::HashSet, path::PathBuf, rc::Rc};

use gpui_kit::{
    AnyElement, AsyncApp, ClipboardItem, Context, Div, FocusHandle, InteractiveElement as _, IntoElement as _,
    MouseDownEvent, ParentElement as _, Pixels, Point, Stateful, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, div, px,
};

use crate::views::after::After as _;
use crate::views::dialogs::rename_files;
use crate::{
    api::{DeletedFiles, FileDeletion, FileRow, Kind, Priority, StateName, Torrent},
    format::{bytes, count},
    i18n::{L, Lf, comma, here, has_trash, plural},
    model::{AppModel, ToastRun, ToastTone},
    present::{after_colon, engine_text},
    theme::{Palette, glyph},
    views::session_ctl::{self, Confirm},
};

use super::{
    DetailsView,
    ui::{self, Variant, button},
};

/// The menu of a line of the file list: where it opened and for what.
pub struct FileMenu {
    at: Point<Pixels>,
    /// The file's or the folder's path in the torrent (Rename).
    path: Option<Vec<String>>,
    /// Where it is on the disk (Copy path).
    disk: Option<PathBuf>,
    /// Opened on a folder's line.
    folder: bool,
    /// The file, all the picked ones, or every file in the folder.
    files: Vec<u32>,
    /// It takes the focus when it is drawn, so Esc reaches it (`PeerMenu`).
    focus: FocusHandle,
    focused: Cell<bool>,
}

fn failed() -> &'static str {
    L("Couldn't delete the files", "Не удалось удалить файлы")
}

fn delete_label() -> &'static str {
    L("Delete from disk…", "Удалить с\u{a0}диска…")
}

/// The second button of the bar with Apply.
pub(super) fn apply_and_delete() -> &'static str {
    L("Apply and delete…", "Применить и\u{a0}удалить…")
}

fn files_n(n: usize) -> String {
    count(n as u64, ["file", "files"], ["файл", "файла", "файлов"])
}

/// Something of the file is on the disk under its name, as far as the list knows. What its neighbours need of a file
/// left out may lie apart: then there is nothing of it to delete.
pub(super) fn is_there(f: &FileRow) -> bool {
    !f.deleted && !f.apart && f.have_bytes > 0
}

/// The same, or it is downloaded.
fn may_be_there(f: &FileRow) -> bool {
    is_there(f) || f.included && !f.deleted
}

/// The question before the files go: how many, what room comes back, whether they can be
/// restored, and what becomes of the others. `name`: of the only file; `theirs`: the names of those that may be
/// files of the user's own (`FileDeletion::not_known`); `rest`: what stays.
fn question(d: &FileDeletion, name: Option<&str>, theirs: &[&str], rest: Rest, run: ToastRun) -> Confirm {
    let n = d.files.len();
    if d.on_disk == 0 {
        return question_of_none(d, name, rest, run);
    }
    let title = match name.filter(|_| n == 1) {
        Some(name) => Lf!("Delete “{name}” from the disk?", "Удалить «{name}» с\u{a0}диска?"),
        None => Lf!("Delete {files} from the disk?", "Удалить {files} с\u{a0}диска?", files = files_n(n)),
    };
    let room = bytes(d.freed_bytes);
    let mut text = match (d.to_bin, d.on_disk) {
        (true, 1) if has_trash() => Lf!(
            "The file goes to the Trash. Emptying it frees {room}.",
            "Файл уйдёт в\u{a0}корзину. Когда вы её очистите, освободится {room}.",
        ),
        (true, _) if has_trash() => Lf!(
            "The files go to the Trash. Emptying it frees {room}.",
            "Файлы уйдут в\u{a0}корзину. Когда вы её очистите, освободится {room}.",
        ),
        (true, 1) => here(Lf!(
            "The file goes to the Recycle Bin. Emptying it frees {room}.",
            "Файл уйдёт в\u{a0}корзину. Когда вы её очистите, освободится {room}.",
        )),
        (true, _) => here(Lf!(
            "The files go to the Recycle Bin. Emptying it frees {room}.",
            "Файлы уйдут в\u{a0}корзину. Когда вы её очистите, освободится {room}.",
        )),
        (false, 1) => Lf!(
            "This frees {room}. The file can't be restored.",
            "Освободится {room}. Вернуть файл будет нельзя.",
        ),
        (false, _) => Lf!(
            "This frees {room}. The files can't be restored.",
            "Освободится {room}. Вернуть файлы будет нельзя.",
        ),
    };
    let mut say = |more: &str| {
        text.push(' ');
        text.push_str(more);
    };
    let there = d.on_disk as usize;
    if there < n {
        say(&Lf!(
            "Of these, {there_are} on the disk.",
            "Из них на\u{a0}диске только {there}.",
            there_are = count(there as u64, ["is", "are"], ["", "", ""]),
        ));
        if d.may_be_away {
            say(L(
                "The others may only be away, on a drive that is not connected or in a folder that was renamed or moved. They will count as deleted.",
                "Остальные, возможно, просто в\u{a0}другом месте: на\u{a0}неподключённом диске или в\u{a0}папке, которую переименовали или перенесли. Они будут считаться удалёнными.",
            ));
        }
    }
    if let Some(warning) = may_be_yours(theirs) {
        say(&warning);
    }
    say(&what_stays(d, rest));
    Confirm {
        title,
        about: None,
        text,
        ok: L("Delete", "Удалить").to_owned(),
        danger: !d.to_bin,
        run,
        other: None,
    }
}

/// Said of files that may be the user's own, by name: three of them at most, and how many more there are.
fn may_be_yours(names: &[&str]) -> Option<String> {
    let quoted = |name: &&str| Lf!("“{name}”", "«{name}»");
    let list = names.iter().take(3).map(quoted).collect::<Vec<_>>().join(comma());
    let n = names.len().saturating_sub(3);
    let list = if n > 0 { Lf!("{list} and {n} more", "{list} и\u{a0}ещё {n}") } else { list };
    match names.len() {
        0 => None,
        1 => Some(Lf!(
            "It is not certain that everything in {list} came from this torrent: it may be a file of yours.",
            "Не\u{a0}всё, что лежит в\u{a0}{list}, точно скачано этой раздачей: это может быть ваш файл.",
        )),
        _ => Some(Lf!(
            "Some may be files of yours, as it is not certain that everything in them came from this torrent: {list}.",
            "Среди них могут быть ваши файлы, не\u{a0}всё в\u{a0}них точно скачано этой раздачей: {list}.",
        )),
    }
}

/// The choice of files that is made with the same yes as a deletion.
#[derive(Clone)]
struct Ticks {
    /// The files that were chosen as it was asked about.
    were: HashSet<u32>,
    /// Those that are from now on.
    to: Vec<u32>,
}

/// What the torrent has beside the files that go.
#[derive(Clone, Copy)]
enum Rest {
    /// Files that are wanted, and it gives them away now.
    Seeding,
    Wanted,
    /// None is ticked: it stands from now on (issue #201). Unticked ones stay on the disk.
    Unticked,
    /// Nor is there one on the disk.
    Nothing,
}

/// The end of both questions: what is kept, that the others stay, and how a file comes back.
fn what_stays(d: &FileDeletion, rest: Rest) -> String {
    let mut text = String::new();
    if d.kept_bytes > 0 {
        let kept = bytes(d.kept_bytes);
        text = Lf!(
            "{kept} stays in a hidden folder: pieces shared with the files you keep.",
            "{kept} останется в\u{a0}скрытой папке: это куски, общие с\u{a0}остальными файлами.",
        );
        text.push(' ');
    }
    text.push_str(match rest {
        Rest::Seeding => {
            L("The other files stay and keep seeding.", "Остальные файлы останутся и\u{a0}продолжат раздаваться.")
        }
        Rest::Wanted => L("The other files stay.", "Остальные файлы останутся."),
        Rest::Unticked => L(
            "The other files stay on the disk, but none of them is ticked: the torrent stays in the list, stopped.",
            "Остальные файлы останутся на\u{a0}диске, но\u{a0}ни один из\u{a0}них не\u{a0}отмечен: раздача останется в\u{a0}списке остановленной.",
        ),
        Rest::Nothing => L(
            "No file of the torrent will be left on the disk. The torrent itself stays in the list, stopped, with no files chosen.",
            "На\u{a0}диске не\u{a0}останется ни одного файла раздачи. Сама раздача останется в\u{a0}списке: остановленной, без выбранных файлов.",
        ),
    });
    text.push(' ');
    text.push_str(L("To download a deleted file again, tick it.", "Чтобы снова скачать удалённый файл, отметьте его."));
    text
}

/// Said instead of a question when nothing of the files is on the disk and none of them was wanted anyway (issue #216).
fn nothing_left(name: Option<&str>) -> String {
    match name {
        Some(name) => Lf!("Nothing of “{name}” is on the disk", "От\u{a0}«{name}» на\u{a0}диске ничего нет"),
        None => L(
            "Nothing of the unticked files is left on the disk",
            "От\u{a0}неотмеченных файлов на\u{a0}диске ничего не\u{a0}осталось",
        )
        .to_owned(),
    }
}

/// The question when none of the files is on the disk (issue #191): there is nothing to delete, and a yes only marks
/// them, so that they are not offered for deletion again.
fn question_of_none(d: &FileDeletion, name: Option<&str>, rest: Rest, run: ToastRun) -> Confirm {
    let n = d.files.len();
    if d.may_be_away {
        return question_of_away(n, name, rest, run);
    }
    let title = match name.filter(|_| n == 1) {
        Some(name) => Lf!("“{name}” is not on the disk", "«{name}» нет на\u{a0}диске"),
        None => Lf!("Not on the disk: {files}", "Нет на\u{a0}диске: {files}", files = files_n(n)),
    };
    let (what, ok) = if n == 1 {
        (
            L(
                "There is nothing to delete. The file is only marked as deleted and is not downloaded.",
                "Удалять нечего. Файл будет только отмечен удалённым, и\u{a0}скачиваться он не\u{a0}будет.",
            ),
            L("Mark it as deleted", "Отметить удалённым"),
        )
    } else {
        (
            L(
                "There is nothing to delete. The files are only marked as deleted and are not downloaded.",
                "Удалять нечего. Файлы будут только отмечены удалёнными, и\u{a0}скачиваться они не\u{a0}будут.",
            ),
            L("Mark them as deleted", "Отметить удалёнными"),
        )
    };
    let text = format!("{what} {}", what_stays(d, rest));
    Confirm { title, about: None, text, ok: ok.to_owned(), danger: false, run, other: None }
}

/// The same when they may only be away (`FileDeletion::may_be_away`): nobody can tell, so their person is asked.
fn question_of_away(n: usize, name: Option<&str>, rest: Rest, run: ToastRun) -> Confirm {
    let title = match name.filter(|_| n == 1) {
        Some(name) => Lf!("“{name}” was not found", "«{name}» не\u{a0}найден"),
        None => Lf!("Not found: {files}", "Не\u{a0}найдено: {files}", files = files_n(n)),
    };
    let stands = matches!(rest, Rest::Unticked | Rest::Nothing).then(|| {
        L(
            "The torrent stays in the list, stopped, with no files chosen.",
            "Раздача останется в\u{a0}списке: остановленной, без выбранных файлов.",
        )
    });
    let mut text = vec![
        L("None of the torrent's files is in its folder.", "В\u{a0}папке раздачи нет ни\u{a0}одного её файла."),
        L(
            "They may only be away: on a drive that is not connected, or in a folder that was renamed or moved.",
            "Возможно, они просто в\u{a0}другом месте: на\u{a0}неподключённом диске или в\u{a0}папке, которую переименовали или перенесли.",
        ),
        if n == 1 {
            L(
                "If you go on, BoltTorrent forgets the file: it counts as deleted, and Remove with files will leave it where it is.",
                "Если продолжить, BoltTorrent забудет об этом файле: он будет считаться удалённым, и\u{a0}удаление раздачи вместе с\u{a0}файлами его не\u{a0}тронет.",
            )
        } else {
            L(
                "If you go on, BoltTorrent forgets these files: they count as deleted, and Remove with files will leave them where they are.",
                "Если продолжить, BoltTorrent забудет об этих файлах: они будут считаться удалёнными, и\u{a0}удаление раздачи вместе с\u{a0}файлами их не\u{a0}тронет.",
            )
        },
    ];
    text.extend(stands);
    text.push(L(
        "A whole file that turns up later is read from the disk when you tick it.",
        "Если целый файл потом найдётся, отметьте его: он будет прочитан с\u{a0}диска.",
    ));
    let text = text.join(" ");
    let ok = if n == 1 { L("Forget it", "Забыть о\u{a0}нём") } else { L("Forget them", "Забыть о\u{a0}них") };
    Confirm { title, about: None, text, ok: ok.to_owned(), danger: false, run, other: None }
}

/// What is said once it is over: how many files went and where (`bin`: to the Recycle Bin), how many were not there
/// any more, and those still on the disk with the reason.
fn said(done: &DeletedFiles, bin: bool) -> (String, ToastTone) {
    let gone = files_n(done.deleted as usize);
    let noted = files_n(done.were_gone as usize);
    let mut went = if bin && has_trash() {
        Lf!("Moved to the Trash: {gone}", "Убрано в\u{a0}корзину: {gone}")
    } else if bin {
        here(Lf!("Moved to the Recycle Bin: {gone}", "Убрано в\u{a0}корзину: {gone}"))
    } else {
        Lf!("Deleted from the disk: {gone}", "Удалено с\u{a0}диска: {gone}")
    };
    if done.were_gone > 0 && done.deleted == 0 {
        went = Lf!("Marked as deleted: {noted}", "Отмечено удалёнными: {noted}");
    } else if done.were_gone > 0 {
        let more = Lf!("Not there any more: {noted}", "Уже не\u{a0}было на\u{a0}диске: {noted}");
        went = format!("{went}{stop}{more}", stop = crate::i18n::stop());
    }
    let Some(first) = done.kept.first() else {
        return (went, ToastTone::Ok);
    };
    let why = engine_text(first);
    let why = why.trim_end_matches(crate::i18n::STOPS);
    let what = failed();
    let mut text = match done.kept.len() {
        1 => Lf!("Couldn't delete: {why}.", "Не удалось удалить: {why}.", why = after_colon(why)),
        n => Lf!(
            "{what}: {n} stay on the disk. The first: {why}.",
            "{what}: на\u{a0}диске остались {n}. Первый: {why}.",
        ),
    };
    if done.deleted + done.were_gone > 0 {
        text = format!("{went}{stop}{text}", stop = crate::i18n::stop());
    }
    (text, ToastTone::Error)
}

impl DetailsView {
    /// Opens the menu of a file's line at the pointer.
    pub(super) fn file_menu_listener(
        &self,
        file: u32,
        path: Vec<String>,
        disk: PathBuf,
        cx: &mut Context<Self>,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
            let files = this.menu_files(file);
            // Of several picked, only what is done to all of them.
            let one = files.len() == 1;
            let (path, disk) = (one.then(|| path.clone()), one.then(|| disk.clone()));
            this.open_file_menu(e.position, path, disk, false, files, cx)
        })
    }

    /// Opens the menu of a folder's line at the pointer; `id`: the folder's in the tree.
    pub(super) fn folder_menu_listener(
        &self,
        id: String,
        path: Option<Vec<String>>,
        folder: &str,
        cx: &mut Context<Self>,
    ) -> impl Fn(&MouseDownEvent, &mut Window, &mut gpui_kit::App) + 'static {
        let disk = path.as_ref().map(|p| super::copy_path::disk_path(folder, p));
        cx.listener(move |this, e: &MouseDownEvent, _, cx| {
            let files = this.files_in(&id);
            this.open_file_menu(e.position, path.clone(), disk.clone(), true, files, cx)
        })
    }

    fn open_file_menu(
        &mut self,
        at: Point<Pixels>,
        path: Option<Vec<String>>,
        disk: Option<PathBuf>,
        folder: bool,
        files: Vec<u32>,
        cx: &mut Context<Self>,
    ) {
        // The panel around it has a menu too.
        cx.stop_propagation();
        self.extra.file_menu = Some(FileMenu {
            at,
            path,
            disk,
            folder,
            files,
            focus: cx.focus_handle(),
            focused: Cell::new(false),
        });
        cx.notify();
    }

    /// Closes the menu (Esc); false when none was open.
    pub(super) fn close_file_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let open = self.extra.file_menu.take().is_some();
        if open {
            cx.notify();
        }
        open
    }

    fn esc_file_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_file_menu(cx);
        window.focus(&self.focus, cx);
    }

    /// Those of `files` (None: of all that are not ticked) a deletion can be asked for.
    fn deletable(&self, files: Option<&[u32]>) -> Vec<u32> {
        let asked: Option<HashSet<u32>> = files.map(|f| f.iter().copied().collect());
        let ticked = |i: u32| self.sel.as_ref().is_some_and(|s| s.contains(&i));
        (self.files.iter().flatten())
            .filter(|f| match &asked {
                Some(asked) => asked.contains(&f.index) && may_be_there(f),
                None => !ticked(f.index) && is_there(f),
            })
            .map(|f| f.index)
            .collect()
    }

    /// The open menu over everything, with a clear layer that closes it on a click.
    pub(super) fn file_menu_layer(
        &self,
        t: &Torrent,
        cols: &super::files::FileCols,
        window: &Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.extra.file_menu.as_ref()?;
        let item = |id: &'static str, label: &str| {
            ui::popup_item(id, label, false, true, p).debug_selector(move || id.into())
        };
        let mut card = ui::popup_card("file-menu", 200., true, p);
        if t.kind == Kind::Intake
            && let Some(path) = menu.path.clone()
        {
            card = card.child(item("file-menu-rename", L("Rename", "Переименовать")).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.close_file_menu(cx);
                    this.start_rename(path.clone(), window, cx);
                }),
            ));
        }
        // Of a folder; of one file the line above does it, and all of them have their button.
        if menu.folder
            && rename_files::can(t)
            && let Some(path) = menu.path.clone()
        {
            card = card.child(item("file-menu-rename-files", rename_files::label()).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.close_file_menu(cx);
                    this.rename_many(path.clone(), cx);
                },
            )));
        }
        if let Some(disk) = menu.disk.clone() {
            let label = if menu.folder {
                L("Open folder", "Открыть папку")
            } else {
                L("Show in folder", "Показать в папке")
            };
            let (hash, disk) = (t.info_hash.clone(), disk.display().to_string());
            let one = menu.files.first().copied().filter(|_| !menu.folder);
            // Its files may be kept apart for a while, all together.
            let disk = match menu.path.as_ref().filter(|_| menu.folder).zip(self.folder_apart(&menu.files)) {
                Some((path, folder)) => super::copy_path::disk_path(folder, path).display().to_string(),
                None => disk,
            };
            card = card.child(item("file-menu-show", label).on_click(cx.listener(move |this, _, _, cx| {
                this.close_file_menu(cx);
                let disk = disk.clone();
                this.model.update(cx, |m, cx| match one {
                    Some(file) => m.show_file(&hash, file, disk, cx),
                    None => m.open_path(disk, cx),
                });
            })));
        }
        if let Some(disk) = menu.disk.clone() {
            card = card.child(item("file-menu-copy", L("Copy path", "Скопировать путь")).on_click(
                cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(disk.display().to_string()));
                    this.close_file_menu(cx);
                    this.model.update(cx, |m, cx| {
                        m.say(L("Path copied", "Путь скопирован"), ToastTone::Ok, cx)
                    });
                }),
            ));
        }
        // What the line has no room for in a narrow pane of Classic.
        if !cols.prio && t.kind == Kind::Intake {
            let of: HashSet<u32> = menu.files.iter().copied().collect();
            let ticked: Vec<&FileRow> =
                (self.files.iter().flatten()).filter(|f| f.included && of.contains(&f.index)).collect();
            if !ticked.is_empty() {
                let high = ticked.iter().all(|f| f.priority == Priority::High);
                let to = if high { Priority::Normal } else { Priority::High };
                let files: Vec<u32> = ticked.iter().map(|f| f.index).collect();
                let hash = t.info_hash.clone();
                card = card.child(
                    ui::popup_item("file-menu-high", L("High priority", "Высокий приоритет"), high, true, p)
                        .debug_selector(|| "file-menu-high".into())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.close_file_menu(cx);
                            this.set_priority(hash.clone(), files.clone(), to, cx);
                        })),
                );
            }
        }
        if !cols.play
            && let [one] = menu.files[..]
            && let Some(f) = self.files.iter().flatten().find(|f| f.index == one && f.included)
            && f.path.last().is_some_and(|name| bolttorrent_services::is_media(name))
        {
            let hash = t.info_hash.clone();
            card = card.child(item("file-menu-play", L("Play", "Смотреть")).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.close_file_menu(cx);
                    this.play_file(hash.clone(), one, cx);
                },
            )));
        }
        for line in self.check_items(t, &menu.files, menu.folder, p, cx) {
            card = card.child(line);
        }
        if t.kind == Kind::Intake {
            let these = self.deletable(Some(&menu.files));
            let unticked = self.deletable(None);
            let all = (unticked.len() > 1 && unticked != these).then(|| {
                let n = unticked.len();
                let label = Lf!(
                    "Delete all unticked from disk ({n})…",
                    "Удалить с\u{a0}диска все неотмеченные ({n})…",
                );
                (label, unticked)
            });
            if !these.is_empty() || all.is_some() {
                card = card.child(div().my(px(4.)).mx(px(8.)).h(px(1.)).bg(p.line));
            }
            if !these.is_empty() {
                card = card.child(item("file-menu-delete", delete_label()).text_color(p.red).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.close_file_menu(cx);
                        this.ask_delete_files(these.clone(), cx);
                    }),
                ));
            }
            if let Some((label, files)) = all {
                card = card.child(item("file-menu-unticked", &label).text_color(p.red).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.close_file_menu(cx);
                        this.ask_delete_files(files.clone(), cx);
                    }),
                ));
            }
        }
        let menu = (menu.at, &menu.focus, &menu.focused);
        let close = |this: &mut Self, cx: &mut Context<Self>| {
            this.close_file_menu(cx);
        };
        Some(ui::menu_at("file-menu", menu, card, Self::esc_file_menu, close, window, cx))
    }

    /// The folder all of `files` are in when it is not the torrent's own.
    fn folder_apart(&self, files: &[u32]) -> Option<&str> {
        let of: HashSet<u32> = files.iter().copied().collect();
        let mut folders =
            self.files.iter().flatten().filter(|f| of.contains(&f.index)).map(|f| f.folder.as_deref());
        let first = folders.next()??;
        folders.all(|f| f == Some(first)).then_some(first)
    }

    /// Files unticked now, not applied yet, with data on the disk: the bar with Apply asks about them.
    fn just_unticked(&self) -> Vec<&FileRow> {
        let Some(sel) = self.sel.as_ref().filter(|_| self.dirty) else {
            return Vec::new();
        };
        (self.files.iter().flatten())
            .filter(|f| f.included && f.have_bytes > 0 && !sel.contains(&f.index))
            .collect()
    }

    /// Over the files, while unticked ones have data on the disk: the menu's "Delete all unticked"
    /// where it can be seen (issue #111). While the bar with Apply asks about files unticked just
    /// now it is not drawn, and its place stays: the lines do not move under a pointer that ticks.
    /// With its words, for the room they take.
    pub(super) fn unticked_button(&self, p: &Palette, cx: &mut Context<Self>) -> Option<(AnyElement, String)> {
        let sel = self.sel.as_ref()?;
        // Asked in this order: a torrent may have ten thousand files.
        let mut there = (self.files.iter().flatten())
            .filter(|f| !f.included && is_there(f))
            .peekable();
        there.peek()?;
        let n = there.filter(|f| !sel.contains(&f.index)).count();
        let shown = n > 0 && self.just_unticked().is_empty();
        let label = Lf!("Delete unticked ({n})…", "Удалить неотмеченные ({n})…");
        let words = label.clone();
        let button = button("dt-delete-unticked", Variant::Quiet, true, Some(glyph::DELETE), label, !shown, p);
        let button = if shown {
            button
                .debug_selector(|| "dt-delete-unticked".into())
                .tooltip(ui::tip(L(
                    "Unticked files that are still on the disk. You will be asked first",
                    "Неотмеченные файлы, которые ещё лежат на\u{a0}диске. Сначала будет вопрос",
                )))
                .on_click(cx.listener(|this, _, _, cx| this.ask_delete_files(this.deletable(None), cx)))
                .into_any_element()
        } else {
            button.invisible().into_any_element()
        };
        Some((button, words))
    }

    /// Beside Apply: files unticked now, with data on the disk, stay there unless they are deleted too. What is
    /// said of them, and the button that applies the ticks and deletes them, in one step (issue #202). None when
    /// nothing of them is there. `small`: it stands with its words, not among the bar's buttons.
    pub(super) fn unticked_part(&self, small: bool, p: &Palette, cx: &mut Context<Self>) -> Option<(String, Stateful<Div>)> {
        let gone = self.just_unticked();
        if gone.is_empty() {
            return None;
        }
        let size = bytes(gone.iter().map(|f| f.have_bytes).sum());
        let files: Vec<u32> = gone.iter().map(|f| f.index).collect();
        let n = files.len() as u64;
        let what = count(
            n,
            ["unticked file", "unticked files"],
            ["неотмеченный файл", "неотмеченных файла", "неотмеченных файлов"],
        );
        let stay = plural(n, ["stays", "stay"], ["останется", "останутся", "останутся"]);
        let words = Lf!("{what} ({size}) {stay} on the disk", "{what} ({size}) {stay} на\u{a0}диске");
        let delete = button("dt-delete-files", Variant::Ghost, small, None, apply_and_delete(), false, p)
            .debug_selector(|| "dt-delete-files".into())
            .tooltip(ui::tip(L(
                "Applies the ticks and deletes the files unticked just now from the disk. You will be asked first",
                "Применит отметки и\u{a0}удалит с\u{a0}диска файлы, с\u{a0}которых они сняты. Сначала будет вопрос",
            )))
            .on_click(cx.listener(move |this, _, _, cx| {
                let ticks = this.sel.iter().flatten().copied().collect();
                this.ask_delete(files.clone(), Some(ticks), cx)
            }));
        Some((words, delete))
    }

    /// Looks at the files on the disk, then asks; yes deletes them.
    fn ask_delete_files(&mut self, files: Vec<u32>, cx: &mut Context<Self>) {
        self.ask_delete(files, None, cx)
    }

    /// The same; `ticks`: these files are chosen with the same yes, whether or not the others can be deleted.
    fn ask_delete(&mut self, files: Vec<u32>, ticks: Option<Vec<u32>>, cx: &mut Context<Self>) {
        let Some(hash) = self.hash.clone() else {
            return;
        };
        let name = match files[..] {
            [one] => (self.files.iter().flatten())
                .find(|f| f.index == one)
                .and_then(|f| f.path.last().cloned()),
            _ => None,
        };
        let h = hash.clone();
        let were: HashSet<u32> = self.files.iter().flatten().filter(|f| f.included).map(|f| f.index).collect();
        // A tick that is not applied yet says that it is wanted as well.
        let is_wanted = |i: &u32| were.contains(i) || self.sel.as_ref().is_some_and(|sel| sel.contains(i));
        let none_wanted = ticks.is_none() && !files.iter().any(is_wanted);
        let ticks = ticks.map(|to| Ticks { were, to });
        let look = self.call(failed(), move |b| b.files().file_deletion(&h, files), cx);
        let own_window = self.always_docked;
        cx.after_ok(look, move |this, d, cx| {
            let view = cx.entity().downgrade();
            if d.on_disk == 0 && none_wanted && !d.may_be_away {
                // Nothing to ask about: what the list knew of them was old, and it forgets that.
                let say = nothing_left(name.as_deref());
                return this.model.update(cx, |m, cx| delete(m, hash, d, None, Some(say), view, cx));
            }
            let goes: HashSet<usize> = d.files.iter().copied().collect();
            let is_left = |f: &FileRow| is_there(f) && !goes.contains(&(f.index as usize));
            // Files ticked with it are wanted, whatever becomes of those that were.
            let is_none_chosen = d.none_chosen && ticks.as_ref().is_none_or(|ticks| ticks.to.is_empty());
            let left = is_none_chosen.then(|| match this.files.iter().flatten().any(is_left) {
                true => Rest::Unticked,
                false => Rest::Nothing,
            });
            let is_theirs = |f: &&FileRow| d.not_known.contains(&(f.index as usize));
            let theirs: Vec<String> =
                this.files.iter().flatten().filter(is_theirs).filter_map(|f| f.path.last().cloned()).collect();
            // The question is the main window's: it comes up from under this one.
            if own_window {
                cx.defer(crate::views::mini::show_main);
            }
            this.model.update(cx, |m, cx| {
                let seeding =
                    m.torrent(&hash).is_some_and(|t| t.state == StateName::Seeding);
                let rest = left.unwrap_or(if seeding { Rest::Seeding } else { Rest::Wanted });
                let asked = d.clone();
                let run: ToastRun = Rc::new(move |m, cx| {
                    delete(m, hash.clone(), asked.clone(), ticks.clone(), None, view.clone(), cx)
                });
                let theirs: Vec<&str> = theirs.iter().map(String::as_str).collect();
                session_ctl::ask(m, question(&d, name.as_deref(), &theirs, rest, run), cx);
            });
        });
    }

    /// The files as the engine has them after a deletion of `asked`. What went is not ticked;
    /// other ticks that are not applied yet wait on.
    fn files_deleted(&mut self, asked: &[usize], rows: Vec<FileRow>, cx: &mut Context<Self>) {
        if let Some(sel) = self.sel.as_mut().filter(|_| self.dirty) {
            for r in &rows {
                if !r.included && asked.contains(&(r.index as usize)) {
                    sel.remove(&r.index);
                }
            }
            self.dirty = sel.len() != rows.iter().filter(|r| r.included).count()
                || rows.iter().any(|r| r.included && !sel.contains(&r.index));
            self.files_changed(true);
        }
        self.got_files(rows, cx);
        cx.notify();
    }
}

/// `nothing`: nobody was asked, for nothing of the files is there and none is ticked; said when that is still so.
fn delete(
    m: &mut AppModel,
    hash: String,
    told: FileDeletion,
    ticks: Option<Ticks>,
    nothing: Option<String>,
    view: WeakEntity<DetailsView>,
    cx: &mut Context<AppModel>,
) {
    let api = m.backend().files();
    cx.spawn(async move |model: WeakEntity<AppModel>, cx: &mut AsyncApp| {
        let (asked, bin) = (told.files.clone(), told.to_bin);
        // Files are ticked in place of all that go: before the deletion, or it would keep nothing of the pieces they share.
        let is_first = told.none_chosen && ticks.as_ref().is_some_and(|ticks| !ticks.to.is_empty());
        if ticks.is_some() || nothing.is_some() {
            // The choice can be another one by now: made in another window, or by the Web API.
            let rows = match api.rows(&hash).await {
                Ok(rows) => rows,
                Err(e) => return drop(model.update(cx, |m, cx| m.failed(failed(), &e, cx))),
            };
            let now: HashSet<u32> = rows.iter().filter(|f| f.included).map(|f| f.index).collect();
            let is_as_it_was = match &ticks {
                Some(ticks) => now == ticks.were,
                None => !asked.iter().any(|i| now.contains(&(*i as u32))),
            };
            if !is_as_it_was {
                let _ = model.update(cx, |m, cx| {
                    let text = L(
                        "The choice of files changed meanwhile. Nothing was deleted, look at it once more",
                        "Выбор файлов за\u{a0}это время изменился. Ничего не\u{a0}удалено, посмотрите ещё раз",
                    );
                    m.say(text, ToastTone::Error, cx)
                });
                let _ = view.update(cx, |this, cx| {
                    if this.hash.as_deref() == Some(hash.as_str()) {
                        this.files_deleted(&[], rows, cx);
                    }
                });
                return;
            }
        }
        let choose = async |cx: &mut AsyncApp| {
            let Some(ticks) = &ticks else { return true };
            let what = L("Couldn't change the file selection", "Не удалось сменить выбор файлов");
            let chosen = api.set_files(&hash, ticks.to.clone());
            let Ok(task) = model.update(cx, |m, cx| m.act(what, chosen, cx)) else { return false };
            task.await.is_some()
        };
        if is_first && !choose(cx).await {
            return;
        }
        let call = api.delete_files(&hash, told);
        let Ok(task) = model.update(cx, |m, cx| m.act(failed(), call, cx)) else { return };
        if let Some(done) = task.await {
            let _ = model.update(cx, |m, cx| {
                let (text, tone) = match nothing.filter(|_| done.deleted == 0 && done.kept.is_empty()) {
                    Some(text) => (text, ToastTone::Ok),
                    None => said(&done, bin),
                };
                m.say(text, tone, cx)
            });
        }
        // Also when nothing could be deleted: then they are only unticked, and the reason was said.
        if !is_first {
            choose(cx).await;
        }
        let Ok(rows) = api.rows(&hash).await else { return };
        let _ = view.update(cx, |this, cx| {
            if this.hash.as_deref() == Some(hash.as_str()) {
                this.files_deleted(&asked, rows, cx);
            }
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, own_lang, set_lang};

    /// What stands here for the Recycle Bin.
    fn bin(text: &str) -> String {
        if has_trash() { text.replace("Recycle Bin", "Trash") } else { text.to_owned() }
    }

    fn asked(d: FileDeletion, name: Option<&str>, seeding: bool) -> (String, String, bool) {
        asked_of(d, name, if seeding { Rest::Seeding } else { Rest::Wanted })
    }

    fn asked_of(d: FileDeletion, name: Option<&str>, rest: Rest) -> (String, String, bool) {
        let c = question(&d, name, &[], rest, Rc::new(|_, _| {}));
        (c.title, c.text.replace('\u{a0}', " "), c.danger)
    }

    #[test]
    fn the_question_says_what_goes_and_what_stays() {
        let _lock = own_lang();
        let one = FileDeletion {
            files: vec![2],
            bytes: 3 << 30,
            on_disk: 1,
            freed_bytes: 3 << 30,
            ..Default::default()
        };
        let many = FileDeletion {
            files: vec![0, 1, 2, 5, 6],
            bytes: 9 << 30,
            on_disk: 2,
            freed_bytes: 1 << 30,
            kept_bytes: 2 << 20,
            to_bin: true,
            ..Default::default()
        };
        set_lang(Lang::En);
        let (title, text, danger) = asked(one.clone(), Some("extras.mkv"), true);
        assert_eq!(title, "Delete “extras.mkv” from the disk?");
        assert_eq!(
            text,
            "This frees 3.0 GB. The file can't be restored. The other files stay and keep seeding. \
             To download a deleted file again, tick it."
        );
        assert!(danger, "for good");
        let (title, text, danger) = asked(many.clone(), None, false);
        assert_eq!(title, "Delete 5 files from the disk?");
        assert_eq!(
            text,
            bin(
                "The files go to the Recycle Bin. Emptying it frees 1.0 GB. Of these, 2 are on the \
                 disk. 2.0 MB stays in a hidden folder: pieces shared with the files you keep. \
                 The other files stay. To download a deleted file again, tick it.",
            )
        );
        assert!(!danger, "it can be taken back");
        set_lang(Lang::Ru);
        let (title, text, _) = asked(many, None, true);
        assert_eq!(title.replace('\u{a0}', " "), "Удалить 5 файлов с диска?");
        assert_eq!(
            text,
            "Файлы уйдут в корзину. Когда вы её очистите, освободится 1,0 ГБ. Из них на диске \
             только 2. 2,0 МБ останется в скрытой папке: это куски, общие с остальными файлами. \
             Остальные файлы останутся и продолжат раздаваться. Чтобы снова скачать удалённый \
             файл, отметьте его."
        );
        let (_, text, _) = asked(one, Some("extras.mkv"), false);
        assert!(text.starts_with("Освободится 3,0 ГБ. Вернуть файл будет нельзя."), "{text}");
        // None of them is there (issue #191).
        let none = FileDeletion { files: vec![1, 4], bytes: 9 << 30, ..Default::default() };
        let (title, text, danger) = asked(none.clone(), None, true);
        assert_eq!(title.replace('\u{a0}', " "), "Нет на диске: 2 файла");
        assert!(text.starts_with("Удалять нечего. Файлы будут только отмечены удалёнными"), "{text}");
        assert!(!danger);
        set_lang(Lang::En);
        let (title, text, _) = asked(FileDeletion { files: vec![4], ..none }, Some("extras.mkv"), true);
        assert_eq!(title, "“extras.mkv” is not on the disk");
        assert_eq!(
            text,
            "There is nothing to delete. The file is only marked as deleted and is not downloaded. The other files \
             stay and keep seeding. To download a deleted file again, tick it."
        );
    }

    /// Issue #216: they may only be away, and the question says so.
    #[test]
    fn the_question_says_that_files_may_only_be_away() {
        let _lock = own_lang();
        let many = FileDeletion { files: vec![1, 4], may_be_away: true, ..Default::default() };
        let one = FileDeletion { files: vec![4], ..many.clone() };
        set_lang(Lang::En);
        let (title, text, danger) = asked(many.clone(), None, true);
        assert_eq!((title.as_str(), danger), ("Not found: 2 files", false));
        assert_eq!(
            text,
            "None of the torrent's files is in its folder. They may only be away: on a drive that is not connected, or in a \
             folder that was renamed or moved. If you go on, BoltTorrent forgets these files: they count as deleted, and \
             Remove with files will leave them where they are. A whole file that turns up later is read from the disk when you \
             tick it."
        );
        let (title, text, _) = asked(one.clone(), Some("extras.mkv"), true);
        assert_eq!(title, "“extras.mkv” was not found");
        assert!(text.contains("forgets the file: it counts as deleted"), "{text}");
        let (_, text, _) = asked(FileDeletion { on_disk: 1, ..many.clone() }, None, true);
        assert!(text.contains("Of these, 1 is on the disk. The others may only be away"), "{text}");
        for rest in [Rest::Unticked, Rest::Nothing] {
            let (_, text, _) = asked_of(many.clone(), None, rest);
            assert!(text.contains("where they are. The torrent stays in the list, stopped, with no files chosen. A whole"), "{text}");
        }
        set_lang(Lang::Ru);
        let (title, text, _) = asked(many, None, true);
        assert_eq!(title.replace('\u{a0}', " "), "Не найдено: 2 файла");
        assert!(text.starts_with("В папке раздачи нет ни одного её файла. Возможно, они просто в другом месте"), "{text}");
        assert!(text.contains("забудет об этих файлах: они будут считаться удалёнными"), "{text}");
        let (title, text, _) = asked(one, Some("extras.mkv"), true);
        assert_eq!(title.replace('\u{a0}', " "), "«extras.mkv» не найден");
        assert!(text.contains("забудет об этом файле"), "{text}");
        set_lang(Lang::En);
    }

    /// Issue #201: no file is chosen once they are gone, and the question says what becomes of the torrent.
    #[test]
    fn the_question_about_the_last_files_says_that_the_torrent_stays() {
        let _lock = own_lang();
        let all = FileDeletion {
            files: vec![0, 1],
            bytes: 3 << 30,
            on_disk: 2,
            freed_bytes: 3 << 30,
            none_chosen: true,
            ..Default::default()
        };
        set_lang(Lang::En);
        let (title, text, danger) = asked_of(all.clone(), None, Rest::Nothing);
        assert_eq!((title.as_str(), danger), ("Delete 2 files from the disk?", true));
        assert_eq!(
            text,
            "This frees 3.0 GB. The files can't be restored. No file of the torrent will be left on the disk. The torrent \
             itself stays in the list, stopped, with no files chosen. To download a deleted file again, tick it."
        );
        let (_, text, _) = asked_of(all.clone(), None, Rest::Unticked);
        assert!(text.contains("The other files stay on the disk, but none of them is ticked"), "{text}");
        set_lang(Lang::Ru);
        let (_, text, _) = asked_of(all, None, Rest::Nothing);
        assert!(text.contains("Сама раздача останется в списке"), "{text}");
        set_lang(Lang::En);
    }

    /// Files that may be the user's own are named before the yes.
    #[test]
    fn the_question_names_files_that_may_be_the_users() {
        let _lock = own_lang();
        set_lang(Lang::En);
        assert_eq!(may_be_yours(&[]), None);
        let one = may_be_yours(&["notes.txt"]).unwrap();
        assert_eq!(one, "It is not certain that everything in “notes.txt” came from this torrent: it may be a file of yours.");
        let many = may_be_yours(&["a", "b", "c", "d", "e"]).unwrap();
        assert!(many.ends_with(": “a”, “b”, “c” and 2 more."), "{many}");
        let d = FileDeletion { files: vec![0, 1], on_disk: 2, not_known: vec![1], ..Default::default() };
        let c = question(&d, None, &["notes.txt"], Rest::Wanted, Rc::new(|_, _| {}));
        assert!(c.text.contains(&one), "{}", c.text);
        set_lang(Lang::Ru);
        let one = may_be_yours(&["notes.txt"]).unwrap().replace('\u{a0}', " ");
        assert_eq!(one, "Не всё, что лежит в «notes.txt», точно скачано этой раздачей: это может быть ваш файл.");
        set_lang(Lang::En);
    }

    /// Issue #191: a file left out of which only the ends are kept apart is not offered for deletion.
    #[test]
    fn what_is_kept_apart_is_not_there_to_delete() {
        let row = |have_bytes, included, apart| FileRow {
            index: 0,
            path: vec!["e02.mkv".into()],
            length: 100,
            have_bytes,
            included,
            priority: Priority::Normal,
            folder: None,
            check: None,
            deleted: false,
            apart,
            found: None,
        };
        assert!(is_there(&row(10, false, false)) && may_be_there(&row(0, true, false)));
        assert!(!may_be_there(&row(0, false, false)));
        assert!(!is_there(&row(10, false, true)) && !may_be_there(&row(10, false, true)));
        assert!(!may_be_there(&FileRow { deleted: true, ..row(10, true, false) }));
    }

    #[test]
    fn what_stayed_is_told_with_its_reason() {
        let _lock = own_lang();
        set_lang(Lang::En);
        let done = |deleted, kept: &[&str]| DeletedFiles {
            deleted,
            were_gone: 0,
            kept: kept.iter().map(|s| s.to_string()).collect(),
        };
        let (text, tone) = said(&done(3, &[]), false);
        assert_eq!(text, "Deleted from the disk: 3 files");
        assert!(tone == ToastTone::Ok);
        assert_eq!(said(&done(1, &[]), true).0, bin("Moved to the Recycle Bin: 1 file"));
        let gone = |deleted| said(&DeletedFiles { were_gone: 4, ..done(deleted, &[]) }, false).0;
        assert_eq!(gone(1), "Deleted from the disk: 1 file. Not there any more: 4 files");
        assert_eq!(gone(0), "Marked as deleted: 4 files");
        let (text, tone) = said(&done(1, &["D:\\a.mkv: it is in use"]), false);
        assert_eq!(
            text,
            "Deleted from the disk: 1 file. Couldn't delete: D:\\a.mkv: it is in use."
        );
        assert!(tone == ToastTone::Error);
        let (text, _) = said(&done(0, &["D:\\a.mkv", "D:\\b.mkv"]), false);
        assert_eq!(text, "Couldn't delete the files: 2 stay on the disk. The first: D:\\a.mkv.");
        set_lang(Lang::Ru);
        let (text, _) = said(&done(2, &[]), true);
        assert_eq!(text.replace('\u{a0}', " "), "Убрано в корзину: 2 файла");
        set_lang(Lang::En);
    }
}
