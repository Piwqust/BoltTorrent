//! The toolbar (`.t-tool`, 48 px): «Добавить торрент», the user's buttons (`layout::Tool`; a
//! right click on the toolbar chooses them), the search box (Ctrl+F) with the conditions it
//! understands, the table's view, the speed limits, Settings. The buttons that act on torrents
//! wake up with the selection. Where the words do not fit the buttons keep their icons, and
//! those that still do not fit wait under «⋯».

use crate::theme::KeyStop as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    Anchor, AnyElement, AppContext as _, Context, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, point, prelude::FluentBuilder as _,
    px,
};

use crate::{
    api::SpeedMode,
    format::speed,
    appearance::Density,
    i18n::{L, Lang, lang},
    layout::{RowOpen, Tool},
    model::{Gate, Lane, SettingsSection, UiEvent},
    prefs::Look,
    theme::{self, Palette},
    views::list::{SearchEscape, actions as row_actions, menu::{RowAct, playable}, query},
};

use super::{
    ClassicView, Frame, Pop, TOOL_H, pop,
    ui::{self, Btn, kbd, probe, tip, tok, tool_button, vsep},
};

/// The common limits the speed menu offers, in KiB/s.
const DOWN_STEPS: [u32; 5] = [1024, 2048, 5120, 10240, 20480];
const UP_STEPS: [u32; 5] = [256, 512, 1024, 2048, 5120];
const LIMITS_PROBE: &str = "cl-limits";
const VIEW_PROBE: &str = "cl-view";
const FIND_PROBE: &str = "cl-find-help";
const MORE_PROBE: &str = "cl-more";

/// A button of the toolbar as it is now.
struct Face {
    icon: &'static str,
    label: &'static str,
    hint: String,
    enabled: bool,
    /// What it turns on is on.
    on: bool,
}

/// What the buttons can do to the picked torrents now, worked out once for all of them: with
/// thousands of rows it is the dear part.
#[derive(Clone, Copy)]
struct Ready {
    start: bool,
    pause: bool,
    any: bool,
    up: bool,
    down: bool,
    play: bool,
}

/// The buttons that say their names where there is room; the rest are known by their icons.
fn named(t: Tool) -> bool {
    matches!(t, Tool::Link | Tool::Start | Tool::Pause | Tool::Remove)
}

fn key(text: &str, keys: &str) -> String {
    format!("{text} ({})", crate::keys::shown(keys))
}

/// The lines of a limit in the speed menu: none, the steps, and the one set now when it is not
/// a step. `set` runs with the chosen limit.
fn limit_lines(
    now: Option<u32>,
    steps: &[u32],
    set: fn(&mut ClassicView, Option<u32>, &mut Context<ClassicView>),
) -> Vec<Pop> {
    let mut out = vec![Pop::check(
        L("No limit", "Без предела"),
        now.is_none(),
        false,
        move |this, _, cx| set(this, None, cx),
    )];
    let mut all: Vec<u32> = steps.to_vec();
    if let Some(n) = now.filter(|n| !steps.contains(n)) {
        all.push(n);
        all.sort_unstable();
    }
    for k in all {
        out.push(Pop::check(
            speed(k as u64 * 1024),
            now == Some(k),
            false,
            move |this, _, cx| set(this, Some(k), cx),
        ));
    }
    out
}

impl ClassicView {
    /// Sets the download limit, keeping the upload one (`None`: no limit).
    fn set_down_limit(&mut self, kib: Option<u32>, cx: &mut Context<Self>) {
        self.set_limits(None, Some(kib), cx);
    }

    fn set_up_limit(&mut self, kib: Option<u32>, cx: &mut Context<Self>) {
        self.set_limits(Some(kib), None, cx);
    }

    /// The engine's limits with one of them changed (`Some(None)`: no limit).
    fn set_limits(
        &mut self,
        up: Option<Option<u32>>,
        down: Option<Option<u32>>,
        cx: &mut Context<Self>,
    ) {
        self.model.update(cx, |m, cx| {
            let Some(s) = m.engine_now() else {
                return;
            };
            let up = up.unwrap_or(s.upload_limit_kib);
            let down = down.unwrap_or(s.download_limit_kib);
            m.save_engine_settings(
                Lane::Settings,
                L(
                    "Couldn't change the speed limits",
                    "Не удалось сменить пределы скорости",
                ),
                move |s| (s.upload_limit_kib, s.download_limit_kib) = (up, down),
                move |b| b.set_limits(up, down),
                cx,
            );
        });
    }

    /// The speed menu under its button; a second press puts it away.
    fn press_limits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.put_away(pop::LIMITS, window, cx) {
            return;
        }
        let Some(b) = self.probes.borrow().get(LIMITS_PROBE).copied() else {
            return;
        };
        let Some(s) = self
            .model
            .read(cx)
            .snap
            .as_deref()
            .map(|s| s.settings.clone())
        else {
            return;
        };
        let quiet = s.speed_mode == SpeedMode::Quiet;
        let mut items = vec![Pop::Title(L("Download", "Загрузка"))];
        items.extend(limit_lines(
            s.download_limit_kib,
            &DOWN_STEPS,
            Self::set_down_limit,
        ));
        items.push(Pop::Sep);
        items.push(Pop::Title(L("Upload", "Отдача")));
        items.extend(limit_lines(
            s.upload_limit_kib,
            &UP_STEPS,
            Self::set_up_limit,
        ));
        items.push(Pop::Sep);
        items.push(Pop::check(
            L("Quiet upload", "Тихая отдача"),
            quiet,
            false,
            |this, _, cx| this.model.update(cx, |m, cx| m.toggle_quiet(cx)),
        ));
        items.push(Pop::item(
            L("Speed settings…", "Настройки скорости…"),
            Some("gauge"),
            |this, _, cx| {
                this.model.update(cx, |m, cx| {
                    m.open_settings(true, Some(SettingsSection::Speed), cx)
                });
            },
        ));
        let at = point(b.right(), b.bottom() + px(4.));
        self.popup_at(at, Some(Anchor::TopRight), pop::LIMITS, items, window, cx);
    }

    /// A press on the button of an open menu puts it away: true when it was there.
    fn put_away(&mut self, tag: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.menu_is(tag) {
            return false;
        }
        if self.row_menu.as_ref().is_some_and(|m| m.is_open()) {
            self.close_row_menu(window, cx);
        }
        true
    }

    /// A menu hanging from the button drawn under `probe`.
    fn hang(
        &mut self,
        probe: &'static str,
        tag: usize,
        items: Vec<Pop>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(b) = self.probes.borrow().get(probe).copied() else {
            return;
        };
        let at = point(b.right(), b.bottom() + px(4.));
        self.popup_at(at, Some(Anchor::TopRight), tag, items, window, cx);
    }

    /// How the table looks and what a double click does.
    fn press_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.put_away(pop::VIEW, window, cx) {
            return;
        }
        let l = self.layout(cx);
        let density = self.model.read(cx).prefs.appearance.density;
        let heights = Density::ALL
            .into_iter()
            .map(|d| {
                let name = match d {
                    Density::Compact => L("Compact", "Тесно"),
                    Density::Normal => L("Normal", "Обычно"),
                    Density::Comfortable => L("Roomy", "Просторно"),
                };
                Pop::check(name, density == d, false, move |this, _, cx| {
                    this.model.update(cx, |m, cx| {
                        let mut a = m.prefs.appearance.clone();
                        a.density = d;
                        m.set_appearance(a, cx);
                    });
                })
            })
            .collect();
        let opens = |done: bool| {
            let now = if done { l.open_done } else { l.open_active };
            RowOpen::ALL.into_iter().map(move |o| {
                Pop::check(o.name(), now == o, false, move |this, _, cx| {
                    this.edit_layout(cx, |l| {
                        if done {
                            l.open_done = o
                        } else {
                            l.open_active = o
                        }
                    })
                })
            })
        };
        let mut click = vec![Pop::Title(L("While it downloads", "Пока качается"))];
        click.extend(opens(false));
        click.push(Pop::Sep);
        click.push(Pop::Title(L("Once it is complete", "Когда скачано")));
        click.extend(opens(true));
        let items = vec![
            self.group_pop(cx),
            Pop::sub(L("Columns", "Колонки"), "columns-3", {
                let mut v = self.column_pops(cx);
                v.push(self.wide_pop(cx));
                v
            }),
            Pop::sub(L("Row height", "Высота строк"), "ruler", heights),
            Pop::sub(L("Double click", "Двойной щелчок"), "hand", click),
            Pop::Sep,
            Pop::check(
                L("Stripes", "Полосы через строку"),
                l.stripes,
                false,
                |this, _, cx| this.edit_layout(cx, |l| l.stripes = !l.stripes),
            ),
            Pop::check(
                L("Names coloured by state", "Цвет названия по статусу"),
                l.tint,
                false,
                |this, _, cx| this.edit_layout(cx, |l| l.tint = !l.tint),
            ),
            Pop::check(
                L("Hide empty filters", "Прятать пустые фильтры"),
                l.hide_empty,
                false,
                |this, _, cx| this.edit_layout(cx, |l| l.hide_empty = !l.hide_empty),
            ),
            Pop::check(
                L("Speed graph in the sidebar", "График скорости сбоку"),
                l.speed_card,
                false,
                |this, _, cx| this.edit_layout(cx, |l| l.speed_card = !l.speed_card),
            ),
            Pop::Sep,
            Pop::item(
                L("Layout settings…", "Настроить раскладку…"),
                Some("layout-dashboard"),
                |this, _, cx| {
                    this.model.update(cx, |m, cx| {
                        m.open_settings(true, Some(SettingsSection::Layout), cx)
                    });
                },
            ),
        ];
        self.hang(VIEW_PROBE, pop::VIEW, items, window, cx);
    }

    /// The conditions the search box understands, each put into it by a click.
    fn press_find_help(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.put_away(pop::FIND, window, cx) {
            return;
        }
        let mut items = vec![Pop::Title(L("Search with conditions", "Поиск с условиями"))];
        for (what, q) in query::examples() {
            items.push(Pop::item(format!("{what}   {q}"), None, move |this, window, cx| {
                let now = this.model.read(cx).search.trim_end().to_owned();
                // One that waits for its word keeps the caret right after the colon.
                let end = if q.ends_with(':') { "" } else { " " };
                let gap = if now.is_empty() { "" } else { " " };
                let text = format!("{now}{gap}{q}{end}");
                this.model.update(cx, |m, cx| m.set_search(text.clone(), cx));
                if let Some(s) = this.search.clone() {
                    super::after_menu(window, cx, move |window, cx| {
                        s.update(cx, |s, cx| {
                            s.set_value(text, window, cx);
                            s.focus(window, cx);
                        });
                    });
                }
            }));
        }
        items.push(Pop::Sep);
        items.push(Pop::Item {
            label: L(
                "Together they narrow; a minus before a word excludes it",
                "Условия складываются, минус перед словом исключает",
            )
            .into(),
            icon: None,
            checked: false,
            disabled: true,
            run: std::rc::Rc::new(|_, _, _| {}),
        });
        self.hang(FIND_PROBE, pop::FIND, items, window, cx);
    }

    /// The toolbar's own menu: which buttons it has.
    fn tools_menu(
        &mut self,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let l = self.layout(cx);
        let ready = self.ready(cx);
        let mut items = vec![Pop::Title(L("Toolbar", "Панель инструментов"))];
        for (i, group) in Tool::GROUPS.into_iter().enumerate() {
            if i > 0 {
                items.push(Pop::Sep);
            }
            for &t in group {
                let face = self.face(t, ready, cx);
                items.push(Pop::check(face.label, l.has_tool(t), false, move |this, _, cx| {
                    this.edit_layout(cx, |l| l.toggle_tool(t))
                }));
            }
        }
        items.push(Pop::Sep);
        items.push(Pop::check(
            L("Labels", "Подписи"),
            l.labels,
            false,
            |this, _, cx| this.edit_layout(cx, |l| l.labels = !l.labels),
        ));
        items.push(Pop::item(
            L("Reset the toolbar", "Вернуть как было"),
            Some("rotate-ccw"),
            |this, _, cx| {
                this.edit_layout(cx, |l| {
                    l.hidden_tools = Tool::EXTRA.to_vec();
                    l.labels = true;
                })
            },
        ));
        self.popup(at, items, window, cx);
    }

    fn ready(&self, cx: &gpui_kit::App) -> Ready {
        let (start, pause, any) = self.can_act(cx);
        let cursor = self.cursor(cx);
        let (up, down) = super::queue_room(self.model.read(cx), cursor.as_ref());
        Ready {
            start,
            pause,
            any,
            up,
            down,
            play: cursor.as_ref().is_some_and(playable),
        }
    }

    fn face(&self, t: Tool, r: Ready, cx: &gpui_kit::App) -> Face {
        let m = self.model.read(cx);
        let Ready {
            start: can_start,
            pause: can_pause,
            any,
            up: can_up,
            down: can_down,
            play,
        } = r;
        let f = |icon, label, hint: String, enabled| Face {
            icon,
            label,
            hint,
            enabled,
            on: false,
        };
        match t {
            // It adds any link in the clipboard, a magnet one or not.
            Tool::Link => f(
                "link",
                L("Link", "Ссылка"),
                key(
                    L(
                        "Add the links from the clipboard; several open “Add links”",
                        "Добавить ссылки из буфера обмена; несколько — в «Добавить ссылки»",
                    ),
                    "Ctrl+Shift+O",
                ),
                true,
            ),
            Tool::Create => f(
                "file-plus",
                L("Create torrent", "Создать торрент"),
                key(L("Create a .torrent", "Создать .torrent"), "Ctrl+N"),
                true,
            ),
            Tool::Search => f(
                "telescope",
                L("Search torrents", "Поиск торрентов"),
                L(
                    "Search for torrents through plugins and indexers",
                    "Искать торренты через плагины и индексаторы",
                )
                .to_owned(),
                true,
            ),
            Tool::Rss => f(
                "rss",
                L("RSS feeds", "RSS-ленты"),
                L("RSS feeds and their rules", "RSS-ленты и их правила").to_owned(),
                true,
            ),
            Tool::Start => f(
                "play",
                L("Start", "Старт"),
                L("Resume the selected torrents", "Запустить выбранные раздачи").to_owned(),
                can_start,
            ),
            Tool::Pause => f(
                "pause",
                L("Pause", "Пауза"),
                L("Pause the selected torrents", "Поставить выбранные на паузу").to_owned(),
                can_pause,
            ),
            Tool::Remove => f(
                "trash",
                L("Remove", "Удалить"),
                key(
                    L("Remove the selected torrents", "Удалить выбранные раздачи"),
                    "Del",
                ),
                any,
            ),
            Tool::Recheck => f(
                "file-check",
                L("Check files", "Проверить файлы"),
                key(L("Check the files", "Проверить файлы"), "Ctrl+Shift+R"),
                any,
            ),
            Tool::Announce => f(
                "megaphone",
                L("Announce now", "Обновить трекеры"),
                key(L("Ask the trackers now", "Спросить трекеры сейчас"), "Ctrl+Shift+U"),
                any,
            ),
            Tool::Edit => f(
                "square-pen",
                L("Category, tags, limits", "Категория, метки, пределы"),
                key(
                    L("Category, tags and limits", "Категория, метки и пределы"),
                    "Alt+Enter",
                ),
                any,
            ),
            Tool::QueueUp => f(
                "circle-chevron-up",
                L("Up in the queue", "Выше в очереди"),
                key(L("Up in the queue", "Выше в очереди"), "Alt+↑"),
                can_up,
            ),
            Tool::QueueDown => f(
                "circle-chevron-down",
                L("Down in the queue", "Ниже в очереди"),
                key(L("Down in the queue", "Ниже в очереди"), "Alt+↓"),
                can_down,
            ),
            // qBittorrent 5.3's "Open destination folder" (the selected torrent's).
            Tool::Folder => f(
                "folder-open",
                L("Open folder", "Открыть папку"),
                key(
                    L("Open destination folder", "Открыть папку назначения"),
                    "Ctrl+E",
                ),
                any,
            ),
            Tool::Play => f(
                "clapperboard",
                L("Play in your player", "Смотреть в плеере"),
                L("Play in your player", "Смотреть в плеере").to_owned(),
                play,
            ),
            Tool::Quiet => {
                let on = m
                    .snap
                    .as_deref()
                    .is_some_and(|s| s.settings.speed_mode == SpeedMode::Quiet);
                Face {
                    on,
                    ..f(
                        "feather",
                        L("Quiet upload", "Тихая отдача"),
                        key(
                            if on {
                                L("Quiet upload is on", "Тихая отдача включена")
                            } else {
                                L(
                                    "Quiet upload: leave the line to others",
                                    "Тихая отдача: уступить канал другим",
                                )
                            },
                            "Ctrl+Shift+Q",
                        ),
                        true,
                    )
                }
            }
            Tool::Stats => Face {
                on: m.stats_open,
                ..f(
                    "chart-column",
                    L("Statistics", "Статистика"),
                    L("Statistics", "Статистика").to_owned(),
                    true,
                )
            },
            Tool::Journal => f(
                "history",
                L("Event journal", "Журнал событий"),
                key(L("Event journal", "Журнал событий"), "Ctrl+Shift+E"),
                true,
            ),
            Tool::Mini => f(
                "picture-in-picture-2",
                L("Mini window", "Мини-окно"),
                key(L("Mini window", "Мини-окно"), "Ctrl+Shift+M"),
                true,
            ),
        }
    }

    fn run_tool(&mut self, t: Tool, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.clone();
        match t {
            Tool::Link => row_actions::add_from_clipboard(&model, cx),
            Tool::Create => model.update(cx, |m, cx| m.open_create(true, cx)),
            Tool::Search => model.update(cx, |m, cx| m.open_search(true, cx)),
            Tool::Rss => model.update(cx, |m, cx| m.open_rss(true, cx)),
            Tool::Start => self.start_selected(cx),
            Tool::Pause => self.pause_selected(cx),
            Tool::Remove => self.remove_selected(cx),
            Tool::Recheck => row_actions::run(&model, RowAct::Check, None, cx),
            Tool::Announce => row_actions::run(&model, RowAct::Announce, None, cx),
            Tool::Edit => row_actions::run(&model, RowAct::Edit, None, cx),
            Tool::Play => row_actions::run(&model, RowAct::Play, None, cx),
            Tool::QueueUp => self.queue_selected(true, cx),
            Tool::QueueDown => self.queue_selected(false, cx),
            Tool::Folder => {
                if let Some(t) = self.cursor(cx).or_else(|| self.targets(cx).into_iter().next()) {
                    row_actions::reveal(&model, &t, cx);
                }
            }
            Tool::Quiet => model.update(cx, |m, cx| m.toggle_quiet(cx)),
            Tool::Stats => model.update(cx, |m, cx| {
                if m.stats_open {
                    m.close_stats(cx)
                } else {
                    m.open_stats(cx)
                }
            }),
            Tool::Journal => model.update(cx, |m, cx| m.open_events(cx)),
            Tool::Mini => window.dispatch_action(Box::new(crate::app::ToggleMini), cx),
        }
    }

    /// A button of the toolbar; `words`: there is room for names.
    fn tool(
        &self,
        t: Tool,
        ready: Ready,
        words: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let face = self.face(t, ready, cx);
        let label = (words && named(t)).then_some(face.label);
        let kind = match (t, label) {
            (Tool::Link, _) => Btn::Outline,
            (_, Some(_)) => Btn::Plain,
            _ => Btn::Icon,
        };
        // What is on is told by its colour and a quiet ground.
        let on = face.on.then(|| {
            div()
                .absolute()
                .inset(px(4.))
                .left(px(3.))
                .right(px(3.))
                .rounded(theme::r(8.))
                .bg(p.amber.opacity(0.14))
        });
        div()
            .id(tool_id(t))
            .relative()
            .flex_shrink_0()
            .children(on)
            .child(
                tool_button(tool_id(t), kind, face.icon, label, face.enabled, p)
                    .debug_selector(move || tool_id(t).to_owned())
                    .when(face.on, |d| d.text_color(p.amber))
                    .tooltip(tip(face.hint))
                    .when(face.enabled, |b| {
                        b.on_click(cx.listener(move |this, _, window, cx| {
                            this.run_tool(t, window, cx)
                        }))
                    }),
            )
            .into_any_element()
    }
}

fn tool_id(t: Tool) -> &'static str {
    match t {
        Tool::Link => "cl-magnet",
        Tool::Create => "cl-create",
        Tool::Search => "cl-search",
        Tool::Rss => "cl-rss",
        Tool::Start => "cl-start",
        Tool::Pause => "cl-pause",
        Tool::Remove => "cl-remove",
        Tool::Recheck => "cl-recheck",
        Tool::Announce => "cl-announce",
        Tool::Edit => "cl-edit",
        Tool::QueueUp => "cl-q-up",
        Tool::QueueDown => "cl-q-down",
        Tool::Folder => "cl-open-dir",
        Tool::Play => "cl-play",
        Tool::Quiet => "cl-quiet",
        Tool::Stats => "cl-stats",
        Tool::Journal => "cl-journal",
        Tool::Mini => "cl-mini",
    }
}

/// How many buttons, taken from the groups in order, fit `room`: an icon is 32 px and a gap,
/// a rule parts the groups.
fn fitting(groups: &[Vec<(Tool, f32)>], room: f32) -> usize {
    let (mut used, mut n) = (0., 0);
    for g in groups {
        used += SEP_W;
        for (_, w) in g {
            used += w + TOOL_GAP;
            if used > room {
                return n;
            }
            n += 1;
        }
    }
    n
}

const TOOL_GAP: f32 = 6.;
/// A rule between groups (`ui::vsep`) and the gap after it.
const SEP_W: f32 = 13. + TOOL_GAP;
/// The search box's own key context (Esc empties it), shared with Tablo's.
const SEARCH: &str = "TorrentSearch";

fn placeholder() -> &'static str {
    L("Filter torrents", "Фильтр раздач")
}

/// The filter box's key, written as everywhere else.
const FIND_KEY: &str = "Ctrl+F";

impl ClassicView {
    /// The filter box's state and its wiring to `AppModel::search`, made on the first draw.
    fn ensure_search(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(s) = &self.search {
            return s.clone();
        }
        let initial = self.model.read(cx).search.clone();
        let state = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(placeholder());
            if !initial.is_empty() {
                s.set_value(initial, window, cx);
            }
            s
        });
        self.subs.push(
            cx.subscribe_in(&state, window, |this, state, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = state.read(cx).value().to_string();
                    this.model.update(cx, |m, cx| {
                        if m.search != v {
                            m.set_search(v, cx)
                        }
                    });
                } else if matches!(ev, InputEvent::PressEnter { .. }) && !this.rows.is_empty() {
                    this.select_at(0, false, cx);
                    window.focus(&this.table_focus, cx);
                }
            }),
        );
        // Another tab or "Show all" empties it; the placeholder follows the language.
        self.subs.push(
            cx.observe_in(&self.model, window, |this, model, window, cx| {
                let Some(state) = this.search.clone() else {
                    return;
                };
                let want = model.read(cx).search.clone();
                let relabel = this.search_lang != Some(lang());
                this.search_lang = Some(lang());
                state.update(cx, |s, cx| {
                    if s.value().as_ref() != want.as_str() {
                        s.set_value(want, window, cx);
                    }
                    if relabel {
                        s.set_placeholder(placeholder(), window, cx);
                    }
                });
            }),
        );
        // Ctrl+F.
        self.subs.push(cx.subscribe_in(
            &self.model,
            window,
            |this, model, ev: &UiEvent, window, cx| match ev {
                UiEvent::FocusSearch => {
                    if model.read(cx).look() != Look::Classic {
                        return;
                    }
                    if let Some(s) = this.search.clone() {
                        s.update(cx, |s, cx| {
                            s.focus(window, cx);
                            s.select_all(window, cx);
                        });
                    }
                }
                UiEvent::RowMenu(..) => {}
            },
        ));
        self.search = Some(state.clone());
        self.search_lang = Some(lang());
        state
    }

    pub(super) fn render_toolbar(
        &mut self,
        f: &Frame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = theme::colors(cx);
        let tk = tok(&p);
        // The layout may ask for icons only.
        let l = self.layout(cx);
        let mode = f.mode;
        let m = self.model.read(cx);
        let settings = m.snap.as_deref().map(|s| s.settings.clone());
        // The speed limits' words: what they take counts below.
        let kib = |k: Option<u32>| k.map_or_else(|| "∞".to_owned(), |k| speed(k as u64 * 1024));
        let (up_l, down_l) = settings.as_ref().map_or((None, None), |s| s.limits_now());
        let (up_l, down_l) = (kib(up_l), kib(down_l));

        let ready = self.ready(cx);
        // What has room: the names, then the icons, then «⋯» for the rest.
        let (text, small_text) = (theme::fs(12.5).as_f32(), theme::fs(10.5).as_f32());
        let add_words = L("Add torrent", "Добавить торрент");
        let add_short = L("Add", "Добавить");
        let word = |window: &mut Window, s: &str| {
            ui::text_w_in(window, s, text, FontWeight::SEMIBOLD) + 16. + 7. + 22. + 2.
        };
        let limits_w = ui::text_w_in(window, &down_l, text, FontWeight::MEDIUM)
            + ui::text_w_in(window, &up_l, text, FontWeight::MEDIUM)
            + 2. * 16.
            + 10.
            + 22.;
        // The search box: at its least as wide as its placeholder and key need at the text
        // size, so that neither is cut mid-word.
        let find_need = (10. + 16. + 8. + 8. + 26. + 10.
            + ui::text_w(window, placeholder(), text)
            + ui::text_w(window, &crate::keys::shown(FIND_KEY), small_text)
            + 12.)
            .clamp(200., 290.)
            .ceil();
        let room = window.viewport_size().width.as_f32() - 24.;
        let groups: Vec<Vec<Tool>> = Tool::GROUPS
            .iter()
            .map(|g| g.iter().copied().filter(|t| l.has_tool(*t)).collect::<Vec<_>>())
            .filter(|g: &Vec<Tool>| !g.is_empty())
            .collect();
        let sized = |words: bool, window: &mut Window| -> Vec<Vec<(Tool, f32)>> {
            groups
                .iter()
                .map(|g| {
                    g.iter()
                        .map(|&t| {
                            let w = if words && named(t) {
                                word(window, self.face(t, ready, cx).label)
                            } else {
                                32.
                            };
                            (t, w)
                        })
                        .collect()
                })
                .collect()
        };
        let width = |g: &[Vec<(Tool, f32)>]| -> f32 {
            g.iter()
                .map(|g| SEP_W + g.iter().map(|x| x.1 + TOOL_GAP).sum::<f32>())
                .sum()
        };
        // After the buttons: the box, the view, the limits and Settings.
        let rest = find_need + limits_w + 2. * 32. + 4. * TOOL_GAP;
        let (full, short) = (sized(true, window), sized(false, window));
        let words = l.labels && word(window, add_words) + width(&full) + rest <= room;
        let add_w = match (l.labels, words) {
            (false, _) => 32.,
            (true, true) => word(window, add_words),
            (true, false) => word(window, add_short),
        };
        let sizes = if words { full } else { short };
        let total: usize = groups.iter().map(Vec::len).sum();
        let free = room - add_w - rest;
        let fits = if width(&sizes) <= free {
            total
        } else {
            fitting(&sizes, free - 32. - TOOL_GAP)
        };
        let find_w = if words { (find_need + 40.).min(290.) } else { find_need };

        let add = tool_button(
            "cl-add",
            Btn::Primary,
            "plus",
            match (l.labels, words) {
                (false, _) => None,
                (true, false) => Some(add_short),
                (true, true) => Some(add_words),
            },
            true,
            &p,
        )
        .tooltip(tip(L(
            "Add a .torrent file or a link (Ctrl+O)",
            "Добавить .torrent-файл или ссылку (Ctrl+O)",
        )))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.model.update(cx, |m, cx| {
                m.open_gate(
                    Some(Gate {
                        kind: mode,
                        source: None,
                    }),
                    cx,
                )
            })
        }));
        let mut tools: Vec<AnyElement> = Vec::new();
        let mut left_out: Vec<Tool> = Vec::new();
        let mut n = 0;
        for g in &groups {
            for (i, &t) in g.iter().enumerate() {
                if n < fits {
                    if i == 0 {
                        tools.push(vsep(&p).into_any_element());
                    }
                    tools.push(self.tool(t, ready, words, &p, cx));
                } else {
                    left_out.push(t);
                }
                n += 1;
            }
        }
        if !left_out.is_empty() {
            tools.push(
                div()
                    .relative()
                    .flex_shrink_0()
                    .child(probe(self.probes.clone(), MORE_PROBE))
                    .child(
                        tool_button("cl-more", Btn::Icon, "ellipsis", None, true, &p)
                            .debug_selector(|| "cl-more".to_owned())
                            .when(!self.menu_is(pop::MORE), |d| {
                                d.tooltip(tip(L("More buttons", "Ещё кнопки")))
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if this.put_away(pop::MORE, window, cx) {
                                    return;
                                }
                                let ready = this.ready(cx);
                                let items = left_out
                                    .iter()
                                    .map(|&t| {
                                        let face = this.face(t, ready, cx);
                                        Pop::Item {
                                            label: face.label.into(),
                                            icon: Some(face.icon),
                                            checked: face.on,
                                            disabled: !face.enabled,
                                            run: std::rc::Rc::new(move |this, window, cx| {
                                                this.run_tool(t, window, cx)
                                            }),
                                        }
                                    })
                                    .collect();
                                this.hang(MORE_PROBE, pop::MORE, items, window, cx);
                            })),
                    )
                    .into_any_element(),
            );
        }

        // The filter box.
        let state = self.ensure_search(window, cx);
        let focused = state.focus_handle(cx).is_focused(window);
        let empty = state.read(cx).value().trim().is_empty();
        let (chip_hover, chip_ink) = (p.raise_2, p.text);
        let help = div()
            .id("cl-find-help")
            .debug_selector(|| "cl-find-help".to_owned())
            .relative()
            .flex_shrink_0()
            .size(px(22.))
            .rounded(theme::r(5.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(chip_hover).text_color(chip_ink))
            .child(probe(self.probes.clone(), FIND_PROBE))
            .child(theme::svg_icon_inherit("list-filter", 16.))
            .when(!self.menu_is(pop::FIND), |d| {
                d.tooltip(tip(L(
                    "Conditions: size, ratio, date, tag…",
                    "Условия: размер, рейтинг, дата, метка…",
                )))
            })
            // The press is not the field's.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                cx.stop_propagation();
                window.prevent_default();
            })
            .on_click(cx.listener(|this, _, window, cx| this.press_find_help(window, cx)));
        let field = state.clone();
        let find = div()
            .id("cl-find")
            .key_context(SEARCH)
            .on_action(cx.listener(|this, _: &SearchEscape, window, cx| {
                this.model
                    .update(cx, |m, cx| m.set_search(String::new(), cx));
                window.focus(&this.table_focus, cx);
            }))
            // The whole box is the field: a press on its icon, its key hint or its padding
            // puts the caret in it too (a press on the text places the caret itself).
            .cursor_text()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !field.focus_handle(cx).is_focused(window) {
                    field.update(cx, |s, cx| s.focus(window, cx));
                }
                // The layout's root would hand the keys to the table otherwise.
                window.prevent_default();
            })
            .ml_auto()
            .flex_shrink_0()
            .w(px(find_w))
            .h(px(32.))
            .rounded(theme::r(8.))
            .bg(tk.card)
            .border_1()
            .border_color(if focused { p.k.opacity(0.7) } else { p.line })
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(10.))
            .pr(px(4.))
            .text_color(p.text_3)
            .child(theme::svg_icon_inherit("search", 16.))
            .child(
                div().flex_1().min_w_0().text_color(p.text).child(
                    Input::new(&state)
                        .appearance(false)
                        .bordered(false)
                        .h(px(28.))
                        .px_0()
                        .text_size(theme::fs(12.5)),
                ),
            )
            .when(!focused && empty, |d| d.child(kbd(&crate::keys::shown(FIND_KEY), &p)))
            .child(help);

        // The speed limits; a click opens their menu.
        let quiet = settings.as_ref().is_some_and(|s| s.speed_mode == SpeedMode::Quiet);
        let (hover_bg, press_bg) = (p.raise_2, p.raise_3);
        let open = self.menu_is(pop::LIMITS) && self.row_menu.as_ref().is_some_and(|m| m.is_open());
        let value = |text: String, c| {
            div()
                .text_color(c)
                .font_weight(FontWeight::MEDIUM)
                .child(text)
        };
        let limits = div()
            .id("cl-limits")
            .relative()
            .flex_shrink_0()
            .h(px(32.))
            .rounded(theme::r(8.))
            .border_1()
            .border_color(if quiet {
                p.amber.opacity(0.45)
            } else {
                p.line_2
            })
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(10.))
            .text_color(p.text_2)
            .cursor_pointer()
            .key_stop()
            .when(open, |d| d.bg(press_bg))
            .when(!open, |d| d.hover(move |s| s.bg(hover_bg)))
            .active(move |s| s.bg(press_bg))
            .child(probe(self.probes.clone(), LIMITS_PROBE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(theme::svg_icon_inherit("arrow-down", 12.))
                    .child(value(down_l, p.text)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(theme::svg_icon_inherit("arrow-up", 12.))
                    .child(value(up_l, if quiet { p.amber } else { p.text })),
            )
            .when(!open, |d| {
                d.tooltip(tip(match (quiet, lang()) {
                    (true, Lang::En) => "Quiet upload is on. Click to change the speed limits",
                    (true, Lang::Ru) => {
                        "Включена тихая отдача. Нажмите, чтобы сменить пределы скорости"
                    }
                    (false, Lang::En) => "Speed limits: click to change them",
                    (false, Lang::Ru) => "Пределы скорости: нажмите, чтобы сменить",
                }))
            })
            // The menu opens on the press, so a second press can put it away.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    this.press_limits(window, cx);
                }),
            )
            .on_click(cx.listener(|this, ev: &gpui_kit::ClickEvent, window, cx| {
                if matches!(ev, gpui_kit::ClickEvent::Keyboard(_)) {
                    this.press_limits(window, cx);
                }
            }));

        let settings_btn = tool_button("cl-settings", Btn::Icon, "settings", None, true, &p)
            .tooltip(tip(L("Settings (Ctrl+,)", "Настройки (Ctrl+,)")))
            .on_click(cx.listener(|this, _, _, cx| {
                this.model
                    .update(cx, |m, cx| m.open_settings(true, None, cx));
            }));

        let view = div()
            .relative()
            .flex_shrink_0()
            .child(probe(self.probes.clone(), VIEW_PROBE))
            .child(
                tool_button("cl-view", Btn::Icon, "table-2", None, true, &p)
                    .debug_selector(|| "cl-view".to_owned())
                    .when(!self.menu_is(pop::VIEW), |d| {
                        d.tooltip(tip(L(
                            "The table's view: groups, columns, row height",
                            "Вид таблицы: группы, колонки, высота строк",
                        )))
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.press_view(window, cx))),
            );

        div()
            .id("cl-toolbar")
            .debug_selector(|| "cl-toolbar".to_owned())
            // A right click chooses the buttons, as in other programs' toolbars.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                    this.tools_menu(ev.position, window, cx)
                }),
            )
            .h(px(TOOL_H))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .bg(p.bg_2)
            .border_b_1()
            .border_color(p.line)
            .child(add)
            .children(tools)
            .child(find)
            .child(view)
            .child(limits)
            .child(settings_btn)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_buttons_that_do_not_fit_are_counted() {
        let g = vec![
            vec![(Tool::Link, 32.), (Tool::Rss, 32.)],
            vec![(Tool::Start, 32.), (Tool::Pause, 32.)],
        ];
        let all = 2. * SEP_W + 4. * (32. + TOOL_GAP);
        assert_eq!(fitting(&g, all), 4);
        assert_eq!(fitting(&g, all - 1.), 3);
        assert_eq!(fitting(&g, SEP_W + 32. + TOOL_GAP), 1);
        assert_eq!(fitting(&g, 0.), 0);
    }
}
