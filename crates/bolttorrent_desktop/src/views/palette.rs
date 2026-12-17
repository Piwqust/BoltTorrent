//! Command Palette (`Ctrl+P`): instant keyboard-first launcher for actions, torrents, and
//! settings sections, modeled after Raycast / Linear / Zed.

use gpui_kit::component::input::{Input, InputEvent, InputState};

use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div, point, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{AfterDone, Kind, SpeedMode, StateName, Torrent},
    format::{bytes, speed},
    i18n::{L, Lang, count, lang},
    model::{AppModel, Gate, SettingsSection, ViewMode},
    prefs::Look,
    present::{content_glyph, state_word},
    tabs::TabId,
    theme::{self, Palette, glyph, size as sz},
    views::{
        list::{
            actions as row_actions,
            menu::{RowAct, can_force, can_super_seed, force_label, playable, super_seed_label},
        },
        smoke,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Actions,
    Torrents,
    Settings,
}

impl Group {
    fn label(self) -> &'static str {
        match self {
            Group::Actions => L("Actions", "Действия"),
            Group::Torrents => L("Torrents", "Торренты"),
            Group::Settings => L("Settings", "Настройки"),
        }
    }
}

#[derive(Clone)]
enum PaletteAction {
    Mode(Kind),
    /// Air and Intake into one tab, or back into two.
    ToggleMerge,
    Stats,
    Achievements,
    /// The list «Что починить» (`views::fixes`).
    Fixes,
    AddTorrent,
    CreateTorrent,
    ToggleQuiet,
    CycleTheme,
    ToggleLang,
    ToggleHero,
    ToggleMini,
    ToggleView,
    OpenSearch,
    OpenSearchPlugins,
    OpenRss,
    OpenLogs,
    OpenSettings(Option<SettingsSection>),
    PauseAll(Kind),
    ResumeAll(Kind),
    OpenTorrent(Kind, String),
    SetLook(Look),
    /// A panel into a window of its own, or back (`views::popout`).
    Detach(crate::layout::Panel),
    /// A change of the arrangement (`layout.rs`).
    Arrange(fn(&mut crate::layout::Layout)),
    /// A torrent command on the picked rows or the selected one.
    Row(RowAct),
    AddLinks,
    Events,
    Health,
    /// Settings → General → «Обновления», looking for a new version.
    Updates,
    AfterDone(AfterDone),
    /// Pauses (true) or resumes the open tab's session (`views::session_ctl`).
    Session(bool),
    Lock,
}

struct PaletteItem {
    group: Group,
    svg: Option<&'static str>,
    glyph: Option<char>,
    accent: Option<Hsla>,
    title: String,
    subtitle: Option<String>,
    shortcut: Option<&'static str>,
    action: PaletteAction,
}

type Command<A> = (&'static str, String, &'static str, Option<&'static str>, A);

/// Commands that are not about one torrent: several links, the journal, after-done.
fn more_actions(after: AfterDone) -> Vec<Command<PaletteAction>> {
    let mut out: Vec<Command<PaletteAction>> = vec![
        (
            "list-plus",
            L("Add several links…", "Добавить несколько ссылок…").to_owned(),
            "links magnets many bulk paste ссылки магнеты несколько",
            Some("Ctrl+Shift+O"),
            PaletteAction::AddLinks,
        ),
        (
            "history",
            L("Open the event journal", "Открыть журнал событий").to_owned(),
            "events journal history adapter tracker события журнал история",
            Some("Ctrl+Shift+E"),
            PaletteAction::Events,
        ),
        (
            "heart-pulse",
            L("Air health", "Здоровье Эфира").to_owned(),
            "health why not seeding adapter port incoming trackers vpn здоровье почему не раздаёт адаптер порт входящие трекеры",
            None,
            PaletteAction::Health,
        ),
        (
            "package",
            L("Check for updates", "Проверить обновления").to_owned(),
            "update upgrade new version release обновление обновить новая версия",
            None,
            PaletteAction::Updates,
        ),
        (
            "circle-stop",
            L("Pause the session", "Приостановить сессию").to_owned(),
            "session pause stop everything сессия пауза остановить всё",
            None,
            PaletteAction::Session(true),
        ),
        (
            "circle-play",
            L("Resume the session", "Продолжить сессию").to_owned(),
            "session resume start сессия продолжить",
            None,
            PaletteAction::Session(false),
        ),
        (
            "lock",
            L("Lock BoltTorrent", "Заблокировать BoltTorrent").to_owned(),
            "lock password блокировка пароль закрыть",
            Some("Ctrl+Alt+L"),
            PaletteAction::Lock,
        ),
    ];
    for (v, title) in [
        (
            AfterDone::Nothing,
            L(
                "When downloads finish: do nothing",
                "Когда всё скачается: ничего не делать",
            ),
        ),
        (
            AfterDone::Sleep,
            L(
                "When downloads finish: sleep",
                "Когда всё скачается: перевести в сон",
            ),
        ),
        (
            AfterDone::Shutdown,
            L(
                "When downloads finish: shut down",
                "Когда всё скачается: выключить компьютер",
            ),
        ),
    ] {
        if v != after {
            out.push((
                "power",
                title.to_owned(),
                "after done finish sleep shutdown power сон выключить после",
                None,
                PaletteAction::AfterDone(v),
            ));
        }
    }
    out
}

/// The torrent commands the palette offers for the selection; `t` is its first torrent.
fn selection_commands(t: &Torrent) -> Vec<Command<RowAct>> {
    let intake = t.kind == Kind::Intake;
    let mut out: Vec<Command<RowAct>> = vec![
        (
            "square-pen",
            L("Category, tags, limits…", "Категория, метки, пределы…").to_owned(),
            "category tags limits edit speed категория метки пределы",
            Some("Alt+Enter"),
            RowAct::Edit,
        ),
        (
            "pencil",
            L("Rename the torrent…", "Переименовать раздачу…").to_owned(),
            "rename name title переименовать название имя",
            Some("F2"),
            RowAct::Rename,
        ),
        (
            "file-check",
            L("Check files", "Проверить файлы").to_owned(),
            "check recheck verify hash проверить",
            Some("Ctrl+Shift+R"),
            RowAct::Check,
        ),
        (
            "megaphone",
            L("Announce now", "Обновить трекеры").to_owned(),
            "announce reannounce trackers peers трекеры анонс",
            Some("Ctrl+Shift+U"),
            RowAct::Announce,
        ),
        (
            "folder-open",
            L("Open folder", "Открыть папку").to_owned(),
            "open folder explorer reveal папка",
            Some("Ctrl+E"),
            RowAct::OpenFolder,
        ),
        (
            "copy",
            L("Copy name", "Скопировать название").to_owned(),
            "copy name скопировать название",
            Some("Ctrl+C"),
            RowAct::CopyName,
        ),
        (
            "magnet",
            L("Copy magnet link", "Скопировать magnet-ссылку").to_owned(),
            "copy magnet link скопировать ссылку",
            Some("Ctrl+Shift+C"),
            RowAct::CopyMagnet,
        ),
        (
            "hash",
            L("Copy info hash", "Скопировать хеш").to_owned(),
            "copy info hash скопировать хеш",
            None,
            RowAct::CopyHash,
        ),
        (
            "message-square",
            L("Copy comment", "Скопировать комментарий").to_owned(),
            "copy comment скопировать комментарий",
            None,
            RowAct::CopyComment,
        ),
        (
            "signpost",
            L("Copy content path", "Скопировать путь к содержимому").to_owned(),
            "copy content path folder скопировать путь папка",
            None,
            RowAct::CopyPath,
        ),
        (
            "save",
            L("Save .torrent…", "Сохранить .torrent…").to_owned(),
            "save export torrent file сохранить экспорт",
            Some("Ctrl+S"),
            RowAct::SaveTorrent,
        ),
        (
            "folder-input",
            if intake {
                L("Move files…", "Перенести файлы…")
            } else {
                L("Set location…", "Указать новое место…")
            }
            .to_owned(),
            "move location folder relocate перенести место папка",
            // No key of its own (Ctrl+Alt+R resumes every torrent of the tab).
            None,
            if intake {
                RowAct::MoveFiles
            } else {
                RowAct::Relocate
            },
        ),
        (
            "user-plus",
            L("Add peers…", "Добавить пиров…").to_owned(),
            "add peers ip connect пиры добавить",
            None,
            RowAct::AddPeers,
        ),
        (
            "settings-2",
            L("Torrent options", "Параметры раздачи").to_owned(),
            "options settings torrent параметры раздачи",
            None,
            RowAct::Options,
        ),
    ];
    if t.info_hash_v2.is_some() {
        out.push((
            "hash",
            L("Copy info hash v2", "Скопировать хеш v2").to_owned(),
            "copy info hash v2 bep52 скопировать хеш",
            None,
            RowAct::CopyHashV2,
        ));
    }
    if can_force(t) {
        out.push((
            "fast-forward",
            force_label(t).to_owned(),
            "force start queue вне очереди принудительно",
            Some("Ctrl+Shift+F"),
            RowAct::Force,
        ));
    }
    if can_super_seed(t) {
        out.push((
            "sprout",
            super_seed_label(t).to_owned(),
            "super seeding superseed суперсид",
            None,
            RowAct::SuperSeed,
        ));
    }
    if playable(t) {
        out.push((
            "clapperboard",
            L("Play in your player", "Смотреть в плеере").to_owned(),
            "play watch player video смотреть плеер",
            // No key of its own (Ctrl+Alt+P pauses every torrent of the tab).
            None,
            RowAct::Play,
        ));
    }
    if intake && t.queue_pos.is_some() && !t.finished {
        out.push((
            "arrow-up-to-line",
            L("Top of the queue", "Первой в очереди").to_owned(),
            "queue top first очередь первой",
            Some("Alt+Home"),
            RowAct::QueueTop,
        ));
        out.push((
            "arrow-down-to-line",
            L("Bottom of the queue", "Последней в очереди").to_owned(),
            "queue bottom last очередь последней",
            Some("Alt+End"),
            RowAct::QueueBottom,
        ));
    }
    out
}

fn section_keywords(s: SettingsSection) -> &'static str {
    match s {
        SettingsSection::General => {
            "update version release обновление версия language folder data eta seconds tray startup launch awake lock password confirm remove exit recheck title session paused mark of the web motw smartscreen default apps magnet associations язык папка секунды трей автозапуск блокировка пароль подтверждение удаление выход заголовок"
        }
        SettingsSection::Appearance => {
            "theme colors accent font size density dark light corners mica motion smooth scroll тема цвет шрифт размер оформление тёмная светлая углы анимация прокрутка"
        }
        SettingsSection::Layout => {
            "tabs panels columns dock tiles move status bar вкладки панели колонки плитки раскладка строка состояния"
        }
        SettingsSection::Notifications => super::settings::ALERTS_KEYWORDS,
        SettingsSection::Downloads => {
            "add dialog paused stopped stop condition queue top duplicate merge trackers content layout subfolder excluded names extension tmm category watch folders move incomplete unfinished .!qb preallocate disk space guard recycle bin delete qbittorrent import migrate импорт переход добавление папки категории автопапки перенос недокачанные место корзина"
        }
        SettingsSection::Speed => {
            "limit upload download quiet bandwidth schedule hours days weekdays weekends utp lan overhead скорость лимит тихо расписание часы дни будни выходные"
        }
        SettingsSection::Connections => {
            "peers slots ratio queue slow inactive idle share action super seeding requests country geoip host dns очередь пиры порты предел слоты страна хост"
        }
        SettingsSection::Network => {
            "vpn adapter kill switch dht utp encryption port upnp nat-pmp lsd tracker announce tier embedded i2p sam b32 mixed tunnels pex адаптер сеть шифрование порт роутер трекер туннели"
        }
        SettingsSection::Privacy => {
            "blocklist proxy socks anonymous ban cidr range прокси приватность блокировка диапазон анонимный"
        }
        SettingsSection::Search => "torznab jackett prowlarr indexers plugins python tabs индексаторы поиск плагины",
        SettingsSection::Rss => super::settings::RSS_KEYWORDS,
        SettingsSection::Access => {
            "http api localhost loopback port webui web ui qbittorrent vuetorrent sonarr radarr remote https dyndns доступ порт веб-интерфейс"
        }
        SettingsSection::Advanced => {
            "log level file backup rotate diagnostics debug trace timeout connect read write dht bootstrap refresh interval shutdown quit журнал файл копия таймаут узлы обновление выход"
        }
        SettingsSection::Keys => "hotkeys keyboard shortcuts клавиши команды",
    }
}

pub struct PaletteView {
    model: Entity<AppModel>,
    focus: FocusHandle,
    back: Option<FocusHandle>,
    input: Option<Entity<InputState>>,
    query: String,
    _sub: Option<Subscription>,
    was_open: bool,
    selected: usize,
    scroll: ScrollHandle,
    /// The language of the box's placeholder.
    input_lang: Option<Lang>,
}

impl PaletteView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: cx.focus_handle(),
            back: None,
            input: None,
            query: String::new(),
            _sub: None,
            was_open: false,
            selected: 0,
            scroll: ScrollHandle::new(),
            input_lang: None,
        }
    }

    fn ensure_input(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        let ph = L(
            "Type a command, setting, or torrent…",
            "Введите команду, настройку или торрент…",
        );
        let relabel = self.input_lang.replace(lang()) != Some(lang());
        if let Some(inp) = &self.input {
            if relabel {
                inp.update(cx, |s, cx| s.set_placeholder(ph, window, cx));
            }
            return inp.clone();
        }
        let inp = cx.new(|cx| InputState::new(window, cx).placeholder(ph));
        let sub = cx.subscribe_in(&inp, window, |this, state, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.query = state.read(cx).value().to_string();
                this.selected = 0;
                this.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify();
            }
        });
        self._sub = Some(sub);
        self.input = Some(inp.clone());
        inp
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.open_palette(false, cx));
        if let Some(back) = self.back.take() {
            window.focus(&back, cx);
        }
    }

    fn execute(&mut self, action: PaletteAction, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        match action {
            PaletteAction::Row(act) => return row_actions::run(&self.model, act, None, cx),
            PaletteAction::AfterDone(v) => return row_actions::set_after_done(&self.model, v, cx),
            _ => {}
        }
        self.model.update(cx, |m, cx| match action {
            PaletteAction::Row(_) | PaletteAction::AfterDone(_) => {}
            PaletteAction::AddLinks => m.open_links(Some(String::new()), cx),
            PaletteAction::Events => m.open_events(cx),
            PaletteAction::Health => m.open_health(true, cx),
            PaletteAction::Updates => m.look_for_updates(cx),
            PaletteAction::Mode(k) => m.set_mode(k, cx),
            PaletteAction::ToggleMerge => m.edit_tabs(|t| t.merged = !t.merged, cx),
            PaletteAction::Stats => m.open_stats(cx),
            PaletteAction::Achievements => m.open_achievements(true, None, cx),
            PaletteAction::Fixes => m.open_fixes(true, cx),
            PaletteAction::AddTorrent => m.open_gate(
                Some(Gate {
                    kind: m.mode,
                    source: None,
                }),
                cx,
            ),
            PaletteAction::CreateTorrent => m.open_create(true, cx),
            PaletteAction::ToggleQuiet => m.toggle_quiet(cx),
            PaletteAction::CycleTheme => m.cycle_theme(cx),
            PaletteAction::ToggleLang => {
                let next = match lang() {
                    Lang::En => Lang::Ru,
                    Lang::Ru => Lang::En,
                };
                m.set_lang(next, cx);
            }
            PaletteAction::ToggleHero => m.toggle_hero_compact(cx),
            PaletteAction::ToggleMini => cx.defer(super::mini::toggle),
            PaletteAction::ToggleView => {
                let next = match m.view {
                    ViewMode::Rows => ViewMode::Table,
                    ViewMode::Table => ViewMode::Rows,
                };
                m.set_view(next, cx);
            }
            PaletteAction::OpenSearch => m.open_search(true, cx),
            PaletteAction::OpenSearchPlugins => m.open_plugins(true, cx),
            PaletteAction::OpenRss => m.open_rss(true, cx),
            PaletteAction::OpenLogs => m.open_logs(true, cx),
            PaletteAction::Session(paused) => super::session_ctl::pause_in(m, paused, cx),
            PaletteAction::Lock => super::session_ctl::lock_in(m, cx),
            PaletteAction::OpenSettings(sec) => m.open_settings(true, sec, cx),
            PaletteAction::PauseAll(k) | PaletteAction::ResumeAll(k) => {
                let pause = matches!(action, PaletteAction::PauseAll(_));
                let what = row_actions::pause_what(pause);
                row_actions::batch_in(m, what, |b| b.pause_all(Some(k), pause), None, cx);
            }
            PaletteAction::OpenTorrent(k, hash) => {
                m.set_mode(k, cx);
                *m.selected.get_mut(k) = Some(hash.clone());
                m.open_details(Some(hash), None, cx);
            }
            PaletteAction::SetLook(l) => m.set_look(l, cx),
            PaletteAction::Detach(p) => cx.defer(move |cx| super::popout::toggle(cx, p)),
            PaletteAction::Arrange(edit) => m.edit_layout(edit, cx),
        });
    }

    fn build_items(&self, p: &Palette, cx: &App) -> Vec<PaletteItem> {
        let m = self.model.read(cx);
        let q = self.query.trim().to_lowercase();
        let matches = |hay: &str| q.is_empty() || hay.to_lowercase().contains(&q);
        let quiet_on = m
            .snap
            .as_deref()
            .is_some_and(|s| s.settings.speed_mode == SpeedMode::Quiet);
        let compact = m.hero_compact();
        let table = m.view == ViewMode::Table;
        let mode = m.mode;
        let arrangement = &m.prefs.layout;

        let mut items = Vec::new();

        // The tabs by the names the user gave them, with the key of their place in the bar.
        let tabs = m.tabs();
        let key_of = |t: TabId| -> Option<&'static str> {
            let shown = tabs.shown_as(t)?;
            ["Ctrl+1", "Ctrl+2", "Ctrl+3"]
                .get(tabs.index(shown)?)
                .copied()
        };
        let go = |t: TabId, what: &str| match lang() {
            Lang::En => format!("Switch to {} ({what})", tabs.name(t)),
            Lang::Ru => format!("Перейти: {} ({what})", tabs.name(t)),
        };
        let go_air = go(TabId::Air, L("seeding", "раздача"));
        let go_intake = go(TabId::Intake, L("downloads", "загрузки"));
        let go_stats = match lang() {
            Lang::En => format!("Open {}", tabs.name(TabId::Stats)),
            Lang::Ru => format!("Открыть: {}", tabs.name(TabId::Stats)),
        };
        let (air_name, intake_name) = (tabs.name(TabId::Air), tabs.name(TabId::Intake));
        let merge = if tabs.merged {
            match lang() {
                Lang::En => format!("Split into «{air_name}» and «{intake_name}»"),
                Lang::Ru => format!("Разделить на «{air_name}» и «{intake_name}»"),
            }
        } else {
            match lang() {
                Lang::En => format!("Merge «{air_name}» and «{intake_name}» into one tab"),
                Lang::Ru => format!("Объединить «{air_name}» и «{intake_name}» в одну вкладку"),
            }
        };
        let air_hay = format!("air seed upload эфир отдача {}", air_name.to_lowercase());
        let intake_hay = format!(
            "intake download приёмная загрузки {}",
            intake_name.to_lowercase()
        );

        // 1. Actions
        let (fixes_n, _) = super::fixes::tally(m);
        let fixes_label = match lang() {
            Lang::En => format!("What to fix: {}", super::fixes::count_text(fixes_n)),
            Lang::Ru => format!("Что починить: {}", super::fixes::count_text(fixes_n)),
        };
        let mut action_defs: Vec<(&str, &str, &str, Option<&'static str>, PaletteAction)> = vec![
            (
                "radio-tower",
                &go_air,
                &air_hay,
                key_of(TabId::Air),
                PaletteAction::Mode(Kind::Air),
            ),
            (
                "inbox",
                &go_intake,
                &intake_hay,
                key_of(TabId::Intake),
                PaletteAction::Mode(Kind::Intake),
            ),
            (
                "chart-column",
                &go_stats,
                "stats statistics traffic статистика трафик",
                key_of(TabId::Stats),
                PaletteAction::Stats,
            ),
            (
                "arrow-up-down",
                &merge,
                "merge split tabs together объединить разделить вкладки вместе",
                None,
                PaletteAction::ToggleMerge,
            ),
            (
                "trophy",
                L("Open awards", "Открыть награды"),
                "awards achievements badges trophies награды достижения значки",
                None,
                PaletteAction::Achievements,
            ),
            (
                "plus",
                L(
                    "Add torrent or magnet link…",
                    "Добавить торрент или magnet-ссылку…",
                ),
                "add torrent magnet open файл ссылка",
                Some("Ctrl+O"),
                PaletteAction::AddTorrent,
            ),
            (
                "file-plus",
                L("Create .torrent from folder…", "Создать .torrent из папки…"),
                "create make torrent создать торрент",
                Some("Ctrl+Shift+N"),
                PaletteAction::CreateTorrent,
            ),
            (
                if quiet_on { "rocket" } else { "feather" },
                if quiet_on {
                    L(
                        "Disable Quiet speed mode (Full speed)",
                        "Выключить тихий режим (полная скорость)",
                    )
                } else {
                    L("Enable Quiet speed mode", "Включить тихий режим скорости")
                },
                "quiet full speed cap тихий полная скорость",
                Some("Ctrl+Shift+Q"),
                PaletteAction::ToggleQuiet,
            ),
            (
                "sun-moon",
                L(
                    "Cycle theme (System / Dark / Light)",
                    "Сменить тему (Система / Тёмная / Светлая)",
                ),
                "theme dark light system тема тёмная светлая",
                Some("Ctrl+Shift+T"),
                PaletteAction::CycleTheme,
            ),
            (
                "picture-in-picture-2",
                L("Mini window", "Мини-окно"),
                "mini window мини-окно",
                Some("Ctrl+Shift+M"),
                PaletteAction::ToggleMini,
            ),
            (
                "external-link",
                if super::popout::is_open(cx, crate::layout::Panel::Stats) {
                    L(
                        "Statistics back into the main window",
                        "Вернуть статистику в главное окно",
                    )
                } else {
                    L(
                        "Statistics in a separate window",
                        "Статистика в отдельном окне",
                    )
                },
                "window detach pop out separate stats окно отдельное открепить статистика",
                None,
                PaletteAction::Detach(crate::layout::Panel::Stats),
            ),
            (
                "external-link",
                if super::popout::is_open(cx, crate::layout::Panel::Details) {
                    L(
                        "Details back into the main window",
                        "Вернуть подробности в главное окно",
                    )
                } else {
                    L(
                        "Details in a separate window",
                        "Подробности в отдельном окне",
                    )
                },
                "window detach pop out separate details окно отдельное открепить подробности",
                None,
                PaletteAction::Detach(crate::layout::Panel::Details),
            ),
            if arrangement.classic.pane == crate::layout::PaneDock::Right {
                (
                    "panel-bottom",
                    L(
                        "Classic: details pane under the table",
                        "Классика: подробности под таблицей",
                    ),
                    "layout pane dock bottom раскладка панель снизу",
                    None,
                    PaletteAction::Arrange(|l| l.classic.pane = crate::layout::PaneDock::Bottom),
                )
            } else {
                (
                    "panel-right",
                    L(
                        "Classic: details pane beside the table",
                        "Классика: подробности справа от таблицы",
                    ),
                    "layout pane dock right раскладка панель справа",
                    None,
                    PaletteAction::Arrange(|l| l.classic.pane = crate::layout::PaneDock::Right),
                )
            },
            if arrangement.tablo.inspector == crate::layout::InspectorDock::Left {
                (
                    "panel-right",
                    L("Tablo: inspector on the right", "Табло: инспектор справа"),
                    "layout inspector side right раскладка инспектор справа",
                    None,
                    PaletteAction::Arrange(|l| {
                        l.tablo.inspector = crate::layout::InspectorDock::Right
                    }),
                )
            } else {
                (
                    "panel-left",
                    L("Tablo: inspector on the left", "Табло: инспектор слева"),
                    "layout inspector side left раскладка инспектор слева",
                    None,
                    PaletteAction::Arrange(|l| {
                        l.tablo.inspector = crate::layout::InspectorDock::Left
                    }),
                )
            },
            (
                "layout-dashboard",
                if arrangement.tablo.hero {
                    L("Tablo: hide the row of tiles", "Табло: скрыть ряд плиток")
                } else {
                    L("Tablo: show the row of tiles", "Табло: показать ряд плиток")
                },
                "layout tiles hero row раскладка плитки ряд",
                None,
                PaletteAction::Arrange(|l| l.tablo.hero = !l.tablo.hero),
            ),
            (
                "layout-grid",
                L("Look: Tablo", "Вид: Табло"),
                "look layout tablo dashboard вид раскладка табло",
                None,
                PaletteAction::SetLook(Look::Tablo),
            ),
            (
                "table-2",
                L("Look: Classic", "Вид: Классика"),
                "look layout classic table qbittorrent вид раскладка классика таблица",
                None,
                PaletteAction::SetLook(Look::Classic),
            ),
            (
                "languages",
                match lang() {
                    Lang::En => "Switch language to Русский",
                    Lang::Ru => "Переключить язык на English",
                },
                "language english russian язык русский английский",
                None,
                PaletteAction::ToggleLang,
            ),
            (
                if compact {
                    "chevrons-down"
                } else {
                    "chevrons-up"
                },
                if compact {
                    L("Expand speed chart", "Развернуть график скорости")
                } else {
                    L(
                        "Collapse speed chart (Compact mode)",
                        "Свернуть график скорости (компактно)",
                    )
                },
                "chart hero collapse expand compact график свернуть развернуть",
                Some("Ctrl+H"),
                PaletteAction::ToggleHero,
            ),
            (
                if table { "rows" } else { "table-2" },
                if table {
                    L(
                        "Switch list to Card rows view",
                        "Переключить список в карточки",
                    )
                } else {
                    L("Switch list to Table view", "Переключить список в таблицу")
                },
                "view rows table list вид таблица строки карточки",
                None,
                PaletteAction::ToggleView,
            ),
            (
                "telescope",
                L("Search for torrents…", "Найти торрент…"),
                "search tracker indexer plugin поиск трекер плагин",
                Some("Ctrl+K"),
                PaletteAction::OpenSearch,
            ),
            (
                "puzzle",
                L("Search plugins…", "Поисковые плагины…"),
                "search plugins python nova engines install update поиск плагины питон установить обновить",
                None,
                PaletteAction::OpenSearchPlugins,
            ),
            (
                "rss",
                L("Open RSS feeds & auto-rules", "Открыть RSS-ленты и правила"),
                "rss feed auto rule лента",
                Some("Ctrl+R"),
                PaletteAction::OpenRss,
            ),
            (
                "scroll-text",
                L("Open App Log", "Открыть журнал программы"),
                "log debug errors журнал лог",
                Some("Ctrl+L"),
                PaletteAction::OpenLogs,
            ),
            (
                "settings",
                L("Open Settings", "Открыть настройки"),
                "settings preferences options настройки параметры",
                Some("Ctrl+,"),
                PaletteAction::OpenSettings(None),
            ),
            (
                "pause",
                if mode == Kind::Air {
                    L("Pause all in Air", "Поставить на паузу всё в Эфире")
                } else {
                    L("Pause all in Intake", "Поставить на паузу всё в Приёмной")
                },
                "pause stop all пауза все",
                // The keys pause the tab's list: the same torrents unless the tabs are merged.
                (!tabs.merged).then_some("Ctrl+Alt+P"),
                PaletteAction::PauseAll(mode),
            ),
            (
                "play",
                if mode == Kind::Air {
                    L("Resume all in Air", "Возобновить всё в Эфире")
                } else {
                    L("Resume all in Intake", "Возобновить всё в Приёмной")
                },
                "resume start all продолжить возобновить",
                (!tabs.merged).then_some("Ctrl+Alt+R"),
                PaletteAction::ResumeAll(mode),
            ),
        ];

        // Only while there is something to mend, and then first.
        if fixes_n > 0 {
            action_defs.insert(
                0,
                (
                    "triangle-alert",
                    &fixes_label,
                    "errors problems fix trouble ошибки проблемы починить неполадки",
                    None,
                    PaletteAction::Fixes,
                ),
            );
        }
        // The tiles and the rows are Tablo's: in Classic these would do nothing.
        let classic = m.look() == Look::Classic;
        for (svg, title, kw, sc, action) in action_defs {
            let tablo_only =
                matches!(action, PaletteAction::ToggleHero | PaletteAction::ToggleView);
            if classic && tablo_only {
                continue;
            }
            if matches(title) || matches(kw) {
                items.push(PaletteItem {
                    group: Group::Actions,
                    svg: Some(svg),
                    glyph: None,
                    accent: None,
                    title: title.to_owned(),
                    subtitle: None,
                    shortcut: sc,
                    action,
                });
            }
        }
        let after = m.app.as_ref().map_or(AfterDone::Nothing, |a| a.after_done);
        for (svg, title, kw, sc, action) in more_actions(after) {
            if matches(&title) || matches(kw) {
                items.push(PaletteItem {
                    group: Group::Actions,
                    svg: Some(svg),
                    glyph: None,
                    accent: None,
                    title,
                    subtitle: None,
                    shortcut: sc,
                    action,
                });
            }
        }

        // Commands on the selection, named after it. Without a query only the first few show,
        // so the list stays short; a word finds the rest.
        let targets = row_actions::targets(m, None);
        if let Some(first) = targets.first() {
            let subtitle = if targets.len() == 1 {
                first.name.clone()
            } else {
                count(
                    targets.len() as u64,
                    ["torrent", "torrents"],
                    ["раздача", "раздачи", "раздач"],
                )
            };
            let cap = if q.is_empty() { 3 } else { usize::MAX };
            for (svg, title, _, sc, act) in selection_commands(first)
                .into_iter()
                .filter(|c| matches(&c.1) || matches(c.2))
                .take(cap)
            {
                items.push(PaletteItem {
                    group: Group::Actions,
                    svg: Some(svg),
                    glyph: None,
                    accent: None,
                    title,
                    subtitle: Some(subtitle.clone()),
                    shortcut: sc,
                    action: PaletteAction::Row(act),
                });
            }
        }

        // 2. Torrents
        if let Some(snap) = m.snap.as_deref() {
            let mut torrents: Vec<&Torrent> = snap.torrents.iter().collect();
            torrents.sort_by_key(|t| {
                let active = (t.up_bps + t.down_bps) > 0 || t.state == StateName::Downloading;
                (!active, t.kind != mode, t.name.to_lowercase())
            });
            let cap = if q.is_empty() { 4 } else { 8 };
            for t in torrents
                .into_iter()
                .filter(|t| matches(&t.name) || t.tags.iter().any(|tag| matches(tag)))
                .take(cap)
            {
                let (k_color, _) = p.accent(t.kind);
                let kind_name = match t.kind {
                    Kind::Air => L("Air", "Эфир"),
                    Kind::Intake => L("Intake", "Приёмная"),
                };
                let sp = if t.down_bps > 0 {
                    format!("↓ {}", speed(t.down_bps))
                } else if t.up_bps > 0 {
                    format!("↑ {}", speed(t.up_bps))
                } else {
                    state_word(t).to_owned()
                };
                items.push(PaletteItem {
                    group: Group::Torrents,
                    svg: None,
                    glyph: Some(content_glyph(t.content)),
                    accent: Some(k_color),
                    title: t.name.clone(),
                    subtitle: Some(format!("{kind_name} · {} · {sp}", bytes(t.total_bytes))),
                    shortcut: None,
                    action: PaletteAction::OpenTorrent(t.kind, t.info_hash.clone()),
                });
            }
        }

        // 3. Settings sections
        let s_cap = if q.is_empty() {
            4
        } else {
            SettingsSection::ALL.len()
        };
        for s in SettingsSection::ALL
            .into_iter()
            .filter(|s| matches(s.label()) || matches(section_keywords(*s)))
            .take(s_cap)
        {
            items.push(PaletteItem {
                group: Group::Settings,
                svg: Some(super::settings::section_svg(s)),
                glyph: None,
                accent: None,
                title: format!("{} → {}", L("Settings", "Настройки"), s.label()),
                subtitle: None,
                shortcut: None,
                action: PaletteAction::OpenSettings(Some(s)),
            });
        }

        items
    }
}

impl gpui_kit::Render for PaletteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = self.model.read(cx).palette_open;
        let inp = self.ensure_input(window, cx);
        if open && !self.was_open {
            self.back = window.focused(cx);
            self.query.clear();
            self.selected = 0;
            self.scroll.set_offset(point(px(0.), px(0.)));
            inp.update(cx, |s, cx| s.set_value("", window, cx));
            let fh = inp.focus_handle(cx);
            window.focus(&fh, cx);
        } else if !open
            && self.was_open
            && let Some(back) = self.back.take()
        {
            window.focus(&back, cx);
        }
        self.was_open = open;

        if !open {
            return div().into_any_element();
        }

        let p = theme::colors(cx);
        let items = self.build_items(&p, cx);
        let found = items.len();
        if found > 0 && self.selected >= found {
            self.selected = found - 1;
        }
        let actions_for_keys: Vec<PaletteAction> = items.iter().map(|i| i.action.clone()).collect();
        let selected_idx = self.selected;

        let search_row = div()
            .px(px(16.))
            .py(px(12.))
            .border_b_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(10.))
            .child(theme::svg_icon("search", 16., p.k))
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(&inp)
                        .appearance(false)
                        .bordered(false)
                        .h(px(28.))
                        .px_0()
                        .text_size(theme::fs(15.)),
                ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(theme::r(5.))
                    .bg(p.raise_2)
                    .border_1()
                    .border_color(p.line)
                    .font_family(theme::font_mono())
                    .text_size(theme::fs(10.))
                    .text_color(p.text_3)
                    .child("Esc"),
            );

        let mut list = div()
            .id("palette-list")
            .track_scroll(&self.scroll)
            .max_h(px(390.))
            .overflow_y_scroll()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.));

        // Where each item sits among the list's children (group titles come between them), for
        // the arrow keys to scroll the right row into view.
        let mut child_ix: Vec<usize> = Vec::with_capacity(found);
        if items.is_empty() {
            list = list.child(
                div()
                    .py(px(36.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.))
                    .text_color(p.text_3)
                    .child(theme::svg_icon("search", 20., p.text_3))
                    .child(
                        div()
                            .text_size(theme::fs(13.))
                            .text_color(p.text_2)
                            .child(L("Nothing matches that search", "Ничего не найдено")),
                    )
                    .child(div().text_size(theme::fs(12.)).child(L(
                        "Commands, settings and torrents are found by their names.",
                        "Ищутся команды, разделы настроек и раздачи по названию.",
                    ))),
            );
        } else {
            let mut last_group: Option<Group> = None;
            let hover_bg = p.raise_2;
            let press_bg = p.raise_3;
            let mut children = 0;
            for (idx, item) in items.into_iter().enumerate() {
                if last_group != Some(item.group) {
                    last_group = Some(item.group);
                    children += 1;
                    list = list.child(
                        div()
                            .mt(px(if idx == 0 { 2. } else { 8. }))
                            .mb(px(3.))
                            .px(px(10.))
                            .font_family(theme::font_mono())
                            .text_size(theme::fs(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text_3)
                            .child(item.group.label().to_uppercase()),
                    );
                }
                child_ix.push(children);
                children += 1;
                let active = idx == selected_idx;
                let action = item.action;
                let icon_el = if let Some(svg) = item.svg {
                    // The chosen line's icon is solid.
                    theme::svg_icon_as(
                        svg,
                        16.,
                        if active {
                            item.accent.unwrap_or(p.k)
                        } else {
                            p.text_2
                        },
                        active,
                    )
                } else {
                    theme::icon_as(
                        item.glyph.unwrap_or(glyph::DOCUMENT),
                        16.,
                        item.accent.unwrap_or(p.text_2),
                        active,
                    )
                };

                list = list.child(
                    div()
                        .id(SharedString::from(format!("pal-item-{idx}")))
                        .relative()
                        .px(px(10.))
                        .py(px(8.))
                        .rounded(theme::r(8.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .cursor_pointer()
                        .border_1()
                        .map(|this| {
                            if active {
                                this.bg(if p.dark { p.raise_2 } else { p.menu })
                                    .border_color(p.line_2)
                            } else {
                                this.border_color(gpui_kit::transparent_black())
                                    .hover(move |s| s.bg(hover_bg))
                                    .active(move |s| s.bg(press_bg))
                            }
                        })
                        .when(active, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .left(px(3.))
                                    .top(px(8.))
                                    .bottom(px(8.))
                                    .w(px(2.5))
                                    .rounded_full()
                                    .bg(p.k),
                            )
                        })
                        .child(
                            div()
                                .flex_shrink_0()
                                .size(px(28.))
                                .rounded(theme::r(7.))
                                .bg(if active { p.k.opacity(0.16) } else { p.raise_2 })
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon_el),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                // One weight for every row: the highlight is the row's colour,
                                // so the title never reflows as it moves.
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(theme::fs(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text)
                                        .child(item.title),
                                )
                                .when_some(item.subtitle, |this, sub| {
                                    this.child(
                                        div()
                                            .truncate()
                                            .text_size(theme::fs(11.5))
                                            .text_color(p.text_3)
                                            .child(sub),
                                    )
                                }),
                        )
                        .when_some(item.shortcut, |this, sc| {
                            this.child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(theme::r(5.))
                                    .bg(p.raise_2)
                                    .border_1()
                                    .border_color(p.line)
                                    .font_family(theme::font_mono())
                                    .text_size(theme::fs(10.5))
                                    .text_color(p.text_2)
                                    .child(sc),
                            )
                        })
                        .when(active && item.shortcut.is_none(), |this| {
                            this.child(theme::svg_icon("arrow-right", 16., p.k))
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.execute(action.clone(), window, cx);
                        })),
                );
            }
        }

        if self.scroll.bounds().size.height <= px(0.) {
            window.request_animation_frame();
        }
        let list = div()
            .relative()
            .flex()
            .flex_col()
            .child(list)
            .children(crate::views::dialogs::scroll_thumb(&self.scroll, p.line_2));

        let footer = div()
            .px(px(14.))
            .py(px(8.))
            .bg(p.bg_2)
            .rounded_b(theme::r_in(14., 1.))
            .border_t_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .justify_between()
            .text_size(theme::fs(11.5))
            .text_color(p.text_3)
            .child(L(
                "↑↓ Navigate · ↵ Run · Esc Close",
                "↑↓ Выбор · ↵ Выполнить · Esc Закрыть",
            ))
            .child(div().child(count(
                found as u64,
                ["result", "results"],
                ["результат", "результата", "результатов"],
            )));

        let card = div()
            .id("palette-dlg")
            .track_focus(&self.focus)
            .occlude()
            .w(px(580.))
            .max_w(window.viewport_size().width - px(48.))
            .bg(p.surface)
            .border_1()
            .border_color(p.line_2)
            .rounded(theme::r(14.))
            .shadow(p.shadow())
            .overflow_hidden()
            .flex()
            .flex_col()
            .on_action(
                cx.listener(|this, _: &crate::app::CloseTop, window, cx| this.close(window, cx)),
            )
            // The highlight moves at once: keyboard moves never animate.
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, window, cx| {
                let k = e.keystroke.key.as_str();
                let row = |i: usize| child_ix.get(i).copied().unwrap_or(i);
                match k {
                    "down" if !actions_for_keys.is_empty() => {
                        this.selected = (this.selected + 1) % actions_for_keys.len();
                        this.scroll.scroll_to_item(row(this.selected));
                        cx.notify();
                        cx.stop_propagation();
                    }
                    "up" if !actions_for_keys.is_empty() => {
                        this.selected = if this.selected == 0 {
                            actions_for_keys.len() - 1
                        } else {
                            this.selected - 1
                        };
                        this.scroll.scroll_to_item(row(this.selected));
                        cx.notify();
                        cx.stop_propagation();
                    }
                    "enter" => {
                        if let Some(act) = actions_for_keys.get(this.selected).cloned() {
                            this.execute(act, window, cx);
                            cx.stop_propagation();
                        }
                    }
                    _ => {}
                }
            }))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(search_row)
            .child(list)
            .child(footer);

        let caps = 3. * sz::CAPTION_BUTTON;
        // A command menu is opened many times a day: it opens and closes at once, with no
        // motion to wait for (the `emil-animations` rule for things used a hundred times a day).
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                smoke("palette", &p)
                    .child(
                        div()
                            .id("palette-out-bar")
                            .absolute()
                            .top_0()
                            .left_0()
                            .right(px(caps))
                            .h(px(sz::TITLE_BAR))
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    )
                    .child(
                        div()
                            .id("palette-out")
                            .absolute()
                            .top(px(sz::TITLE_BAR))
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_start()
                    .justify_center()
                    .pt(px(80.))
                    .px(px(24.))
                    // Tab stays in the box: nothing of the window under the palette takes it.
                    .child(gpui_kit::base::FocusTrapElement::focus_trap(
                        card,
                        "palette-dlg",
                        &self.focus,
                    )),
            )
            .into_any_element()
    }
}
