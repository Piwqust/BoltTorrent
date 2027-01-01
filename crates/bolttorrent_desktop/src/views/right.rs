//! What is under the right button where there was nothing: the bars, the empty part of the list, a
//! fact, a tracker, a line of a log, a day, an award, a row of Settings. Each place asks for its lines
//! with one call (`popup::RightMenu`); all they do are commands that are somewhere else too. A text
//! that can be copied is copied by its menu.

use gpui_kit::{
    App, ClipboardItem, Context, Div, Entity, IntoElement, MouseDownEvent, ParentElement as _, SharedString, Window, div,
};

use crate::{
    api::{AfterDone, ChartSpan, Kind, SpeedMode, Torrent, TrackerRow},
    format::speed,
    i18n::{L, Lf},
    layout::Tile,
    model::{AppModel, DetailsTab, Gate, SettingsSection, SpeedList, ToastTone, UiEvent, ViewMode},
    prefs::{AwardNews, Look},
    model_chart::{ChartAt, span_name},
    theme::glyph,
    views::{
        achievements::copy as award_words,
        list::{actions, sort::{pauses, starts}},
        popup::{Act, Icon, Line, RightMenu as _, act, list, on_a_box},
        settings::section_svg,
        speed_menu,
    },
};

/// The text goes to the clipboard, and a toast says which.
pub fn to_clipboard(model: &Entity<AppModel>, text: String, cx: &mut App) {
    let first = text.lines().next().unwrap_or_default();
    let short: String = first.chars().take(60).collect();
    let more = if short.len() < text.trim_end().len() { "…" } else { "" };
    let said = Lf!("Copied: {what}", "Скопировано: {what}", what = format!("{short}{more}"));
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    model.update(cx, |m, cx| m.say(said, ToastTone::Ok, cx));
}

/// «`label`»: copies `text`; off when there is none.
pub fn copy(id: &'static str, label: &'static str, text: impl Into<String>, model: &Entity<AppModel>) -> Act {
    let (text, model) = (text.into(), model.clone());
    let none = text.trim().is_empty();
    act(id, glyph::COPY, label, move |_, cx| to_clipboard(&model, text.clone(), cx)).off(none)
}

/// A line that runs on the model.
fn on(
    id: &'static str,
    g: impl Into<Icon>,
    label: impl Into<SharedString>,
    model: &Entity<AppModel>,
    run: impl Fn(&mut AppModel, &mut Context<AppModel>) + 'static,
) -> Act {
    let model = model.clone();
    act(id, g, label, move |_, cx| model.update(cx, |m, cx| run(m, cx)))
}

fn settings(section: SettingsSection, label: &'static str, model: &Entity<AppModel>) -> Act {
    on("r-settings", glyph::SETTINGS, label, model, move |m, cx| m.open_settings(true, Some(section), cx))
}

fn quiet_is_on(m: &AppModel) -> bool {
    m.engine_now().is_some_and(|s| s.speed_mode == SpeedMode::Quiet)
}

fn quiet(model: &Entity<AppModel>, cx: &App) -> Act {
    let on_now = quiet_is_on(model.read(cx));
    let line = on("r-quiet", "feather", L("Quiet mode", "Тихий режим"), model, |m, cx| m.toggle_quiet(cx)).keys("Ctrl+Shift+Q");
    // A tick while it is on, its icon while it is off.
    if on_now { line.on(true) } else { line }
}

/// Nothing to say, or everything in sight goes or stands: one command for all of the open tab.
fn pause_all(model: &Entity<AppModel>, cx: &App) -> [Line; 2] {
    let m = model.read(cx);
    let all = m.list_torrents();
    let (stop, go) = (all.iter().any(|t| pauses(t)), all.iter().any(|t| starts(t)));
    [true, false].map(|pause| {
        let (g, label, keys, there) = if pause {
            (glyph::PAUSE, L("Pause all", "Приостановить все"), "Ctrl+Alt+P", stop)
        } else {
            (glyph::PLAY, L("Resume all", "Продолжить все"), "Ctrl+Alt+R", go)
        };
        on(if pause { "r-pause-all" } else { "r-resume-all" }, g, label, model, move |m, cx| {
            let scope = m.scope();
            actions::batch_in(m, actions::pause_what(pause), |t| t.pause_all(scope, pause), None, cx);
        })
        .keys(keys)
        .off(!there)
        .into()
    })
}

/// For [`RightMenu`](crate::views::popup::RightMenu): the lines of `f`, made when they are asked for.
pub fn of<F: Fn(&Entity<AppModel>, &App) -> Vec<Line> + 'static>(
    model: &Entity<AppModel>,
    f: F,
) -> impl Fn(&mut Window, &mut App) -> Vec<Line> + use<F> {
    let model = model.clone();
    move |_, cx| f(&model, cx)
}

/// [`of`] for what is drawn without the model at hand: `model` finds it in the view.
pub fn by<V: 'static, F: Fn(&Entity<AppModel>, &App) -> Vec<Line> + 'static>(
    cx: &Context<V>,
    model: fn(&V) -> &Entity<AppModel>,
    f: F,
) -> impl Fn(&mut Window, &mut App) -> Vec<Line> + use<V, F> {
    let view = cx.weak_entity();
    move |_, cx| {
        let Ok(model) = view.read_with(cx, |v, _| model(v).clone()) else { return Vec::new() };
        f(&model, cx)
    }
}

/// `el` with these lines under the right button, for what is drawn already.
pub fn over(
    el: impl IntoElement,
    model: &Entity<AppModel>,
    f: impl Fn(&Entity<AppModel>, &App) -> Vec<Line> + 'static,
) -> Div {
    div().child(el).right_menu(of(model, f))
}

// ---- the title bar -------------------------------------------------------------------------------

/// The state of the network: what a press on it opens, its words, and where it is set up.
pub fn network(words: &[String; 2], model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let m = model.read(cx);
    let air = m.mode == Kind::Air;
    let mut out: Vec<Line> = vec![
        on(
            "r-net-open",
            "heart-pulse",
            if air { L("Health of Air", "Здоровье Эфира") } else { L("Connection settings", "Настройки подключения") },
            model,
            |m, cx| m.open_net_state(cx),
        )
        .into(),
    ];
    out.push(copy("r-copy", L("Copy the status", "Скопировать состояние"), words.join("\n"), model).into());
    out.push(Line::Rule);
    out.push(on("r-vpn", glyph::SHIELD, L("VPN settings…", "Настройки VPN…"), model, |m, cx| {
        m.open_settings(true, Some(SettingsSection::Vpn), cx)
    }).into());
    out.push(settings(SettingsSection::Network, L("Network settings…", "Настройки сети…"), model).into());
    out
}

/// The badge with the number of troubles.
pub fn troubles(model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        on("r-fixes", glyph::WARNING, L("Show what to fix", "Показать, что починить"), model, |m, cx| m.open_fixes(true, cx)).into(),
        on("r-events", glyph::HISTORY, L("Open the event log", "Открыть журнал событий"), model, |m, cx| m.open_events(cx))
            .keys("Ctrl+Shift+E")
            .into(),
    ]
}

/// The gauge: without the panel, what is done to the speeds most.
pub fn speeds(model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let limited = model.read(cx).engine_now().is_some_and(|s| {
        (s.upload_limit_kib, s.download_limit_kib) != (None, None)
    });
    vec![
        quiet(model, cx).into(),
        on("r-no-limits", glyph::SPEED_HIGH, L("No limits", "Без пределов"), model, |m, cx| {
            m.put_speed_limits(None, None, Some(SpeedMode::Full), cx)
        })
        .off(!limited && !quiet_is_on(model.read(cx)))
        .into(),
        Line::Rule,
        on("r-edit-speeds", glyph::EDIT, speed_menu::edit_label(), model, |m, cx| m.edit_speeds(SpeedList::Down, cx)).into(),
        settings(SettingsSection::Speed, speed_menu::settings_label(), model).into(),
    ]
}

/// The gear: every page of Settings.
pub fn gear(model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let say = model.read(cx).update_say().menu();
    let mut out: Vec<Line> = SettingsSection::ALL
        .into_iter()
        .map(|s| {
            let model = model.clone();
            act(format!("r-page-{}", s.key()), section_svg(s), s.label(), move |_, cx| {
                model.update(cx, |m, cx| m.open_settings(true, Some(s), cx))
            })
            .into()
        })
        .collect();
    out.push(Line::Rule);
    out.push(on("r-updates", "package", say, model, |m, cx| m.look_for_updates(cx)).into());
    out.push(
        on("r-keys", "keyboard", L("Shortcuts that work here", "Клавиши, которые работают здесь"), model, |m, cx| {
            m.open_keys(true, cx)
        })
        .keys("F1")
        .into(),
    );
    out
}

/// The box «Commands».
pub fn commands(model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        on("r-palette", glyph::FIND, L("Find a command", "Найти команду"), model, |m, cx| m.open_palette(true, cx))
            .keys("Ctrl+P")
            .into(),
        on("r-keys", "keyboard", L("Shortcuts that work here", "Клавиши, которые работают здесь"), model, |m, cx| {
            m.open_keys(true, cx)
        })
        .keys("F1")
        .into(),
    ]
}

// ---- the tiles -----------------------------------------------------------------------------------

/// The menu of a tile: what it shows and what changes it, then the tile itself.
pub fn tile(t: Tile, model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let m = model.read(cx);
    let (air, now) = (m.mode == Kind::Air, m.chart_span());
    let mut out: Vec<Line> = Vec::new();
    if t == Tile::Speed {
        out.push(Line::Head(L("Chart for", "График за").into()));
        out.extend(ChartSpan::ALL.into_iter().map(|span| {
            let model = model.clone();
            act(format!("r-span-{}", span.key()), glyph::CHECK, span_name(span), move |_, cx| {
                model.update(cx, |m, cx| m.set_chart(ChartAt::Tile, Some(span), cx))
            })
            .on(span == now)
            .into()
        }));
        out.push(Line::Rule);
    }
    out.push(Line::Head(t.name().into()));
    match t {
        Tile::Speed => out.extend(speed_figure(air, model, cx)),
        Tile::Upload => out.extend(speed_figure(true, model, cx)),
        Tile::Queue => out.extend(queue(model, cx)),
        Tile::Today => out.extend(today(model, cx)),
        Tile::Adapter => out.extend(adapter(model, cx)),
        Tile::Copies => out.extend(copies(model, cx)),
    }
    out.push(Line::Rule);
    out.push(on("r-hide", "eye-off", L("Hide this tile", "Скрыть плитку"), model, move |m, cx| {
        m.edit_layout(|l| l.tablo.toggle_tile(t), cx)
    }).into());
    out.push(on("r-hide-row", "eye-off", L("Hide the row of tiles", "Скрыть ряд плиток"), model, |m, cx| {
        m.edit_layout(|l| l.tablo.hero = false, cx)
    }).into());
    out.push(settings(SettingsSection::Layout, L("Layout settings…", "Настроить раскладку…"), model).into());
    out
}

/// The figure of the speed, and what changes it.
pub fn speed_figure(up: bool, model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let m = model.read(cx);
    let all = m.snap.as_ref().map_or((0, 0), |s| (s.down_bps, s.up_bps));
    let text = speed(if up { all.1 } else { all.0 });
    let mut out: Vec<Line> = vec![copy("r-copy", L("Copy the speed", "Скопировать скорость"), text, model).into()];
    out.extend(speeds(model, cx));
    out
}

/// The queue: what it does now, and once it is done.
pub fn queue(model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let after = model.read(cx).app.as_ref().map_or(AfterDone::Nothing, |a| a.after_done);
    let then = [
        (AfterDone::Nothing, "r-after-nothing", L("Do nothing", "Ничего не делать")),
        (AfterDone::Sleep, "r-after-sleep", L("Sleep", "Перевести в сон")),
        (AfterDone::Shutdown, "r-after-off", L("Shut down", "Выключить компьютер")),
        (AfterDone::Quit, "r-after-quit", L("Quit BoltTorrent", "Выйти из BoltTorrent")),
    ];
    let then = then.map(|(v, id, label)| {
        on(id, glyph::CHECK, label, model, move |m, cx| m.set_after_done(v, cx)).on(v == after).into()
    });
    let mut out = pause_all(model, cx).to_vec();
    out.push(
        list("r-after", "clock", L("When the queue is done", "Когда очередь скачается"), then.to_vec()).into(),
    );
    out.push(settings(SettingsSection::Connections, L("Queue settings…", "Настройки очереди…"), model).into());
    out
}

/// What was moved today.
fn today(model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        on("r-stats", "chart-column", L("Open Statistics", "Открыть статистику"), model, |m, cx| m.open_stats(cx)).into(),
        on("r-session", "clock", L("Since BoltTorrent started", "С запуска BoltTorrent"), model, |m, cx| {
            m.open_session_stats(true, cx)
        })
        .into(),
    ]
}

/// The copies given away.
fn copies(model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let awards = model.read(cx).awards_on();
    let mut out: Vec<Line> = vec![
        on("r-stats", "chart-column", L("Open Statistics", "Открыть статистику"), model, |m, cx| m.open_stats(cx)).into(),
    ];
    if awards {
        out.push(on("r-awards", "trophy", L("Open awards", "Открыть награды"), model, |m, cx| m.open_achievements(true, None, cx)).into());
    }
    out
}

/// The adapter and who reaches it.
fn adapter(model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        on("r-health", "heart-pulse", L("Health of Air", "Здоровье Эфира"), model, |m, cx| m.open_health(true, cx)).into(),
        on("r-adapter", glyph::SHIELD, L("Choose the adapter…", "Выбрать адаптер…"), model, |m, cx| m.pick_adapter(cx)).into(),
    ]
}

// ---- the status bar --------------------------------------------------------------------------------

/// A number of the bar: `text` as it stands there.
pub fn bar_peers(text: String, model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        copy("r-copy", L("Copy", "Скопировать"), text, model).into(),
        on("r-session", "chart-column", L("Statistics of this session", "Статистика этой сессии"), model, |m, cx| {
            m.open_session_stats(true, cx)
        })
        .into(),
        Line::Rule,
        settings(SettingsSection::Connections, L("Connection settings…", "Настройки соединений…"), model).into(),
    ]
}

pub fn bar_session(text: String, model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        copy("r-copy", L("Copy", "Скопировать"), text, model).into(),
        on("r-session", "clock", L("Statistics of this session", "Статистика этой сессии"), model, |m, cx| {
            m.open_session_stats(true, cx)
        })
        .into(),
        on("r-stats", "chart-column", L("Open Statistics", "Открыть статистику"), model, |m, cx| m.open_stats(cx)).into(),
    ]
}

pub fn bar_disk(text: String, model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let dir = model.read(cx).app.as_ref().map(|a| a.download_dir.clone()).unwrap_or_default();
    vec![
        on("r-space", "hard-drive", L("Free up space…", "Освободить место…"), model, |m, cx| m.open_space(None, cx)).into(),
        open_folder(dir.clone(), model).into(),
        Line::Rule,
        copy("r-copy", L("Copy", "Скопировать"), text, model).into(),
        copy("r-copy-dir", L("Copy the folder's path", "Скопировать путь к папке"), dir, model).into(),
        settings(SettingsSection::Downloads, L("Change the folder…", "Сменить папку…"), model).into(),
    ]
}

/// A new award, in the status bar or on the card over it.
pub fn cup(model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        on("r-awards", "trophy", L("Open awards", "Открыть награды"), model, |m, cx| m.open_achievements(true, None, cx)).into(),
        Line::Rule,
        on("r-award-card", "message-square", L("Tell of new ones by a card", "Сообщать о\u{a0}новых карточкой"), model, |m, cx| {
            m.tell_awards(AwardNews::Card, cx)
        })
        .into(),
        on("r-award-none", "eye-off", L("Don't tell of new ones", "Не\u{a0}сообщать о\u{a0}новых"), model, |m, cx| m.silence_awards(cx)).into(),
        award_settings(model).into(),
    ]
}

fn award_settings(model: &Entity<AppModel>) -> Act {
    let label = L("Award settings…", "Настроить награды…");
    on("r-settings", glyph::SETTINGS, label, model, |m, cx| m.open_settings_at(SettingsSection::Notifications, "set-awards", cx))
}

pub fn bar_log(model: &Entity<AppModel>, _: &App) -> Vec<Line> {
    vec![
        on("r-events", glyph::HISTORY, L("Open the event log", "Открыть журнал событий"), model, |m, cx| m.open_events(cx))
            .keys("Ctrl+Shift+E")
            .into(),
        on("r-logs", glyph::LOGS, L("Open the technical log", "Открыть технический журнал"), model, |m, cx| {
            m.opens.logs_events = false;
            m.open_logs(true, cx)
        })
        .keys("Ctrl+L")
        .into(),
    ]
}

/// Between its parts.
pub fn bar_ground(model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let mut out = pause_all(model, cx).to_vec();
    out.push(quiet(model, cx).into());
    out.push(Line::Rule);
    out.push(settings(SettingsSection::Layout, L("Layout settings…", "Настроить раскладку…"), model).into());
    out
}

fn open_folder(dir: String, model: &Entity<AppModel>) -> Act {
    let none = dir.is_empty();
    on("r-folder", glyph::FOLDER_OPEN, L("Open folder", "Открыть папку"), model, move |m, cx| {
        m.open_path(dir.clone(), cx)
    })
    .off(none)
}

// ---- the list ------------------------------------------------------------------------------------

/// Where the list has no row, and where it is empty.
pub fn list_ground(model: &Entity<AppModel>, cx: &App) -> Vec<Line> {
    let m = model.read(cx);
    let (kind, view, some) = (m.mode, m.list.view, !m.list_torrents().is_empty());
    let mut out: Vec<Line> = vec![
        on("r-add", glyph::ADD, L("Add torrent or link…", "Добавить торрент или ссылку…"), model, move |m, cx| {
            m.open_gate(Some(Gate { kind, source: None }), cx)
        })
        .keys("Ctrl+O")
        .into(),
        on("r-create", glyph::CREATE, L("Share a folder or file…", "Поделиться папкой или файлом…"), model, |m, cx| {
            m.open_create(true, cx)
        })
        .keys("Ctrl+Shift+N")
        .into(),
        on("r-find", glyph::FIND, L("Find torrents…", "Найти торрент…"), model, |m, cx| m.open_search(true, cx))
            .keys("Ctrl+K")
            .into(),
    ];
    if some {
        out.push(Line::Rule);
        out.extend(pause_all(model, cx));
        out.push(Line::Rule);
        let classic = m.look() == Look::Classic;
        let look = [
            (ViewMode::Rows, "r-view-rows", L("Rows", "Строки")),
            (ViewMode::Table, "r-view-table", L("Table", "Таблица")),
        ]
        .map(|(v, id, label)| on(id, glyph::LIST, label, model, move |m, cx| m.set_view(v, cx)).on(v == view).into());
        // The rows and the table are Tablo's two.
        if !classic {
            out.push(list("r-view", glyph::LIST, L("View", "Вид"), look.to_vec()).into());
        }
    }
    out.push(settings(SettingsSection::Layout, L("Layout settings…", "Настроить раскладку…"), model).into());
    out
}

/// The torrents of a filter: those `has` takes, of the open tab.
pub fn group(model: &Entity<AppModel>, cx: &App, has: impl Fn(Option<Kind>, &Torrent) -> bool) -> Vec<Line> {
    let m = model.read(cx);
    let scope = m.scope();
    let all = m.list_torrents();
    let of: Vec<&Torrent> = all.iter().copied().filter(|t| has(scope, t)).collect();
    let hashes: Vec<String> = of.iter().map(|t| t.info_hash.clone()).collect();
    let (stop, go) = (of.iter().any(|t| pauses(t)), of.iter().any(|t| starts(t)));
    let run = |pause: bool| {
        let hashes = hashes.clone();
        move |m: &mut AppModel, cx: &mut Context<AppModel>| {
            let of: Vec<String> = hashes
                .iter()
                .filter(|h| m.torrent(h).is_some_and(if pause { pauses } else { starts }))
                .cloned()
                .collect();
            actions::batch_in(m, actions::pause_what(pause), |t| t.set_paused(of, pause), None, cx);
        }
    };
    let picks = hashes.clone();
    vec![
        on("r-pick", glyph::CHECK, L("Select these", "Выделить их"), model, move |m, cx| m.set_picked(picks.clone(), cx))
            .off(of.is_empty())
            .into(),
        on("r-pause-these", glyph::PAUSE, L("Pause these", "Приостановить их"), model, run(true)).off(!stop).into(),
        on("r-resume-these", glyph::PLAY, L("Resume these", "Продолжить их"), model, run(false)).off(!go).into(),
    ]
}

// ---- a torrent's details ---------------------------------------------------------------------------

/// For the name over the details: the menu of the torrent itself, as its row has it.
pub fn whole(hash: String, model: &Entity<AppModel>) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    let model = model.clone();
    move |e, window, cx| {
        if on_a_box(window) {
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
        let (hash, at) = (hash.clone(), e.position);
        model.update(cx, |_, cx| cx.emit(UiEvent::RowMenu(hash, at)));
    }
}

/// A fact: «`name`» and its value, which is copied.
pub fn fact(name: &'static str, value: impl Into<String>, model: &Entity<AppModel>) -> Vec<Line> {
    vec![
        Line::Head(name.into()),
        copy("r-copy", L("Copy", "Скопировать"), value, model).into(),
    ]
}

/// The folder, or a file in it.
pub fn place(name: &'static str, path: String, model: &Entity<AppModel>) -> Vec<Line> {
    vec![
        Line::Head(name.into()),
        copy("r-copy", L("Copy the path", "Скопировать путь"), path.clone(), model).into(),
        open_folder(path, model).into(),
    ]
}

/// An address with what may be a key in it: it is copied, and not written on the screen. `masked`: the key is not in
/// it any more, which is said.
fn copy_address(address: &str, masked: bool, model: &Entity<AppModel>) -> Act {
    let (text, model) = (address.to_owned(), model.clone());
    act("r-copy-url", glyph::COPY, L("Copy the address", "Скопировать адрес"), move |_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        let said = if masked {
            L("The address is copied, without the personal key", "Адрес скопирован, без личного ключа")
        } else {
            L("The address is copied", "Адрес скопирован")
        };
        model.update(cx, |m, cx| m.say(said, ToastTone::Ok, cx));
    })
}

/// An HTTP source.
pub fn source(url: &str, model: &Entity<AppModel>) -> Vec<Line> {
    let site = bolttorrent_core::host_of(url);
    vec![
        copy_address(url, false, model).into(),
        copy("r-copy", L("Copy the site's name", "Скопировать имя сайта"), site, model).into(),
    ]
}

/// Asks all trackers of the torrent `hash`.
pub fn announce(hash: &str, model: &Entity<AppModel>) -> Act {
    let hash = hash.to_owned();
    on("r-announce", glyph::ANNOUNCE, L("Announce now", "Обновить трекеры"), model, move |m, cx| {
        let mut torrents = m.snap.iter().flat_map(|s| &s.torrents);
        let held = crate::views::details::held_back(torrents.find(|t| t.info_hash == hash));
        if let Some(text) = held {
            m.say(text, ToastTone::Info, cx);
        }
        let call = m.backend().swarm().reannounce(&hash);
        m.act(L("Couldn't announce", "Не удалось обратиться к трекерам"), call, cx).detach();
    })
}

/// A tracker of the torrent `hash`; `address` is its own, when it is known.
pub fn tracker(hash: &str, host: &str, address: Option<&TrackerRow>, model: &Entity<AppModel>) -> Vec<Line> {
    let all = vec![hash.to_owned()];
    let mut out = Vec::new();
    if let Some(a) = address {
        out.push(copy_address(&a.url, a.masked, model).into());
    }
    out.push(copy("r-copy", L("Copy the site's name", "Скопировать имя сайта"), host, model).into());
    out.push(Line::Rule);
    out.push(announce(hash, model).into());
    out.push(
        on("r-replace", glyph::EDIT, L("Replace the address…", "Заменить адрес…"), model, move |m, cx| {
            m.ask_replace_trackers(Some(all.clone()), cx)
        })
        .into(),
    );
    out
}

// ---- logs ------------------------------------------------------------------------------------------

/// A line of a log: `text` as it reads, `hash` of a torrent that is still here.
pub fn log_line(text: String, hash: Option<String>, model: &Entity<AppModel>) -> Vec<Line> {
    let mut out: Vec<Line> = vec![copy("r-copy", L("Copy the line", "Скопировать строку"), text, model).into()];
    if let Some(h) = hash {
        let (show, only) = (h.clone(), h);
        out.push(Line::Rule);
        out.push(
            on("r-show", glyph::LIST, L("Go to the torrent", "Перейти к торренту"), model, move |m, cx| {
                m.open_logs(false, cx);
                m.show_torrent(&show, cx);
            })
            .into(),
        );
        out.push(
            on("r-only", glyph::HISTORY, L("The log of this torrent", "Журнал этого торрента"), model, move |m, cx| {
                m.open_logs(false, cx);
                m.show_torrent(&only, cx);
                m.open_details(Some(only.clone()), Some(DetailsTab::Journal), cx);
            })
            .into(),
        );
    }
    out
}

/// A toast: its words, and away with it unless it holds the only way to cancel something.
/// A toast; `award`: it tells of an award or of a torrent that has grown, and can be told not to come again.
pub fn toast(text: String, id: u64, closes: bool, award: bool, model: &Entity<AppModel>) -> Vec<Line> {
    let none = text.trim().is_empty();
    // Said with another toast it would push this one away.
    let copied = act("r-copy", glyph::COPY, L("Copy", "Скопировать"), move |_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
    })
    .off(none);
    let mut out: Vec<Line> = vec![copied.into()];
    if closes {
        out.push(on("r-dismiss", glyph::CANCEL, L("Hide", "Скрыть"), model, move |m, cx| m.dismiss(id, cx)).into());
    }
    if award {
        out.extend([
            Line::Rule,
            on("r-award-line", "panel-bottom", L("Tell in the status bar", "Сообщать строкой внизу"), model, move |m, cx| {
                m.dismiss(id, cx);
                m.tell_awards(AwardNews::Line, cx)
            })
            .into(),
            on("r-award-none", "eye-off", L("Don't tell of new ones", "Не\u{a0}сообщать о\u{a0}новых"), model, move |m, cx| {
                m.dismiss(id, cx);
                m.silence_awards(cx)
            })
            .into(),
            award_settings(model).into(),
        ]);
    }
    out
}

// ---- the side column, Statistics, awards ------------------------------------------------------------

/// A torrent in a list of names: a finished download of the side column, one of the best. `opens`:
/// with its folder.
pub fn named(name: String, opens: bool, hash: Option<String>, model: &Entity<AppModel>) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    if let Some(h) = hash {
        let (show, whose) = (h.clone(), h.clone());
        out.push(
            on("r-details", "info", L("Details", "Подробнее"), model, move |m, cx| {
                m.open_details(Some(h.clone()), None, cx)
            })
            .into(),
        );
        out.push(
            on("r-show", glyph::LIST, L("Go to the torrent", "Перейти к торренту"), model, move |m, cx| {
                m.show_torrent(&show, cx)
            })
            .into(),
        );
        if opens {
            out.push(
                on("r-folder", glyph::FOLDER_OPEN, L("Open folder", "Открыть папку"), model, move |m, cx| {
                    m.open_folder_of(&whose, cx)
                })
                .into(),
            );
        }
    }
    out.push(Line::Rule);
    out.push(copy("r-copy", L("Copy name", "Скопировать название"), name, model).into());
    out
}

/// A day: what is said of it, and its month as a picture.
pub fn day(date: chrono::NaiveDate, said: String, model: &Entity<AppModel>) -> Vec<Line> {
    use chrono::Datelike as _;
    let month = date.with_day(1);
    vec![
        copy("r-copy", L("Copy", "Скопировать"), said, model).into(),
        on("r-month", "image", L("This month as a picture…", "Этот месяц картинкой…"), model, move |m, cx| {
            m.open_month_picture(month, cx)
        })
        .into(),
    ]
}

/// An award: its name, and what it is given for.
pub fn award(s: &crate::api::AwardState, model: &Entity<AppModel>) -> Vec<Line> {
    let name = award_words::name(s);
    let rule = award_words::rule_text(s);
    vec![
        Line::Head(name.into()),
        copy("r-copy", L("Copy name", "Скопировать название"), name, model).into(),
        copy(
            "r-copy-rule",
            L("Copy with what it is for", "Скопировать вместе с условием"),
            format!("{name}\n{rule}"),
            model,
        )
        .into(),
        Line::Rule,
        on("r-stats", "chart-column", L("Open Statistics", "Открыть статистику"), model, |m, cx| {
            m.open_achievements(false, None, cx);
            m.open_stats(cx);
        })
        .into(),
    ]
}

/// A row of Settings: its name, and the way back to how it was installed.
pub fn setting(
    name: SharedString,
    back: Option<impl Fn(&mut Window, &mut App) + 'static>,
) -> Vec<Line> {
    let text = name.to_string();
    let mut out: Vec<Line> = vec![
        Line::Head(name),
        act("r-copy", glyph::COPY, L("Copy its name", "Скопировать название"), move |_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
        })
        .into(),
    ];
    if let Some(back) = back {
        out.push(act("r-reset", "undo-2", L("Put back as installed", "Вернуть как при установке"), back).into());
    }
    out
}
