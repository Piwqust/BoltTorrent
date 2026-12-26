//! «Общие» → «Перенос и копия»: the torrents of a qBittorrent on this computer come
//! over to Intake with their folders, trackers, categories, counters and limits
//! (`bolttorrent_services::qb_import`). Shown only where there is such a list. Started or
//! stopped is asked by the two buttons, because Intake's network may be another one than
//! qBittorrent's was. Torrents that came over without their files are listed under the row,
//! each with the way to the folder they are in now (issue #14).
//!
//! A torrent on "Default" there follows Settings here (issue #67). Where qBittorrent's global share
//! limits are others than the ones of Settings, a tick over the buttons takes them over, with both
//! named. It is a tick and no switch: nothing changes before a button is pressed.

use std::{collections::BTreeSet, time::Duration};

use gpui_kit::{
    AnyElement, AsyncApp, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, div, px,
};

use super::{
    SettingsView,
    category_rules::{action_word, ratio_shown},
    defaults, ui,
};
use crate::theme::{KeyStop as _, Words as _};
use crate::{
    api::{GlobalLimits, QbImported, QbLook, QbLost, QbTake},
    i18n::{L, Lf, count},
    model::{QB_ROW, SettingsSection, ToastTone},
    theme::{self, Palette},
    views::dialogs::use_folder,
};

/// Torrents without their files listed under the row, at most.
const LOST_SHOWN: usize = 8;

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
    /// The tick of its share limits as it was pressed; None: as `takes_limits` says.
    limits: Option<bool>,
}

/// What would change in Settings (`ours`) with qBittorrent's global share limits: a line for each,
/// both values named. `theirs`: as they come over (`GlobalLimits::beside`); `removed`: qBittorrent
/// removes torrents at the limit, which does not.
fn limits_apart(theirs: GlobalLimits, ours: GlobalLimits, removed: bool) -> Vec<String> {
    let none = || L("none", "нет").to_owned();
    let ratio = |r: Option<f32>| r.map_or_else(none, |r| format!("{}×", ratio_shown(r)));
    let time = |m: Option<u32>| m.map_or_else(none, |m| crate::format::duration(u64::from(m) * 60));
    let mut out = Vec::new();
    if theirs.ratio != ours.ratio {
        out.push(Lf!(
            "Ratio limit: {theirs} in qBittorrent, {ours} here",
            "Предел рейтинга: в\u{a0}qBittorrent {theirs}, здесь {ours}",
            theirs = ratio(theirs.ratio),
            ours = ratio(ours.ratio),
        ));
    }
    if theirs.seed_mins != ours.seed_mins {
        out.push(Lf!(
            "Seeding time limit: {theirs} in qBittorrent, {ours} here",
            "Предел времени раздачи: в\u{a0}qBittorrent {theirs}, здесь {ours}",
            theirs = time(theirs.seed_mins),
            ours = time(ours.seed_mins),
        ));
    }
    if theirs.inactive_mins != ours.inactive_mins {
        out.push(Lf!(
            "Inactive seeding time limit: {theirs} in qBittorrent, {ours} here",
            "Предел раздачи без отдачи: в\u{a0}qBittorrent {theirs}, здесь {ours}",
            theirs = time(theirs.inactive_mins),
            ours = time(ours.inactive_mins),
        ));
    }
    if theirs.action != ours.action {
        let ours = action_word(ours.action).to_lowercase();
        out.push(if removed {
            Lf!(
                "When a limit is reached: {ours} here. qBittorrent removes the torrent, and that would become “stop”",
                "Когда предел достигнут: здесь {ours}. qBittorrent удаляет раздачу, а\u{a0}вместо этого она будет останавливаться",
            )
        } else {
            Lf!(
                "When a limit is reached: {theirs} in qBittorrent, {ours} here",
                "Когда предел достигнут: в\u{a0}qBittorrent {theirs}, здесь {ours}",
                theirs = action_word(theirs.action).to_lowercase(),
            )
        });
    }
    if theirs.match_all != ours.match_all {
        out.push(if theirs.match_all {
            L(
                "Limits that must be reached: all in qBittorrent, any one here",
                "Какие пределы нужны: в\u{a0}qBittorrent все, здесь любой",
            )
            .to_owned()
        } else {
            L(
                "Limits that must be reached: any one in qBittorrent, all here",
                "Какие пределы нужны: в\u{a0}qBittorrent любой, здесь все",
            )
            .to_owned()
        });
    }
    out
}

fn torrents(n: usize) -> String {
    count(
        n as u64,
        ["torrent", "torrents"],
        ["раздача", "раздачи", "раздач"],
    )
}

/// Keep the toast short. The log names every affected category.
fn category_names(names: &BTreeSet<String>) -> String {
    let mut list = names
        .iter()
        .take(3)
        .map(|name| Lf!("“{name}”", "«{name}»"))
        .collect::<Vec<_>>()
        .join(crate::i18n::comma());
    if names.len() > 3 {
        let more = names.len() - 3;
        list.push_str(&Lf!(" and {more} more", " и ещё {more}"));
    }
    if names.len() == 1 {
        Lf!("category {list}", "категории {list}")
    } else {
        Lf!("categories {list}", "категорий {list}")
    }
}

/// How the import went, in one line.
fn outcome(r: &QbImported) -> String {
    let mut parts = vec![Lf!(
        "Brought over: {torrents}",
        "Перенесено: {torrents}",
        torrents = torrents(r.added),
    )];
    let lost = r.lost.len();
    if lost > 0 {
        parts.push(Lf!(
            "{lost} without their files on the disk, stopped",
            "без файлов на\u{a0}диске: {lost}, они остановлены",
        ));
    }
    if r.already > 0 {
        parts.push(Lf!(
            "{already} were here already",
            "уже были в\u{a0}списке: {already}",
            already = r.already,
        ));
    }
    if !r.failed.is_empty() {
        parts.push(Lf!(
            "{failed} left out, the reasons are in the log",
            "не\u{a0}перенесено: {failed}, причины в\u{a0}журнале",
            failed = r.failed.len(),
        ));
    }
    if r.kept_manual > 0 {
        parts.push(Lf!(
            "{kept_manual} keep their own folder instead of the category's",
            "со\u{a0}своей папкой вместо папки категории: {kept_manual}",
            kept_manual = r.kept_manual,
        ));
    }
    if r.limits_taken {
        parts.push(L(
            "Settings have its share limits now",
            "его пределы раздачи теперь в\u{a0}настройках",
        )
        .to_owned());
    }
    // Issue #27: nothing is removed by surprise after the move.
    if r.stopped_removals > 0 {
        parts.push(Lf!(
            "{n} past the share limit here, stopped instead of being removed",
            "уже за\u{a0}здешним пределом раздачи: {n}, они остановлены, а\u{a0}не\u{a0}удалены",
            n = r.stopped_removals,
        ));
    }
    if !r.stopped_category_removals.is_empty() {
        let names = category_names(&r.stopped_category_removals);
        parts.push(Lf!(
            "for {names}, downloads stop at the share limit instead of being removed",
            "для {names} загрузки на\u{a0}пределе раздачи останавливаются, а\u{a0}не\u{a0}удаляются",
        ));
    }
    if !r.skipped_category_download_paths.is_empty() {
        let names = category_names(&r.skipped_category_download_paths);
        parts.push(Lf!(
            "incomplete download folder settings were not imported for {names}",
            "для {names} не перенесены настройки папки незавершённых загрузок",
        ));
    }
    parts.join("; ")
}

impl Page {
    /// It is known whether there is anything to bring over.
    pub(super) fn settled(&self) -> bool {
        self.look.is_some()
    }
}

impl SettingsView {
    /// «Общие» opens: looks for qBittorrent's list, then again every few seconds, so the
    /// row notices that qBittorrent was closed.
    pub(super) fn qb_enter(&mut self, cx: &mut Context<Self>) {
        let gen_ = self.load_gen;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let call = this.update(cx, |this, cx| {
                    let open = this.load_gen == gen_
                        && this.shown == Some(SettingsSection::General)
                        && this.model.read(cx).settings_open;
                    open.then(|| this.model.read(cx).backend().backup().qb_look())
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

    /// Asks once whether there is such a list, for a search and «Изменено вами».
    pub(super) fn qb_ask(&mut self, cx: &mut Context<Self>) {
        if self.qb.look.is_some() {
            return;
        }
        let call = self.model.read(cx).backend().backup().qb_look();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let look = call.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.qb.look.get_or_insert(look);
                cx.notify();
            });
        })
        .detach();
    }

    /// qBittorrent's global share limits as they would be in Settings, and what they would change
    /// there; None where they change nothing.
    fn qb_limits(&self, cx: &Context<Self>) -> Option<(GlobalLimits, Vec<String>)> {
        let theirs = self.qb.look.as_ref()?.limits?;
        let ours = self.engine(cx)?.share_globals();
        let new = theirs.beside(ours.action);
        let apart = limits_apart(new, ours, theirs.action.removes());
        (!apart.is_empty()).then_some((new, apart))
    }

    /// Whether the tick of the share limits is on. Until it is pressed: where the limits of Settings
    /// are still the ones of a new install, so nobody chose them, and the torrents go on by the
    /// limits they had. Limits set here are not replaced unless asked for.
    fn takes_limits(&self, cx: &Context<Self>) -> bool {
        self.qb.limits.unwrap_or_else(|| {
            let as_installed = GlobalLimits::of(defaults::engine());
            self.engine(cx).is_some_and(|s| s.share_globals() == as_installed)
        })
    }

    fn qb_start(&mut self, stopped: bool, cx: &mut Context<Self>) {
        let limits = self.qb_limits(cx).filter(|_| self.takes_limits(cx)).map(|(new, _)| new);
        let Some(new) = limits else {
            return self.qb_go(QbTake { stopped, limits: false }, cx);
        };
        let Some(next) = self.share_try(cx, |t| {
            (t.ratio, t.seed_time_mins) = (new.ratio, new.seed_mins);
            t.share.inactive_mins = new.inactive_mins;
            t.share.action = new.action;
            t.share.match_all = new.match_all;
        }) else {
            return;
        };
        // They hold for the downloads that are here already too.
        self.ask_removals(next, cx, move |this, cx| {
            this.qb_go(QbTake { stopped, limits: true }, cx)
        });
    }

    fn qb_go(&mut self, take: QbTake, cx: &mut Context<Self>) {
        if self.qb.busy {
            return;
        }
        self.qb.busy = true;
        self.qb.done = None;
        let backend = self.model.read(cx).backend();
        let call = backend.backup().qb_import(take);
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
            let look = backend.backup().qb_look().await.ok();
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
                        this.qb.progress = this.model.read(cx).backend().backup().qb_progress();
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

    /// The row, or None while there is nothing to bring over.
    pub(super) fn qb_row(&mut self, p: &Palette, cx: &mut Context<Self>) -> Option<ui::Row> {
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
                Some((i, all)) if all > 0 => Lf!(
                    "Bringing them over: {i} of {all}…",
                    "Переношу: {i} из\u{a0}{all}…",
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
                Some(r) => Lf!(
                    "{outcome}. Not here yet: {torrents}.",
                    "{outcome}. Ещё не\u{a0}здесь: {torrents}",
                    outcome = outcome(r),
                    torrents = torrents(look.fresh),
                ),
                None => Lf!(
                    "Found {torrents} that are not here. They go on here from the same folders, with their trackers, category names, torrent limits and counters. Nothing changes in qBittorrent. Don't run the same torrents in both programs.",
                    "Нашлось: {torrents}. Раздачи продолжатся из\u{a0}тех\u{a0}же папок. Сохранятся трекеры, названия категорий, пределы отдельных раздач и\u{a0}счётчики. В\u{a0}qBittorrent ничего не\u{a0}изменится. Не\u{a0}запускайте одни и\u{a0}те\u{a0}же раздачи в\u{a0}обеих программах",
                    torrents = torrents(look.fresh),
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
                    Lf!(
                        "Found {torrents}. qBittorrent worked only through {name}, and BoltTorrent goes through your ordinary network. Choose the adapter in Network first, or bring them over stopped.",
                        "Нашлось: {torrents}. qBittorrent работал только через {name}, а\u{a0}BoltTorrent ходит через обычную сеть. Сначала выберите этот адаптер в\u{a0}разделе «Сеть» или перенесите раздачи остановленными",
                        torrents = torrents(look.fresh),
                    )
                })
            };
            row = row.hint(found).warn(warn).below_all(self.qb_limits_tick(p, cx));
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
            let through = look.bound.is_some() && ordinary && !look.open;
            let adapter = through.then(|| {
                ui::button("set-qb-adapter", None, L("Choose the adapter", "Выбрать адаптер"), p).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.lead_to(SettingsSection::Network, "set-in-adapter", window, cx)
                    }),
                )
            });
            row = row.wide().control(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .children(adapter)
                    .child(go)
                    .child(go_stopped),
            );
        }
        let lost = done.map(|d| self.still_lost(&d.lost, cx)).unwrap_or_default();
        if !busy && !lost.is_empty() {
            let limits = (look.fresh > 0 && !look.database).then(|| self.qb_limits_tick(p, cx)).flatten();
            row = row.below(div().col().child(self.qb_lost(&lost, p, cx)).children(limits));
        }
        Some(row)
    }

    /// The tick that takes qBittorrent's global share limits into Settings, where they differ.
    fn qb_limits_tick(&self, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, apart) = self.qb_limits(cx)?;
        let on = self.takes_limits(cx);
        let then = if on {
            L(
                "They will hold for every torrent without limits of its own, those already here too.",
                "Они будут действовать для всех раздач без своих пределов, и\u{a0}для тех, что уже здесь.",
            )
        } else {
            L(
                "Settings stay as they are, and the torrents that have no limits of their own in qBittorrent follow them.",
                "Настройки останутся прежними, и\u{a0}раздачи, у\u{a0}которых в\u{a0}qBittorrent нет своих пределов, будут следовать им.",
            )
        };
        let lines = apart.into_iter().map(|line| div().text_color(p.text_2).child(line));
        let tick = div()
            .id("set-qb-limits")
            .debug_selector(|| "set-qb-limits".into())
            .mt(px(10.))
            .flex()
            .items_start()
            .gap(px(10.))
            .cursor_pointer()
            .key_stop()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.qb.limits = Some(!on);
                cx.notify();
            }))
            .child(ui::check_square(on, p))
            .child(
                div()
                    .rest()
                    .col()
                    .gap(px(2.))
                    .text(12., 16.)
                    .child(
                        div()
                            .text(13.5, 18.)
                            .text_color(p.text)
                            .child(L(
                                "Take qBittorrent's share limits into Settings",
                                "Взять пределы раздачи из\u{a0}qBittorrent в\u{a0}настройки",
                            )),
                    )
                    .children(lines)
                    .child(div().text_color(p.text_3).child(then)),
            );
        Some(tick.into_any_element())
    }

    /// The torrents of the last import that still have their files where qBittorrent had them
    /// not: one pointed at another folder since is done with.
    fn still_lost(&self, lost: &[QbLost], cx: &Context<Self>) -> Vec<QbLost> {
        let m = self.model.read(cx);
        lost.iter()
            .filter(|l| {
                m.torrent(&l.info_hash)
                    .is_some_and(|t| t.folder == l.folder.display().to_string())
            })
            .cloned()
            .collect()
    }

    /// Each torrent that came over without its files: where they were, and the ways to the
    /// folder they are in now. The one folder beside that holds them all is only offered: the
    /// question after it says what is there, and its files are read and checked first.
    fn qb_lost(&self, lost: &[QbLost], p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div().mt(px(8.)).col().gap(px(10.));
        for (i, l) in lost.iter().take(LOST_SHOWN).enumerate() {
            let folder = l.folder.display().to_string();
            let mut where_ = Lf!("Not in {folder}", "Нет в\u{a0}{folder}");
            let mut buttons = div().flex().flex_wrap().gap(px(8.));
            if let Some(beside) = &l.beside {
                let name = match beside.file_name() {
                    Some(name) => name.to_string_lossy().into_owned(),
                    None => beside.display().to_string(),
                };
                where_.push_str(&Lf!(
                    ". Files of the same names and sizes are in {beside}",
                    ". Файлы с\u{a0}теми\u{a0}же именами и\u{a0}размерами есть в\u{a0}{beside}",
                    beside = beside.display(),
                ));
                let (h, dir) = (l.info_hash.clone(), beside.display().to_string());
                buttons = buttons.child(
                    ui::button(
                        format!("set-qb-beside-{i}"),
                        Some("folder-search"),
                        Lf!("Use “{name}”…", "Взять «{name}»…"),
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        use_folder::ask_about(this.model.clone(), h.clone(), dir.clone(), cx);
                    })),
                );
            }
            let h = l.info_hash.clone();
            buttons = buttons.child(
                ui::button(format!("set-qb-use-{i}"), Some("folder-open"), use_folder::label(), p)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        use_folder::use_folder_dialog(this.model.clone(), vec![h.clone()], cx);
                    })),
            );
            list = list.child(
                div()
                    .col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(theme::fs(12.5))
                            .text_color(p.text)
                            .child(l.name.clone()),
                    )
                    .child(
                        div()
                            .text(12., 16.)
                            .text_color(p.text_3)
                            .child(where_),
                    )
                    .child(buttons),
            );
        }
        if lost.len() > LOST_SHOWN {
            let more = lost.len() - LOST_SHOWN;
            list = list.child(
                div()
                    .text_size(theme::fs(12.))
                    .text_color(p.text_3)
                    .child(Lf!(
                        "And {more} more: their menus have “Use existing folder…”.",
                        "И\u{a0}ещё {more}: в\u{a0}их меню есть «Указать папку с\u{a0}файлами…»",
                    )),
            );
        }
        list.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::ShareAction,
        i18n::{Lang, set_lang},
    };

    /// Issue #67: each limit that would change in Settings is named with both values, and no other.
    #[test]
    fn the_limits_that_differ_are_named_with_both_values() {
        let _g = crate::i18n::own_lang();
        set_lang(Lang::En);
        let ours = GlobalLimits { ratio: Some(2.), ..GlobalLimits::default() };
        assert!(limits_apart(ours, ours, false).is_empty());
        let theirs = GlobalLimits { action: ShareAction::SuperSeed, ..GlobalLimits::default() };
        assert_eq!(
            limits_apart(theirs, ours, false),
            [
                "Ratio limit: none in qBittorrent, 2.0× here",
                "When a limit is reached: super seed in qBittorrent, stop here",
            ]
        );
        let all = GlobalLimits {
            ratio: Some(1.25),
            seed_mins: Some(10_080),
            inactive_mins: Some(30),
            action: ShareAction::Stop,
            match_all: true,
        };
        assert_eq!(limits_apart(all, ours, false).len(), 4);
        // It removes there, which does not come over.
        let here = GlobalLimits { action: ShareAction::SuperSeed, ..all };
        let said = limits_apart(all, here, true);
        assert!(said.len() == 1 && said[0].contains("would become “stop”"), "{said:?}");
        set_lang(Lang::Ru);
        let said = limits_apart(all, ours, false);
        assert_eq!(said[0], "Предел рейтинга: в\u{a0}qBittorrent 1,25×, здесь 2,0×");
        assert!(said[1].ends_with("7\u{a0}дн, здесь нет"), "{said:?}");
        set_lang(Lang::En);
    }

    #[test]
    fn the_summary_names_only_the_rules_left_behind_in_both_languages() {
        let mut done = QbImported {
            added: 2,
            ..QbImported::default()
        };
        let en = outcome(&done);
        assert!(!en.contains("not imported") && !en.contains("stop"));
        done.stopped_category_removals.insert("TV".into());
        let en = outcome(&done);
        assert!(en.contains("for category “TV”, downloads stop at the share limit instead of being removed"));
        assert!(!en.contains("folder"));
        done.kept_manual = 2;
        assert!(outcome(&done).contains("2 keep their own folder instead of the category's"));
        set_lang(Lang::Ru);
        let ru = outcome(&done);
        assert!(ru.contains("для категории «TV» загрузки на\u{a0}пределе раздачи останавливаются"), "{ru}");
        assert!(ru.contains("со\u{a0}своей папкой вместо папки категории: 2"));
        done.stopped_category_removals.clear();
        done.kept_manual = 0;
        done.skipped_category_download_paths = ["A", "B", "C", "D"].map(String::from).into();
        let ru = outcome(&done);
        assert!(ru.contains("для категорий «A», «B», «C» и ещё 1"));
        assert!(ru.contains("папки незавершённых загрузок") && !ru.contains("пределе"));
    }
}
