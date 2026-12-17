//! Tablo's details panel: the selected torrent in the right column, where the inspector stood
//! (round 8, «Панель»). The list stays in view
//! and ↑ ↓ there change the torrent; the panel follows the selection. A click in the panel gives
//! it the focus: Esc then closes its own select or menu first, and ↑ ↓ go on to the list.
//!
//! Top: the kind and what it is, the name, the state in a line, the big copies figure (the
//! share while it downloads) with sent, size and peers beside it. Underline tabs: Overview
//! (the upload chart for the half hour or the day, the copy milestones, the facts, where it
//! lies, the .torrent file), Journal, Peers, Trackers, Files (only with more than one file),
//! Options. Bottom: round buttons and the wide button, whose label follows the state
//! ([`MainAct`]); only a finished download's «Открыть папку» and an error's way out are lit
//! with the accent (round 13, «Ярко только по делу»).

use crate::theme::KeyStop as _;
use chrono::Timelike as _;
use gpui_kit::{
    AnyElement, ClickEvent, ClipboardItem, Context, Div, FontWeight, Hsla,
    InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::{
    api::{ContentHint, Kind, StateName, Torrent},
    format::{ago, bytes, duration, local, percent, ratio, speed},
    i18n::{L, Lang, count, lang},
    model::{DetailsTab, UiEvent},
    present::copies,
    theme::{self, Palette, glyph},
    views::explain::{Explain, Term},
    views::tablo::{
        anim,
        figure::{figure, split_sign, with_unit},
        meters,
    },
};

use super::{
    DetailsView, l2, pieces::piece_map, trackers::tracker_sub, ui, ui::text_width, unix_now,
};

/// The big figure and its unit.
const BIG: f32 = 40.;
const UNIT: f32 = 14.;
/// The width of a fact's label.
const LABEL_W: f32 = 96.;
/// The chart's height.
const CHART_H: f32 = 84.;

fn content_word(c: ContentHint) -> &'static str {
    match c {
        ContentHint::Video => L("video", "видео"),
        ContentHint::Audio => L("audio", "аудио"),
        ContentHint::Image => L("images", "картинки"),
        ContentHint::Archive => L("archive", "архив"),
        ContentHint::Disk => L("disk image", "образ"),
        ContentHint::Book => L("book", "книга"),
        ContentHint::App => L("app", "программа"),
        ContentHint::Other => L("files", "файлы"),
    }
}

fn peers_n(n: u32) -> String {
    count(u64::from(n), ["peer", "peers"], ["пир", "пира", "пиров"])
}

/// The state in a line: the dot's colour (and whether it glows), the word, and what goes after.
/// `place` is the place in line among the queued torrents, as the list counts it.
fn status(t: &Torrent, place: Option<u32>, p: &Palette) -> (Hsla, bool, String, String) {
    let air = t.kind == Kind::Air;
    if let Some(e) = &t.error {
        let word = if air {
            L("Not sharing", "Не отдаёт")
        } else {
            L("Error", "Ошибка")
        };
        return (p.red, false, word.into(), crate::present::engine_text(e));
    }
    match t.state {
        StateName::Paused | StateName::Done => (
            p.text_3,
            false,
            L("Paused", "На паузе").into(),
            if air || t.finished {
                L("not announced to the trackers", "трекерам не сообщает").into()
            } else {
                let share = t.progress_bytes as f64 / t.selected_bytes.max(1) as f64;
                l2(
                    format!("{} downloaded", percent(share)),
                    format!("скачано {}", percent(share)),
                )
            },
        ),
        StateName::Checking => (
            p.text_2,
            false,
            L("Checking the files", "Проверка файлов").into(),
            percent(f64::from(t.check_fraction.unwrap_or(0.))),
        ),
        StateName::Moving => (
            p.text_2,
            false,
            L("Moving the files", "Перенос файлов").into(),
            percent(f64::from(t.check_fraction.unwrap_or(0.))),
        ),
        StateName::WaitingAdapter => (
            p.amber,
            false,
            L("Waiting for the VPN adapter", "Ждёт адаптер VPN").into(),
            L("seeding goes on once it is back", "вернётся — раздача продолжится").into(),
        ),
        StateName::WaitingNetwork => (
            p.amber,
            false,
            L("Waiting for the network", "Ждёт сеть").into(),
            String::new(),
        ),
        StateName::Queued => (
            p.text_3,
            false,
            L("Queued", "В очереди").into(),
            place
                .map(|q| l2(format!("number {q}"), format!("№ {q}")))
                .unwrap_or_default(),
        ),
        StateName::Downloading => {
            let mut rest = format!("↓ {}", speed(t.down_bps));
            if let Some(eta) = t.eta_secs.filter(|_| t.down_bps > 0) {
                rest += &l2(
                    format!(" · {} left", crate::format::eta(eta)),
                    format!(" · ещё {}", crate::format::eta(eta)),
                );
            }
            (
                p.k,
                t.down_bps > 0,
                L("Downloading", "Качается").into(),
                rest,
            )
        }
        StateName::Seeding | StateName::Error => {
            let word = if air {
                L("Sharing", "Отдаёт")
            } else {
                L("Seeding", "Раздаётся")
            };
            if t.up_bps > 0 {
                (
                    p.k,
                    true,
                    word.into(),
                    format!("↑ {} · {}", speed(t.up_bps), peers_n(t.peers_connected)),
                )
            } else if t.peers_connected > 0 {
                (
                    p.text_3,
                    false,
                    L("Connected", "На связи").into(),
                    l2(
                        format!("{}, nobody is downloading now", peers_n(t.peers_connected)),
                        format!("{}, сейчас никто не качает", peers_n(t.peers_connected)),
                    ),
                )
            } else {
                (
                    p.text_3,
                    false,
                    L("Waiting for peers", "Ждёт пиров").into(),
                    L("nobody is connected", "никто не подключён").into(),
                )
            }
        }
    }
}

/// A section: its heading (and what goes at its right), then its body.
fn sec(title: &str, right: Option<AnyElement>, top: f32, p: &Palette) -> Div {
    sec_with(title, None, right, top, p)
}

/// [`sec`] with a «?» after its title.
fn sec_with(
    title: &str,
    help: Option<Explain>,
    right: Option<AnyElement>,
    top: f32,
    p: &Palette,
) -> Div {
    div().mt(px(top)).flex().flex_col().gap(px(8.)).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(theme::fs(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(title.to_owned()),
                    )
                    .children(help),
            )
            .children(right),
    )
}

/// The rows of a section of facts: label and value, hairlines between them.
fn rows(items: Vec<AnyElement>, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(p.line)
        .children(items)
}

fn row(label: &str, value: impl IntoElement, p: &Palette) -> Div {
    row_with(label, None, value, p)
}

/// [`row`] with a «?» after its label.
fn row_with(
    label: &str,
    help: Option<Explain>,
    value: impl IntoElement,
    p: &Palette,
) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .min_h(px(31.))
        .py(px(6.))
        .border_b_1()
        .border_color(p.line)
        .text_size(theme::fs(12.5))
        .line_height(theme::fs(17.))
        .child(
            div()
                .w(px(LABEL_W))
                .flex_shrink_0()
                .flex()
                .items_start()
                .gap(px(2.))
                .text_color(p.text_2)
                .child(label.to_owned())
                .children(help.map(|h| div().my(px(1.)).child(h))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(p.text)
                .font_features(theme::tnum())
                .child(value),
        )
}

/// A value and a quieter tail: "41 GB · 3.4 copies".
fn val(main: String, tail: Option<String>, p: &Palette) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(4.))
        .child(main)
        .when_some(tail, |d, t| d.child(div().text_color(p.text_3).child(t)))
}

/// A 28 px icon button with an icon of the set.
fn ib(id: String, icon: &str, tip: &str, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.raise_2, p.text);
    let press = p.raise_3;
    div()
        .id(SharedString::from(id))
        .flex_shrink_0()
        .size(px(28.))
        .rounded(theme::r(8.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(p.text_2)
        .cursor_pointer()
        .key_stop()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .active(move |s| s.bg(press).text_color(hover_fg))
        .child(theme::svg_icon_inherit(icon, 16.))
        .tooltip(ui::tip(tip.to_owned()))
}

/// A round 40 px button with a hairline; a play triangle sits a pixel toward its point.
fn round(id: String, g: char, p: &Palette) -> Stateful<Div> {
    let (hover_bg, hover_fg) = (p.raise_3, p.text);
    let press = anim::pressed(hover_bg, hover_fg);
    div()
        .id(SharedString::from(id))
        .flex_shrink_0()
        .size(px(40.))
        .rounded_full()
        .border_1()
        .border_color(p.line_2)
        .bg(p.bg_2)
        .flex()
        .items_center()
        .justify_center()
        .when(g == glyph::PLAY, |d| d.pl(px(1.)))
        .text_color(p.text_2)
        .cursor_pointer()
        .key_stop()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .active(move |s| s.bg(press).text_color(hover_fg))
        .child(theme::icon_inherit(g, 16.))
}

/// The wide 40 px button of the foot. Loud ([`MainAct::loud`]): the accent with its ink. Quiet
/// (Pause, Resume): the raised grey of a ghost button with a hairline, the text colour, still
/// plainly a button: it lightens under the pointer, darkens when pressed, and Tab reaches it
/// with the 2 px focus ring.
fn main_button(id: String, act: MainAct, label: &str, p: &Palette) -> Stateful<Div> {
    let loud = act.loud();
    let (bg, fg, hover) = if loud {
        (
            p.k,
            p.k_ink,
            theme::mix(p.k, gpui_kit::white(), 0.88),
        )
    } else {
        (p.raise_2, p.text, p.raise_3)
    };
    let press = anim::pressed(hover, fg);
    // A quiet face is see-through in the dark themes: its ring keeps the panel's ground inside.
    let ring = if loud {
        theme::focus_ring(p)
    } else {
        theme::focus_ring_on(p, p.bg_2)
    };
    div()
        .id(SharedString::from(id))
        .flex_1()
        .min_w_0()
        .h(px(40.))
        .px(px(12.))
        .rounded_full()
        .bg(bg)
        .text_color(fg)
        .when(!loud, |d| d.border_1().border_color(p.line_2))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .text_size(theme::fs(13.))
        .font_weight(if loud {
            FontWeight::BOLD
        } else {
            FontWeight::SEMIBOLD
        })
        .whitespace_nowrap()
        .cursor_pointer()
        .tab_index(0)
        .focus_visible(move |s| s.shadow(ring))
        .key_spot()
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(press))
        .child(theme::icon_inherit(act.glyph(), 16.))
        .child(div().min_w_0().truncate().child(label.to_owned()))
}

/// What the wide button at the foot of the panel does: it follows the torrent's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MainAct {
    Pause,
    Resume,
    /// A finished download that stands: its files are what is left to look at. «Продолжить
    /// раздачу» moves into «⋯» (the row menu's first line).
    OpenFolder,
    /// A torrent in error: the way out its error names (`DetailsView::mend`).
    Mend,
}

impl MainAct {
    pub fn of(t: &Torrent) -> Self {
        let paused = matches!(t.state, StateName::Paused | StateName::Done);
        if t.state == StateName::Error {
            MainAct::Mend
        } else if paused && t.kind == Kind::Intake && t.finished {
            MainAct::OpenFolder
        } else if paused {
            MainAct::Resume
        } else {
            MainAct::Pause
        }
    }

    /// Lit with the accent only when there is something to do; Pause and Resume are quiet,
    /// never the loudest thing on screen.
    pub fn loud(self) -> bool {
        matches!(self, MainAct::OpenFolder | MainAct::Mend)
    }

    pub fn glyph(self) -> char {
        match self {
            MainAct::Pause => glyph::PAUSE,
            MainAct::Resume => glyph::PLAY,
            MainAct::OpenFolder | MainAct::Mend => glyph::FOLDER_OPEN,
        }
    }
}

/// The user's text size against the design's (1.0 at 100 %, 1.25 at 125 %).
pub fn text_scale() -> f32 {
    theme::fs(16.).as_f32() / 16.
}

/// The tabs the panel shows for `t`: Files only with more than one file.
pub fn shown_tabs(files: Option<usize>) -> Vec<DetailsTab> {
    DetailsTab::SHOWN
        .into_iter()
        .filter(|&k| k != DetailsTab::Files || files.is_some_and(|n| n > 1))
        .collect()
}

impl DetailsView {
    /// The panel follows the selection and its tab: a new torrent loads afresh (the file list
    /// too, to know whether Files has a tab), a new tab restarts the loads.
    fn follow_panel(&mut self, want: Option<String>, tab: DetailsTab, cx: &mut Context<Self>) {
        if !self.panel {
            self.panel = true;
            // From the drawer or the pane: the loads start over in the panel's way.
            self.hash = None;
        }
        if want != self.hash {
            self.hash = want;
            self.reset_for_torrent();
            self.tab = tab;
            self.scroll.set_offset(point(px(0.), px(0.)));
            if self.hash.is_some() {
                self.restart(cx);
                self.load_info(cx);
                if tab != DetailsTab::Files {
                    self.reload_files(cx);
                }
            }
        } else if self.tab != tab {
            self.set_tab(tab, cx);
        }
    }

    /// Turns the panel to a tab, for this torrent and the next ones.
    fn panel_to(&mut self, tab: DetailsTab, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| {
            m.panel_tab = tab;
            cx.notify();
        });
        self.set_tab(tab, cx);
    }

    pub(super) fn render_panel(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.docked = true;
        let (t, tab) = {
            let m = self.model.read(cx);
            (m.selected_torrent().cloned(), m.panel_tab)
        };
        let want = t.as_ref().map(|t| t.info_hash.clone());
        let files_n = self.files.as_ref().map(Vec::len);
        let mut tabs = shown_tabs(files_n);
        // HTTP sources are Intake's: Air never uses them.
        if t.as_ref().is_some_and(|t| t.kind != Kind::Intake) {
            tabs.retain(|&k| k != DetailsTab::Sources);
        }
        // A tab the torrent has not got (Files of a single file) shows the Overview.
        let tab = if tabs.contains(&tab) || files_n.is_none() {
            tab
        } else {
            DetailsTab::Overview
        };
        self.follow_panel(want, tab, cx);
        let Some(t) = t else {
            return div().size_full().into_any_element();
        };
        let mut p = theme::colors(cx);
        (p.k, p.k_ink) = p.accent(t.kind);
        // The column's width less the panel's hairlines and padding.
        let column = self.model.read(cx).prefs.layout.tablo.inspector_width(
            window.viewport_size().width.as_f32(),
            crate::layout::LIST_MIN,
        );
        self.room = Some(column - 2. - 32.);
        if self.tab == DetailsTab::Options {
            self.fill_inputs(&t, window, cx);
            self.take_rename(&t, window, cx);
        } else if self.tab == DetailsTab::Trackers || self.tab == DetailsTab::Files {
            self.ensure_inputs(window, cx);
        }
        if std::mem::take(&mut self.clear_trackers_box)
            && let Some(i) = &self.inputs
        {
            i.trackers
                .update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }

        let body = match self.tab {
            DetailsTab::Overview => self.panel_overview(&t, &p, cx),
            DetailsTab::Journal => self.render_journal(&t, &p, cx),
            DetailsTab::Files => self.render_files(&t, window, &p, cx),
            DetailsTab::Peers => self.panel_peers(&t, window, &p, cx),
            DetailsTab::Trackers => self.render_trackers(&t, window, &p, cx),
            DetailsTab::Options => self.render_options(&t, window, &p, cx),
            DetailsTab::Sources => self.render_sources(&t, window, &p, cx),
        };
        let files_apply = (self.tab == DetailsTab::Files)
            .then(|| self.render_files_apply(&t, &p, cx))
            .flatten();
        let turn = window.use_keyed_state("panel-tab-turn", cx, |_, _| {
            (t.info_hash.clone(), self.tab, 0usize, false)
        });
        let kbd = std::mem::take(&mut self.panel_tab_kbd);
        let (fade_n, play_fade) = turn.update(cx, |(last_hash, last_tab, n, play), _| {
            if *last_hash != t.info_hash {
                *last_hash = t.info_hash.clone();
                *last_tab = self.tab;
                *play = false;
            } else if *last_tab != self.tab {
                *last_tab = self.tab;
                if !kbd {
                    *n += 1;
                    *play = true;
                } else {
                    *play = false;
                }
            }
            (*n, *play)
        });
        let body = if play_fade && fade_n > 0 {
            crate::motion::enter_fade(
                div().child(body),
                ("panel-tab-in", fade_n),
                crate::motion::HOVER,
            )
            .into_any_element()
        } else {
            body
        };

        div()
            .id("panel")
            // A click in the panel gives it the focus (not the window's root), so Esc reaches
            // its open select or peer menu first, and ↑ ↓ still move through the list.
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let down = match e.keystroke.key.as_str() {
                    "down" => true,
                    "up" => false,
                    _ => return,
                };
                let m = &e.keystroke.modifiers;
                let plain = !(m.shift || m.control || m.alt || m.platform);
                let ours = this.focus.is_focused(window) || this.tabs_focus.is_focused(window);
                if plain && ours && this.popup.is_none() {
                    cx.stop_propagation();
                    this.model.update(cx, |_, cx| {
                        cx.emit(crate::views::list::StepList(down))
                    });
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(theme::r(18.))
            .bg(p.bg_2)
            .border_1()
            .border_color(p.line)
            .text_size(theme::fs(13.))
            .on_action(cx.listener(|this, _: &crate::app::CloseTop, window, cx| {
                // Esc closes an open select or the peer menu first, then leaves a text box
                // (what was typed stays); after that the window lets the selection go.
                if this.popup.is_some() {
                    this.close_select();
                    cx.notify();
                } else if !this.close_peer_menu(cx) && !this.esc_in_field(window, cx) {
                    cx.propagate();
                }
            }))
            .child(self.panel_top(&t, &p, window, cx))
            .child(self.panel_tabs(&t, &tabs, files_n, window, &p, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("panel-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .key_scroll(&self.scroll)
                            .pb(px(22.))
                            .child(body),
                    )
                    .children(crate::views::dialogs::scroll_thumb(&self.scroll, p.line_2)),
            )
            .children(files_apply)
            .child(self.panel_foot(&t, &p, window, cx))
            .into_any_element()
    }

    fn panel_top(
        &self,
        t: &Torrent,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let air = t.kind == Kind::Air;
        let what = t
            .category
            .clone()
            .unwrap_or_else(|| content_word(t.content).to_owned());
        // Only seeding through a VPN is worth naming: the rest is as in any client.
        let eyebrow = if air {
            format!("{} · {}", L("AIR · VPN", "ЭФИР · VPN"), what.to_uppercase())
        } else {
            what.to_uppercase()
        };
        let place = {
            let m = self.model.read(cx);
            crate::views::list::sort::queue_numbers(&m.list_torrents())
                .into_iter()
                .find(|(h, _)| *h == t.info_hash)
                .map(|(_, n)| n)
        };
        let (dot, glow, word, rest) = status(t, place, p);
        let red = t.error.is_some();

        // The big figure: the copies given away, or the share while it downloads, or while its
        // files are checked or moved.
        let checking = t.state.on_files();
        let share_view = checking || (!air && !t.finished);
        let (digits, unit) = if share_view {
            let f = if checking {
                f64::from(t.check_fraction.unwrap_or(0.))
            } else {
                t.progress_bytes as f64 / t.selected_bytes.max(1) as f64
            };
            (format!("{:.0}", (f * 100.).floor()), "%".to_owned())
        } else {
            split_sign(&ratio(copies(t)))
        };
        let side = |v: String, label: &str| {
            div()
                .flex()
                .flex_col()
                .pb(px(1.))
                .min_w_0()
                .child(
                    div()
                        .text_size(theme::fs(14.))
                        .line_height(theme::fs(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .font_features(theme::tnum())
                        .whitespace_nowrap()
                        .child(v),
                )
                .child(
                    div()
                        .text_size(theme::fs(11.5))
                        .line_height(theme::fs(14.))
                        .text_color(p.text_3)
                        .whitespace_nowrap()
                        .child(label.to_owned()),
                )
        };
        let peers_word = crate::i18n::plural(
            u64::from(t.peers_connected),
            ["peer", "peers"],
            ["пир", "пира", "пиров"],
        );
        let facts: Vec<(String, &str)> = vec![
            if share_view && !checking {
                (bytes(t.progress_bytes), L("downloaded", "скачано"))
            } else {
                (bytes(t.uploaded_bytes), L("sent", "отдано"))
            },
            (bytes(t.selected_bytes), L("size", "размер")),
            (t.peers_connected.to_string(), peers_word),
        ];
        // The figures beside the big one go from the right when the column has no room for
        // them (125 % text in a 300 px column ran them together): the peers first, then the size.
        let fig_w = text_width(window, &digits, theme::fs(BIG), FontWeight::SEMIBOLD)
            + 4.
            + text_width(window, &unit, theme::fs(UNIT), FontWeight::MEDIUM);
        let mut used = fig_w + 6.;
        let mut keep = 0;
        for (v, label) in &facts {
            let w = text_width(window, v, theme::fs(14.), FontWeight::SEMIBOLD).max(text_width(
                window,
                label,
                theme::fs(11.5),
                FontWeight::NORMAL,
            ));
            if used + 18. + w > self.room.unwrap_or(f32::MAX) {
                break;
            }
            used += 18. + w;
            keep += 1;
        }
        let sides: Vec<_> = facts
            .into_iter()
            .take(keep)
            .map(|(v, label)| side(v, label))
            .collect();
        let fig = with_unit(
            figure("panel-fig", &digits, BIG, p.text, window, cx),
            BIG,
            unit,
            UNIT,
            p.text_2,
        );

        div()
            .flex_shrink_0()
            .pt(px(15.))
            .px(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(theme::fs(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text_3)
                            .child(eyebrow),
                    )
                    .child(
                        ib(
                            "panel-detach".into(),
                            "external-link",
                            L("Open in a window of its own", "Открыть в отдельном окне"),
                            p,
                        )
                        .on_click(cx.listener(|_, _, _, cx| {
                            cx.defer(|cx| {
                                crate::views::popout::toggle(cx, crate::layout::Panel::Details)
                            });
                        })),
                    )
                    .child(
                        ib(
                            "panel-close".into(),
                            "x",
                            L("Back to the tab's overview (Esc)", "Снять выбор (Esc)"),
                            p,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.model.update(cx, |m, cx| m.select(None, cx));
                        })),
                    ),
            )
            .child(
                div()
                    .id("panel-name")
                    .text_size(theme::fs(17.))
                    .line_height(theme::fs(21.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .line_clamp(2)
                    .child(t.name.clone())
                    .tooltip(ui::tip(t.name.clone())),
            )
            .child(
                div()
                    .id("panel-status")
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .min_w_0()
                    .text_size(theme::fs(12.5))
                    .line_height(theme::fs(16.))
                    .text_color(p.text_2)
                    .child(crate::motion::status_dot(8., dot, glow))
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if red { p.red } else { p.text })
                            .whitespace_nowrap()
                            .child(word),
                    )
                    .when(!rest.is_empty(), |d| {
                        d.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_features(theme::tnum())
                                .child(format!("· {rest}")),
                        )
                    })
                    .tooltip(ui::tip(rest.clone())),
            )
            .child(
                div()
                    .mt(px(4.))
                    .flex()
                    .items_end()
                    .gap(px(18.))
                    .child(fig)
                    .children(sides),
            )
            .into_any_element()
    }

    fn panel_tabs(
        &self,
        t: &Torrent,
        tabs: &[DetailsTab],
        files_n: Option<usize>,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focused = self.tabs_focus.is_focused(window);
        let shown = tabs.to_vec();
        let bad = t.trackers.iter().filter(|x| x.error.is_some()).count();
        // The peers are counted at the top already; a tracker in trouble gets a mark.
        let mark = |k: DetailsTab| -> (Option<String>, bool) {
            match k {
                DetailsTab::Trackers if bad > 0 => (Some("!".into()), true),
                DetailsTab::Files => (files_n.map(|n| n.to_string()), false),
                _ => (None, false),
            }
        };
        // The strip never runs past the column: with less room the gaps close up and the files'
        // count goes, then the tabs that are not open keep only their icon (the name is in the
        // tooltip), then the open one too. Six tabs at 125 % in a 300 px column still fit.
        let (name_size, compact_size, mark_size) =
            (theme::fs(12.5), theme::fs(11.5), theme::fs(11.));
        let icon = theme::icon_size(16.);
        let names: Vec<f32> = tabs
            .iter()
            .map(|k| text_width(window, super::panel_tab_name(*k), name_size, FontWeight::MEDIUM))
            .collect();
        let compact_names: Vec<f32> = tabs
            .iter()
            .map(|k| {
                text_width(
                    window,
                    super::panel_tab_name(*k),
                    compact_size,
                    FontWeight::MEDIUM,
                )
            })
            .collect();
        let mark_w = |k: DetailsTab, window: &mut Window| -> f32 {
            mark(k)
                .0
                .map(|s| 5. + text_width(window, &s, mark_size, FontWeight::NORMAL))
                .unwrap_or(0.)
        };
        let marks: Vec<f32> = tabs.iter().map(|k| mark_w(*k, window)).collect();
        let bang = if bad > 0 {
            5. + text_width(window, "!", mark_size, FontWeight::NORMAL)
        } else {
            0.
        };
        let gaps = |g: f32| g * tabs.len().saturating_sub(1) as f32;
        let full: f32 = names.iter().sum::<f32>() + marks.iter().sum::<f32>() + gaps(13.);
        let tight: f32 = names.iter().sum::<f32>() + bang + gaps(10.);
        let compact: f32 = compact_names.iter().sum::<f32>() + bang + gaps(6.);
        let open_w = tabs
            .iter()
            .position(|k| *k == self.tab)
            .map(|i| names[i])
            .unwrap_or(0.);
        // An icon-only tab is its icon with 4 px either side, so it is easy to hit.
        let icons_open: f32 = (icon + 8.) * (tabs.len().saturating_sub(1)) as f32
            + icon
            + 6.
            + open_w
            + bang
            + gaps(8.);
        let room = self.room.unwrap_or(f32::MAX);
        let level = panel_tabs_level(full, tight, compact, icons_open, room);
        let mut strip = div()
            .id("panel-tabs")
            .track_focus(&self.tabs_focus)
            .on_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                let right = match e.keystroke.key.as_str() {
                    "right" => true,
                    "left" => false,
                    _ => return,
                };
                cx.stop_propagation();
                let next = super::step_tab(&shown, this.tab, right);
                this.panel_tab_kbd = true;
                this.panel_to(next, cx);
            }))
            .flex_shrink_0()
            // 12 px over the words, 4 of them inside: the keyboard's ring stands there.
            .mt(px(8.))
            .pt(px(4.))
            .px(px(if level == 2 { 12. } else { 16. }))
            .border_b_1()
            .border_color(p.line)
            .flex()
            .gap(px(match level {
                0 => 13.,
                1 => 10.,
                2 => 6.,
                _ => 8.,
            }))
            .overflow_x_scroll();
        for k in tabs.iter().copied() {
            let on = self.tab == k;
            let (mut n, err) = mark(k);
            if level >= 1 && !err {
                n = None;
            }
            let icon_only = level == 4 || (level == 3 && !on);
            let with_icon = level >= 3;
            let name = super::panel_tab_name(k);
            let (hover, line) = (p.text, p.line_2);
            strip = strip.child(
                div()
                    .id(SharedString::from(format!("panel-tab-{k:?}")))
                    .debug_selector(move || format!("panel-tab-{k:?}"))
                    .flex_shrink_0()
                    .pb(px(8.))
                    .mb(px(-1.))
                    .when(icon_only, |d| d.px(px(4.)).tooltip(ui::tip(name)))
                    .flex()
                    .map(|d| {
                        if with_icon {
                            d.items_center()
                        } else {
                            d.items_baseline()
                        }
                    })
                    .gap(px(5.))
                    .whitespace_nowrap()
                    .text_size(theme::fs(if level == 2 { 11.5 } else { 12.5 }))
                    .line_height(theme::fs(15.))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .border_b_2()
                    .hover(move |s| s.text_color(hover))
                    .map(|this| {
                        if on {
                            this.text_color(p.text).border_color(p.k)
                        } else {
                            this.text_color(p.text_3)
                                .border_color(gpui_kit::transparent_black())
                                .active(move |s| s.text_color(hover).border_color(line))
                        }
                    })
                    .children(theme::tab_ring(on && focused))
                    // The open tab's icon is filled.
                    .when(with_icon, |d| {
                        d.child(theme::svg_icon_inherit_as(super::tab_icon(k), 16., on))
                    })
                    .when(!icon_only, |d| d.child(name))
                    .when_some(n, |d, n| {
                        d.child(
                            div()
                                .text_size(theme::fs(11.))
                                .font_features(theme::tnum())
                                .text_color(if err { p.red } else { p.text_3 })
                                .child(n),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        window.focus(&this.tabs_focus, cx);
                        this.panel_tab_kbd = false;
                        this.panel_to(k, cx);
                    })),
            );
        }
        strip.into_any_element()
    }

    /// The foot: two round buttons, the wide one ([`MainAct`]) and «⋯». A finished download's
    /// wide button opens its folder, so its round ones are ▶ (when there is something to play)
    /// and ↻; elsewhere they are the folder and ▶ (a download that plays) or ↻.
    /// In a column too narrow for the wide button's words the round ones go from the right:
    /// «⋯» has them all.
    fn panel_foot(
        &self,
        t: &Torrent,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let act = MainAct::of(t);
        let h = t.info_hash.clone();
        let playable = crate::views::list::menu::playable(t);
        let folder_btn = |id: String, folder: String, cx: &mut Context<Self>| {
            round(id, glyph::FOLDER_OPEN, p)
                .tooltip(ui::tip(L("Open folder", "Открыть папку")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let f = folder.clone();
                    this.fire(
                        L("Couldn't open the folder", "Не удалось открыть папку"),
                        move |b| b.reveal(&f),
                        cx,
                    );
                }))
        };
        let play_btn = |h: String, tip: &str, cx: &mut Context<Self>| {
            round(format!("panel-play-{h}"), glyph::PLAY, p)
                .tooltip(ui::tip(tip.to_owned()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(
                        L("Couldn't start the player", "Не удалось открыть плеер"),
                        move |b| b.open_in_player(&h, None),
                        cx,
                    );
                }))
        };
        let check_btn = |h: String, cx: &mut Context<Self>| {
            round(format!("panel-check-{h}"), glyph::RECHECK, p)
                .tooltip(ui::tip(L("Check the files", "Проверить файлы")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(
                        L("Couldn't start the check", "Не удалось начать проверку"),
                        move |b| b.recheck(&h),
                        cx,
                    );
                }))
        };
        let mut rounds = Vec::new();
        if act == MainAct::OpenFolder {
            if playable {
                rounds.push(play_btn(
                    h.clone(),
                    L("Play in your player", "Смотреть в плеере"),
                    cx,
                ));
            }
            rounds.push(check_btn(h.clone(), cx));
        } else {
            rounds.push(folder_btn(
                format!("panel-folder-{h}"),
                t.folder.clone(),
                cx,
            ));
            rounds.push(if t.kind == Kind::Intake && playable {
                play_btn(
                    h.clone(),
                    L("Play while it downloads", "Смотреть, пока качается"),
                    cx,
                )
            } else {
                check_btn(h.clone(), cx)
            });
        }

        let label = match act {
            MainAct::Pause => L("Pause", "Пауза"),
            MainAct::Resume => L("Resume", "Продолжить"),
            MainAct::OpenFolder => L("Open folder", "Открыть папку"),
            MainAct::Mend => Self::mend_label(t),
        };
        // Its icon, gap, padding and hairline beside the words; 46 px a round button.
        let words = text_width(window, label, theme::fs(13.), FontWeight::BOLD) + 16. + 7. + 26.;
        let room = self.room.unwrap_or(f32::MAX);
        while !rounds.is_empty() && words > room - 46. * (rounds.len() + 1) as f32 {
            rounds.pop();
        }
        let wide = main_button(format!("panel-pause-{h}"), act, label, p);
        let wide = match act {
            MainAct::Mend => {
                let t2 = t.clone();
                wide.debug_selector(|| "panel-mend".into())
                    .on_click(cx.listener(move |this, _, _, cx| this.mend(&t2, cx)))
            }
            MainAct::OpenFolder => {
                let f = t.folder.clone();
                wide.debug_selector(|| "panel-open".into())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let f = f.clone();
                        this.fire(
                            L("Couldn't open the folder", "Не удалось открыть папку"),
                            move |b| b.reveal(&f),
                            cx,
                        );
                    }))
            }
            MainAct::Pause | MainAct::Resume => {
                let (hp, paused) = (h.clone(), act == MainAct::Resume);
                wide.debug_selector(|| "panel-pause".into())
                    .on_click(cx.listener(move |this, _, _, cx| {
                    crate::views::list::actions::set_paused(&this.model, vec![hp.clone()], !paused, cx);
                }))
            }
        };

        let (hm, hk) = (h.clone(), h.clone());
        div()
            .flex_shrink_0()
            .pt(px(10.))
            .pb(px(14.))
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_t_1()
            .border_color(p.line)
            .children(rounds)
            .child(wide)
            .child(
                round(format!("panel-more-{h}"), glyph::MORE, p)
                    .tooltip(ui::tip(L("More", "Ещё")))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let h = hm.clone();
                            let at = ev.position;
                            this.model
                                .update(cx, |_, cx| cx.emit(UiEvent::RowMenu(h, at)));
                        }),
                    )
                    // The pointer opened it as it went down; Enter and Space come as a click.
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                        if matches!(ev, ClickEvent::Keyboard(_)) {
                            let (h, at) = (hk.clone(), ev.position());
                            this.model
                                .update(cx, |_, cx| cx.emit(UiEvent::RowMenu(h, at)));
                        }
                    })),
            )
            .into_any_element()
    }

    // ---- Peers -------------------------------------------------------------------------------

    /// The peers in the column's width: who (the client, the address under it), how much it
    /// has, the speed both ways, and a ban.
    fn panel_peers(
        &mut self,
        t: &Torrent,
        window: &Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = div().px(px(16.)).pt(px(12.)).pb(px(16.)).flex().flex_col();
        let Some(rows) = &self.peers else {
            return body
                .child(ui::note(L("Loading peers…", "Загружаем пиров…"), p).mt_0())
                .into_any_element();
        };
        let live = rows.iter().filter(|x| x.state == "live").count();
        let known = rows.len();
        let all = self.peers_all;
        let h = t.info_hash.clone();
        let k = p.k;
        // A narrow column: the share is a number without its bar, so the peer keeps its room.
        let narrow = self.room.is_some_and(|r| r < 330. * text_scale());
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .mb(px(8.))
            .text_size(theme::fs(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(p.text_3)
                    .font_features(theme::tnum())
                    .child(if narrow {
                        l2(
                            format!("{live} of {known} connected"),
                            format!("на связи {live} из {known}"),
                        )
                    } else {
                        l2(
                            format!("{live} connected · {known} known"),
                            format!("на связи {live} · известно {known}"),
                        )
                    }),
            )
            .when(known > live, |d| {
                d.child(
                    div()
                        .id("panel-peers-all")
                        .flex_shrink_0()
                        .text_color(k)
                        .cursor_pointer()
                        .key_stop()
                        .hover(|s| s.underline())
                        .child(if all {
                            L("Connected only", "Только на связи")
                        } else {
                            L("Show all", "Показать всех")
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.peers_all = !this.peers_all;
                            cx.notify();
                        })),
                )
            })
            .child(
                ib(
                    "panel-add-peers".into(),
                    "user-plus",
                    L("Add peers…", "Добавить пиров…"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.model.update(cx, |m, cx| m.ask_add_peers(Some(h), cx));
                })),
            );
        let intake = t.kind == Kind::Intake && !t.finished;
        let key = if intake {
            super::peers::PeerSort::Down
        } else {
            super::peers::PeerSort::Up
        };
        let shown = super::peers::sorted(rows, key, false, all);
        if shown.is_empty() {
            let text = if matches!(t.state, StateName::Seeding | StateName::Downloading) {
                L(
                    "No one has connected yet. The trackers share our address: peers come when someone starts downloading.",
                    "Пока никто не подключился. Трекеры раздают наш адрес: пиры приходят, когда кто-то начинает качать.",
                )
            } else {
                L("The torrent isn't running.", "Раздача не запущена.")
            };
            return body
                .child(head)
                .child(ui::note(text, p).mt_0())
                .into_any_element();
        }
        let has_w = if narrow { 40. } else { 64. };
        let th = |s: &str, w: Option<f32>| {
            div()
                .when_some(w, |d, w| d.w(px(w)).flex_shrink_0().flex().justify_end())
                .when(w.is_none(), |d| d.flex_1().min_w_0())
                .child(s.to_owned())
        };
        let table = div().flex().flex_col().child(
            div()
                .flex()
                .gap(px(8.))
                .pb(px(6.))
                .border_b_1()
                .border_color(p.line)
                .text_size(theme::fs(11.5))
                .text_color(p.text_3)
                .child(th(L("Peer", "Пир"), None))
                .child(th(L("Has", "Есть"), Some(has_w)))
                .child(th(
                    if intake {
                        L("Gives ↓", "Даёт ↓")
                    } else {
                        L("We send ↑", "Отдаём ↑")
                    },
                    Some(76.),
                ))
                .child(div().w(px(24.)).flex_shrink_0()),
        );
        let rows = self.peer_list(&shown, 46., window, cx, |i, x, cx| {
            let live = x.state == "live";
            // TCP as is, uTP in its own spelling.
            let kind = x
                .conn_kind
                .as_deref()
                .map(|k| {
                    if k.eq_ignore_ascii_case("utp") {
                        "uTP".to_owned()
                    } else {
                        k.to_uppercase()
                    }
                })
                .unwrap_or_default();
            let mut second = div()
                .flex()
                .items_center()
                .gap(px(4.))
                .min_w_0()
                .text_size(theme::fs(11.))
                .text_color(p.text_3);
            // The lock's place is kept on every line, so the addresses start in one column; the
            // transport stays whole after an address cut short.
            second = second.child(if x.encrypted {
                theme::svg_icon("lock-keyhole", 12., p.green).into_any_element()
            } else {
                div().w(px(10.)).flex_shrink_0().into_any_element()
            });
            if let Some(c) = &x.country {
                second = second.child(
                    div()
                        .id(SharedString::from(format!("panel-cc-{i}")))
                        .flex_shrink_0()
                        .font_family(theme::font_mono())
                        .text_color(p.text_2)
                        .child(c.clone())
                        .tooltip(ui::tip(super::peer_extra::country_tip(c))),
                );
            }
            second = second
                .child(
                    div()
                        .id(SharedString::from(format!("panel-addr-{i}")))
                        .min_w_0()
                        .truncate()
                        .font_family(theme::font_mono())
                        .child(x.host.clone().unwrap_or_else(|| x.addr.clone()))
                        .tooltip(ui::tip(peer_tip(&x))),
                )
                // A narrow column gives the address the room (the tooltip names the transport).
                .when(!kind.is_empty() && !narrow, |d| {
                    d.child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .font_family(theme::font_mono())
                            .child(format!("· {kind}")),
                    )
                });
            // The column has no room for the flags beside the address: they, the relevance,
            // the contribution and the files are in the address's tooltip.
            let who = match &x.client {
                Some(c) => div().truncate().text_color(p.text).child(c.clone()),
                None => div()
                    .truncate()
                    .text_color(p.text_3)
                    .child(L("client didn't say", "клиент не назвался")),
            };
            let has = x.progress.unwrap_or(0.).clamp(0., 1.);
            let (now, total) = if intake {
                (x.down_bps, x.downloaded_bytes)
            } else {
                (x.up_bps, x.uploaded_bytes)
            };
            let addr = x.addr.clone();
            let (ban_hover, ban_fg) = (p.raise_2, p.red);
            let menu_peer = x.clone();
                div()
                    .id(SharedString::from(format!("panel-peer-{i}")))
                    .debug_selector(move || format!("panel-peer-{i}"))
                    .group(SharedString::from(format!("panel-peer-{i}")))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            this.open_peer_menu(ev.position, &menu_peer, cx)
                        }),
                    )
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(p.line)
                    .text_size(theme::fs(12.5))
                    .line_height(theme::fs(16.))
                    .when(!live, |d| d.opacity(0.6))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(who)
                            .child(second),
                    )
                    .child(
                        div()
                            .w(px(has_w))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_end()
                            .gap(px(5.))
                            .text_size(theme::fs(11.5))
                            .font_features(theme::tnum())
                            .text_color(p.text_2)
                            .when(!narrow, |d| {
                                d.child(
                                    meters::meter(has, 4., p.text, p.piece_miss)
                                        .w(px(24.))
                                        .flex_shrink_0(),
                                )
                            })
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .whitespace_nowrap()
                                    .flex()
                                    .justify_end()
                                    .child(percent(f64::from(has))),
                            ),
                    )
                    .child(
                        div()
                            .w(px(76.))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .items_end()
                            .font_features(theme::tnum())
                            .child(if now > 0 {
                                speed(now)
                            } else {
                                "—".to_owned()
                            })
                            .child(
                                div()
                                    .text_size(theme::fs(11.))
                                    .text_color(p.text_3)
                                    .child(if total > 0 { bytes(total) } else { String::new() }),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("panel-ban-{i}")))
                            .w(px(24.))
                            .h(px(24.))
                            .flex_shrink_0()
                            .rounded(theme::r(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(p.text_3)
                            .opacity(0.)
                            // An I2P peer has no IP address to ban: the place stays empty.
                            .when(!addr.ends_with(".b32.i2p"), |d| d
                            .group_hover(SharedString::from(format!("panel-peer-{i}")), |s| {
                                s.opacity(1.)
                            })
                            .hover(move |s| s.bg(ban_hover).text_color(ban_fg))
                            .cursor_pointer()
                            .child(theme::icon_inherit(glyph::BAN_PEER, 12.))
                            .tooltip(ui::tip(l2(
                                format!("Ban {addr}"),
                                format!("Заблокировать {addr}"),
                            )))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let a = addr.clone();
                                let ok = l2(
                                    format!("Banned {a}. Unban it in Settings → Privacy."),
                                    format!(
                                        "{a} заблокирован. Снять блокировку — в настройках, «Приватность»."
                                    ),
                                );
                                this.fire_then_toast(
                                    L("Couldn't ban the peer", "Не удалось заблокировать пира"),
                                    move |b| b.ban_peer(&a),
                                    ok,
                                    cx,
                                );
                            }))),
                    )
                    .into_any_element()
        });
        body.child(head)
            .child(table.child(rows))
            .children(self.peer_menu_layer(window, p, cx))
            .into_any_element()
    }

    // ---- Overview ----------------------------------------------------------------------------

    /// The map of the pieces is worth its place only while they come or are checked.
    fn shows_pieces(&self, t: &Torrent) -> bool {
        (t.kind == Kind::Intake && !t.finished) || t.state == StateName::Checking
    }

    fn panel_overview(&mut self, t: &Torrent, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let air = t.kind == Kind::Air;
        let downloading = !air && !t.finished;
        let mut body = div().px(px(16.)).pt(px(14.)).pb(px(18.)).flex().flex_col();
        if let Some(e) = &t.error {
            // What went wrong, and under it the two ways out: the folder, a new check.
            let mend = self.mend_buttons(t, p, cx);
            body = body.child(
                div()
                    .mb(px(14.))
                    .py(px(9.))
                    .px(px(12.))
                    .rounded(theme::r(10.))
                    .bg(p.red.opacity(0.1))
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .child(
                        div()
                            .text_color(p.red)
                            .text_size(theme::fs(12.5))
                            .line_height(theme::fs(17.))
                            .child(crate::present::engine_text(e)),
                    )
                    .child(mend),
            );
        }
        let mut first = true;
        let mut top = || {
            let v = if first { 0. } else { 22. };
            first = false;
            v
        };
        if self.shows_pieces(t) {
            body = body.child(
                sec_with(
                    L("Pieces", "Куски"),
                    Some(Explain::new("pn-pieces", &[Term::Piece], p)),
                    None,
                    top(),
                    p,
                )
                    .child(piece_map(self.haves.as_ref(), self.haves_failed, p.k, p))
                    .children(self.availability_block(t, p)),
            );
        }
        if !downloading {
            body = body.child(self.panel_miles(t, p, top()));
        }
        body = body.child(self.panel_chart(t, p, top(), cx));
        body = body.child(self.panel_facts(t, p, top(), cx));
        body = body.child(self.panel_where(t, p, top(), cx));
        if self.info.is_some() {
            body = body.child(self.panel_about(t, p, top()));
        }
        body.into_any_element()
    }

    /// «Вехи»: the six steps toward the next milestone, the bytes still to go, and the
    /// milestones reached with their dates.
    fn panel_miles(&self, t: &Torrent, p: &Palette, top: f32) -> AnyElement {
        let c = copies(t);
        let shown = c as f32;
        let bounds = meters::mile_bounds(c);
        let next = meters::next_mile(c);
        let ticks = div()
            .flex()
            .text_size(theme::fs(10.5))
            .line_height(theme::fs(12.))
            .font_features(theme::tnum())
            .children(bounds[1..].iter().map(|&m| {
                let on = Some(m) == next;
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .pr(px(1.))
                    .text_color(if on { p.text } else { p.text_3 })
                    .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .child(format!("{m}×"))
            }));
        let to_go = match next {
            Some(m) => {
                let left =
                    bytes((u64::from(m) * t.selected_bytes).saturating_sub(t.uploaded_bytes));
                match lang() {
                    Lang::En => format!("{left} more to {m}×"),
                    Lang::Ru => format!("До {m}× осталось отдать {left}"),
                }
            }
            None => L(
                "Past a thousand copies: no milestones left",
                "Больше тысячи копий — дальше вех нет",
            )
            .to_owned(),
        };
        let mut reached = div().flex().flex_col();
        let marks: Vec<_> = t.copy_marks.iter().rev().take(6).collect();
        if marks.is_empty() {
            reached = reached.child(
                div()
                    .text_size(theme::fs(12.))
                    .text_color(p.text_3)
                    .child(L(
                        "The first full copy hasn't gone yet",
                        "Первая полная копия ещё не ушла",
                    )),
            );
        }
        for m in marks {
            let what = if m.copies == 1 {
                L("first full copy", "первая полная копия").to_owned()
            } else {
                count(
                    u64::from(m.copies),
                    ["copy", "copies"],
                    ["копия", "копии", "копий"],
                )
            };
            let when = m.at_unix.map_or_else(
                || L("earlier", "раньше").to_owned(),
                |at| ago(at, unix_now()),
            );
            reached = reached.child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .py(px(3.))
                    .text_size(theme::fs(12.))
                    .font_features(theme::tnum())
                    .child(
                        div()
                            .w(px(40.))
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(format!("{}×", m.copies)),
                    )
                    // A short phrase wraps rather than losing its last word to an ellipsis.
                    .child(div().flex_1().min_w_0().text_color(p.text_2).child(what))
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_color(p.text_3)
                            .child(when),
                    ),
            );
        }
        // The copies given away are the ratio of other clients.
        let help = Explain::new("pn-ratio", &[Term::Ratio], p);
        sec_with(L("Copies", "Копии"), Some(help), None, top, p)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        meters::miles(shown, 3., 6., p.text, meters::ink_soft(p), p.piece_miss)
                            .w_full(),
                    )
                    .child(ticks),
            )
            .child(
                div()
                    .text_size(theme::fs(12.))
                    .text_color(p.text_2)
                    .font_features(theme::tnum())
                    .child(to_go),
            )
            .child(reached)
            .into_any_element()
    }

    /// The upload by the minute (the half hour) or by the hour (the day).
    fn panel_chart(
        &self,
        t: &Torrent,
        p: &Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // A download still fetching shows what came in (the window's own count, minute by
        // minute: the engine counts the hours of uploads only); after 100 %, what went out.
        let receiving = t.kind == Kind::Intake && !t.finished;
        let day = self.chart_day && !receiving;
        let now = unix_now();
        let mut counted = 30;
        let mut vals: Vec<u64> = if receiving {
            let (v, c) = self
                .model
                .read(cx)
                .received
                .get(&t.info_hash)
                .map_or((vec![0; 30], 0), |r| r.minutes(now));
            counted = c;
            v
        } else if day {
            t.up_hours.clone()
        } else {
            self.minutes.clone().unwrap_or_default()
        };
        if !day && !receiving {
            // A torrent added within the half hour: the minutes before it belong to an earlier
            // life of the same torrent (removed and added again), not to this one.
            let n = vals.len();
            for (i, v) in vals.iter_mut().enumerate() {
                let ends = now.saturating_sub(((n - 1 - i) * 60) as u64);
                if ends < t.added_unix {
                    *v = 0;
                }
            }
        }
        let seg =
            |id: &'static str, label: &str, on: bool, to_day: bool, cx: &mut Context<Self>| {
                let (hover, raise) = (p.text, p.raise);
                div()
                    .id(id)
                    .h(px(22.))
                    .px(px(8.))
                    .rounded(theme::r(6.))
                    .flex()
                    .items_center()
                    .text_size(theme::fs(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .key_stop()
                    .map(|d| {
                        if on {
                            d.bg(raise)
                                .text_color(p.text)
                                .shadow(vec![ui::small_shadow(0.08)])
                        } else {
                            d.text_color(p.text_2).hover(move |s| s.text_color(hover))
                        }
                    })
                    .child(label.to_owned())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.chart_day = to_day;
                        cx.notify();
                    }))
            };
        // Hours are counted for uploads only: a download has the half hour.
        let switch = (!receiving).then(|| {
            div()
                .flex()
                .p(px(2.))
                .gap(px(1.))
                .rounded(theme::r(8.))
                .bg(p.raise_2)
                .child(seg("panel-span-30", L("30 min", "30 мин"), !day, false, cx))
                .child(seg("panel-span-day", L("Day", "Сутки"), day, true, cx))
                .into_any_element()
        });
        let title = if receiving {
            L("Download", "Приём")
        } else {
            L("Upload", "Отдача")
        };
        let sec = sec(title, switch, top, p);
        if vals.is_empty() {
            let text = if day {
                L(
                    "The hours appear once the engine has counted some.",
                    "Часы появятся, когда движок их насчитает.",
                )
            } else {
                L("Loading…", "Загружаем…")
            };
            return sec.child(ui::note(text, p).mt_0()).into_any_element();
        }
        let max = vals.iter().copied().max().unwrap_or(0).max(1) as f64;
        let n = vals.len();
        let soft = meters::ink_soft(p);
        let peak = vals
            .iter()
            .enumerate()
            .max_by_key(|(_, v)| **v)
            .map(|(i, _)| i)
            .filter(|&i| vals[i] > 0);
        // The engine counts whole hours of the clock (unix time) and minutes back from the last
        // second it saw: the labels say exactly those spans, in local time.
        let label_of = |i: usize| -> String {
            if day {
                let back = (n - 1 - i) as u64;
                let start = (now / 3600).saturating_sub(back) * 3600;
                let (s, e) = (local(start), local(start + 3600));
                format!(
                    "{:02}:{:02}–{:02}:{:02}",
                    s.hour(),
                    s.minute(),
                    e.hour(),
                    e.minute()
                )
            } else if i + 1 == n {
                L("the last minute", "последняя минута").to_owned()
            } else {
                let m = n - 1 - i;
                l2(
                    format!("{m}–{} min ago", m + 1),
                    format!("{m}–{} мин назад", m + 1),
                )
            }
        };
        let mut bars = div()
            .h(px(CHART_H))
            .flex()
            .items_end()
            .gap(px(if day { 3. } else { 2. }));
        for (i, &v) in vals.iter().enumerate() {
            let h = if v == 0 {
                2.
            } else {
                ((v as f64 / max).sqrt() * f64::from(CHART_H - 2.)).max(3.) as f32
            };
            let tip = if v == 0 {
                l2(
                    format!("{}: quiet", label_of(i)),
                    format!("{}: тихо", label_of(i)),
                )
            } else {
                format!("{}: {}", label_of(i), bytes(v))
            };
            bars = bars.child(
                div()
                    .id(SharedString::from(format!("panel-bar-{i}")))
                    .flex_1()
                    .h(px(h))
                    .rounded_t(px(if v == 0 { 1. } else { 2. }))
                    .when(v == 0, |d| d.rounded(px(1.)))
                    .bg(if v == 0 {
                        p.piece_miss
                    } else if Some(i) == peak {
                        p.text
                    } else {
                        soft
                    })
                    .tooltip(ui::tip(tip)),
            );
        }
        let axis_label = |s: String| div().child(s);
        let axis = if day {
            let first = label_of(0);
            let first = first.split('–').next().unwrap_or("").to_owned();
            let mid = label_of(n / 2);
            let mid = mid.split('–').next().unwrap_or("").to_owned();
            vec![
                axis_label(first),
                axis_label(mid),
                axis_label(L("now", "сейчас").into()),
            ]
        } else {
            vec![
                axis_label(L("30 min ago", "30 мин назад").into()),
                axis_label("15".into()),
                axis_label(L("now", "сейчас").into()),
            ]
        };
        let total: u64 = vals.iter().sum();
        let cap = if receiving && (total == 0 || counted < 30) {
            // The window counts only while it is open.
            match (total, lang()) {
                (0, Lang::En) if counted <= 1 => {
                    "Counting from this minute, while the window is open".to_owned()
                }
                (0, Lang::Ru) if counted <= 1 => {
                    "Считаем с этой минуты, пока окно открыто".to_owned()
                }
                (0, Lang::En) => "Nothing has come in yet".to_owned(),
                (0, Lang::Ru) => "Пока ничего не пришло".to_owned(),
                (_, Lang::En) => format!(
                    "{} in {counted} min, since the window opened",
                    bytes(total)
                ),
                (_, Lang::Ru) => format!("{} за {counted} мин, с открытия окна", bytes(total)),
            }
        } else if total == 0 {
            if day {
                L(
                    "Nothing went out in the last day",
                    "За сутки ничего не ушло",
                )
                .to_owned()
            } else {
                L(
                    "Nothing went out in the last half hour",
                    "За полчаса ничего не ушло",
                )
                .to_owned()
            }
        } else if day {
            let at = peak
                .map(|i| label_of(i).split('–').next().unwrap_or("").to_owned())
                .unwrap_or_default();
            l2(
                format!("{} in the last day, most at {at}", bytes(total)),
                format!("За сутки {}, больше всего в {at}", bytes(total)),
            )
        } else {
            // The bar drawn darker is the busiest minute: the caption says which it is.
            match peak.map(&label_of) {
                Some(at) => l2(
                    format!("{} in the last 30 minutes, most {at}", bytes(total)),
                    format!("За 30 минут {}, больше всего — {at}", bytes(total)),
                ),
                None => l2(
                    format!("{} in the last 30 minutes", bytes(total)),
                    format!("За 30 минут {}", bytes(total)),
                ),
            }
        };
        sec.child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(bars)
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(theme::fs(10.5))
                        .text_color(p.text_3)
                        .font_features(theme::tnum())
                        .children(axis),
                )
                .child(
                    div()
                        .text_size(theme::fs(12.))
                        .text_color(p.text_2)
                        .font_features(theme::tnum())
                        .child(cap),
                ),
        )
        .into_any_element()
    }

    /// The facts the top does not already say.
    fn panel_facts(
        &self,
        t: &Torrent,
        p: &Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = unix_now();
        let mut items: Vec<AnyElement> = Vec::new();
        if t.kind == Kind::Intake && !t.finished {
            let share = t.progress_bytes as f64 / t.selected_bytes.max(1) as f64;
            items.push(
                row(
                    L("Downloaded", "Скачано"),
                    val(
                        l2(
                            format!("{} of {}", bytes(t.progress_bytes), bytes(t.selected_bytes)),
                            format!("{} из {}", bytes(t.progress_bytes), bytes(t.selected_bytes)),
                        ),
                        Some(format!("· {}", percent(share))),
                        p,
                    ),
                    p,
                )
                .into_any_element(),
            );
            if let Some(eta) = t.eta_secs.filter(|_| t.down_bps > 0) {
                items.push(
                    row(L("Time left", "Осталось"), crate::format::eta(eta), p).into_any_element(),
                );
            }
        }
        // qBittorrent's Availability: the copies the connected peers hold between them.
        if let Some(a) = t.availability {
            items.push(
                row_with(
                    L("Availability", "Доступность"),
                    // A download explains it at the bar under its pieces already.
                    (!self.shows_pieces(t) || self.extra.avail.as_ref().is_none_or(|c| c.is_empty()))
                        .then(|| Explain::new("pn-avail-fact", &[Term::Availability], p)),
                    super::peer_extra::copies_text(a),
                    p,
                )
                .into_any_element(),
            );
        }
        if t.selected_bytes != t.total_bytes {
            items.push(
                row(
                    L("Chosen", "Выбрано"),
                    l2(
                        format!("{} of {}", bytes(t.selected_bytes), bytes(t.total_bytes)),
                        format!("{} из {}", bytes(t.selected_bytes), bytes(t.total_bytes)),
                    ),
                    p,
                )
                .into_any_element(),
            );
        }
        let swarm: AnyElement = match t.seeders {
            Some(s) => {
                let l = t.leechers.unwrap_or(0);
                let say = |n: u32, en: [&str; 2], ru: [&str; 3]| {
                    format!("{n} {}", crate::i18n::plural(u64::from(n), en, ru))
                };
                div()
                    .child(format!(
                        "{} · {}",
                        say(s, ["seeding", "seeding"], ["раздаёт", "раздают", "раздают"]),
                        say(
                            l,
                            ["downloading", "downloading"],
                            ["качает", "качают", "качают"]
                        ),
                    ))
                    .into_any_element()
            }
            None => div()
                .text_color(p.text_3)
                .child(L("the tracker doesn't say", "трекер не сообщает"))
                .into_any_element(),
        };
        let help = Explain::new("pn-swarm", &[Term::Seed, Term::Peer], p).note(L(
            "Here is everyone the tracker counts, not only those you are connected to.",
            "Здесь все, кого насчитал трекер, а не только те, с кем вы соединены.",
        ));
        items.push(row_with(L("Swarm", "В рое"), Some(help), swarm, p).into_any_element());
        if let Some(tr) = t
            .trackers
            .iter()
            .find(|x| x.error.is_none() && x.contacted)
            .or_else(|| t.trackers.first())
        {
            items.push(
                row(
                    L("Tracker", "Трекер"),
                    div()
                        .id("panel-tracker")
                        .truncate()
                        .child(format!("{} · {}", tr.host, tracker_sub(tr)))
                        .tooltip(ui::tip(format!("{} · {}", tr.host, tracker_sub(tr)))),
                    p,
                )
                .into_any_element(),
            );
        }
        let bad = t.trackers.iter().filter(|x| x.error.is_some()).count();
        if bad > 0 && t.trackers.len() > 1 {
            let amber = p.amber;
            items.push(
                row(
                    "",
                    div()
                        .id("panel-bad-trackers")
                        .text_color(amber)
                        .cursor_pointer()
                        .key_stop()
                        .underline()
                        .child(l2(
                            format!("{bad} not answering — look"),
                            format!("Не отвечают: {bad} — посмотреть"),
                        ))
                        .on_click(
                            cx.listener(|this, _, _, cx| this.panel_to(DetailsTab::Trackers, cx)),
                        ),
                    p,
                )
                .into_any_element(),
            );
        }
        let added = local(t.added_unix);
        // "3 h ago" says something the date does not; a day further back it would only say
        // the date again ("Wed, 9 Dec · Wed at 01:12").
        let fresh = now.saturating_sub(t.added_unix) < 86_400;
        items.push(
            row(
                L("Added", "Добавлена"),
                val(
                    crate::format::day(added.date_naive()),
                    fresh.then(|| format!("· {}", ago(t.added_unix, now))),
                    p,
                ),
                p,
            )
            .into_any_element(),
        );
        if let Some(at) = t.finished_unix.filter(|_| t.kind == Kind::Intake) {
            items.push(row(L("Downloaded", "Скачана"), ago(at, now), p).into_any_element());
        }
        if t.seeding_secs > 0 && (t.kind == Kind::Air || t.finished) {
            items.push(
                row(L("Seeding for", "Раздаётся"), duration(t.seeding_secs), p).into_any_element(),
            );
        }
        let mut s = sec(L("Torrent", "Раздача"), None, top, p).child(rows(items, p));
        if t.kind == Kind::Intake {
            s = s.child(self.render_ratio(t, p, cx));
        }
        s.into_any_element()
    }

    /// Where it lies: the folder, the single file, the hash, the links.
    fn panel_where(
        &self,
        t: &Torrent,
        p: &Palette,
        top: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let line = |label: &str, value: AnyElement, buttons: Vec<AnyElement>| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .min_h(px(36.))
                .py(px(4.))
                .border_b_1()
                .border_color(p.line)
                .text_size(theme::fs(12.5))
                .child(
                    div()
                        .w(px(LABEL_W))
                        .flex_shrink_0()
                        .text_color(p.text_2)
                        .child(label.to_owned()),
                )
                .child(div().flex_1().min_w_0().child(value))
                .children(buttons)
                .into_any_element()
        };
        let mono = |id: &str, s: String| {
            div()
                .id(SharedString::from(id.to_owned()))
                .truncate()
                .font_family(theme::font_mono())
                .text_size(theme::fs(11.5))
                .text_color(p.text)
                .child(s.clone())
                .tooltip(ui::tip(s))
                .into_any_element()
        };
        let (f1, f2, h1, h2, h3) = (
            t.folder.clone(),
            t.folder.clone(),
            t.info_hash.clone(),
            t.info_hash.clone(),
            t.info_hash.clone(),
        );
        let (folder, name) = (t.folder.clone(), t.name.clone());
        let mut items = vec![line(
            L("Folder", "Папка"),
            mono("panel-folder-path", t.folder.clone()),
            vec![
                ib(
                    "panel-reveal".into(),
                    "folder-open",
                    L("Open folder", "Открыть папку"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let f = f1.clone();
                    this.fire(
                        L("Couldn't open the folder", "Не удалось открыть папку"),
                        move |b| b.reveal(&f),
                        cx,
                    );
                }))
                .into_any_element(),
                ib(
                    "panel-copy-path".into(),
                    if self.path_copied { "check" } else { "copy" },
                    L("Copy the path", "Скопировать путь"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(f2.clone()));
                    this.flash(|this, v| this.path_copied = v, cx);
                }))
                .into_any_element(),
            ],
        )];
        if let Some(f) = self
            .files
            .as_ref()
            .filter(|f| f.len() == 1)
            .and_then(|f| f.first())
        {
            let name = f.path.last().cloned().unwrap_or_default();
            items.push(line(
                L("File", "Файл"),
                div()
                    .id("panel-file")
                    .flex()
                    .gap(px(6.))
                    .child(div().min_w_0().truncate().child(name.clone()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_color(p.text_3)
                            .font_features(theme::tnum())
                            .child(bytes(f.length)),
                    )
                    .tooltip(ui::tip(f.path.join(std::path::MAIN_SEPARATOR_STR)))
                    .into_any_element(),
                Vec::new(),
            ));
        }
        items.push(line(
            L("Hash", "Хеш"),
            mono("panel-hash", t.info_hash.clone()),
            vec![
                ib(
                    "panel-copy-hash".into(),
                    if self.hash_copied { "check" } else { "copy" },
                    L("Copy hash", "Скопировать хеш"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(h1.clone()));
                    this.flash(|this, v| this.hash_copied = v, cx);
                }))
                .into_any_element(),
            ],
        ));
        items.push(line(
            L("Link", "Ссылка"),
            div()
                .truncate()
                .text_color(p.text_2)
                .child(L(
                    "magnet link and the .torrent file",
                    "magnet-ссылка и файл .torrent",
                ))
                .into_any_element(),
            vec![
                ib(
                    "panel-magnet".into(),
                    if self.magnet_copied {
                        "check"
                    } else {
                        "magnet"
                    },
                    L("Copy magnet link", "Скопировать magnet-ссылку"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.copy_magnet(h2.clone(), cx)))
                .into_any_element(),
                ib(
                    "panel-save-torrent".into(),
                    "save",
                    L("Save .torrent…", "Сохранить .torrent…"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.save_torrent(h3.clone(), &folder, &name, cx)
                }))
                .into_any_element(),
            ],
        ));
        sec(L("Where it lies", "Где лежит"), None, top, p)
            .child(rows(items, p))
            .into_any_element()
    }

    /// The facts of the .torrent file.
    fn panel_about(&self, t: &Torrent, p: &Palette, top: f32) -> AnyElement {
        let Some(info) = &self.info else {
            return div().into_any_element();
        };
        let mut items: Vec<AnyElement> = Vec::new();
        if let Some(at) = info.creation_unix {
            let d = local(at);
            items.push(
                row(
                    L("Created", "Создан"),
                    format!(
                        "{} {}",
                        crate::format::day(d.date_naive()),
                        chrono::Datelike::year(&d)
                    ),
                    p,
                )
                .into_any_element(),
            );
        }
        if let Some(by) = &info.created_by {
            items.push(row(L("Created with", "Чем создан"), by.clone(), p).into_any_element());
        }
        let pieces = count(
            u64::from(info.pieces),
            ["piece", "pieces"],
            ["кусок", "куска", "кусков"],
        );
        let len = bytes(info.piece_length);
        items.push(
            row(
                L("Pieces", "Куски"),
                l2(format!("{pieces} of {len}"), format!("{pieces} по {len}")),
                p,
            )
            .into_any_element(),
        );
        if t.web_seeds > 0 {
            items.push(
                row(
                    L("Web seeds", "Веб-сиды"),
                    count(
                        u64::from(t.web_seeds),
                        ["HTTP source", "HTTP sources"],
                        ["HTTP-источник", "HTTP-источника", "HTTP-источников"],
                    ),
                    p,
                )
                .into_any_element(),
            );
        }
        items.push(
            row(
                L("Private", "Закрытый"),
                if info.private {
                    L(
                        "yes: no DHT and no peer exchange",
                        "да: без DHT и обмена пирами",
                    )
                } else {
                    L("no", "нет")
                },
                p,
            )
            .into_any_element(),
        );
        for (k, v) in super::v2::v2_facts(&t.info_hash, info) {
            items.push(row(k, v, p).into_any_element());
        }
        if let Some(c) = info.comment.as_ref().filter(|c| !c.trim().is_empty()) {
            items.push(row(L("Comment", "Комментарий"), c.clone(), p).into_any_element());
        }
        sec(L("The .torrent file", "Файл .torrent"), None, top, p)
            .child(rows(items, p))
            .into_any_element()
    }
}

/// A peer's row tooltip in the narrow panel: its address and what the wide tables show in
/// their own columns (relevance, contribution, files, flags).
fn peer_tip(x: &crate::api::PeerDetail) -> String {
    use super::peer_extra::{files_text, pct1};
    // The transport too: a narrow column leaves it off the line.
    let mut lines = vec![match x.conn_kind.as_deref() {
        Some(k) if k.eq_ignore_ascii_case("utp") => format!("{} · uTP", x.addr),
        Some(k) => format!("{} · {}", x.addr, k.to_uppercase()),
        None => x.addr.clone(),
    }];
    if let Some(h) = &x.host {
        lines.push(h.clone());
    }
    if let Some(r) = x.relevance {
        lines.push(l2(
            format!("Relevance {}", pct1(f64::from(r))),
            format!("Нужность {}", pct1(f64::from(r))),
        ));
    }
    if x.uploaded_bytes > 0 {
        let c = pct1(f64::from(x.contribution));
        lines.push(l2(
            format!("Our contribution {c}"),
            format!("Наш вклад {c}"),
        ));
    }
    let files = files_text(x);
    if !files.is_empty() {
        lines.push(l2(format!("Files: {files}"), format!("Файлы: {files}")));
    }
    if !x.flags.is_empty() {
        lines.push(super::peer_extra::flags_legend(&x.flags));
    }
    lines.join("\n")
}

/// Chooses the panel tab density level for available horizontal `room`:
/// 0 full (12.5px + marks), 1 tight (12.5px + bang), 2 compact text (11.5px, 6px gap, 12px pad),
/// 3 icons + active tab name, 4 all icons.
fn panel_tabs_level(full: f32, tight: f32, compact: f32, icons_open: f32, room: f32) -> u8 {
    if full <= room {
        0
    } else if tight <= room {
        1
    } else if compact <= room + 8. {
        2
    } else if icons_open <= room {
        3
    } else {
        4
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_have_a_tab_only_when_there_are_several() {
        assert!(!shown_tabs(None).contains(&DetailsTab::Files));
        assert!(!shown_tabs(Some(1)).contains(&DetailsTab::Files));
        assert!(shown_tabs(Some(3)).contains(&DetailsTab::Files));
        assert_eq!(
            shown_tabs(Some(1))[..2],
            [DetailsTab::Overview, DetailsTab::Journal]
        );
    }

    #[test]
    fn compact_tabs_level_and_sources_label() {
        let _g = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set_lang(Lang::En);
        assert_eq!(super::super::panel_tab_name(DetailsTab::Sources), "Sources");
        assert_eq!(super::super::panel_tab_name(DetailsTab::Options), "Options");
        crate::i18n::set_lang(Lang::Ru);
        assert_eq!(
            super::super::panel_tab_name(DetailsTab::Sources),
            "Источники"
        );
        assert_eq!(super::super::panel_tab_name(DetailsTab::Options), "Опции");
        crate::i18n::set_lang(Lang::En);

        assert_eq!(panel_tabs_level(380., 360., 335., 250., 400.), 0);
        assert_eq!(panel_tabs_level(380., 360., 335., 250., 365.), 1);
        assert_eq!(panel_tabs_level(380., 360., 335., 250., 330.), 2);
        assert_eq!(panel_tabs_level(380., 360., 335., 250., 280.), 3);
        assert_eq!(panel_tabs_level(380., 360., 335., 250., 210.), 4);
    }

    /// «Ярко только по делу»: the wide button names what it does now, and only a finished
    /// download's folder and an error's way out wear the accent.
    #[test]
    fn the_wide_button_follows_the_state_and_is_loud_only_when_needed() {
        use crate::views::list::sort::tests::torrent;
        let at = |kind, state, finished| {
            let mut t = torrent("x", kind, state);
            t.finished = finished;
            MainAct::of(&t)
        };
        assert_eq!(at(Kind::Intake, StateName::Downloading, false), MainAct::Pause);
        assert_eq!(at(Kind::Intake, StateName::Queued, false), MainAct::Pause);
        assert_eq!(at(Kind::Intake, StateName::Paused, false), MainAct::Resume);
        assert_eq!(at(Kind::Intake, StateName::Seeding, true), MainAct::Pause);
        assert_eq!(at(Kind::Intake, StateName::Paused, true), MainAct::OpenFolder);
        assert_eq!(at(Kind::Intake, StateName::Done, true), MainAct::OpenFolder);
        assert_eq!(at(Kind::Air, StateName::Seeding, true), MainAct::Pause);
        // Air's files are its own: a stopped seed starts again.
        assert_eq!(at(Kind::Air, StateName::Paused, true), MainAct::Resume);
        assert_eq!(at(Kind::Air, StateName::Error, true), MainAct::Mend);
        assert_eq!(at(Kind::Intake, StateName::Error, false), MainAct::Mend);
        for (act, loud) in [
            (MainAct::Pause, false),
            (MainAct::Resume, false),
            (MainAct::OpenFolder, true),
            (MainAct::Mend, true),
        ] {
            assert_eq!(act.loud(), loud, "{act:?}");
        }
    }
}
