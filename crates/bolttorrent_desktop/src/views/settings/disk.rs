//! Downloads → «Пока качается» (↓ Intake; qBittorrent: Options → Downloads): the folder for
//! incomplete downloads with moving finished files out of it one by one, the `.!qB` ending of
//! unfinished files and preallocation. Air never downloads, so none of these touch its files.

use std::rc::Rc;

use gpui_kit::{Context, Window};

use super::{SettingsView, defaults, help::Term, ui};
use crate::{api::EngineSettings, i18n::L, theme::Palette};

/// What the options are now, to save one changed with the others kept.
#[derive(Clone, PartialEq)]
pub(super) struct Disk {
    pub(super) preallocate: bool,
    folder: Option<String>,
    pub(super) ext: bool,
    /// Each finished file leaves the folder for unfinished downloads at once.
    pub(super) one_by_one: bool,
}

impl Disk {
    fn of(s: &EngineSettings) -> Self {
        Disk {
            preallocate: s.preallocate,
            folder: s.incomplete_folder.clone(),
            ext: s.incomplete_ext,
            one_by_one: s.move_completed_files,
        }
    }
}

impl SettingsView {
    /// The disk options as they are now, with some changed («Отменить» puts the ones that
    /// changed back).
    pub(super) fn save_disk(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Disk)) {
        let Some(s) = self.engine(cx) else { return };
        let old = Disk::of(&s);
        let mut new = old.clone();
        edit(&mut new);
        if new != old {
            self.send_disk(old, new, cx);
        }
    }

    pub(super) fn send_disk(&mut self, old: Disk, new: Disk, cx: &mut Context<Self>) {
        let (n, shown) = (new.clone(), new.clone());
        self.change_engine(
            L(
                "Couldn't change the download options",
                "Не удалось сменить настройки загрузки",
            ),
            cx,
            move |s| {
                s.preallocate = shown.preallocate;
                s.incomplete_folder = shown.folder.clone();
                s.incomplete_ext = shown.ext;
                s.move_completed_files = shown.one_by_one;
            },
            move |b| b.set_disk_options(n.preallocate, n.folder, n.ext, n.one_by_one),
            move |this, cx| {
                this.save_disk(cx, move |d| {
                    if new.preallocate != old.preallocate {
                        d.preallocate = old.preallocate;
                    }
                    if new.folder != old.folder {
                        d.folder = old.folder;
                    }
                    if new.ext != old.ext {
                        d.ext = old.ext;
                    }
                    if new.one_by_one != old.one_by_one {
                        d.one_by_one = old.one_by_one;
                    }
                })
            },
        );
    }

    /// The rows of «Пока качается».
    pub(super) fn disk_rows(
        &mut self,
        s: &EngineSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<ui::Row> {
        let d = defaults::engine();
        let folder = self.folder_row(
            "set-incomplete",
            L("Folder for unfinished downloads", "Папка для недокачанного"),
            s.incomplete_folder.clone(),
            L(
                "Files stay here while they download; a finished one moves to its folder.",
                "Пока файл качается, он лежит здесь; готовый переезжает в\u{a0}папку загрузок",
            ),
            Some(L(
                "Off: a download is written straight into its folder.",
                "Выключено: загрузка пишется сразу в\u{a0}свою папку",
            )),
            Rc::new(|this, f, cx| this.save_disk(cx, move |d| d.folder = f)),
            p,
            cx,
        );
        let one_default = d.move_completed_files;
        let one_by_one = ui::switch_row(
            "set-move-completed-files",
            s.move_completed_files,
            L(
                "Move finished files to their folder one by one",
                "Переносить готовые файлы в\u{a0}папку загрузки по\u{a0}одному",
            ),
            p,
            window,
            cx,
        )
        .hint(L(
            "Each file moves from the folder for unfinished downloads as soon as it's complete and checked; the rest keeps downloading there.",
            "Каждый файл переезжает из папки для недокачанного, как только он скачан и проверен, а остальное докачивается там",
        ))
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_disk(cx, |d| d.one_by_one = !d.one_by_one)
        }))
        .changed(
            s.move_completed_files != one_default,
            cx.listener(move |this, _, _, cx| {
                this.save_disk(cx, move |d| d.one_by_one = one_default)
            }),
        );
        let ext_default = d.incomplete_ext;
        let ext = ui::switch_row(
            "set-incomplete-ext",
            s.incomplete_ext,
            L("“.!qB” on unfinished files", "Окончание .!qB у\u{a0}недокачанных файлов"),
            p,
            window,
            cx,
        )
        .hint(L(
            "Until it's complete a file is named “name.!qB”, so nothing opens it by mistake. As in qBittorrent.",
            "Пока файл не докачан, он называется «имя.!qB», и его не откроют по ошибке. Как в\u{a0}qBittorrent",
        ))
        .help(Term::QbExt)
        .on_click(cx.listener(|this, _, _, cx| this.save_disk(cx, |d| d.ext = !d.ext)))
        .changed(
            s.incomplete_ext != ext_default,
            cx.listener(move |this, _, _, cx| this.save_disk(cx, move |d| d.ext = ext_default)),
        );
        let pre_default = d.preallocate;
        let prealloc = ui::switch_row(
            "set-preallocate",
            s.preallocate,
            L("Reserve disk space for whole files", "Сразу занимать место под файлы целиком"),
            p,
            window,
            cx,
        )
        .hint(L(
            "Each file you download takes its full size on the disk at once, so the disk can't run out halfway. Skipped files take nothing.",
            "Каждый файл сразу занимает на диске весь свой размер, и место не кончится на середине. Пропущенные файлы места не занимают",
        ))
        .help(Term::Prealloc)
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_disk(cx, |d| d.preallocate = !d.preallocate)
        }))
        .changed(
            s.preallocate != pre_default,
            cx.listener(move |this, _, _, cx| {
                this.save_disk(cx, move |d| d.preallocate = pre_default)
            }),
        );
        vec![folder, one_by_one, ext, prealloc]
    }
}
