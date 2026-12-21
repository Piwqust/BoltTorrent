//! Remove torrents (`RemoveDialog` of components/Overlays.tsx): one or several from the list,
//! and for Intake optionally with the downloaded files. Air's files are never deleted.

use std::rc::Rc;

use gpui_kit::{
    AsyncApp, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, RemoveMode, StateName, Torrent},
    format::bytes,
    i18n::{L, Lang, count, here, lang},
    model::{AppModel, ToastTone},
    theme::{self, glyph},
    views::{
        dialogs::{Btn, DialogFocus, Frame, Shown, Size, btn, check, question, rich},
        list::actions::report_batch,
    },
};

pub struct RemoveView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    shown: Shown<Vec<Torrent>>,
    with_files: bool,
    /// The hashes the dialog was opened for: a new set unticks the box.
    for_hashes: Option<Vec<String>>,
}

impl RemoveView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            shown: Shown::default(),
            with_files: false,
            for_hashes: None,
        }
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.ask_remove(None, cx));
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        let model = self.model.clone();
        let with_files = self.with_files;
        let recycles;
        let list: Vec<(String, Kind)> = {
            let m = model.read(cx);
            recycles = to_bin(m);
            let hashes = m.removing.clone().unwrap_or_default();
            m.snap
                .as_deref()
                .map(|s| {
                    s.torrents
                        .iter()
                        .filter(|t| hashes.contains(&t.info_hash))
                        .map(|t| (t.info_hash.clone(), t.kind))
                        .collect()
                })
                .unwrap_or_default()
        };
        model.update(cx, |m, cx| {
            m.ask_remove(None, cx);
            m.set_picked(Vec::new(), cx);
        });
        // What goes with its files (Intake, when asked) and what only leaves the list.
        let (with, without): (Vec<_>, Vec<_>) = list
            .into_iter()
            .partition(|(_, kind)| *kind == Kind::Intake && with_files);
        let hashes = |l: Vec<(String, Kind)>| l.into_iter().map(|(h, _)| h).collect::<Vec<_>>();
        let (with, without) = (hashes(with), hashes(without));
        let backend = model.read(cx).backend();
        cx.spawn(async move |_: WeakEntity<Self>, cx: &mut AsyncApp| {
            let what = L("Couldn't remove", "Не удалось убрать");
            let mut gone = [0, 0];
            for (i, hashes) in [with, without].into_iter().enumerate() {
                if hashes.is_empty() {
                    continue;
                }
                let result = backend.remove_many(hashes, i == 0).await;
                // Those whose files stayed are told by `report_batch`.
                gone[i] = result.as_ref().map_or(0, |b| b.done.len() - b.left.len());
                model.update(cx, |m, cx| report_batch(m, what, result, None, cx));
            }
            if let Some(text) = removed_text(gone[0], gone[1], recycles) {
                model.update(cx, |m, cx| {
                    m.toast(text, ToastTone::Ok, None, None, cx);
                });
            }
        })
        .detach();
    }
}

/// Whether deleted files go to the Recycle Bin (Settings → Downloads).
fn to_bin(m: &AppModel) -> bool {
    (m.snap.as_deref()).is_some_and(|s| s.settings.adding.remove_mode == RemoveMode::RecycleBin)
}

/// The toast after removing: how many went with their files (`bin`: into the Recycle Bin) and
/// how many only left the list (Air's files are never deleted, so a mixed list says both).
fn removed_text(deleted: usize, removed: usize, bin: bool) -> Option<String> {
    let with = match (lang(), bin) {
        (Lang::En, false) => format!("Deleted with files: {deleted}"),
        (Lang::Ru, false) => format!("Удалено с файлами: {deleted}"),
        (Lang::PtBr, false) if deleted == 1 => format!("Excluído com os arquivos: {deleted}"),
        (Lang::PtBr, false) => format!("Excluídos com os arquivos: {deleted}"),
        (Lang::En, true) => here(format!("Removed, files in the Recycle Bin: {deleted}")),
        (Lang::Ru, true) => format!("Удалено, файлы в\u{a0}корзине: {deleted}"),
        (Lang::PtBr, true) if deleted == 1 => {
            here(format!("Removido, arquivos na Lixeira: {deleted}"))
        }
        (Lang::PtBr, true) => here(format!("Removidos, arquivos na Lixeira: {deleted}")),
    };
    let only = |first: bool| match (lang(), first) {
        (Lang::En, true) => format!("Removed from the list: {removed}"),
        (Lang::En, false) => format!("removed from the list: {removed}"),
        (Lang::Ru, true) => format!("Убрано из списка: {removed}"),
        (Lang::Ru, false) => format!("убрано из списка: {removed}"),
        (Lang::PtBr, true) if removed == 1 => format!("Removido da lista: {removed}"),
        (Lang::PtBr, true) => format!("Removidos da lista: {removed}"),
        (Lang::PtBr, false) if removed == 1 => format!("removido da lista: {removed}"),
        (Lang::PtBr, false) => format!("removidos da lista: {removed}"),
    };
    match (deleted, removed) {
        (0, 0) => None,
        (_, 0) => Some(with),
        (0, _) => Some(only(true)),
        _ => Some(format!("{with}; {}", only(false))),
    }
}

impl Render for RemoveView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let bin = to_bin(m);
        let hashes = m.removing.clone();
        let list: Vec<_> = m
            .snap
            .as_deref()
            .map(|s| {
                s.torrents
                    .iter()
                    .filter(|t| hashes.as_ref().is_some_and(|h| h.contains(&t.info_hash)))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let open = hashes.is_some() && !list.is_empty();
        let opened = self.focus.sync(open, window, cx);
        // Every opening starts unticked, also one for the same torrents while the last one is
        // still fading out: deleting the files is never carried over.
        if open && (opened || hashes != self.for_hashes) {
            self.for_hashes = hashes;
            self.with_files = false;
        }
        // On its way out it shows the torrents it was asked about, the box as it was ticked.
        let Some((list, at)) = self.shown.tick(open.then_some(list), window, cx) else {
            self.for_hashes = None;
            return div().into_any_element();
        };

        let air = list.iter().all(|t| t.kind == Kind::Air);
        let one = (list.len() == 1).then(|| &list[0]);
        let name = match one {
            Some(t) => match lang() {
                Lang::En | Lang::PtBr => format!("“{}”", t.name),
                Lang::Ru => format!("«{}»", t.name),
            },
            None => count(
                list.len() as u64,
                ["torrent", "torrents"],
                ["раздачу", "раздачи", "раздач"],
            ),
        };
        let with_files = self.with_files;
        let title = match (lang(), air, with_files) {
            (Lang::En, true, _) => format!("Stop seeding {name} through the VPN?"),
            (Lang::Ru, true, _) => format!("Убрать {name} из раздачи через VPN?"),
            (Lang::PtBr, true, _) => format!("Parar de semear {name} pela VPN?"),
            (Lang::En, false, true) => format!("Delete {name} and the downloaded files?"),
            (Lang::Ru, false, true) => format!("Удалить {name} вместе с файлами?"),
            (Lang::PtBr, false, true) => format!("Excluir {name} e os arquivos baixados?"),
            (Lang::En, false, false) => format!("Remove {name} from the list?"),
            (Lang::Ru, false, false) => format!("Убрать {name} из списка?"),
            (Lang::PtBr, false, false) => format!("Remover {name} da lista?"),
        };
        let intake_bytes: u64 = list
            .iter()
            .filter(|t| t.kind == Kind::Intake)
            .map(|t| t.progress_bytes)
            .sum();
        let size = bytes(intake_bytes);

        // The title already names a lone torrent: no line under it repeats the name.
        let mut body = div().flex().flex_col();
        // `.dlg-p`
        let para = div().mt(px(6.)).mb(px(14.)).text_color(p.text_2);
        if air {
            let folder = one.map(|t| t.folder.clone());
            let text = match (lang(), &folder) {
                (Lang::En, Some(_)) => "Seeding stops. The files in ",
                (Lang::Ru, Some(_)) => "Раздача остановится. Файлы в ",
                (Lang::PtBr, Some(_)) => "A semeadura para. Os arquivos em ",
                (Lang::En, None) => "Seeding stops. The files",
                (Lang::Ru, None) => "Раздачи остановятся. Файлы",
                (Lang::PtBr, None) => "A semeadura para. Os arquivos",
            };
            let rest = L(
                " stay where they are — BoltTorrent never deletes them. Its upload count is lost.",
                " останутся на месте — BoltTorrent их никогда не удаляет. Счётчик отданного пропадёт.",
            );
            let folder = folder.unwrap_or_default();
            let parts = [
                (text, None),
                (folder.as_str(), Some((p.text, FontWeight::SEMIBOLD))),
                (rest, None),
            ];
            body = body.child(para.child(rich(&parts, p.text_2)));
        } else {
            // In the number and the state of what is removed: a lone finished torrent is a
            // seed, a lone unfinished one a download, and only a running one "stops".
            let what = match one {
                None => L(
                    "They stop and leave the list.",
                    "Они остановятся и пропадут из списка.",
                ),
                Some(t) => match (t.finished, t.state) {
                    (true, StateName::Seeding) => L(
                        "It stops seeding and leaves the list.",
                        "Раздача остановится и пропадёт из списка.",
                    ),
                    (true, _) => L("It leaves the list.", "Раздача пропадёт из списка."),
                    (false, StateName::Downloading) => L(
                        "The download stops and leaves the list.",
                        "Загрузка остановится и пропадёт из списка.",
                    ),
                    (false, _) => L(
                        "The download leaves the list.",
                        "Загрузка пропадёт из списка.",
                    ),
                },
            };
            let files = match (lang(), one.is_some_and(|t| t.finished)) {
                (Lang::En, true) => {
                    format!("Its files ({size}) stay on disk unless you tick the box below.")
                }
                (Lang::Ru, true) => {
                    format!("Её файлы ({size}) останутся на диске, если не отметить ниже.")
                }
                (Lang::PtBr, true) => {
                    format!("Os arquivos dele ({size}) ficam no disco, a menos que você marque a caixa abaixo.")
                }
                (Lang::En, false) => format!(
                    "What's already downloaded ({size}) stays on disk unless you tick the box below."
                ),
                (Lang::Ru, false) => {
                    format!("Уже скачанное ({size}) останется на диске, если не отметить ниже.")
                }
                (Lang::PtBr, false) => format!(
                    "O que já foi baixado ({size}) fica no disco, a menos que você marque a caixa abaixo."
                ),
            };
            let mut text = format!("{what} {files}");
            if list.iter().any(|t| t.kind == Kind::Air) {
                text.push_str(L(
                    " The files seeded through the VPN are never deleted.",
                    " Файлы, которые раздаются через VPN, не удаляются никогда.",
                ));
            }
            let label = match (lang(), bin) {
                (Lang::En, false) => here(format!(
                    "Also delete the downloaded files ({size}) — they skip the Recycle Bin and can't be restored"
                )),
                (Lang::Ru, false) => format!(
                    "Удалить и скачанные файлы ({size}) — без корзины, вернуть будет нельзя"
                ),
                (Lang::PtBr, false) => here(format!(
                    "Excluir também os arquivos baixados ({size}) — eles não vão para a Lixeira e não podem ser restaurados"
                )),
                (Lang::En, true) => {
                    here(format!("Also move the downloaded files ({size}) to the Recycle Bin"))
                }
                (Lang::Ru, true) => format!("Убрать и скачанные файлы ({size}) в\u{a0}корзину"),
                (Lang::PtBr, true) => here(format!(
                    "Mover também os arquivos baixados ({size}) para a Lixeira"
                )),
            };
            // Red is for what cannot be taken back.
            let for_good = with_files && !bin;
            body = body.child(para.child(text)).child(
                div()
                    .when(for_good, |d| {
                        d.px(px(10.))
                            .py(px(8.))
                            .rounded(theme::r(8.))
                            .bg(p.red.opacity(0.08))
                            .border_1()
                            .border_color(p.red.opacity(0.28))
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        check("rm-files", with_files, false, label, &p)
                            .flex_1()
                            .min_w_0()
                            .text_color(if for_good { p.red } else { p.text })
                            .font_weight(FontWeight::SEMIBOLD)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.with_files = !this.with_files;
                                cx.notify();
                            })),
                    )
                    .when(for_good, |d| {
                        d.child(
                            crate::theme::svg_icon("triangle-alert", 16., p.red).flex_shrink_0(),
                        )
                    }),
            );
        }

        let footer = vec![
            btn(
                "rm-cancel",
                Btn::Ghost,
                Size::Md,
                None,
                L("Cancel", "Отмена"),
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element(),
            btn(
                "rm-go",
                // Removing takes something away, so it never wears the positive colour; deleting
                // the files, which cannot be undone, is the solid red.
                if with_files && !bin {
                    Btn::Danger
                } else {
                    Btn::Caution
                },
                Size::Md,
                Some(glyph::DELETE),
                if with_files {
                    L("Delete with files", "Удалить с файлами")
                } else {
                    L("Remove", "Убрать")
                },
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, _, cx| this.remove(cx)))
            .into_any_element(),
        ];

        question(
            Frame {
                id: "remove",
                width: 500.,
                title: title.into(),
                sub: None,
                body: body.into_any_element(),
                footer: Some(footer),
                at,
                body_scrolls: false,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| this.close(window, cx)),
            Rc::new(|this: &mut Self, _, cx| this.remove(cx)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mixed_list_says_what_lost_its_files_and_what_only_left() {
        let _g = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set_lang(Lang::Ru);
        assert_eq!(removed_text(0, 0, false), None);
        assert_eq!(removed_text(2, 0, false).unwrap(), "Удалено с файлами: 2");
        assert_eq!(removed_text(0, 3, true).unwrap(), "Убрано из списка: 3");
        // Two Intake downloads with their files and an Air torrent, whose files stay.
        assert_eq!(
            removed_text(2, 1, false).unwrap(),
            "Удалено с файлами: 2; убрано из списка: 1"
        );
        // «В корзину» of Settings: not "deleted", the files can be put back.
        assert_eq!(removed_text(2, 0, true).unwrap(), "Удалено, файлы в\u{a0}корзине: 2");
        crate::i18n::set_lang(Lang::En);
    }
}
