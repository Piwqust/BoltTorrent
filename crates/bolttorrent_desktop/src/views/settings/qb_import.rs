//! «Загрузки» → «Переход с qBittorrent»: the torrents of a qBittorrent on this computer come
//! over to Intake with their folders, trackers, categories, counters and limits
//! (`bolttorrent_services::qb_import`). Shown only where there is such a list. Started or
//! stopped is asked by the two buttons, because Intake's network may be another one than
//! qBittorrent's was.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AsyncApp, Context, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, div, px,
};

use super::{SettingsView, tr, ui};
use crate::{
    api::{QbImported, QbLook},
    i18n::{L, count},
    model::{QB_ROW, SettingsSection, ToastTone},
    theme::Palette,
};

/// How often the row looks again whether qBittorrent was closed, and how far the import is.
const LOOK_EVERY: Duration = Duration::from_secs(3);
const PROGRESS_EVERY: Duration = Duration::from_millis(400);

#[derive(Default)]
pub struct Page {
    look: Option<QbLook>,
    busy: bool,
    /// Torrents done and all of them, while the import runs.
    progress: Option<(usize, usize)>,
    /// The last import of this window; the row stays to say how it went.
    done: Option<QbImported>,
}

fn torrents(n: usize) -> String {
    count(
        n as u64,
        ["torrent", "torrents"],
        ["раздача", "раздачи", "раздач"],
    )
}

/// How the import went, in one line.
fn outcome(r: &QbImported) -> String {
    let mut parts = vec![tr(
        format!("Brought over: {}", torrents(r.added)),
        format!("Перенесено: {}", torrents(r.added)),
        format!("Importados: {}", torrents(r.added)),
    )];
    if r.without_files > 0 {
        parts.push(tr(
            format!("{} without their files on the disk, stopped", r.without_files),
            format!("без файлов на\u{a0}диске: {}, они остановлены", r.without_files),
            if r.without_files == 1 {
                "1 sem arquivos no disco, parado".to_owned()
            } else {
                format!("{} sem arquivos no disco, parados", r.without_files)
            },
        ));
    }
    if r.already > 0 {
        parts.push(tr(
            format!("{} were here already", r.already),
            format!("уже были в\u{a0}списке: {}", r.already),
            if r.already == 1 {
                "1 já estava aqui".to_owned()
            } else {
                format!("{} já estavam aqui", r.already)
            },
        ));
    }
    if !r.failed.is_empty() {
        parts.push(tr(
            format!("{} left out, the reasons are in the log", r.failed.len()),
            format!("не\u{a0}перенесено: {}, причины в\u{a0}журнале", r.failed.len()),
            if r.failed.len() == 1 {
                "1 ficou de fora; o motivo está no registro".to_owned()
            } else {
                format!("{} ficaram de fora; os motivos estão no registro", r.failed.len())
            },
        ));
    }
    parts.join("; ")
}

impl SettingsView {
    /// «Загрузки» opens: looks for qBittorrent's list, then again every few seconds, so the
    /// row notices that qBittorrent was closed.
    pub(super) fn qb_enter(&mut self, cx: &mut Context<Self>) {
        let gen_ = self.load_gen;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let call = this.update(cx, |this, cx| {
                    let open = this.load_gen == gen_
                        && this.shown == Some(SettingsSection::Downloads)
                        && this.model.read(cx).settings_open;
                    open.then(|| this.model.read(cx).backend().qb_look())
                });
                let Ok(Some(call)) = call else { break };
                // A list that cannot be read is no list: the row is not shown.
                let look = call.await.unwrap_or_default();
                let _ = this.update(cx, |this, cx| {
                    let look = Some(look);
                    if this.qb.look != look {
                        this.qb.look = look;
                        cx.notify();
                    }
                });
                cx.background_executor().timer(LOOK_EVERY).await;
            }
        })
        .detach();
    }

    fn qb_start(&mut self, stopped: bool, cx: &mut Context<Self>) {
        if self.qb.busy {
            return;
        }
        self.qb.busy = true;
        self.qb.done = None;
        let backend = self.model.read(cx).backend();
        let call = backend.qb_import(stopped);
        let import = self.model.update(cx, |m, cx| {
            m.act(
                L(
                    "Couldn't bring the torrents over",
                    "Не удалось перенести раздачи",
                ),
                call,
                cx,
            )
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let result = import.await;
            let look = backend.qb_look().await.ok();
            let _ = this.update(cx, |this, cx| {
                this.qb.busy = false;
                this.qb.progress = None;
                if look.is_some() {
                    this.qb.look = look;
                }
                if let Some(r) = &result {
                    // The window may show another page by now: the toast says it everywhere.
                    let (text, tone) = (outcome(r), ToastTone::Info);
                    this.model
                        .update(cx, |m, cx| m.toast(text, tone, Some(10), None, cx));
                }
                this.qb.done = result;
                cx.notify();
            });
        })
        .detach();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(PROGRESS_EVERY).await;
                let busy = this.update(cx, |this, cx| {
                    if this.qb.busy {
                        this.qb.progress = this.model.read(cx).backend().qb_progress();
                        cx.notify();
                    }
                    this.qb.busy
                });
                if !busy.unwrap_or(false) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// The group, or None while there is nothing to bring over.
    pub(super) fn qb_group(&mut self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let look = self.qb.look.clone().unwrap_or_default();
        let ordinary = self.engine(cx).is_some_and(|s| s.intake_adapter.is_none());
        let (busy, done) = (self.qb.busy, self.qb.done.as_ref());
        if look.fresh == 0 && !look.database && !busy && done.is_none() {
            return None;
        }
        let title = L("Torrents of qBittorrent", "Раздачи из\u{a0}qBittorrent");
        let mut row = ui::Row::new(QB_ROW, title).keywords(
            "qbittorrent import move migrate bring transfer импорт перенос перенести переход мигрировать раздачи список",
        );
        if busy {
            let at = match self.qb.progress {
                Some((i, all)) if all > 0 => tr(
                    format!("Bringing them over: {i} of {all}…"),
                    format!("Переношу: {i} из\u{a0}{all}…"),
                    format!("Importando: {i} de {all}…"),
                ),
                _ => L("Reading the list…", "Читаю список…").to_owned(),
            };
            row = row.hint(at);
        } else if look.database {
            row = row.warn(Some(L(
                "Its list is in a database, which BoltTorrent can't read. In qBittorrent choose Options → Advanced → Resume data storage type → Fastresume files, restart it and close it.",
                "Список хранится в\u{a0}базе данных, её BoltTorrent не\u{a0}читает. В\u{a0}qBittorrent выберите Настройки → Расширенные → «Тип хранилища данных возобновления» → «Файлы быстрого возобновления», перезапустите его и\u{a0}закройте",
            )));
        } else if look.fresh == 0 {
            row = row.hint(done.map(outcome).unwrap_or_default());
        } else {
            let found = match done {
                Some(r) => tr(
                    format!("{}. Not here yet: {}.", outcome(r), torrents(look.fresh)),
                    format!("{}. Ещё не\u{a0}здесь: {}", outcome(r), torrents(look.fresh)),
                    format!("{}. Ainda não importados: {}.", outcome(r), torrents(look.fresh)),
                ),
                None => tr(
                    format!(
                        "Found {} that are not here. They go on here from the same folders, with their trackers, categories, limits and counters. Nothing changes in qBittorrent; don't run the same torrents in both programs.",
                        torrents(look.fresh)
                    ),
                    format!(
                        "Нашлось: {}. Они продолжатся здесь из\u{a0}тех\u{a0}же папок, со\u{a0}своими трекерами, категориями, лимитами и\u{a0}счётчиками. В\u{a0}qBittorrent ничего не\u{a0}изменится; не\u{a0}держите одни и\u{a0}те\u{a0}же раздачи запущенными в\u{a0}обеих программах",
                        torrents(look.fresh)
                    ),
                    format!(
                        "Encontrados {} que ainda não estão aqui. Eles continuarão nas mesmas pastas, com seus trackers, categorias, limites e contadores. Nada muda no qBittorrent; não execute os mesmos torrents nos dois programas.",
                        torrents(look.fresh)
                    ),
                ),
            };
            // Closing it comes first; then, whose network the torrents would go on in.
            let warn = if look.open {
                Some(
                    L(
                        "Close qBittorrent first (its tray icon → Exit): it saves its list when it quits.",
                        "Сначала закройте qBittorrent (значок в\u{a0}трее → «Выход»): он сохраняет список при выходе",
                    )
                    .to_owned(),
                )
            } else {
                look.bound.as_ref().filter(|_| ordinary).map(|name| {
                    tr(
                        format!(
                            "Found {}. qBittorrent worked only through {name}, and BoltTorrent goes through your ordinary network. Choose the adapter in Network first, or bring them over stopped.",
                            torrents(look.fresh)
                        ),
                        format!(
                            "Нашлось: {}. qBittorrent работал только через {name}, а\u{a0}BoltTorrent ходит через обычную сеть. Сначала выберите этот адаптер в\u{a0}разделе «Сеть» или перенесите раздачи остановленными",
                            torrents(look.fresh)
                        ),
                        format!(
                            "Encontrados {}. O qBittorrent usava apenas {name}, enquanto o BoltTorrent usa sua rede normal. Escolha o adaptador em Rede primeiro ou importe-os parados.",
                            torrents(look.fresh)
                        ),
                    )
                })
            };
            row = row.hint(found).warn(warn);
            let ready = !look.open;
            let mut go = ui::button_if(
                "set-qb-go",
                Some("download"),
                L("Bring over", "Перенести"),
                ready,
                p,
            );
            let mut go_stopped = ui::button_if(
                "set-qb-go-stopped",
                None,
                L("Bring over stopped", "Перенести остановленными"),
                ready,
                p,
            );
            if ready {
                go = go.on_click(cx.listener(|this, _, _, cx| this.qb_start(false, cx)));
                go_stopped =
                    go_stopped.on_click(cx.listener(|this, _, _, cx| this.qb_start(true, cx)));
            }
            row = row.wide().control(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(go)
                    .child(go_stopped),
            );
        }
        Some(
            ui::Group::new(L("Moving from qBittorrent", "Переход с\u{a0}qBittorrent"))
                .icon("log-in")
                .about(L(
                    "Its list continues here, from the same folders",
                    "Его список продолжится здесь, из\u{a0}тех\u{a0}же папок",
                ))
                .row(row)
                .build(p)
                .into_any_element(),
        )
    }
}
