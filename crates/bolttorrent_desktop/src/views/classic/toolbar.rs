//! The toolbar (`.t-tool`, 48 px): add, magnet | start, pause, remove | up and down the queue |
//! the filter box (Ctrl+F) | the speed limits | Settings. The buttons that act on torrents wake
//! up with the selection. Below 1100 px the middle buttons keep only their icons. The speed
//! limits open a menu of common limits, quiet upload and the way to Settings.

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
    i18n::{L, Lang, lang},
    model::{Gate, Lane, SettingsSection, UiEvent},
    prefs::Look,
    theme,
    views::list::SearchEscape,
};

use super::{
    ClassicView, Frame, Pop, TOOL_H, pop,
    ui::{self, Btn, kbd, probe, tip, tok, tool_button, vsep},
};

/// The common limits the speed menu offers, in KiB/s.
const DOWN_STEPS: [u32; 5] = [1024, 2048, 5120, 10240, 20480];
const UP_STEPS: [u32; 5] = [256, 512, 1024, 2048, 5120];
const LIMITS_PROBE: &str = "cl-limits";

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
        if self.menu_is(pop::LIMITS) {
            if self.row_menu.as_ref().is_some_and(|m| m.is_open()) {
                self.close_row_menu(window, cx);
            }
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
}

/// Below this window width the toolbar gets compact.
const NARROW: f32 = 1100.;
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
        // The layout may ask for icons only (Settings → «Раскладка»).
        let labels = self.layout(cx).labels;
        let small = window.viewport_size().width.as_f32() < NARROW;
        let narrow = small || !labels;
        let (can_start, can_pause, can_remove) = self.can_act(cx);
        // Not past the queue's first and last places.
        let (can_up, can_down) = self.queue_room(cx);
        let mode = f.mode;
        let m = self.model.read(cx);
        let settings = m.snap.as_deref().map(|s| s.settings.clone());

        let label = |full: &'static str| (!narrow).then_some(full);

        let add = tool_button(
            "cl-add",
            Btn::Primary,
            "plus",
            match (labels, narrow) {
                (false, _) => None,
                (true, true) => Some(L("Add", "Добавить")),
                (true, false) => Some(L("Add torrent", "Добавить торрент")),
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
        // It adds any link in the clipboard, a magnet one or not.
        let magnet = tool_button(
            "cl-magnet",
            Btn::Outline,
            "link",
            labels.then_some(L("Link", "Ссылка")),
            true,
            &p,
        )
        .tooltip(tip(L(
            "Add the links from the clipboard; several open “Add links” (Ctrl+Shift+O)",
            "Добавить ссылки из буфера обмена; несколько — в «Добавить ссылки» (Ctrl+Shift+O)",
        )))
        .on_click(cx.listener(|this, _, _, cx| {
            crate::views::list::actions::add_from_clipboard(&this.model, cx)
        }));

        let act = |id: &'static str,
                   icon: &'static str,
                   full: &'static str,
                   hint: &'static str,
                   on: bool| {
            let kind = if narrow { Btn::Icon } else { Btn::Plain };
            tool_button(id, kind, icon, label(full), on, &p).tooltip(tip(hint))
        };
        let start = act(
            "cl-start",
            "play",
            L("Start", "Старт"),
            L(
                "Resume the selected torrents",
                "Запустить выбранные раздачи",
            ),
            can_start,
        )
        .when(can_start, |b| {
            b.on_click(cx.listener(|this, _, _, cx| this.start_selected(cx)))
        });
        let pause = act(
            "cl-pause",
            "pause",
            L("Pause", "Пауза"),
            L(
                "Pause the selected torrents",
                "Поставить выбранные на паузу",
            ),
            can_pause,
        )
        .when(can_pause, |b| {
            b.on_click(cx.listener(|this, _, _, cx| this.pause_selected(cx)))
        });
        let remove = act(
            "cl-remove",
            "trash",
            L("Remove", "Удалить"),
            L(
                "Remove the selected torrents (Del)",
                "Удалить выбранные раздачи (Del)",
            ),
            can_remove,
        )
        .when(can_remove, |b| {
            b.on_click(cx.listener(|this, _, _, cx| this.remove_selected(cx)))
        });
        let up = tool_button("cl-q-up", Btn::Icon, "circle-chevron-up", None, can_up, &p)
            .tooltip(tip(L("Up in the queue (Alt+↑)", "Выше в очереди (Alt+↑)")))
            .when(can_up, |b| {
                b.on_click(cx.listener(|this, _, _, cx| this.queue_selected(true, cx)))
            });
        let down = tool_button("cl-q-down", Btn::Icon, "circle-chevron-down", None, can_down, &p)
            .tooltip(tip(L(
                "Down in the queue (Alt+↓)",
                "Ниже в очереди (Alt+↓)",
            )))
            .when(can_down, |b| {
                b.on_click(cx.listener(|this, _, _, cx| this.queue_selected(false, cx)))
            });
        // qBittorrent 5.3's "Open destination folder" (the selected torrent's, as Ctrl+E).
        let can_open = can_remove;
        let open_dir = tool_button("cl-open-dir", Btn::Icon, "folder-open", None, can_open, &p)
            .tooltip(tip(L(
                "Open destination folder (Ctrl+E)",
                "Открыть папку назначения (Ctrl+E)",
            )))
            .when(can_open, |b| {
                b.on_click(cx.listener(|this, _, _, cx| {
                    if let Some(t) = this.cursor(cx).or_else(|| this.targets(cx).into_iter().next())
                    {
                        crate::views::list::actions::reveal(&this.model, &t, cx);
                    }
                }))
            });

        // The filter box.
        let state = self.ensure_search(window, cx);
        let focused = state.focus_handle(cx).is_focused(window);
        let empty = state.read(cx).value().trim().is_empty();
        // Compact, the box is as wide as its placeholder and key need at the text size (never
        // cut mid-word), up to its full width; it keeps that width while typing.
        let find_w = if small {
            let need = 10.
                + 16.
                + 8.
                + 8.
                + 8.
                + 2.
                + ui::text_w(window, placeholder(), theme::fs(12.5).as_f32())
                + ui::text_w(window, FIND_KEY, theme::fs(10.5).as_f32())
                + 12.;
            need.clamp(180., 250.).ceil()
        } else {
            250.
        };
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
            .pr(px(8.))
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
            .when(!focused && empty, |d| d.child(kbd(FIND_KEY, &p)));

        // The speed limits; a click opens them in Settings.
        let kib = |k: Option<u32>| k.map_or_else(|| "∞".to_owned(), |k| speed(k as u64 * 1024));
        let (up_l, down_l) = settings.as_ref().map_or((None, None), |s| s.limits_now());
        let (up_l, down_l) = (kib(up_l), kib(down_l));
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

        div()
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
            .child(magnet)
            .child(vsep(&p))
            .child(start)
            .child(pause)
            .child(remove)
            .child(vsep(&p))
            .child(up)
            .child(down)
            .child(vsep(&p))
            .child(open_dir)
            .child(find)
            .child(limits)
            .child(settings_btn)
            .into_any_element()
    }
}
