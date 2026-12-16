//! The torrent commands, for every view that offers them: Tablo's list and its bulk bar, the
//! Classic table, Classic's menu bar, the palette and the keyboard run the same engine calls
//! here, so a fix in one reaches all of them.
//!
//! A command works on its targets: the rows picked with Ctrl or Shift when the row it was asked
//! for is one of them (or when it named no row: a shortcut, the menu bar), else that row, else
//! the selected one. Commands on several torrents run one engine call after another and report
//! their failures in one toast.

use std::sync::Arc;

use gpui_kit::{
    App, AsyncApp, ClipboardItem, Context, Entity, InteractiveElement, KeyBinding, Task,
    WeakEntity, actions,
};

use crate::{
    api::{AfterDone, Backend, Call, Kind, StateName, Torrent},
    i18n::{L, Lang, lang},
    model::{AppModel, DetailsTab, Gate, SettingsSection, ToastTone},
};

use super::{
    menu::{RowAct, can_order, can_super_seed, playable},
    sort::paused_now,
};

actions!(
    bolttorrent_torrent,
    [
        /// Ctrl+Shift+F: start now, past the queues; again: back to the queue
        ForceStart,
        /// Ctrl+Shift+R
        Recheck,
        /// Ctrl+Shift+U: ask every tracker now
        Reannounce,
        /// Ctrl+C in the list
        CopyName,
        /// Ctrl+Shift+C
        CopyMagnet,
        CopyHash,
        /// Ctrl+E
        OpenFolder,
        /// Ctrl+S: one .torrent, or a folder for several
        SaveTorrentFile,
        /// Alt+Enter: category, tags and limits of the targets
        EditTorrents,
        /// F2: the torrent's name, in its box on the Options tab (a file or folder of a
        /// download with the focus renames itself instead: `details::rename`)
        RenameTorrent,
        /// Move files (Intake) or set the location (Air)
        SetLocation,
        /// The torrent as a playlist in the owner's player
        PlayTorrent,
        SuperSeed,
        AddPeersTo,
        /// Alt+Home / Alt+End in the list
        QueueTop,
        QueueBottom,
        /// Ctrl+Alt+P / Ctrl+Alt+R: every torrent of the open tab
        PauseAll,
        ResumeAll,
        /// Ctrl+Shift+O: several magnet or http(s) links at once
        AddLinks,
        /// The link (or links) on the clipboard
        AddFromClipboard,
        /// Ctrl+Shift+E: the engine's journal (Log → Events)
        ShowEvents,
        /// «Здоровье Эфира»
        ShowHealth,
        /// Help → Check for updates: Settings → General → «Обновления», looking
        LookForUpdates,
        /// What happens when every download is done
        AfterDoneNothing,
        AfterDoneSleep,
        AfterDoneShutdown,
        /// Settings → Speed, Settings → Connections (queue and seeding)
        OpenSpeedSettings,
        OpenQueueSettings,
        /// Copy → Comment, Copy → Content path
        CopyComment,
        CopyContentPath,
        /// Every torrent of the open tab stops and, later, exactly those start again (the
        /// session's pause of qBittorrent 5.3); `ToggleSession` does whichever is due.
        PauseSession,
        ResumeSession,
        ToggleSession,
        /// Ctrl+Alt+L: the window asks for the password before showing anything again
        LockWindow,
        /// The search plugins dialog (qBittorrent's View → Search engine → Search plugins…)
        OpenSearchPlugins,
        /// Copy → Info hash v2 (a v2 or hybrid torrent)
        CopyHashV2,
    ]
);

/// The window's own context (`AppView`): these keys work in both looks, wherever the focus is,
/// unless a dialog is open. A text box keeps the keys it binds itself.
const WINDOW: &str = crate::app::WINDOW;
/// The list (Tablo) and the table (Classic): keys that mean something else in a text box.
const LIST: &str = "TorrentList";

/// The keystrokes, and how the menus write them.
pub const KEYS: [(&str, &str); 16] = [
    ("ctrl-shift-f", "Ctrl+Shift+F"),
    ("ctrl-shift-r", "Ctrl+Shift+R"),
    ("ctrl-shift-u", "Ctrl+Shift+U"),
    ("ctrl-shift-c", "Ctrl+Shift+C"),
    ("ctrl-e", "Ctrl+E"),
    ("ctrl-s", "Ctrl+S"),
    ("alt-enter", "Alt+Enter"),
    ("ctrl-alt-p", "Ctrl+Alt+P"),
    ("ctrl-alt-r", "Ctrl+Alt+R"),
    ("ctrl-shift-o", "Ctrl+Shift+O"),
    ("ctrl-shift-e", "Ctrl+Shift+E"),
    ("ctrl-c", "Ctrl+C"),
    ("alt-home", "Alt+Home"),
    ("alt-end", "Alt+End"),
    ("ctrl-alt-l", "Ctrl+Alt+L"),
    ("f2", "F2"),
];

pub fn bind_keys(cx: &mut App) {
    let k = |i: usize| KEYS[i].0;
    cx.bind_keys([
        KeyBinding::new(k(0), ForceStart, Some(WINDOW)),
        KeyBinding::new(k(1), Recheck, Some(WINDOW)),
        KeyBinding::new(k(2), Reannounce, Some(WINDOW)),
        KeyBinding::new(k(3), CopyMagnet, Some(WINDOW)),
        KeyBinding::new(k(4), OpenFolder, Some(WINDOW)),
        KeyBinding::new(k(5), SaveTorrentFile, Some(WINDOW)),
        KeyBinding::new(k(6), EditTorrents, Some(WINDOW)),
        KeyBinding::new(k(7), PauseAll, Some(WINDOW)),
        KeyBinding::new(k(8), ResumeAll, Some(WINDOW)),
        KeyBinding::new(k(9), AddLinks, Some(WINDOW)),
        KeyBinding::new(k(10), ShowEvents, Some(WINDOW)),
        KeyBinding::new(k(11), CopyName, Some(LIST)),
        KeyBinding::new(k(12), QueueTop, Some(LIST)),
        KeyBinding::new(k(13), QueueBottom, Some(LIST)),
        KeyBinding::new(k(14), LockWindow, Some(WINDOW)),
        KeyBinding::new(k(15), RenameTorrent, Some(WINDOW)),
    ]);
}

/// Handles the actions above on the window's root element (`AppView`). Nothing happens while
/// a dialog is open.
pub fn wire<E: InteractiveElement, V: 'static>(
    el: E,
    model: &Entity<AppModel>,
    cx: &mut Context<V>,
) -> E {
    macro_rules! on {
        ($el:expr, $( $action:ty => $f:expr ),* $(,)?) => {{
            let mut el = $el;
            $(
                let m = model.clone();
                el = el.on_action(cx.listener(move |_, _: &$action, _, cx| {
                    if !m.read(cx).modal_open() {
                        #[allow(clippy::redundant_closure_call)]
                        ($f)(&m, cx);
                    }
                }));
            )*
            el
        }};
    }
    on!(el,
        ForceStart => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::Force, None, cx),
        Recheck => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::Check, None, cx),
        Reannounce => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::Announce, None, cx),
        CopyName => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::CopyName, None, cx),
        CopyMagnet => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::CopyMagnet, None, cx),
        CopyHash => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::CopyHash, None, cx),
        OpenFolder => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::OpenFolder, None, cx),
        SaveTorrentFile => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::SaveTorrent, None, cx),
        EditTorrents => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::Edit, None, cx),
        RenameTorrent => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::Rename, None, cx),
        SetLocation => |m: &Entity<AppModel>, cx: &mut Context<V>| {
            let air = m
                .read(cx)
                .selected
                .get(m.read(cx).mode)
                .as_deref()
                .and_then(|h| m.read(cx).kind_of(h))
                .unwrap_or(m.read(cx).mode)
                == Kind::Air;
            let act = if air { RowAct::Relocate } else { RowAct::MoveFiles };
            run(m, act, None, cx)
        },
        PlayTorrent => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::Play, None, cx),
        SuperSeed => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::SuperSeed, None, cx),
        AddPeersTo => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::AddPeers, None, cx),
        QueueTop => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::QueueTop, None, cx),
        QueueBottom => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::QueueBottom, None, cx),
        PauseAll => |m: &Entity<AppModel>, cx: &mut Context<V>| pause_all(m, true, cx),
        ResumeAll => |m: &Entity<AppModel>, cx: &mut Context<V>| pause_all(m, false, cx),
        AddLinks => |m: &Entity<AppModel>, cx: &mut Context<V>| {
            m.update(cx, |m, cx| m.open_links(Some(String::new()), cx))
        },
        AddFromClipboard => |m: &Entity<AppModel>, cx: &mut Context<V>| add_from_clipboard(m, cx),
        ShowEvents => |m: &Entity<AppModel>, cx: &mut Context<V>| m.update(cx, |m, cx| m.open_events(cx)),
        ShowHealth => |m: &Entity<AppModel>, cx: &mut Context<V>| m.update(cx, |m, cx| m.open_health(true, cx)),
        LookForUpdates => |m: &Entity<AppModel>, cx: &mut Context<V>| m.update(cx, |m, cx| m.look_for_updates(cx)),
        AfterDoneNothing => |m: &Entity<AppModel>, cx: &mut Context<V>| set_after_done(m, AfterDone::Nothing, cx),
        AfterDoneSleep => |m: &Entity<AppModel>, cx: &mut Context<V>| set_after_done(m, AfterDone::Sleep, cx),
        AfterDoneShutdown => |m: &Entity<AppModel>, cx: &mut Context<V>| set_after_done(m, AfterDone::Shutdown, cx),
        OpenSpeedSettings => |m: &Entity<AppModel>, cx: &mut Context<V>| {
            m.update(cx, |m, cx| m.open_settings(true, Some(SettingsSection::Speed), cx))
        },
        OpenQueueSettings => |m: &Entity<AppModel>, cx: &mut Context<V>| {
            m.update(cx, |m, cx| m.open_settings(true, Some(SettingsSection::Connections), cx))
        },
        CopyComment => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::CopyComment, None, cx),
        CopyContentPath => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::CopyPath, None, cx),
        PauseSession => |m: &Entity<AppModel>, cx: &mut Context<V>| crate::views::session_ctl::pause(m, true, cx),
        ResumeSession => |m: &Entity<AppModel>, cx: &mut Context<V>| crate::views::session_ctl::pause(m, false, cx),
        ToggleSession => |m: &Entity<AppModel>, cx: &mut Context<V>| crate::views::session_ctl::toggle(m, cx),
        LockWindow => |m: &Entity<AppModel>, cx: &mut Context<V>| crate::views::session_ctl::lock(m, cx),
        OpenSearchPlugins => |m: &Entity<AppModel>, cx: &mut Context<V>| {
            m.update(cx, |m, cx| m.open_plugins(true, cx))
        },
        CopyHashV2 => |m: &Entity<AppModel>, cx: &mut Context<V>| run(m, RowAct::CopyHashV2, None, cx),
    )
}

// ---- targets -----------------------------------------------------------------------------

/// The torrents a command works on (see the module's comment), in the open tab's order.
pub(crate) fn targets(m: &AppModel, hash: Option<&str>) -> Vec<Torrent> {
    let list: Vec<Torrent> = m.list_torrents().into_iter().cloned().collect();
    pick(&list, &m.picked, m.selected.get(m.mode).as_deref(), hash)
}

/// The rule of `targets` on plain data: the tab's torrents, the picked and the selected rows.
fn pick(
    list: &[Torrent],
    picked: &[String],
    selected: Option<&str>,
    hash: Option<&str>,
) -> Vec<Torrent> {
    let in_picked = hash.is_none_or(|h| picked.iter().any(|p| p == h));
    if !picked.is_empty() && in_picked {
        let v: Vec<Torrent> = list
            .iter()
            .filter(|t| picked.contains(&t.info_hash))
            .cloned()
            .collect();
        if !v.is_empty() {
            return v;
        }
    }
    let want = hash.or(selected);
    list.iter()
        .filter(|t| Some(t.info_hash.as_str()) == want)
        .cloned()
        .collect()
}

/// The torrent a toggle reads its state from: the named row, else the selected one if it is a
/// target, else the first target.
fn anchor(m: &AppModel, hash: Option<&str>, all: &[Torrent]) -> Option<Torrent> {
    let want = hash
        .map(str::to_owned)
        .or_else(|| m.selected.get(m.mode).clone());
    want.and_then(|h| all.iter().find(|t| t.info_hash == h).cloned())
        .or_else(|| all.first().cloned())
}

// ---- engine calls --------------------------------------------------------------------------

/// One engine call through `AppModel::act` (its failure becomes a toast).
pub(crate) fn call<V: 'static, T: Send + 'static>(
    model: &Entity<AppModel>,
    what: &str,
    make: impl FnOnce(&Arc<dyn Backend>) -> Call<T>,
    cx: &mut Context<V>,
) -> Task<Option<T>> {
    let what = what.to_owned();
    model.update(cx, |m, cx| {
        let b = m.backend();
        let call = make(&b);
        m.act(what, call, cx)
    })
}

/// One call per torrent, made only when the one before has answered (the live engine starts a
/// call as soon as it is made, and queue moves must keep their order). The failures come back
/// as one toast; `ok`, if any, once every call has worked.
pub(crate) fn bulk<V: 'static>(
    model: &Entity<AppModel>,
    what: &'static str,
    hashes: Vec<String>,
    make: impl Fn(&Arc<dyn Backend>, &str) -> Call<()> + 'static,
    ok: Option<String>,
    cx: &mut Context<V>,
) {
    if hashes.is_empty() {
        return;
    }
    let model = model.clone();
    let b = model.read(cx).backend();
    cx.spawn(async move |_: WeakEntity<V>, cx: &mut AsyncApp| {
        let total = hashes.len();
        let mut errors = Vec::new();
        for h in &hashes {
            if let Err(e) = make(&b, h).await {
                errors.push(e);
            }
        }
        model.update(cx, |m, cx| report(m, what, total, &errors, ok, cx));
    })
    .detach();
}

/// `bulk` from inside the model (a question's answer, `ask_remove`): the model is the one
/// being updated, so it is reached through `cx`, not through its handle.
pub(crate) fn bulk_in(
    m: &AppModel,
    what: &'static str,
    hashes: Vec<String>,
    make: impl Fn(&Arc<dyn Backend>, &str) -> Call<()> + 'static,
    ok: Option<String>,
    cx: &mut Context<AppModel>,
) {
    if hashes.is_empty() {
        return;
    }
    let b = m.backend();
    cx.spawn(async move |this: WeakEntity<AppModel>, cx: &mut AsyncApp| {
        let total = hashes.len();
        let mut errors = Vec::new();
        for h in &hashes {
            if let Err(e) = make(&b, h).await {
                errors.push(e);
            }
        }
        let _ = this.update(cx, |m, cx| report(m, what, total, &errors, ok, cx));
    })
    .detach();
}

/// Removes torrents from the list without asking (their files stay): "Confirm when
/// removing" is off.
pub(crate) fn remove_now(m: &AppModel, hashes: Vec<String>, cx: &mut Context<AppModel>) {
    let ok = match lang() {
        Lang::En => format!("Removed from the list: {}", hashes.len()),
        Lang::Ru => format!("Убрано из списка: {}", hashes.len()),
    };
    bulk_in(
        m,
        L("Couldn't remove", "Не удалось убрать"),
        hashes,
        |b, h| b.remove(h, false),
        Some(ok),
        cx,
    );
}

/// The toast after a command on `total` torrents.
pub(crate) fn report(
    m: &mut AppModel,
    what: &str,
    total: usize,
    errors: &[anyhow::Error],
    ok: Option<String>,
    cx: &mut Context<AppModel>,
) {
    match errors {
        [] => {
            if let Some(ok) = ok {
                m.toast(ok, ToastTone::Ok, None, None, cx);
            }
        }
        [e] if total == 1 => m.failed(what, e, cx),
        [first, ..] => {
            let n = errors.len();
            let why = format!("{first:#}");
            let text = match lang() {
                Lang::En => format!("{what}: failed for {n} of {total}. The first: {why}"),
                Lang::Ru => {
                    format!("{what}: не получилось для {n} из {total}. Первая причина: {why}")
                }
            };
            m.toast(text, ToastTone::Error, None, None, cx);
        }
    }
}

/// Pauses a running torrent, resumes a paused or finished one.
pub(crate) fn toggle_pause<V: 'static>(model: &Entity<AppModel>, t: &Torrent, cx: &mut Context<V>) {
    let paused = paused_now(t);
    set_paused(model, &t.info_hash, !paused, cx);
}

pub(crate) fn set_paused<V: 'static>(
    model: &Entity<AppModel>,
    hash: &str,
    paused: bool,
    cx: &mut Context<V>,
) {
    let h = hash.to_owned();
    call(
        model,
        pause_what(paused),
        move |b| b.set_paused(&h, paused),
        cx,
    )
    .detach();
}

fn pause_what(paused: bool) -> &'static str {
    if paused {
        L("Couldn't pause", "Не удалось поставить на паузу")
    } else {
        L("Couldn't resume", "Не удалось продолжить")
    }
}

pub(crate) fn reveal<V: 'static>(model: &Entity<AppModel>, t: &Torrent, cx: &mut Context<V>) {
    let folder = t.folder.clone();
    call(
        model,
        L("Couldn't open the folder", "Не удалось открыть папку"),
        move |b| b.reveal(&folder),
        cx,
    )
    .detach();
}

pub(crate) fn move_in_queue<V: 'static>(
    model: &Entity<AppModel>,
    hash: &str,
    pos: u32,
    cx: &mut Context<V>,
) {
    let h = hash.to_owned();
    call(model, queue_what(), move |b| b.move_in_queue(&h, pos), cx).detach();
}

fn queue_what() -> &'static str {
    L(
        "Couldn't move it in the queue",
        "Не удалось сдвинуть в очереди",
    )
}

/// "Add magnet link": one link on the clipboard goes to the add dialog, several to "Add links",
/// none opens the add dialog on its first step.
pub(crate) fn add_from_clipboard<V: 'static>(model: &Entity<AppModel>, cx: &mut Context<V>) {
    let text = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    let (links, _) = crate::views::dialogs::links::parse_links(&text);
    model.update(cx, |m, cx| match links.len() {
        0 => {
            let gate = Gate {
                kind: m.mode,
                source: None,
            };
            m.open_gate(Some(gate), cx)
        }
        1 => m.receive(links, cx),
        _ => {
            let text: Vec<&str> = links.iter().map(|s| s.key()).collect();
            m.open_links(Some(text.join("\n")), cx)
        }
    });
}

/// Every torrent of the open tab paused, or every paused one resumed.
pub(crate) fn pause_all<V: 'static>(model: &Entity<AppModel>, pause: bool, cx: &mut Context<V>) {
    let hashes: Vec<String> = {
        let m = model.read(cx);
        m.list_torrents()
            .into_iter()
            .filter(|t| {
                if pause {
                    !paused_now(t) && t.state != StateName::Error
                } else {
                    paused_now(t)
                }
            })
            .map(|t| t.info_hash.clone())
            .collect()
    };
    bulk(
        model,
        pause_what(pause),
        hashes,
        move |b, h| b.set_paused(h, pause),
        None,
        cx,
    );
}

/// What the computer does once every download is done (Tablo's side panel has the same).
pub(crate) fn set_after_done<V: 'static>(
    model: &Entity<AppModel>,
    v: AfterDone,
    cx: &mut Context<V>,
) {
    model.update(cx, |m, cx| m.set_after_done(v, cx));
}

/// Puts text on the clipboard and says what was copied.
fn copy<V: 'static>(model: &Entity<AppModel>, text: String, said: String, cx: &mut Context<V>) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    model.update(cx, |m, cx| {
        m.toast(said, ToastTone::Ok, None, None, cx);
    });
}

/// "Name copied" for one, "Names copied: 3" for several.
fn copied(n: usize, one: (&str, &str), many: (&str, &str)) -> String {
    match (lang(), n) {
        (Lang::En, 1) => one.0.to_owned(),
        (Lang::Ru, 1) => one.1.to_owned(),
        (Lang::En, n) => format!("{}: {n}", many.0),
        (Lang::Ru, n) => format!("{}: {n}", many.1),
    }
}

/// Runs one entry of the row menu on a torrent (and the other picked ones, when it is one of
/// them).
pub(crate) fn run_row<V: 'static>(
    model: &Entity<AppModel>,
    act: RowAct,
    hash: &str,
    cx: &mut Context<V>,
) {
    run(model, act, Some(hash), cx);
}

/// Runs a command on its targets (see the module's comment).
pub(crate) fn run<V: 'static>(
    model: &Entity<AppModel>,
    act: RowAct,
    hash: Option<&str>,
    cx: &mut Context<V>,
) {
    let (all, t) = {
        let m = model.read(cx);
        let all = targets(m, hash);
        let t = anchor(m, hash, &all);
        (all, t)
    };
    let Some(t) = t else {
        return;
    };
    let h = t.info_hash.clone();
    let hashes = |keep: &dyn Fn(&Torrent) -> bool| -> Vec<String> {
        all.iter()
            .filter(|x| keep(x))
            .map(|x| x.info_hash.clone())
            .collect()
    };
    match act {
        RowAct::PauseResume => {
            // The clicked row says which way: a paused one resumes the paused targets.
            let resume = paused_now(&t);
            let list = hashes(&|x| {
                if resume {
                    paused_now(x)
                } else {
                    !paused_now(x) && x.state != StateName::Error
                }
            });
            bulk(
                model,
                pause_what(!resume),
                list,
                move |b, h| b.set_paused(h, !resume),
                None,
                cx,
            );
        }
        RowAct::Details => model.update(cx, |m, cx| m.open_details(Some(h), None, cx)),
        RowAct::Options => model.update(cx, |m, cx| {
            m.open_details(Some(h), Some(DetailsTab::Options), cx)
        }),
        RowAct::Rename => model.update(cx, |m, cx| m.rename_torrent(h, cx)),
        RowAct::OpenFolder => reveal(model, &t, cx),
        RowAct::Check => {
            let list = hashes(&|_| true);
            let what = L("Couldn't start the check", "Не удалось начать проверку");
            let ask = model
                .read(cx)
                .app
                .as_ref()
                .is_some_and(|a| a.behaviour.confirm_recheck);
            if ask {
                // "Confirm torrent recheck" (Advanced): the check runs once answered.
                let n = list.len();
                let go: crate::model::ToastRun = std::rc::Rc::new(move |m, cx| {
                    bulk_in(m, what, list.clone(), |b, h| b.recheck(h), None, cx)
                });
                model.update(cx, |m, cx| {
                    crate::views::session_ctl::ask(
                        m,
                        crate::views::session_ctl::recheck_question(n, go),
                        cx,
                    )
                });
            } else {
                bulk(model, what, list, |b, h| b.recheck(h), None, cx)
            }
        }
        RowAct::Announce => bulk(
            model,
            L("Couldn't announce", "Не удалось обратиться к трекерам"),
            hashes(&|_| true),
            |b, h| b.reannounce(h),
            Some(L("Asking the trackers now", "Спрашиваем трекеры сейчас").to_owned()),
            cx,
        ),
        RowAct::Force => {
            let on = !t.forced;
            bulk(
                model,
                L(
                    "Couldn't change forced start",
                    "Не удалось изменить запуск вне очереди",
                ),
                hashes(&|x| x.forced != on),
                move |b, h| b.set_forced(h, on),
                None,
                cx,
            );
        }
        RowAct::SuperSeed => {
            let on = !t.super_seeding;
            bulk(
                model,
                L(
                    "Couldn't switch super seeding",
                    "Не удалось переключить суперсид",
                ),
                hashes(&|x| can_super_seed(x) && x.super_seeding != on),
                move |b, h| b.set_super_seeding(h, on),
                None,
                cx,
            );
        }
        // Its two toggles open in the menu itself.
        RowAct::PieceOrder => {}
        RowAct::Sequential => {
            let on = !t.sequential;
            bulk(
                model,
                L(
                    "Couldn't change the download order",
                    "Не удалось сменить порядок загрузки",
                ),
                hashes(&|x| can_order(x) && x.sequential != on),
                move |b, h| b.set_sequential(h, on),
                None,
                cx,
            );
        }
        RowAct::FirstLast => {
            let on = !t.first_last_pieces;
            bulk(
                model,
                L(
                    "Couldn't change the download order",
                    "Не удалось сменить порядок загрузки",
                ),
                hashes(&|x| can_order(x) && x.first_last_pieces != on),
                move |b, h| b.set_first_last_pieces(h, on),
                None,
                cx,
            );
        }
        RowAct::Play if playable(&t) => {
            call(
                model,
                L("Couldn't open the player", "Не удалось открыть плеер"),
                move |b| b.open_in_player(&h, None),
                cx,
            )
            .detach();
        }
        RowAct::Play => {}
        RowAct::CopyName => {
            let text = all.iter().map(|x| x.name.as_str()).collect::<Vec<_>>();
            let said = copied(
                text.len(),
                ("Name copied", "Название скопировано"),
                ("Names copied", "Скопировано названий"),
            );
            copy(model, text.join("\n"), said, cx);
        }
        RowAct::CopyHash => {
            let text = all.iter().map(|x| x.info_hash.as_str()).collect::<Vec<_>>();
            let said = copied(
                text.len(),
                ("Info hash copied", "Хеш скопирован"),
                ("Info hashes copied", "Скопировано хешей"),
            );
            copy(model, text.join("\n"), said, cx);
        }
        // BEP 52: only the v2 and hybrid torrents among the targets have one.
        RowAct::CopyHashV2 => {
            let text = all
                .iter()
                .filter_map(|x| x.info_hash_v2.as_deref())
                .collect::<Vec<_>>();
            if !text.is_empty() {
                let said = copied(
                    text.len(),
                    ("Info hash v2 copied", "Хеш v2 скопирован"),
                    ("Info hashes v2 copied", "Скопировано хешей v2"),
                );
                copy(model, text.join("\n"), said, cx);
            }
        }
        RowAct::CopyMagnet => copy_magnets(model, hashes(&|_| true), cx),
        // Its choices open in the menu itself.
        RowAct::CopyMenu => {}
        RowAct::CopyPath => {
            let text: Vec<String> = all
                .iter()
                .map(|x| content_path(x).display().to_string())
                .collect();
            let said = copied(
                text.len(),
                ("Content path copied", "Путь к содержимому скопирован"),
                ("Content paths copied", "Скопировано путей"),
            );
            copy(model, text.join("\n"), said, cx);
        }
        RowAct::CopyComment => copy_comments(model, hashes(&|_| true), cx),
        RowAct::SaveTorrent if all.len() > 1 => {
            crate::views::dialogs::save_torrents_dialog(model.clone(), all, cx);
        }
        RowAct::SaveTorrent => crate::views::dialogs::save_torrent_dialog(
            model.clone(),
            h,
            &t.name,
            crate::views::dialogs::save_dir(&t.folder),
            false,
            cx,
        ),
        RowAct::AddPeers => model.update(cx, |m, cx| m.ask_add_peers(Some(h), cx)),
        RowAct::Edit => {
            let list = hashes(&|_| true);
            model.update(cx, |m, cx| m.ask_edit(Some(list), cx));
        }
        RowAct::MoveFiles => {
            let list = hashes(&|x| x.kind == Kind::Intake);
            if list.len() == 1 {
                crate::views::dialogs::move_storage_dialog(model.clone(), h, |_, _, _| {}, cx);
            } else {
                crate::views::dialogs::to_folder_dialog(model.clone(), list, false, cx);
            }
        }
        RowAct::Relocate => {
            let list = hashes(&|x| x.kind == Kind::Air);
            crate::views::dialogs::to_folder_dialog(model.clone(), list, true, cx);
        }
        RowAct::QueueUp => {
            let pos = t.queue_pos.unwrap_or(0);
            if pos > 0 {
                move_in_queue(model, &h, pos - 1, cx)
            }
        }
        RowAct::QueueDown => move_in_queue(model, &h, t.queue_pos.unwrap_or(0) + 1, cx),
        RowAct::QueueTop | RowAct::QueueBottom => {
            let top = act == RowAct::QueueTop;
            let mut queued: Vec<(u32, String)> = all
                .iter()
                .filter(|x| x.kind == Kind::Intake && !x.finished)
                .filter_map(|x| x.queue_pos.map(|p| (p, x.info_hash.clone())))
                .collect();
            queued.sort();
            // To the top the last goes first, to the bottom the first: the picked keep their
            // order among themselves.
            if top {
                queued.reverse();
            }
            let list: Vec<String> = queued.into_iter().map(|(_, h)| h).collect();
            let to = if top { 0 } else { u32::MAX };
            bulk(
                model,
                queue_what(),
                list,
                move |b, h| b.move_in_queue(h, to),
                None,
                cx,
            );
        }
        RowAct::Remove => {
            let list = hashes(&|_| true);
            model.update(cx, |m, cx| m.ask_remove(Some(list), cx));
        }
    }
}

/// Where a torrent's content is: its own file or folder inside its folder (the name it was
/// added with), else the folder itself (a torrent laid out without its subfolder).
pub(crate) fn content_path(t: &Torrent) -> std::path::PathBuf {
    let folder = std::path::Path::new(&t.folder);
    let own = folder.join(&t.original_name);
    if !t.original_name.is_empty() && own.exists() {
        own
    } else {
        folder.to_path_buf()
    }
}

/// The comments of the targets' .torrent files, one per line; those without one are skipped.
fn copy_comments<V: 'static>(model: &Entity<AppModel>, hashes: Vec<String>, cx: &mut Context<V>) {
    let model = model.clone();
    let b = model.read(cx).backend();
    cx.spawn(async move |_: WeakEntity<V>, cx: &mut AsyncApp| {
        let total = hashes.len();
        let mut comments = Vec::new();
        let mut errors = Vec::new();
        for h in &hashes {
            match b.torrent_info(h).await {
                Ok(info) => comments.extend(info.comment.filter(|c| !c.trim().is_empty())),
                Err(e) => errors.push(e),
            }
        }
        model.update(cx, |m, cx| {
            if comments.is_empty() && errors.is_empty() {
                m.toast(
                    L(
                        "The .torrent has no comment",
                        "В .torrent нет комментария",
                    )
                    .to_owned(),
                    ToastTone::Info,
                    None,
                    None,
                    cx,
                );
                return;
            }
            if !comments.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(comments.join("\n")));
            }
            let said = copied(
                comments.len(),
                ("Comment copied", "Комментарий скопирован"),
                ("Comments copied", "Скопировано комментариев"),
            );
            report(
                m,
                L(
                    "Couldn't read the comment",
                    "Не удалось прочитать комментарий",
                ),
                total,
                &errors,
                Some(said),
                cx,
            );
        });
    })
    .detach();
}

/// The magnet links of the targets, one per line, on the clipboard.
fn copy_magnets<V: 'static>(model: &Entity<AppModel>, hashes: Vec<String>, cx: &mut Context<V>) {
    let model = model.clone();
    let b = model.read(cx).backend();
    cx.spawn(async move |_: WeakEntity<V>, cx: &mut AsyncApp| {
        let total = hashes.len();
        let mut links = Vec::new();
        let mut errors = Vec::new();
        for h in &hashes {
            match b.magnet_link(h).await {
                Ok(link) => links.push(link),
                Err(e) => errors.push(e),
            }
        }
        model.update(cx, |m, cx| {
            if !links.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(links.join("\n")));
            }
            let said = copied(
                links.len(),
                ("Magnet link copied", "Magnet-ссылка скопирована"),
                ("Magnet links copied", "Скопировано magnet-ссылок"),
            );
            report(
                m,
                L(
                    "Couldn't make the magnet link",
                    "Не удалось получить magnet-ссылку",
                ),
                total,
                &errors,
                Some(said),
                cx,
            );
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::list::sort::tests::torrent;

    #[test]
    fn keys_are_written_the_way_menus_show_them() {
        for (stroke, shown) in KEYS {
            let want: Vec<String> = stroke
                .split('-')
                .map(|p| match p {
                    "ctrl" => "Ctrl".to_owned(),
                    "alt" => "Alt".to_owned(),
                    "shift" => "Shift".to_owned(),
                    "enter" => "Enter".to_owned(),
                    "home" => "Home".to_owned(),
                    "end" => "End".to_owned(),
                    k => k.to_uppercase(),
                })
                .collect();
            assert_eq!(want.join("+"), shown);
        }
        let mut strokes: Vec<&str> = KEYS.iter().map(|k| k.0).collect();
        strokes.sort();
        strokes.dedup();
        assert_eq!(strokes.len(), KEYS.len(), "a key bound twice");
        // Keys the window already uses for something else.
        for taken in [
            "ctrl-o",
            "ctrl-n",
            "ctrl-f",
            "ctrl-l",
            "ctrl-r",
            "ctrl-k",
            "ctrl-p",
            "ctrl-h",
            "ctrl-v",
            "ctrl-a",
            "ctrl-j",
            "ctrl-shift-n",
            "ctrl-shift-q",
            "ctrl-shift-t",
            "ctrl-shift-p",
            "ctrl-shift-m",
            "ctrl-shift-l",
        ] {
            assert!(!strokes.contains(&taken), "{taken} is taken");
        }
    }

    #[test]
    fn a_command_on_a_picked_row_takes_all_the_picked() {
        let list = vec![
            torrent("a", Kind::Intake, StateName::Downloading),
            torrent("b", Kind::Intake, StateName::Paused),
            torrent("c", Kind::Intake, StateName::Queued),
        ];
        let targets = |picked: &[&str], selected: Option<&str>, hash: Option<&str>| {
            let picked: Vec<String> = picked.iter().map(|s| s.to_string()).collect();
            pick(&list, &picked, selected, hash)
                .into_iter()
                .map(|t| t.info_hash)
                .collect::<Vec<_>>()
        };
        assert_eq!(targets(&["a", "c"], Some("c"), Some("a")), ["a", "c"]);
        assert_eq!(
            targets(&["a", "c"], Some("c"), Some("b")),
            ["b"],
            "a row outside the picked is alone"
        );
        assert_eq!(
            targets(&["a", "c"], Some("c"), None),
            ["a", "c"],
            "the keyboard takes the picked"
        );
        assert_eq!(
            targets(&[], Some("b"), None),
            ["b"],
            "else the selected one"
        );
        assert_eq!(targets(&[], Some("b"), Some("c")), ["c"]);
        assert!(targets(&[], None, None).is_empty());
        assert_eq!(
            targets(&["gone"], Some("a"), None),
            ["a"],
            "picked rows of another tab do not count"
        );
    }
}
