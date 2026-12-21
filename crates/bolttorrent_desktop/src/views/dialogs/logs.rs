//! The app log (components/Logs.tsx): the engine's log lines as they come, with a level filter,
//! a search, a pause of the stream and a copy of what is shown. The lines are in
//! `AppModel::log_lines`; the list sticks to the bottom unless the reader scrolled up.
//!
//! Its first page is the engine's event journal (`AppModel::events`: adapter drops, finished
//! downloads, tracker errors, copies sent), what «Журнал» of the status bar opens: what happened,
//! for anybody. Then the refused addresses (`logs_peers`), and the log itself, for who looks for
//! a cause (Ctrl+L).

use crate::theme::KeyStop as _;
use std::rc::Rc;

use chrono::Datelike as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, Focusable as _, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    api::{EngineEvent, Kind, LogLevel, LogLine},
    format::{clock, day, month_short, weekday_short},
    i18n::{L, Lang, lang},
    model::{AppModel, SettingsSection, ToastTone},
    present::{EventTone, event_text, event_tone},
    theme::{self, Palette, glyph},
    views::dialogs::{
        Btn, DialogFocus, Frame, Shown, Size, btn, dialog, glyph_el, scroll_thumb, tip,
    },
};

/// What the window's journal shows: all of it but the rows the user cleared
/// (`EngineEvent::hidden`), and without Air's part while Air is off.
fn journal(m: &AppModel) -> Vec<&EngineEvent> {
    let air = m.air_on();
    m.events
        .iter()
        .filter(|e| !e.hidden && (air || (e.scope != Some(Kind::Air) && !e.kind.is_adapter())))
        .collect()
}

/// The events that match the search (name or text), newest first as the engine keeps them.
pub fn filter_events<'a>(events: &[&'a EngineEvent], q: &str) -> Vec<&'a EngineEvent> {
    let needle = q.trim().to_lowercase();
    events
        .iter()
        .copied()
        .filter(|e| {
            needle.is_empty()
                || e.text.to_lowercase().contains(&needle)
                || event_text(e).to_lowercase().contains(&needle)
                || e.name
                    .as_deref()
                    .is_some_and(|n| n.to_lowercase().contains(&needle))
        })
        .collect()
}

/// "12 Dec 15:49" for an event: the day is part of it, the journal spans weeks.
fn event_time(unix: u64) -> String {
    let d = crate::format::local(unix);
    format!("{} {}", day(d.date_naive()), clock(unix, false))
}

/// The same for the journal's column of mono text: a one-digit day takes two places, so the
/// months and times of all rows stand one under the other ("Wed,  9 Dec 02:06").
fn event_time_cell(unix: u64) -> String {
    let d = crate::format::local(unix).date_naive();
    format!(
        "{}, {:>2} {} {}",
        weekday_short(d.weekday().num_days_from_sunday() as usize),
        d.day(),
        month_short(d),
        clock(unix, false)
    )
}

/// One line of the copied journal.
fn event_line(e: &EngineEvent) -> String {
    match &e.name {
        Some(n) => format!("{} {n}: {}", event_time(e.at_unix), event_text(e)),
        None => format!("{} {}", event_time(e.at_unix), event_text(e)),
    }
}

const LEVELS: [LogLevel; 5] = [
    LogLevel::Error,
    LogLevel::Warn,
    LogLevel::Info,
    LogLevel::Debug,
    LogLevel::Trace,
];

fn rank(l: LogLevel) -> usize {
    LEVELS.iter().position(|x| *x == l).unwrap_or(0)
}

fn level_name(l: LogLevel) -> &'static str {
    match l {
        LogLevel::Error => L("error", "ошибка"),
        LogLevel::Warn => L("warning", "внимание"),
        LogLevel::Info => L("info", "инфо"),
        LogLevel::Debug => L("debug", "отладка"),
        LogLevel::Trace => L("trace", "трасса"),
    }
}

/// `n` ems of text `size` px tall at the text size in use: the width of a column that has to
/// hold the same text at 100 % and at 125 % (a time, a level, a tab's name).
fn em(size: f32, n: f32) -> gpui_kit::Pixels {
    theme::fs(size) * n
}

/// "15:49:12": the local time of a line.
fn time(ms: u64) -> String {
    clock(ms / 1000, true)
}

/// The lines that pass the level (`min`: index in `LEVELS`) and the search.
pub fn filter<'a>(lines: &'a [LogLine], min: usize, q: &str) -> Vec<&'a LogLine> {
    let needle = q.trim().to_lowercase();
    lines
        .iter()
        .filter(|l| {
            rank(l.level) <= min
                && (needle.is_empty()
                    || l.text.to_lowercase().contains(&needle)
                    || l.target.to_lowercase().contains(&needle))
        })
        .collect()
}

/// The level buttons: what each shows, as an index in `LEVELS` («All» takes trace too).
const SEG_MIN: [usize; 4] = [0, 1, 2, LEVELS.len() - 1];

/// The list of a page in its frame: as tall as about half the window, shorter when the window
/// leaves less room (the dialog's body gives way, the list first).
fn list_frame(
    rows: gpui_kit::Stateful<gpui_kit::Div>,
    scroll: &ScrollHandle,
    window: &Window,
    p: &Palette,
) -> AnyElement {
    div()
        .relative()
        .h(window.viewport_size().height * 0.52)
        .flex_shrink(1.)
        .min_h(px(120.))
        .flex()
        .flex_col()
        .rounded(theme::r(8.))
        .border_1()
        .border_color(p.line)
        .bg(p.bg)
        .overflow_hidden()
        .child(rows.flex_1().min_h_0())
        .children(scroll_thumb(scroll, p.line_2))
        .child(super::round_corners(
            theme::r(8.),
            1.,
            Some(p.line),
            p.surface,
        ))
        .into_any_element()
}

pub struct LogsView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    presence: Shown<()>,
    /// Index in `LEVELS` of the least important level shown: ERROR, WARN, INFO or TRACE (all,
    /// `SEG_MIN`).
    min: usize,
    query: Option<Entity<InputState>>,
    q: String,
    _sub: Option<Subscription>,
    /// The lines when the stream was paused; None while it runs.
    frozen: Option<Vec<LogLine>>,
    scroll: ScrollHandle,
    /// How many lines the last frame showed, and whether it sat at the bottom.
    shown: usize,
    at_bottom: bool,
    /// The event journal is on screen instead of the log.
    events: bool,
    events_scroll: ScrollHandle,
    /// The event picked over the chart (`AppModel::events_focus`): its row is lit, and scrolled
    /// to once (`events_to`).
    events_mark: Option<EngineEvent>,
    events_to: bool,
    /// The refused banned addresses are on screen (`logs_peers`).
    peers: bool,
    /// How many of the newest matching lines are drawn: the log keeps 2000, and drawing all
    /// of them on every snapshot cost more than the rest of the window.
    limit: usize,
}

/// The newest lines drawn at first, and how many more each «Show earlier» adds.
const LOG_PAGE: usize = 300;

impl LogsView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            presence: Shown::default(),
            min: 2,
            query: None,
            q: String::new(),
            _sub: None,
            frozen: None,
            scroll: ScrollHandle::new(),
            shown: 0,
            at_bottom: true,
            events: false,
            events_scroll: ScrollHandle::new(),
            events_mark: None,
            events_to: false,
            peers: false,
            limit: LOG_PAGE,
        }
    }

    fn ensure_query(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(q) = &self.query {
            return q.clone();
        }
        let q = cx.new(|cx| InputState::new(window, cx).placeholder(L("Search", "Найти")));
        self._sub = Some(cx.subscribe(&q, |this, q, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                this.q = q.read(cx).value().to_string();
                cx.notify();
            }
        }));
        self.query = Some(q.clone());
        q
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.open_logs(false, cx));
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let text = {
            let m = self.model.read(cx);
            if self.peers {
                let lines = self.frozen.as_deref().unwrap_or(&m.log_lines);
                super::logs_peers::banned(lines, &self.q)
                    .iter()
                    .map(|b| format!("{} {} {}", time(b.at_ms), b.ip, b.why))
                    .collect::<Vec<_>>()
                    .join("\n")
            } else if self.events {
                filter_events(&journal(m), &self.q)
                    .iter()
                    .map(|e| event_line(e))
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                let lines = self.frozen.as_deref().unwrap_or(&m.log_lines);
                filter(lines, self.min, &self.q)
                    .iter()
                    .map(|l| {
                        format!(
                            "{} {} {}: {}",
                            time(l.at_ms),
                            l.level.as_str(),
                            l.target,
                            l.text
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.model.update(cx, |m, cx| {
            m.toast(
                L("Log copied", "Журнал скопирован"),
                ToastTone::Ok,
                None,
                None,
                cx,
            );
        });
    }

    /// Shows every level and clears the search: the action of an empty filter.
    fn show_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // «All»: the last of the four level buttons.
        self.min = SEG_MIN[3];
        self.q.clear();
        if let Some(q) = &self.query {
            q.update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    /// The event journal's rows, newest first; `empty` stands in for none; row `lit` is the
    /// event picked over the chart. `tags`: each says whose it is (with Air on).
    fn render_events(
        &self,
        shown: &[EngineEvent],
        tags: bool,
        empty: Option<AnyElement>,
        lit: Option<usize>,
        window: &Window,
        p: &Palette,
    ) -> gpui_kit::AnyElement {
        let mut rows = div()
            .id("events-box")
            .track_scroll(&self.events_scroll)
            .key_scroll(&self.events_scroll)
            .overflow_y_scroll()
            .py(px(6.))
            .text_size(theme::fs(12.5))
            .line_height(theme::fs(18.));
        if shown.is_empty() {
            rows = rows.children(empty);
        }
        let hover = p.raise;
        for (i, e) in shown.iter().enumerate() {
            let (c, svg) = match event_tone(e) {
                EventTone::Red => (p.red, "triangle-alert"),
                EventTone::Amber => (p.amber, "triangle-alert"),
                EventTone::Green => (p.green, "circle-check"),
                EventTone::Blue => (p.blue, "info"),
                EventTone::Gray => (p.text_3, "info"),
            };
            let tab = match e.scope {
                Some(Kind::Air) => L("Air", "Эфир"),
                Some(Kind::Intake) => L("Downloads", "Загрузки"),
                None => "",
            };
            // Its bin shows under the pointer over the row.
            let row = SharedString::from(format!("ev-row-{i}"));
            rows = rows.child(
                div()
                    .id(("ev", i))
                    .group(row.clone())
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(3.))
                    .when(lit == Some(i), |d| {
                        d.debug_selector(|| "events-lit".to_owned()).bg(p.raise_2)
                    })
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .w(em(12., 10.7))
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .font_family(theme::font_mono())
                            .text_size(theme::fs(12.))
                            .text_color(p.text_3)
                            .child(event_time_cell(e.at_unix)),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .pt(px(2.))
                            .child(theme::svg_icon(svg, 16., c)),
                    )
                    .when(tags, |d| {
                        d.child(
                            div()
                                .w(em(12.5, 5.6))
                                .flex_shrink_0()
                                .text_color(p.text_3)
                                .child(tab),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .gap(px(6.))
                            .when_some(e.name.clone(), |d, n| {
                                // A long name is cut: the whole of it on hover.
                                d.child(
                                    div()
                                        .id(("ev-name", i))
                                        .flex_shrink_0()
                                        .max_w(px(280.))
                                        .truncate()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .when(n.chars().count() > 40, |d| d.tooltip(tip(n.clone())))
                                        .child(n),
                                )
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(if event_tone(e) == EventTone::Red {
                                        p.red
                                    } else {
                                        p.text_2
                                    })
                                    .child(event_text(e)),
                            ),
                    )
                    .child({
                        let id = e.id;
                        super::clear_row(
                            format!("events-clear-{i}"),
                            row,
                            self.model.clone(),
                            move |m, cx| m.hide_events(vec![id], cx),
                            p,
                        )
                    }),
            );
        }
        list_frame(rows, &self.events_scroll, window, p)
    }
}

/// The lines on screen: the frozen ones while the stream is paused.
fn lines_now<'a>(this: &'a LogsView, cx: &'a gpui_kit::App) -> &'a [LogLine] {
    this.frozen
        .as_deref()
        .unwrap_or(&this.model.read(cx).log_lines)
}

impl LogsView {
    /// The Peers page: time, address and why, oldest first.
    fn render_peers(
        &self,
        shown: &[super::logs_peers::Banned],
        none_at_all: bool,
        window: &Window,
        p: &Palette,
    ) -> AnyElement {
        let mut rows = div()
            .id("peers-box")
            .track_scroll(&self.events_scroll)
            .key_scroll(&self.events_scroll)
            .overflow_y_scroll()
            .py(px(6.))
            .font_family(theme::font_mono())
            .text_size(theme::fs(12.))
            .line_height(theme::fs(18.));
        if shown.is_empty() {
            rows = rows.child(if none_at_all {
                empty_note(
                    L("No peers refused", "Отказов пока нет"),
                    L(
                        "Addresses banned in Settings → Privacy show up here when the engine turns them away.",
                        "Здесь появятся адреса, запрещённые в настройках, раздел «Приватность», когда движок им откажет.",
                    ),
                    None,
                    p,
                )
            } else {
                empty_note(
                    L("No peers match", "Ничего не подходит"),
                    L("Try another word.", "Попробуйте другое слово."),
                    None,
                    p,
                )
            });
        }
        let hover = p.raise;
        for (i, b) in shown.iter().enumerate() {
            rows = rows.child(
                div()
                    .id(("pr", i))
                    .flex()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(1.))
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .w(em(12., 5.4))
                            .flex_shrink_0()
                            .text_color(p.text_3)
                            .child(time(b.at_ms)),
                    )
                    .child(
                        div()
                            .w(em(12., 21.7))
                            .flex_shrink_0()
                            .truncate()
                            .text_color(p.red)
                            .child(b.ip.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(p.text_2)
                            .child(b.why.clone()),
                    ),
            );
        }
        list_frame(rows, &self.events_scroll, window, p)
    }
}

/// What an empty list says, in its middle: what belongs there, one line on it, and what to do.
fn empty_note(
    title: &'static str,
    line: &'static str,
    action: Option<AnyElement>,
    p: &Palette,
) -> gpui_kit::Div {
    div()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .px(px(24.))
        .font_family(theme::font_text())
        .text_center()
        .child(
            div()
                .text_size(theme::fs(14.))
                .line_height(theme::fs(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(title),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_size(theme::fs(12.5))
                .line_height(theme::fs(18.))
                .text_color(p.text_2)
                .child(line),
        )
        .children(action.map(|a| div().mt(px(6.)).child(a)))
}

/// One button of `.seg.seg-sm`.
fn seg(
    id: &'static str,
    label: &'static str,
    on: bool,
    p: &Palette,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = p.text;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .px(px(10.))
        .py(px(3.))
        .rounded(theme::r(6.))
        .text_size(theme::fs(12.))
        .line_height(theme::fs(18.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .key_stop()
        .map(|this| {
            if on {
                let this = this.text_color(p.text);
                if p.dark {
                    this.bg(p.raise_3)
                } else {
                    this.bg(gpui_kit::white())
                }
            } else {
                let press = p.raise_3.opacity(0.6);
                this.text_color(p.text_2)
                    .hover(move |s| s.text_color(hover))
                    .active(move |s| s.text_color(hover).bg(press))
            }
        })
        .child(label)
}

fn level_color(l: LogLevel, p: &Palette) -> Hsla {
    match l {
        LogLevel::Error => p.red,
        LogLevel::Warn => p.amber,
        LogLevel::Info => p.blue_text,
        LogLevel::Debug | LogLevel::Trace => p.text_3,
    }
}

impl Render for LogsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("logs");
        let p = theme::colors(cx);
        let open = self.model.read(cx).logs_open;
        let opened = self.focus.sync(open, window, cx);
        let query = self.ensure_query(window, cx);
        // A paused stream stays paused until the dialog has gone.
        let Some(at) = self.presence.tick_open(open, window, cx) else {
            self.frozen = None;
            return div().into_any_element();
        };
        if opened {
            self.at_bottom = true;
            self.shown = 0;
            self.events = false;
            self.peers = false;
            self.limit = LOG_PAGE;
            self.events_mark = None;
        }
        // "Events" from a menu, the palette or Ctrl+Shift+E: the journal page, once.
        if self.model.read(cx).logs_events {
            self.model.update(cx, |m, _| m.logs_events = false);
            self.events = true;
            self.peers = false;
        }
        // A mark over the chart: the journal at its event, lit, with nothing filtered out.
        if self.model.read(cx).events_focus.is_some() {
            self.events_mark = self.model.update(cx, |m, _| m.events_focus.take());
            self.events = true;
            self.peers = false;
            self.events_to = true;
            if !self.q.is_empty() {
                self.q.clear();
                query.update(cx, |s, cx| s.set_value("", window, cx));
            }
        }
        if self.model.read(cx).win.logs_peers {
            self.model.update(cx, |m, _| m.win.logs_peers = false);
            self.events = false;
            self.peers = true;
        }
        let m = self.model.read(cx);
        let air_on = m.air_on();
        let journal = journal(m);
        let events_shown: Vec<EngineEvent> = filter_events(&journal, &self.q)
            .into_iter()
            .cloned()
            .collect();
        let events_total = journal.len();
        let lines = self.frozen.as_deref().unwrap_or(&m.log_lines);
        let total = lines.len();
        let shown = filter(lines, self.min, &self.q);
        let n = shown.len();

        // Stick to the bottom unless the reader scrolled up (more than 80 px from the end).
        let off = self.scroll.offset().y.as_f32();
        let max = self.scroll.max_offset().y.as_f32();
        if n != self.shown {
            if self.at_bottom || opened {
                self.scroll.scroll_to_bottom();
            }
            self.shown = n;
        } else {
            self.at_bottom = max + off < 80.;
        }

        let mut rows = div()
            .id("logs-box")
            .track_scroll(&self.scroll)
            .key_scroll(&self.scroll)
            .overflow_y_scroll()
            .py(px(6.))
            .font_family(theme::font_mono())
            .text_size(theme::fs(12.))
            .line_height(theme::fs(18.));
        if shown.is_empty() {
            let note = if total == 0 {
                empty_note(
                    L("Nothing logged yet", "Пока ничего нет"),
                    L(
                        "Engine messages show up here as they come. How much is written is set in Settings → Advanced.",
                        "Сообщения движка появляются здесь по ходу работы. Сколько писать, задаётся в настройках, раздел «Дополнительно».",
                    ),
                    Some(
                        btn(
                            "logs-settings",
                            Btn::Ghost,
                            Size::Sm,
                            None,
                            L("Log settings", "Настройки журнала"),
                            false,
                            &p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.update(cx, |m, cx| {
                                m.open_logs(false, cx);
                                m.open_settings(true, Some(SettingsSection::Advanced), cx);
                            });
                        }))
                        .into_any_element(),
                    ),
                    &p,
                )
            } else {
                empty_note(
                    L("No messages match", "Ничего не подходит"),
                    L(
                        "Try a wider level or another word.",
                        "Попробуйте уровень пошире или другое слово.",
                    ),
                    Some(
                        btn(
                            "logs-all",
                            Btn::Ghost,
                            Size::Sm,
                            None,
                            L("Show everything", "Показать всё"),
                            false,
                            &p,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.show_all(window, cx)))
                        .into_any_element(),
                    ),
                    &p,
                )
            };
            rows = rows.child(note);
        }
        let hover = p.raise;
        // The newest `limit` lines; the earlier ones wait behind a button at the top.
        let skip = if self.events {
            n
        } else {
            n.saturating_sub(self.limit)
        };
        if skip > 0 && !self.events {
            let more = skip.min(LOG_PAGE);
            let label = match lang() {
                Lang::En => format!("Show {more} earlier · {skip} hidden"),
                Lang::Ru => format!("Показать ещё {more} · скрыто {skip}"),
            };
            rows = rows.child(div().flex().justify_center().py(px(4.)).child(
                btn("logs-earlier", Btn::Ghost, Size::Sm, None, label, false, &p).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.limit += LOG_PAGE;
                        this.at_bottom = false;
                        cx.notify();
                    }),
                ),
            ));
        }
        for (i, l) in shown.iter().enumerate().skip(skip) {
            let lc = level_color(l.level, &p);
            let xc = if l.level == LogLevel::Error {
                p.red
            } else {
                p.text
            };
            rows = rows.child(
                div()
                    .id(("lg", i))
                    .flex()
                    .gap(px(10.))
                    .px(px(12.))
                    .py(px(1.))
                    .hover(move |s| s.bg(hover))
                    .child(
                        div()
                            .w(em(12., 5.4))
                            .flex_shrink_0()
                            .text_color(p.text_3)
                            .child(time(l.at_ms)),
                    )
                    .child(
                        div()
                            .w(em(12., 6.))
                            .flex_shrink_0()
                            .text_color(lc)
                            .child(level_name(l.level)),
                    )
                    .child(
                        div()
                            .id(("lg-target", i))
                            .w(em(12., 17.5))
                            .flex_shrink_0()
                            .truncate()
                            .text_color(p.text_3)
                            // 210 px holds about 28 characters of the mono face.
                            .when(l.target.chars().count() > 28, |d| {
                                d.tooltip(tip(l.target.clone()))
                            })
                            .child(l.target.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(xc)
                            .child(l.text.clone()),
                    ),
            );
        }

        let focused = query.focus_handle(cx).contains_focused(window, cx);
        let paused = self.frozen.is_some();
        let segs: [(&'static str, &'static str); 4] = [
            ("lv-0", L("Errors", "Ошибки")),
            ("lv-1", L("+ warnings", "+ внимание")),
            ("lv-2", L("+ info", "+ инфо")),
            ("lv-3", L("All", "Всё")),
        ];
        let mut seg_box = div()
            .flex()
            .flex_shrink_0()
            .gap(px(2.))
            .p(px(3.))
            .rounded(theme::r(8.))
            .bg(p.raise_2);
        for ((id, label), min) in segs.into_iter().zip(SEG_MIN) {
            seg_box = seg_box.child(seg(id, label, self.min == min, &p).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.min = min;
                    cx.notify();
                },
            )));
        }
        let events = self.events;
        let peers = self.peers;
        // The level buttons and the pause belong to the log itself.
        let log_page = !events && !peers;
        let mut pages = div()
            .flex()
            .flex_shrink_0()
            .gap(px(2.))
            .p(px(3.))
            .rounded(theme::r(8.))
            .bg(p.raise_2);
        for (id, label, on) in [
            ("pg-events", L("Events", "События"), events),
            ("pg-peers", L("Refused", "Отказано"), peers),
            ("pg-log", L("Technical", "Технический"), log_page),
        ] {
            let page = seg(id, label, on, &p).debug_selector(move || id.into());
            pages = pages.child(page.on_click(cx.listener(
                move |this, _, _, cx| {
                    let (events, peers) = (id == "pg-events", id == "pg-peers");
                    if (events, peers) != (this.events, this.peers) {
                        // Events and Peers share a scroll: each page starts at its top.
                        this.events_scroll
                            .set_offset(gpui_kit::point(px(0.), px(0.)));
                    }
                    this.events = events;
                    this.peers = peers;
                    cx.notify();
                },
            )));
        }
        // Too narrow for one line (a small window, Russian, bigger text): the search and the
        // pause move to a second line instead of running out of the card.
        let bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .gap_y(px(8.))
            .mb(px(10.))
            .child(pages)
            .when(log_page, |d| d.child(seg_box))
            .child(
                // `.search`
                div()
                    .id("logs-search")
                    .flex_shrink_0()
                    .w(px(170.))
                    .h(px(30.))
                    .rounded(theme::r(6.))
                    .bg(p.raise_2)
                    .border_1()
                    .border_color(if focused {
                        p.text_3
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .pl(px(10.))
                    .pr(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(p.text_3)
                    .child(glyph_el(glyph::SEARCH, 12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(theme::fs(13.))
                            .text_color(p.text)
                            .child(
                                Input::new(&query)
                                    .appearance(false)
                                    .bordered(false)
                                    .h(px(26.))
                                    .px_0()
                                    .text_size(theme::fs(13.)),
                            ),
                    ),
            )
            .child(div().flex_1())
            .when(log_page, |d| {
                d.child(
                    btn(
                        "logs-pause",
                        Btn::Ghost,
                        Size::Sm,
                        Some(if paused { glyph::PLAY } else { glyph::PAUSE }),
                        if paused {
                            L("Resume", "Продолжить")
                        } else {
                            L("Pause stream", "Остановить поток")
                        },
                        false,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.frozen = match this.frozen.take() {
                            Some(_) => None,
                            None => Some(this.model.read(cx).log_lines.clone()),
                        };
                        cx.notify();
                    })),
                )
            });

        let banned = super::logs_peers::banned(lines_now(self, cx), &self.q);
        let (n, total) = if peers {
            (
                banned.len(),
                super::logs_peers::banned(lines_now(self, cx), "").len(),
            )
        } else if events {
            (events_shown.len(), events_total)
        } else {
            (n, total)
        };
        let sum: SharedString = match lang() {
            Lang::En => format!("{n} of {total}"),
            Lang::Ru => format!("{n} из {total}"),
        }
        .into();
        let mut footer = vec![
            div()
                .flex_1()
                .text_size(theme::fs(13.))
                .text_color(p.text_2)
                .child(sum)
                .into_any_element(),
            btn(
                "logs-copy",
                Btn::Ghost,
                Size::Md,
                Some(glyph::COPY),
                L("Copy", "Скопировать"),
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, _, cx| this.copy(cx)))
            .into_any_element(),
            btn(
                "logs-close",
                Btn::Ghost,
                Size::Md,
                None,
                L("Close", "Закрыть"),
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element(),
        ];

        if events && !events_shown.is_empty() {
            let (label, question) = if self.q.trim().is_empty() {
                (
                    L("Clear all", "Очистить всё"),
                    L("Clear the event journal?", "Очистить журнал событий?"),
                )
            } else {
                (
                    L("Clear matches", "Убрать найденные"),
                    L(
                        "Clear all matching events?",
                        "Убрать все найденные события?",
                    ),
                )
            };
            // The rows shown now: one that comes while the question is open stays.
            let ids: Vec<u64> = events_shown.iter().map(|e| e.id).collect();
            let clear = super::clear_all(
                "events-clear-all",
                label,
                question,
                L(
                    "The entries leave the journals but are not deleted: the charts, Health and Awards go on counting them.",
                    "Записи уйдут из журналов, но не удалятся: графики, «Здоровье» и «Награды» по-прежнему их учитывают.",
                ),
                self.model.clone(),
                Rc::new(move |m: &mut AppModel, cx: &mut Context<AppModel>| {
                    m.hide_events(ids.clone(), cx)
                }),
                &p,
            );
            footer.insert(1, clear.into_any_element());
        }

        let list = if peers {
            self.render_peers(&banned, total == 0, window, &p)
        } else if events {
            let empty = events_shown.is_empty().then(|| {
                if events_total == 0 {
                    empty_note(
                        L("No events yet", "Событий пока нет"),
                        if air_on {
                            L(
                                "Adapter drops, finished downloads, tracker errors and copies sent show up here.",
                                "Здесь появятся пропажи адаптера, готовые загрузки, ошибки трекеров и отданные копии.",
                            )
                        } else {
                            L(
                                "Finished downloads, tracker errors and copies sent show up here.",
                                "Здесь появятся готовые загрузки, ошибки трекеров и отданные копии.",
                            )
                        },
                        None,
                        &p,
                    )
                } else {
                    empty_note(
                        L("No events match", "Ничего не подходит"),
                        L("Try another word.", "Попробуйте другое слово."),
                        Some(
                            btn(
                                "events-all",
                                Btn::Ghost,
                                Size::Sm,
                                None,
                                L("Clear the search", "Очистить поиск"),
                                false,
                                &p,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.show_all(window, cx)),
                            )
                            .into_any_element(),
                        ),
                        &p,
                    )
                }
                .into_any_element()
            });
            let lit = self
                .events_mark
                .as_ref()
                .and_then(|mark| events_shown.iter().position(|e| e == mark));
            if let Some(i) = lit
                && std::mem::take(&mut self.events_to)
            {
                self.events_scroll.scroll_to_item(i);
            }
            self.render_events(&events_shown, air_on, empty, lit, window, &p)
        } else {
            list_frame(rows, &self.scroll, window, &p)
        };
        // The body gives way to a short window or bigger text by itself (the list first), so
        // the dialog never scrolls a second time around the list.
        let body = div()
            .flex_shrink(1.)
            .min_h_0()
            .flex()
            .flex_col()
            .px(px(24.))
            .py(px(8.))
            .child(bar)
            .child(list);
        dialog(
            Frame {
                id: "logs",
                width: 980.,
                title: if peers {
                    L("Refused peers", "Отклонённые пиры")
                } else if events {
                    L("Event journal", "Журнал событий")
                } else {
                    L("App log", "Журнал программы")
                }
                .into(),
                sub: Some(
                    if peers {
                        L(
                            "Banned addresses the engine refused, each at most once an hour.",
                            "Запрещённые адреса, которым движок отказал; каждый не чаще раза в час.",
                        )
                    } else if events {
                        if air_on {
                            L(
                                "What happened to the VPN adapter and the torrents, newest first.",
                                "Что происходило с адаптером VPN и раздачами, сначала новое.",
                            )
                        } else {
                            L(
                                "What happened to the torrents, newest first.",
                                "Что происходило с раздачами, сначала новое.",
                            )
                        }
                    } else {
                        L(
                            "Engine messages, live. Set the detail level in Settings → Advanced.",
                            "Сообщения движка вживую. Подробность меняется в настройках, раздел «Дополнительно».",
                        )
                    }
                    .into(),
                ),
                body: body.into_any_element(),
                footer: Some(footer),
                at,
                body_scrolls: true,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| this.close(window, cx)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(level: LogLevel, target: &str, text: &str) -> LogLine {
        LogLine {
            at_ms: 0,
            level,
            target: target.into(),
            text: text.into(),
        }
    }

    /// Two rows alike keep their own ids through the search, so clearing one clears that one.
    #[test]
    fn search_keeps_the_original_ids_even_for_duplicates() {
        let e = EngineEvent {
            id: 7,
            at_unix: 10,
            kind: crate::api::EventKind::TrackerError,
            info_hash: None,
            name: Some("Debian".into()),
            text: "timeout".into(),
            scope: None,
            hidden: false,
        };
        let twin = EngineEvent { id: 2, ..e.clone() };
        let other = EngineEvent {
            id: 8,
            name: None,
            ..e.clone()
        };
        let found = filter_events(&[&other, &e, &twin], " DEBIAN ");
        assert_eq!(found.iter().map(|e| e.id).collect::<Vec<_>>(), [7, 2]);
    }

    #[test]
    fn level_and_search_filter() {
        let lines = vec![
            line(LogLevel::Error, "core", "Disk full"),
            line(LogLevel::Warn, "tracker_comms", "timed out"),
            line(LogLevel::Info, "core", "started"),
            line(LogLevel::Debug, "core", "tick"),
        ];
        assert_eq!(filter(&lines, 0, "").len(), 1);
        assert_eq!(filter(&lines, 2, "").len(), 3);
        assert_eq!(filter(&lines, 3, "").len(), 4);
        assert_eq!(filter(&lines, 3, "DISK").len(), 1);
        assert_eq!(filter(&lines, 3, "tracker").len(), 1);
        // The search finds a target in any case.
        assert_eq!(filter(&lines, 3, "TRACKER_COMMS").len(), 1);
    }

    #[test]
    fn all_shows_every_level_trace_too() {
        let lines = vec![
            line(LogLevel::Debug, "core", "tick"),
            line(LogLevel::Trace, "core", "bytes"),
        ];
        // «All» (the last level button) shows trace lines as well as debug ones.
        assert_eq!(filter(&lines, SEG_MIN[3], "").len(), 2);
        // «+ info» shows neither.
        assert!(filter(&lines, SEG_MIN[2], "").is_empty());
    }
}
