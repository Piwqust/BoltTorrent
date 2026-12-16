//! The table of torrents (`.t-cols` of variant A): # | name | size | progress | status | seeds |
//! peers | down | up | left | ratio. A header sorts by its column and turns the order round on
//! a second click; rows are picked with a click, Ctrl, Shift and the keys of Tablo's list; the
//! row menu is Tablo's, in a gpui-component popup. Narrow windows let the less important
//! columns go, down to the 960 px minimum.
//!
//! The columns are the user's (`layout::ClassicLayout`): a header dragged sideways moves its
//! column, an edge dragged resizes the column it belongs to (a double click fits it to what it
//! shows), a right click on the header shows and hides columns.

use std::{cmp::Ordering, collections::HashMap};

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{
    AnyElement, AppContext as _, ClickEvent, Context, Div, DragMoveEvent, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Pixels,
    Point, SharedString, StatefulInteractiveElement as _, Styled as _, TextRun, Transformation,
    Window, div, point, prelude::FluentBuilder as _, px, radians,
};

use crate::{
    api::{ContentHint, Kind, StateName, Torrent},
    format::{bytes, duration, speed},
    i18n::{L, Lang, lang},
    layout::{self, COL_GAP as GAP, COL_PAD as PAD, ClassicLayout, NAME_MIN, Panel},
    model::{Gate, SettingsSection, SortKey},
    motion,
    theme::{self, Palette, mix},
    views::{
        drag, hints,
        list::{
            self as tablo,
            menu::{Entry, Pick, RowAct, row_menu},
            sort::{cmp_names, order_key, share_of, sorted_in},
        },
        tablo::state_solid,
    },
};

use super::{
    ClassicView, Frame, LIST, Pop, anim, pop, row_actions,
    ui::{self, cat_color, look_of, tok, two},
};

pub use crate::layout::Column as Col;

pub const HEAD_H: f32 = 32.;
pub const ROW_H: f32 = 34.;

/// A header being dragged to another place among the columns.
#[derive(Clone, Copy)]
pub(super) struct ColumnMove(Col);

/// A column's edge being dragged (its numbers are in `ClassicView::resizing`).
#[derive(Clone, Copy)]
pub(super) struct ColumnResize;

/// Where a column's resize began: the column, which way widens it, the pointer's x, the width
/// and how much the name had above its minimum.
#[derive(Clone, Copy, Debug)]
pub(super) struct Resize {
    col: Col,
    sign: f32,
    x0: f32,
    w0: f32,
    room: f32,
}

impl Col {
    fn right(self) -> bool {
        matches!(
            self,
            Col::Size
                | Col::Seeds
                | Col::Peers
                | Col::Down
                | Col::Up
                | Col::Eta
                | Col::Ratio
                | Col::Availability
        )
    }

    /// Big numbers first on the first click.
    fn first_desc(self) -> bool {
        matches!(
            self,
            Col::Size
                | Col::Progress
                | Col::Seeds
                | Col::Peers
                | Col::Down
                | Col::Up
                | Col::Ratio
                | Col::Availability
        )
    }

    /// An order that speeds do not move; the others are worked out again every few seconds.
    fn steady(self) -> bool {
        matches!(self, Col::Num | Col::Name | Col::Size | Col::Status)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Sort {
    pub col: Col,
    pub desc: bool,
    /// The column sorted by before, which orders the ties (qBittorrent 5.3's secondary sort
    /// column), and its way.
    pub then: Option<(Col, bool)>,
}

impl Default for Sort {
    fn default() -> Self {
        Sort {
            col: Col::Num,
            desc: false,
            then: None,
        }
    }
}

impl Sort {
    /// A click on a header: the same column turns round, another starts its own way and the
    /// one before orders its ties.
    fn click(self, col: Col) -> Sort {
        if self.col == col {
            Sort {
                desc: !self.desc,
                ..self
            }
        } else {
            Sort {
                col,
                desc: col.first_desc(),
                then: (self.col != Col::Num).then_some((self.col, self.desc)),
            }
        }
    }
}

fn size_of(t: &Torrent) -> u64 {
    match t.kind {
        Kind::Intake => t.selected_bytes,
        Kind::Air => t.total_bytes,
    }
}

/// Connected seeds (peers with every piece) and the swarm's seeds as the tracker counts them.
/// The connected count is known only when the peer list covers every connection and each
/// peer's share: a partial list would call most seeds leeches.
pub fn seeds(t: &Torrent) -> (Option<u32>, Option<u32>) {
    let whole =
        t.peers.len() as u32 >= t.peers_connected && t.peers.iter().all(|p| p.progress.is_some());
    let n = whole.then(|| {
        t.peers
            .iter()
            .filter(|p| p.progress.is_some_and(|x| x >= 0.999))
            .count() as u32
    });
    (n, t.seeders)
}

/// Connected peers that are not known seeds, and the swarm's downloaders.
pub fn leeches(t: &Torrent) -> (u32, Option<u32>) {
    let known_seeds = seeds(t).0.unwrap_or(0);
    (t.peers_connected.saturating_sub(known_seeds), t.leechers)
}

fn eta(t: &Torrent) -> Option<u64> {
    t.eta_secs
        .filter(|_| t.state == StateName::Downloading && t.down_bps > 0)
}

/// The time-left cell without an estimate, as the details pane says it: nothing left for a
/// finished torrent or an Air one, no estimate while it is checked or broken, never at this
/// rate for a download standing still.
fn no_eta(t: &Torrent) -> &'static str {
    if t.finished
        || t.kind == Kind::Air
        || matches!(t.state, StateName::Checking | StateName::Error)
    {
        "—"
    } else {
        "∞"
    }
}

/// A time left in its larger unit alone ("12 h", "3 d"), for a column too narrow for two.
fn coarse_duration(secs: u64) -> String {
    let (m, h) = (secs / 60, secs / 3600);
    if secs < 60 {
        duration(secs)
    } else if h < 1 {
        duration(m * 60)
    } else if h < 24 {
        duration(h * 3600)
    } else {
        duration(h / 24 * 86400)
    }
}

/// Where a state stands when the table is sorted by status: busy first, trouble last.
fn rank(t: &Torrent) -> u8 {
    match t.state {
        StateName::Downloading => 0,
        StateName::Seeding => 1,
        StateName::Checking => 2,
        StateName::Queued => 3,
        StateName::WaitingAdapter | StateName::WaitingNetwork => 4,
        StateName::Paused => 5,
        StateName::Done => 6,
        StateName::Error => 7,
    }
}

fn cmp(col: Col, a: &Torrent, b: &Torrent) -> Ordering {
    let f = |x: f64, y: f64| x.partial_cmp(&y).unwrap_or(Ordering::Equal);
    match col {
        Col::Num => Ordering::Equal,
        Col::Name => cmp_names(&a.name, &b.name, true),
        Col::Size => size_of(a).cmp(&size_of(b)),
        Col::Progress => f(share_of(a).0, share_of(b).0),
        Col::Status => rank(a).cmp(&rank(b)),
        Col::Seeds => seeds(a).cmp(&seeds(b)),
        Col::Peers => leeches(a).cmp(&leeches(b)),
        Col::Down => a.down_bps.cmp(&b.down_bps),
        Col::Up => a.up_bps.cmp(&b.up_bps),
        Col::Eta => eta(a).unwrap_or(u64::MAX).cmp(&eta(b).unwrap_or(u64::MAX)),
        Col::Ratio => f(crate::present::copies(a), crate::present::copies(b)),
        Col::Availability => f(
            a.availability.map_or(-1., f64::from),
            b.availability.map_or(-1., f64::from),
        ),
    }
}

/// The rows in the order of `sort`; ties go by the column sorted before, then keep the
/// engine's order (`base`).
pub fn order<'a>(base: &[&'a Torrent], sort: Sort) -> Vec<&'a Torrent> {
    let mut v = base.to_vec();
    let Some((then, then_desc)) = sort.then else {
        v.sort_by(|a, b| cmp(sort.col, a, b));
        if sort.desc {
            v.reverse();
        }
        return v;
    };
    let way = |o: Ordering, desc: bool| if desc { o.reverse() } else { o };
    v.sort_by(|a, b| {
        way(cmp(sort.col, a, b), sort.desc).then_with(|| way(cmp(then, a, b), then_desc))
    });
    v
}

/// "64.2%" / "64,2 %": one decimal while it moves.
fn pct(f: f64) -> String {
    let p = (f.clamp(0., 1.) * 100.).max(0.);
    let sign = match lang() {
        Lang::En => "%",
        Lang::Ru => " %",
    };
    if p >= 99.95 {
        return format!("100{sign}");
    }
    if p <= 0. {
        return format!("0{sign}");
    }
    let s = format!("{p:.1}");
    let s = match lang() {
        Lang::Ru => s.replace('.', ","),
        Lang::En => s,
    };
    format!("{s}{sign}")
}

/// «connected (swarm)»; a dash where the connected count is not known.
fn pair((n, swarm): (Option<u32>, Option<u32>)) -> String {
    let n = n.map_or_else(|| "—".to_owned(), |n| n.to_string());
    match swarm {
        Some(s) => format!("{n} ({s})"),
        None => n,
    }
}

/// What a cell shows as text (`status`: the state's word), and the room its icon or bar takes
/// beside it: what a double click on a column's edge fits the column to.
fn cell_text_of(
    numbers: &HashMap<String, usize>,
    c: Col,
    t: &Torrent,
    status: &str,
) -> (String, f32) {
    let running = matches!(t.state, StateName::Downloading | StateName::Seeding);
    match c {
        Col::Num => (
            numbers
                .get(&t.info_hash)
                .map(|n| n.to_string())
                .unwrap_or_default(),
            0.,
        ),
        Col::Name => (t.name.clone(), 24.),
        Col::Size => (bytes(size_of(t)), 0.),
        Col::Progress => (pct(share_of(t).0), 36.),
        Col::Status => (status.to_owned(), 19.),
        Col::Seeds => (pair(seeds(t)), 0.),
        Col::Peers => {
            let (n, s) = leeches(t);
            (pair((Some(n), s)), 0.)
        }
        Col::Down if running => (speed(t.down_bps), 0.),
        Col::Up if running => (speed(t.up_bps), 0.),
        Col::Down | Col::Up => ("—".to_owned(), 0.),
        Col::Eta => (
            eta(t).map_or_else(|| no_eta(t).to_owned(), crate::format::eta),
            0.,
        ),
        Col::Ratio => (two(crate::present::copies(t)), 0.),
        Col::Availability => (
            t.availability
                .map_or_else(|| "—".to_owned(), |v| two(f64::from(v))),
            0.,
        ),
    }
}

/// The colour of a content type's square, when the torrent has no category.
fn content_color(c: ContentHint, p: &Palette) -> (gpui_kit::Hsla, &'static str) {
    let rgb =
        |d: u32, l: u32| -> gpui_kit::Hsla { gpui_kit::rgb(if p.dark { d } else { l }).into() };
    match c {
        ContentHint::Video => (rgb(0xf472b6, 0xec4899), "film"),
        ContentHint::Audio => (rgb(0xf59e0b, 0xf59e0b), "music"),
        ContentHint::Image => (rgb(0x34d399, 0x10b981), "image"),
        ContentHint::Archive => (rgb(0xa78bfa, 0x8b5cf6), "archive"),
        ContentHint::Disk => (rgb(0x60a5fa, 0x3b82f6), "disc"),
        ContentHint::Book => (rgb(0xfbbf24, 0xd97706), "book-open"),
        ContentHint::App => (rgb(0x22d3ee, 0x0891b2), "code"),
        ContentHint::Other => (p.gray, "file"),
    }
}

/// `.t-ico`: a 16 px square with the category's letter, or the content type's icon.
fn type_icon(t: &Torrent, p: &Palette) -> Div {
    let sq = div()
        .flex_shrink_0()
        .size(px(16.))
        .rounded(theme::r(4.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(gpui_kit::white())
        .text_size(theme::fs(9.))
        .font_weight(FontWeight::BOLD);
    if t.state == StateName::Error {
        return sq.bg(p.red).child("!");
    }
    match &t.category {
        Some(c) => sq.bg(cat_color(c, p)).child(
            c.chars()
                .next()
                .map(|ch| ch.to_uppercase().to_string())
                .unwrap_or_default(),
        ),
        None => {
            let (bg, icon) = content_color(t.content, p);
            sq.bg(bg)
                .child(theme::svg_icon(icon, 12., gpui_kit::white()))
        }
    }
}

/// Whether `name` is cut short in a cell `room` px wide, in the table's text.
fn name_cut(name: &str, room: f32, window: &mut Window) -> bool {
    let size = theme::fs(12.5).as_f32();
    // Most names are short: no shaping for those (no glyph is narrower than a quarter em).
    if name.chars().count() as f32 * size * 0.25 < room {
        return false;
    }
    ui::text_w(window, name, size) > room
}

/// `.t-chip.t-air`: a torrent going out through TorrentVPN right now.
fn air_chip(p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.))
        .h(px(18.))
        .flex()
        .items_center()
        .rounded(theme::r(5.))
        .border_1()
        .border_color(p.green.opacity(0.4))
        .text_size(theme::fs(10.5))
        .text_color(p.green)
        .child(L("Air", "Эфир"))
}

impl ClassicView {
    /// The steady order and the "#" numbers, worked out again only when the set, a state or
    /// the queue changes (or every few seconds for orders that follow speeds).
    pub(super) fn reorder(&mut self, f: &Frame, now: u64) {
        let refs: Vec<&Torrent> = f.all.iter().collect();
        let by = if self.sort.col.steady() {
            SortKey::State
        } else {
            SortKey::Speed
        };
        let key = (f.scope, self.sort, order_key(&refs, by, now));
        if self.order_for == Some(key) {
            return;
        }
        let base = sorted_in(&refs, f.scope, SortKey::State);
        self.numbers = base
            .iter()
            .enumerate()
            .map(|(i, t)| (t.info_hash.clone(), i + 1))
            .collect();
        self.order = order(&base, self.sort)
            .into_iter()
            .map(|t| t.info_hash.clone())
            .collect();
        self.order_for = Some(key);
    }

    // ---- selection (as Tablo's list) ----------------------------------------------------------

    fn selected(&self, cx: &gpui_kit::App) -> Option<String> {
        let m = self.model.read(cx);
        m.selected.get(m.mode).clone()
    }

    fn select(&self, hash: Option<String>, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.select(hash, cx));
    }

    fn set_picked(&self, hashes: Vec<String>, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.set_picked(hashes, cx));
    }

    fn cur_index(&self, cx: &gpui_kit::App) -> Option<usize> {
        let sel = self.selected(cx)?;
        self.rows.iter().position(|h| *h == sel)
    }

    /// A click on a row: Ctrl adds or drops it, Shift picks the stretch from the selected one,
    /// a double click opens the details pane on it.
    fn click_row(
        &mut self,
        hash: &str,
        ev: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.kbd = false;
        window.focus(&self.table_focus, cx);
        let mods = ev.modifiers();
        let selected = self.selected(cx);
        let picked = self.model.read(cx).picked.clone();
        if mods.control {
            let mut base: Vec<String> = if !picked.is_empty() {
                picked
            } else {
                selected.iter().filter(|s| *s != hash).cloned().collect()
            };
            if let Some(i) = base.iter().position(|h| h == hash) {
                base.remove(i);
            } else {
                base.push(hash.to_owned());
            }
            self.set_picked(base, cx);
            self.select(Some(hash.to_owned()), cx);
        } else if mods.shift && selected.is_some() {
            let a = self.rows.iter().position(|h| Some(h) == selected.as_ref());
            let b = self.rows.iter().position(|h| h == hash);
            if let (Some(a), Some(b)) = (a, b) {
                let range = self.rows[a.min(b)..=a.max(b)].to_vec();
                self.set_picked(range, cx);
            }
        } else {
            self.set_picked(Vec::new(), cx);
            self.select(Some(hash.to_owned()), cx);
        }
        if ev.click_count() == 2 {
            self.open_row(hash.to_owned(), cx);
        }
    }

    /// ↑/↓ with or without Shift.
    fn step(&mut self, down: bool, extend: bool, cx: &mut Context<Self>) {
        self.kbd = true;
        if self.rows.is_empty() {
            return;
        }
        let i = self.cur_index(cx).map(|i| i as isize).unwrap_or(-1);
        let n = (i + if down { 1 } else { -1 }).clamp(0, self.rows.len() as isize - 1) as usize;
        let next = self.rows[n].clone();
        if extend {
            let picked = self.model.read(cx).picked.clone();
            let mut base = if !picked.is_empty() {
                picked
            } else if i >= 0 {
                vec![self.rows[i as usize].clone()]
            } else {
                Vec::new()
            };
            if !base.contains(&next) {
                base.push(next.clone());
            }
            self.set_picked(base, cx);
        } else if !self.model.read(cx).picked.is_empty() {
            self.set_picked(Vec::new(), cx);
        }
        self.select(Some(next), cx);
    }

    fn select_at(&mut self, last: bool, cx: &mut Context<Self>) {
        self.kbd = true;
        let h = if last {
            self.rows.last()
        } else {
            self.rows.first()
        };
        if let Some(h) = h.cloned() {
            self.set_picked(Vec::new(), cx);
            self.select(Some(h), cx);
        }
    }

    // ---- the row menu ------------------------------------------------------------------------

    pub(super) fn run_row(&mut self, act: RowAct, hash: &str, cx: &mut Context<Self>) {
        // «Details» shows them in the pane, which comes back if the layout hid it.
        if matches!(act, RowAct::Details | RowAct::Options) {
            self.show_hidden_pane(cx);
        }
        row_actions::run_row(&self.model, act, hash, cx);
    }

    /// The row menu of `hash` at `at`; `by_keys` (the Menu key) shows it without its entrance.
    /// Its shortcuts are Tablo's (`Item::hint`); its icons stand 8 px from their text.
    fn open_row_menu(
        &mut self,
        hash: String,
        at: Point<Pixels>,
        by_keys: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let m = self.model.read(cx);
        let Some(t) = m.torrent(&hash).cloned() else {
            return;
        };
        // The row's own network: in the merged list it may not be the open one.
        let entries = row_menu(&t, t.kind);
        let detached = crate::views::popout::is_open(cx, Panel::Details);
        let seps = entries.iter().filter(|e| matches!(e, Entry::Sep)).count() + 1;
        let lines = (entries.len() + 1 - seps, seps);
        let view = cx.weak_entity();
        let order = crate::views::list::menu::order_menu(&t);
        let copies = crate::views::list::menu::copy_menu(&t);
        let menu = PopupMenu::build(window, cx, move |mut menu, window, cx| {
            for e in entries {
                match e {
                    Entry::Sep => menu = menu.separator(),
                    Entry::Item(it)
                        if it.pick == Pick::Row(RowAct::PieceOrder)
                            || it.pick == Pick::Row(RowAct::CopyMenu) =>
                    {
                        // "Download order ›": its two toggles, ticked when on; "Copy ›": what
                        // to copy.
                        let order = if it.pick == Pick::Row(RowAct::CopyMenu) {
                            copies.clone()
                        } else {
                            order.clone()
                        };
                        let (h, view) = (hash.clone(), view.clone());
                        let icon = Some(theme::menu_icon(it.glyph.and_then(theme::glyph_key), false));
                        menu = menu.submenu_with_icon(icon, it.label, window, cx, move |mut sub, _, _| {
                            for e in &order {
                                let Entry::Item(o) = e else { continue };
                                let Pick::Row(act) = o.pick else { continue };
                                let (h, view) = (h.clone(), view.clone());
                                sub = sub.item(
                                    PopupMenuItem::new(o.label.clone())
                                        .checked(o.on)
                                        .disabled(o.disabled)
                                        .on_click(move |_, _, cx| {
                                            let _ = view
                                                .update(cx, |this, cx| this.run_row(act, &h, cx));
                                        }),
                                );
                            }
                            sub
                        });
                    }
                    Entry::Item(it) => {
                        let Pick::Row(act) = it.pick else { continue };
                        let (h, view) = (hash.clone(), view.clone());
                        // A shortcut on the right, faint, as Tablo's menu shows it.
                        let hint = it.hint.filter(|_| !it.danger);
                        let mut item = match hint {
                            Some(hint) => {
                                let label = SharedString::from(it.label.clone());
                                let disabled = it.disabled;
                                PopupMenuItem::element(move |_, cx| {
                                    let p = theme::colors(cx);
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(16.))
                                        .child(div().min_w_0().truncate().child(label.clone()))
                                        .child(
                                            div()
                                                .flex_shrink_0()
                                                .text_size(theme::fs(11.5))
                                                .text_color(if disabled { p.faint } else { p.text_3 })
                                                .child(hint),
                                        )
                                })
                                .accessibility_label(it.label.clone())
                            }
                            None => PopupMenuItem::new(it.label),
                        }
                        .disabled(it.disabled)
                        .on_click(move |_, _, cx| {
                            let _ = view.update(cx, |this, cx| this.run_row(act, &h, cx));
                        });
                        // Every line gets the 16 px slot, so the labels line up.
                        item = item.icon(theme::menu_icon(it.glyph.and_then(theme::glyph_key), false));
                        if it.danger {
                            item = item.danger();
                        }
                        menu = menu.item(item);
                    }
                }
            }
            // The details of this torrent in a window of their own.
            if !detached {
                menu = menu.separator().item(
                    PopupMenuItem::new(L(
                        "Details in a separate window",
                        "Подробности в отдельном окне",
                    ))
                    .icon(theme::menu_icon(Some("external-link"), false))
                    .on_click(|_, _, cx| {
                        cx.defer(|cx| {
                            if let Err(e) = crate::views::popout::open(cx, Panel::Details) {
                                tracing::warn!("Could not open the details' window: {e:#}");
                            }
                        })
                    }),
                );
            }
            menu.min_w(px(232.))
        });
        self.show_menu(menu, at, None, lines, pop::MENU, by_keys, window, cx);
    }

    // ---- the columns' arrangement ------------------------------------------------------------

    /// A double click on a column's edge: as wide as the widest of its cells and its header.
    fn fit_column(&mut self, c: Col, window: &mut Window, cx: &mut Context<Self>) {
        if c == Col::Name {
            return;
        }
        let measure = |text: &str, size: f32, window: &mut Window| -> f32 {
            if text.is_empty() {
                return 0.;
            }
            let mut font = gpui_kit::font(theme::font_text());
            font.features = theme::tnum();
            let run = TextRun {
                len: text.len(),
                font,
                color: gpui_kit::black(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text.to_owned().into(), px(size), &[run], None)
                .width
                .as_f32()
        };
        let head = measure(c.label(), 11.5, window) + 15.;
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let rows: Vec<Torrent> = m.torrents_of(m.mode).into_iter().cloned().collect();
        let mut w = head;
        for t in &rows {
            let (text, extra) = cell_text_of(&self.numbers, c, t, look_of(t, &p).word);
            w = w.max(measure(&text, 12.5, window) + extra);
        }
        // Measured at the design's text size: the layout's widths are, and grow with the
        // user's text size when drawn.
        let w = (w + 4.).ceil();
        let l = self.layout(cx);
        let cols = l.fit(self.table_w / ui::text_scale());
        let room = cols
            .iter()
            .find(|x| x.0 == Col::Name)
            .map_or(0., |x| x.1 - NAME_MIN);
        let w = w.min(l.width_of(c) + room.max(0.));
        self.edit_layout(cx, |l| l.set_width(c, w));
    }

    /// While a header is dragged, the one under the pointer takes it before or after itself.
    fn column_drag_over(&mut self, c: Col, ev: &DragMoveEvent<ColumnMove>, cx: &mut Context<Self>) {
        let moving = ev.drag(cx).0;
        if self.col_moving != Some(moving) {
            self.col_moving = Some(moving);
            cx.notify();
        }
        let b = ev.bounds;
        let at = ev.event.position;
        if !b.contains(&at) {
            return;
        }
        let after = at.x > b.center().x;
        if self.col_drop != Some((c, after)) {
            self.col_drop = Some((c, after));
            cx.notify();
        }
    }

    fn resize_column(&mut self, ev: &DragMoveEvent<ColumnResize>, cx: &mut Context<Self>) {
        let Some(r) = self.resizing else { return };
        let dx = (ev.event.position.x.as_f32() - r.x0) / ui::text_scale();
        let w = layout::resized(r.col, r.w0, r.sign, dx, r.room);
        if (self.layout(cx).width_of(r.col) - w).abs() > 0.25 {
            self.edit_layout(cx, |l| l.set_width(r.col, w));
        }
    }

    /// The header's menu: the columns to show, fitting and resetting them.
    fn header_menu(
        &mut self,
        on: Option<Col>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let l = self.layout(cx);
        let mut items = vec![Pop::Title(L("Columns", "Колонки"))];
        for c in l.columns.iter().copied() {
            let shown = c == Col::Name || !l.hidden.contains(&c);
            items.push(Pop::check(
                c.name(),
                shown,
                c == Col::Name,
                move |this, _, cx| {
                    this.edit_layout(cx, |l| l.toggle_column(c));
                },
            ));
        }
        items.push(Pop::Sep);
        if let Some(c) = on.filter(|c| *c != Col::Name) {
            items.push(Pop::item(
                format!("{} {}", L("Fit", "Подогнать"), ui::quoted(c.label())),
                Some("columns-3"),
                move |this, window, cx| this.fit_column(c, window, cx),
            ));
            items.push(Pop::item(
                format!("{} {}", L("Hide", "Скрыть"), ui::quoted(c.label())),
                Some("eye-off"),
                move |this, _, cx| this.edit_layout(cx, |l| l.toggle_column(c)),
            ));
        }
        items.push(Pop::item(
            L("Reset the columns", "Сбросить колонки"),
            Some("rotate-ccw"),
            |this, _, cx| this.edit_layout(cx, ClassicLayout::reset_columns),
        ));
        items.push(Pop::item(
            L("Layout settings…", "Настроить раскладку…"),
            Some("layout-dashboard"),
            |this, _, cx| {
                this.model.update(cx, |m, cx| {
                    m.open_settings(true, Some(SettingsSection::Layout), cx)
                });
            },
        ));
        self.popup(at, items, window, cx);
    }

    // ---- drawing -----------------------------------------------------------------------------

    fn render_head(
        &self,
        cols: &[(Col, f32)],
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sort = self.sort;
        let s = ui::text_scale();
        let mut head = div()
            .id("cl-head")
            .relative()
            .flex_shrink_0()
            .h(px(HEAD_H))
            .flex()
            .items_center()
            .gap(px(GAP))
            .px(px(PAD))
            .border_b_1()
            .border_color(p.line)
            .text_size(theme::fs(11.5))
            .text_color(p.text_3)
            // A header dragged out of the row lands nowhere.
            .on_drag_move(cx.listener(|this, ev: &DragMoveEvent<ColumnMove>, _, cx| {
                if !ev.bounds.contains(&ev.event.position) && this.col_drop.take().is_some() {
                    cx.notify();
                }
            }))
            .on_drag_move(
                cx.listener(|this, ev: &DragMoveEvent<ColumnResize>, _, cx| {
                    this.resize_column(ev, cx)
                }),
            )
            .on_drop(cx.listener(|this, m: &ColumnMove, _, cx| {
                if let Some((target, after)) = this.col_drop.take() {
                    let c = m.0;
                    this.edit_layout(cx, |l| l.move_column(c, Some(target), after));
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                    this.header_menu(None, ev.position, window, cx)
                }),
            );
        for &(c, w) in cols {
            let on = sort.col == c;
            let (hover, press) = (p.text_2, p.text);
            // The sorted column says so in colour, not weight (a bolder name would push its
            // neighbours), and its arrow turns over when the order does.
            let arrow = on.then(|| {
                let turn = anim::slide(
                    window,
                    cx,
                    SharedString::from(format!("cl-th-turn-{c:?}")),
                    if sort.desc { 1. } else { 0. },
                );
                gpui_kit::svg()
                    .path(theme::icon_path("chevron-up", false))
                    .size(px(12.))
                    .flex_shrink_0()
                    .text_color(p.text)
                    .with_transformation(Transformation::rotate(radians(
                        turn * std::f32::consts::PI,
                    )))
            });
            let moving = self.col_moving == Some(c);
            let cell = div()
                .id(SharedString::from(format!("cl-th-{c:?}")))
                .h_full()
                .flex()
                .items_center()
                .gap(px(3.))
                .when(c.right(), |d| d.justify_end())
                .whitespace_nowrap()
                .overflow_hidden()
                .cursor_pointer()
                .when(on, |d| d.text_color(p.text))
                .when(!on, |d| d.hover(move |s| s.text_color(hover)))
                .active(move |s| s.text_color(press))
                // The header being dragged stays behind, faint, while its ghost travels.
                .when(moving, |d| d.opacity(0.4))
                .map(|d| match c {
                    Col::Name => d.flex_1().min_w_0(),
                    _ => d.w(px(w)).flex_shrink_0(),
                })
                .child(c.label())
                .children(arrow)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.sort = this.sort.click(c);
                    cx.notify();
                }))
                .on_drag(ColumnMove(c), move |_, at, _, cx| {
                    drag::Ghost::new(c.label(), Some("grip-vertical"), at, cx)
                })
                .on_drag_move(
                    cx.listener(move |this, ev: &DragMoveEvent<ColumnMove>, _, cx| {
                        this.column_drag_over(c, ev, cx)
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.header_menu(Some(c), ev.position, window, cx)
                    }),
                );
            head = head.child(cell);
        }

        // The edges that resize. The room the name gives up is in the layout's units. While a
        // header is moved they step aside: a header is dropped between columns, right where
        // they are, and they would catch the drop.
        let name_w = cols.iter().find(|x| x.0 == Col::Name).map_or(0., |x| x.1) / s;
        let edges = if self.col_moving.is_some() {
            Vec::new()
        } else {
            ClassicLayout::dividers(cols)
        };
        for (i, d) in edges.into_iter().enumerate() {
            let start_w = self.layout_width(d.col, cx);
            let grip = drag::grip(
                SharedString::from(format!("cl-th-edge-{i}")),
                true,
                p.blue.opacity(0.6),
            )
            .left(px(d.x - 3.5))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, _| {
                    this.resizing = Some(Resize {
                        col: d.col,
                        sign: d.sign,
                        x0: ev.position.x.as_f32(),
                        w0: start_w,
                        room: name_w - NAME_MIN,
                    });
                }),
            )
            .on_drag(ColumnResize, |_, _, _, cx| cx.new(|_| gpui_kit::EmptyView))
            .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                if ev.click_count() == 2 {
                    this.fit_column(d.col, window, cx);
                }
            }))
            .tooltip(ui::tip(L(
                "Drag to resize · double click to fit",
                "Перетащите, чтобы изменить ширину · двойной щелчок — по содержимому",
            )));
            head = head.child(grip);
        }

        // Where a dragged header would land.
        if let Some((target, after)) = self.col_drop {
            let mut x = PAD;
            for &(c, w) in cols {
                if c == target {
                    let at = if after {
                        x + w + GAP / 2.
                    } else {
                        x - GAP / 2.
                    };
                    head = head.child(drag::marker(true, p.blue).left(px(at - 1.)));
                    break;
                }
                x += w + GAP;
            }
        }
        head.into_any_element()
    }

    fn layout_width(&self, c: Col, cx: &gpui_kit::App) -> f32 {
        self.model.read(cx).prefs.layout.classic.width_of(c)
    }

    /// One row. The hover fades; the selection and the cursor's mark do not: rows are picked a
    /// hundred times a day, often with the keys, and the answer has to be there at once. The
    /// mark shows only while the table has the keyboard.
    #[allow(clippy::too_many_arguments)]
    fn render_row(
        &self,
        t: &Torrent,
        cols: &[(Col, f32)],
        highlighted: bool,
        cursor: bool,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tk = tok(p);
        let h = t.info_hash.clone();
        let id = |what: &str| SharedString::from(format!("cl-{what}-{h}"));
        let hov = anim::fade(
            window,
            cx,
            id("hov"),
            self.hovered.as_deref() == Some(h.as_str()),
            anim::FADE,
        );
        let sel = if highlighted { 1. } else { 0. };
        let bar = if cursor && self.table_focus.contains_focused(window, cx) {
            1.
        } else {
            0.
        };
        let lk = look_of(t, p);
        let share = share_of(t).0;
        // New data shows as it comes: a bar gliding after every update kept the table moving.
        let shown = share as f32;
        let err = t.state == StateName::Error;
        let muted = |s: String| div().text_color(p.text_3).child(s);
        let num = |s: String, zero: bool| {
            if zero { muted(s) } else { div().child(s) }
        };
        let running = matches!(t.state, StateName::Downloading | StateName::Seeding);

        let mut row = div()
            .id(id("row"))
            .relative()
            .flex_shrink_0()
            .h(px(theme::row_h(ROW_H)))
            .font_features(theme::tnum())
            .flex()
            .items_center()
            .gap(px(GAP))
            .px(px(PAD))
            .border_b_1()
            .border_color(p.line)
            .bg(tk.hov.opacity(hov * (1. - sel)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(tk.sel.opacity(sel)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(2.))
                    .bg(p.select.opacity(bar)),
            );
        for &(c, w) in cols {
            let cell = div()
                .relative()
                .h_full()
                .flex()
                .items_center()
                .when(c.right(), |d| d.justify_end())
                .whitespace_nowrap()
                // The status cuts its own word; its mark lights up past the cell's edge.
                .when(c != Col::Status, |d| d.overflow_hidden())
                .map(|d| match c {
                    Col::Name => d.flex_1().min_w_0(),
                    _ => d.w(px(w)).flex_shrink_0(),
                });
            let body: AnyElement = match c {
                Col::Num => muted(
                    self.numbers
                        .get(&h)
                        .map(|n| n.to_string())
                        .unwrap_or_default(),
                )
                .into_any_element(),
                Col::Name => {
                    let live_air = t.kind == Kind::Air
                        && t.state == StateName::Seeding
                        && (t.up_bps > 0 || t.peers_connected > 0);
                    // A name cut short shows in full under the pointer.
                    let room = w - 24. - if live_air { 56. } else { 0. };
                    let cut = name_cut(&t.name, room, window);
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(type_icon(t, p))
                        .child(
                            div()
                                .id(id("name"))
                                .min_w_0()
                                .truncate()
                                .text_color(if err { p.red } else { p.text })
                                .child(t.name.clone())
                                .when(cut, |d| d.tooltip(ui::tip(t.name.clone()))),
                        )
                        .when(live_air, |d| d.child(air_chip(p)))
                        .into_any_element()
                }
                Col::Size => div().child(bytes(size_of(t))).into_any_element(),
                Col::Progress => {
                    // A finished, stopped torrent's bar is paler: the fill as it shows over the
                    // track, so its figure's ink is chosen against what is really there.
                    let fill = if lk.dim {
                        mix(lk.color, tk.track, 0.55)
                    } else {
                        lk.color
                    };
                    let text = pct(share);
                    let label_w = ui::text_w_in(
                        window,
                        &text,
                        theme::fs(10.5).as_f32(),
                        FontWeight::SEMIBOLD,
                    );
                    ui::progress(shown, text, fill, w, label_w, p).into_any_element()
                }
                Col::Status => div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .text_color(if err { p.red } else { p.text })
                    .child(match crate::mark::mark(t) {
                        // What troubles it, in amber, in the state's place; the words stay.
                        Some(m) => {
                            let hk = h.clone();
                            crate::views::health_mark::sign(id("health"), m, true, cursor, p)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if !this.model.read(cx).picked.contains(&hk) {
                                        this.set_picked(Vec::new(), cx);
                                    }
                                    this.select(Some(hk.clone()), cx);
                                    this.model.update(cx, |x, cx| {
                                        x.open_details(Some(hk.clone()), Some(m.tab()), cx)
                                    });
                                }))
                                .into_any_element()
                        }
                        None => theme::svg_icon_as(lk.icon, 16., lk.color, state_solid(t.state))
                            .into_any_element(),
                    })
                    .child(div().min_w_0().truncate().child(lk.word))
                    .into_any_element(),
                Col::Seeds | Col::Peers => {
                    let v = if c == Col::Seeds {
                        seeds(t)
                    } else {
                        let (n, s) = leeches(t);
                        (Some(n), s)
                    };
                    if running || v.0.is_some_and(|n| n > 0) {
                        div().child(pair(v)).into_any_element()
                    } else {
                        muted("—".into()).into_any_element()
                    }
                }
                Col::Down => num(
                    if running {
                        speed(t.down_bps)
                    } else {
                        "—".into()
                    },
                    t.down_bps == 0,
                )
                .into_any_element(),
                Col::Up => num(
                    if running {
                        speed(t.up_bps)
                    } else {
                        "—".into()
                    },
                    t.up_bps == 0,
                )
                .into_any_element(),
                Col::Eta => match eta(t) {
                    Some(s) => {
                        // As the details pane says it; a column too narrow for both units
                        // keeps the larger one.
                        let full = crate::format::eta(s);
                        let size = theme::fs(12.5).as_f32();
                        if ui::text_w(window, &full, size) <= w {
                            div().child(full).into_any_element()
                        } else {
                            div().child(coarse_duration(s)).into_any_element()
                        }
                    }
                    None => muted(no_eta(t).into()).into_any_element(),
                },
                Col::Ratio => div()
                    .child(two(crate::present::copies(t)))
                    .into_any_element(),
                Col::Availability => match t.availability {
                    Some(v) => div().child(two(f64::from(v))).into_any_element(),
                    None => muted("—".into()).into_any_element(),
                },
            };
            row = row.child(cell.child(body));
        }
        let (h1, h2, h3) = (h.clone(), h.clone(), h.clone());
        row.on_hover(cx.listener(move |this, on: &bool, _, cx| {
            if *on {
                this.hovered = Some(h1.clone());
            } else if this.hovered.as_deref() == Some(h1.as_str()) {
                this.hovered = None;
            }
            cx.notify();
        }))
        .on_click(cx.listener(move |this, ev, window, cx| this.click_row(&h2, ev, window, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                this.kbd = false;
                let picked = this.model.read(cx).picked.clone();
                if !picked.contains(&h3) {
                    this.set_picked(Vec::new(), cx);
                }
                this.select(Some(h3.clone()), cx);
                this.open_row_menu(h3.clone(), ev.position, false, window, cx);
            }),
        )
        .into_any_element()
    }

    /// The network has no torrents yet.
    fn render_empty(
        &self,
        mode: Kind,
        p: &Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let picture = window.viewport_size().height.as_f32() >= hints::SHORT_WINDOW;
        let (icon, title, text) = match mode {
            // What Air is, in a line («Вид и подсказки», round 13).
            Kind::Air => (
                "radio-tower",
                L("No seeds yet", "Раздач пока нет"),
                L(
                    "Seed your own files or create a .torrent. Air seeds only through the VPN adapter.",
                    "Раздайте свои файлы или создайте .torrent. Эфир раздаёт только через адаптер VPN.",
                )
                .to_owned(),
            ),
            Kind::Intake => (
                "inbox",
                L("No downloads yet", "Загрузок пока нет"),
                L(
                    "Drop a .torrent on the window or paste a magnet link (Ctrl+V). Downloads use your regular connection, not the VPN.",
                    "Перетащите .torrent в окно или вставьте magnet-ссылку (Ctrl+V). Загрузки идут через обычный интернет, а не через VPN.",
                )
                .to_owned(),
            ),
        };
        let content = div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .p(px(if picture { 24. } else { 8. }))
            .children(picture.then(|| {
                div()
                    .size(px(44.))
                    .rounded(theme::r(12.))
                    .bg(tok(p).card)
                    .border_1()
                    .border_color(p.line_2)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(theme::svg_icon(icon, 20., p.k))
            }))
            .child(
                div()
                    .font_family(theme::font_display())
                    .text_size(theme::fs(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(title),
            )
            .child(
                div()
                    .max_w(px(420.))
                    .text_center()
                    .text_size(theme::fs(12.5))
                    .line_height(theme::fs(18.))
                    .text_color(p.text_2)
                    .child(text),
            )
            .child(
                ui::tool_button(
                    "cl-empty-add",
                    ui::Btn::Primary,
                    "plus",
                    Some(match mode {
                        Kind::Air => L("Seed your files", "Раздать свои файлы"),
                        Kind::Intake => L("Add torrent", "Добавить торрент"),
                    }),
                    true,
                    p,
                )
                // The button's hit area reaches 4 px above its face: this leaves the face
                // where it was.
                .mt(px(0.))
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
                })),
            );
        motion::enter_fade_slide_y(content, "cl-empty-anim", motion::RISE, motion::PAGE)
            .into_any_element()
    }

    /// Nothing passes the filters: what hides the torrents, and the way back to all of them.
    fn render_none(&self, f: &Frame, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        // The filters at work, in the sidebar's and the search box's words.
        let mut on: Vec<String> = Vec::new();
        if self.status != super::Status::All {
            on.push(ui::quoted(self.status.label()));
        }
        if let Some(c) = &self.category {
            on.push(ui::quoted(c));
        }
        if let Some(t) = &self.tracker {
            on.push(ui::quoted(&t.label()));
        }
        let q = f.search.trim();
        if !q.is_empty() {
            on.push(format!("{} {}", L("search", "поиск"), ui::quoted(q)));
        }
        let how = if on.is_empty() {
            L(
                "The filters hide every torrent of this network.",
                "Фильтры скрывают все раздачи этой сети.",
            )
            .to_owned()
        } else {
            format!("{} {}.", L("Filters:", "Фильтры:"), on.join(" · "))
        };
        let all = f.all.len();
        let content = div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .p(px(24.))
            .child(
                div()
                    .size(px(40.))
                    .rounded(theme::r(11.))
                    .bg(tok(p).card)
                    .border_1()
                    .border_color(p.line_2)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(theme::svg_icon("funnel-x", 20., p.text_2)),
            )
            .child(
                div()
                    .font_family(theme::font_display())
                    .text_size(theme::fs(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(L(
                        "Nothing matches the filters",
                        "Под фильтры ничего не подходит",
                    )),
            )
            .child(
                div()
                    .max_w(px(440.))
                    .text_center()
                    .text_size(theme::fs(12.5))
                    .line_height(theme::fs(18.))
                    .text_color(p.text_2)
                    .child(how),
            )
            .child(
                ui::tool_button(
                    "cl-reset-filters",
                    ui::Btn::Outline,
                    "funnel-x",
                    Some(&format!(
                        "{} ({all})",
                        L("Show all torrents", "Показать все раздачи")
                    )),
                    true,
                    p,
                )
                .mt(px(0.))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.status = super::Status::All;
                    this.category = None;
                    this.tracker = None;
                    this.model
                        .update(cx, |m, cx| m.set_search(String::new(), cx));
                    cx.notify();
                })),
            );
        anim::fade_in(content, "cl-none-in", motion::POP_IN).into_any_element()
    }

    pub(super) fn render_table(
        &mut self,
        f: &Frame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = theme::colors(cx);
        // The user's columns that fit, at their widths at once (easing a width would lay every
        // row out again each frame). The widths are the design's and grow with the user's
        // text size, so bigger figures keep their room; the name takes what is left.
        let s = ui::text_scale();
        let fit = self.layout(cx).fit(self.table_w / s);
        let others: f32 = fit
            .iter()
            .filter(|x| x.0 != Col::Name)
            .map(|x| x.1 * s)
            .sum();
        let edges = GAP * fit.len().saturating_sub(1) as f32 + 2. * PAD;
        let cols: Vec<(Col, f32)> = fit
            .iter()
            .map(|&(c, w)| {
                let w = if c == Col::Name {
                    (self.table_w - others - edges).max(0.)
                } else {
                    w * s
                };
                (c, w)
            })
            .collect();

        // Keep the selected row in sight when the selection changes.
        if f.selected != self.scrolled_to {
            if let Some(sel) = &f.selected
                && let Some(i) = f.rows.iter().position(|t| &t.info_hash == sel)
            {
                self.scroll.scroll_to_item(i);
            }
            self.scrolled_to = f.selected.clone();
        }

        let body: AnyElement = if !f.ready {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .text_color(p.text_2)
                .child(motion::spinner_in("cl-boot-spin", 16., p.k, cx.reduce_motion()))
                .child(L("Starting BoltTorrent…", "Запуск BoltTorrent…"))
                .into_any_element()
        } else if f.all.is_empty() {
            self.render_empty(f.mode, &p, window, cx)
        } else if f.rows.is_empty() {
            self.render_none(f, &p, cx)
        } else {
            let mut list = div()
                .id("cl-rows")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .flex()
                .flex_col();
            for t in &f.rows {
                let h = t.info_hash.as_str();
                let picked = f.picked.iter().any(|x| x == h);
                let cursor = f.selected.as_deref() == Some(h);
                let highlighted = picked || (f.picked.is_empty() && cursor);
                list = list.child(self.render_row(t, &cols, highlighted, cursor, &p, window, cx));
            }
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(list)
                .children(crate::views::dialogs::scroll_thumb(&self.scroll, p.line_2))
                .into_any_element()
        };

        div()
            .id("cl-table")
            .key_context(LIST)
            .track_focus(&self.table_focus)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.kbd = false;
                    window.focus(&this.table_focus, cx);
                }),
            )
            .on_action(
                cx.listener(|this, _: &tablo::SelectPrev, _, cx| this.step(false, false, cx)),
            )
            .on_action(cx.listener(|this, _: &tablo::SelectNext, _, cx| this.step(true, false, cx)))
            .on_action(cx.listener(|this, _: &tablo::ExtendPrev, _, cx| this.step(false, true, cx)))
            .on_action(cx.listener(|this, _: &tablo::ExtendNext, _, cx| this.step(true, true, cx)))
            .on_action(cx.listener(|this, _: &tablo::QueueUp, _, cx| this.queue_selected(true, cx)))
            .on_action(
                cx.listener(|this, _: &tablo::QueueDown, _, cx| this.queue_selected(false, cx)),
            )
            .on_action(cx.listener(|this, _: &tablo::SelectFirst, _, cx| this.select_at(false, cx)))
            .on_action(cx.listener(|this, _: &tablo::SelectLast, _, cx| this.select_at(true, cx)))
            .on_action(cx.listener(|this, _: &tablo::OpenRow, window, cx| {
                // A button in a row has the focus: the key presses that.
                if !this.table_focus.is_focused(window) {
                    cx.propagate();
                    return;
                }
                if let Some(i) = this.cur_index(cx) {
                    let h = this.rows[i].clone();
                    this.open_row(h, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &tablo::ToggleRow, window, cx| {
                // A button in a row has the focus: the key presses that.
                if !this.table_focus.is_focused(window) {
                    cx.propagate();
                    return;
                }
                let t = this
                    .cur_index(cx)
                    .and_then(|i| this.model.read(cx).torrent(&this.rows[i]).cloned());
                if let Some(t) = t {
                    row_actions::toggle_pause(&this.model, &t, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &tablo::RemoveRows, _, cx| this.remove_selected(cx)))
            .on_action(cx.listener(|this, _: &tablo::RowMenu, window, cx| {
                let Some(i) = this.cur_index(cx) else { return };
                let h = this.rows[i].clone();
                let at = this
                    .scroll
                    .bounds_for_item(i)
                    .map(|b| point(b.left() + px(40.), b.bottom()))
                    .unwrap_or_else(|| window.mouse_position());
                this.open_row_menu(h, at, true, window, cx);
            }))
            .on_action(cx.listener(|this, _: &tablo::PickAll, _, cx| {
                let all = this.rows.clone();
                this.set_picked(all, cx);
            }))
            .on_action(cx.listener(|this, _: &tablo::ClearPicked, _, cx| {
                if this.model.read(cx).picked.is_empty() {
                    cx.propagate();
                } else {
                    this.set_picked(Vec::new(), cx);
                }
            }))
            .relative()
            .children(self.render_hint(f, &p, cx))
            .child(self.render_head(&cols, &p, window, cx))
            .child(body)
            .children(theme::list_ring(
                window.last_input_was_keyboard()
                    && self.table_focus.is_focused(window)
                    && self.cur_index(cx).is_none(),
            ))
            .into_any_element()
    }

    /// The hint over the table (`views::hints`): on Air whose adapter was never chosen, what to
    /// do; on the empty Intake, where downloads will go.
    fn render_hint(&self, f: &Frame, p: &Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !f.ready {
            return None;
        }
        let air = f.scope != Some(Kind::Intake) && self.net != Some(Kind::Intake);
        let model = self.model.clone();
        let hint = if air && self.model.read(cx).needs_adapter() {
            let pick = ui::tool_button(
                "cl-air-need-pick",
                ui::Btn::Outline,
                "settings",
                Some(hints::adapter_button()),
                true,
                p,
            )
            .debug_selector(|| "cl-air-need-pick".into())
            .on_click(move |_, _, cx| model.update(cx, |m, cx| m.pick_adapter(cx)));
            hints::adapter_bar(pick.into_any_element(), true, p)
        } else if f.mode == Kind::Intake && f.all.is_empty() {
            let folder = hints::download_folder(self.model.read(cx))?;
            let free = self.model.update(cx, |m, cx| m.free_space_of(&folder, cx));
            let change = ui::tool_button(
                "cl-intake-folder-change",
                ui::Btn::Outline,
                "folder-open",
                Some(hints::folder_button()),
                true,
                p,
            )
            .debug_selector(|| "cl-intake-folder-change".into())
            .on_click(move |_, _, cx| hints::pick_download_dir(model.clone(), cx));
            hints::folder_line(&folder, free, change.into_any_element(), true, p)
        } else {
            return None;
        };
        Some(
            div()
                .flex_shrink_0()
                .px(px(8.))
                .pt(px(8.))
                .pb(px(4.))
                .child(hint)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::list::sort::tests::torrent;

    #[test]
    fn every_column_measures_as_text() {
        let _g = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set_lang(Lang::En);
        let mut t = torrent("Arch Linux", Kind::Intake, StateName::Downloading);
        t.down_bps = 2048;
        t.eta_secs = Some(90);
        let numbers = HashMap::from([(t.info_hash.clone(), 7)]);
        for c in Col::ALL {
            let (text, extra) = cell_text_of(&numbers, c, &t, "Downloading");
            assert!(extra >= 0.);
            assert!(!text.is_empty(), "{c:?}");
        }
        assert_eq!(cell_text_of(&numbers, Col::Num, &t, "").0, "7");
        assert_eq!(cell_text_of(&numbers, Col::Eta, &t, "").0, "1\u{a0}min");
        // As the details pane: nothing left of a finished torrent, never for a stalled one.
        t.eta_secs = None;
        assert_eq!(cell_text_of(&numbers, Col::Eta, &t, "").0, "∞");
        t.finished = true;
        assert_eq!(cell_text_of(&numbers, Col::Eta, &t, "").0, "—");
        assert_eq!(coarse_duration(12 * 3600 + 34 * 60), "12\u{a0}h");
        assert_eq!(
            cell_text_of(&numbers, Col::Status, &t, "Downloading"),
            ("Downloading".to_owned(), 19.)
        );
    }

    #[test]
    fn a_second_click_turns_the_order_round() {
        let s = Sort::default().click(Col::Down);
        assert_eq!(
            s,
            Sort {
                col: Col::Down,
                desc: true,
                then: None,
            }
        );
        assert_eq!(
            s.click(Col::Down),
            Sort {
                col: Col::Down,
                desc: false,
                then: None,
            }
        );
        // Another column: the one before orders its ties.
        assert_eq!(
            s.click(Col::Name),
            Sort {
                col: Col::Name,
                desc: false,
                then: Some((Col::Down, true)),
            }
        );
    }

    #[test]
    fn ties_go_by_the_column_sorted_before() {
        let mut a = torrent("a", Kind::Intake, StateName::Downloading);
        a.down_bps = 5;
        let mut b = torrent("b", Kind::Intake, StateName::Downloading);
        b.down_bps = 9;
        let mut c = torrent("c", Kind::Intake, StateName::Paused);
        c.down_bps = 7;
        let base = [&a, &b, &c];
        let names = |v: Vec<&Torrent>| v.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        // By speed, then by status: the two downloading ones keep the speed order.
        let s = Sort::default().click(Col::Down).click(Col::Status);
        assert_eq!(s.then, Some((Col::Down, true)));
        assert_eq!(names(order(&base, s)), ["b", "a", "c"]);
        // Turned round, the status goes the other way, the ties still by speed.
        assert_eq!(names(order(&base, s.click(Col::Status))), ["c", "b", "a"]);
    }

    #[test]
    fn rows_sort_by_their_column_and_keep_the_engine_order_on_ties() {
        let mut a = torrent("a", Kind::Intake, StateName::Downloading);
        a.down_bps = 5;
        let mut b = torrent("b", Kind::Intake, StateName::Downloading);
        b.down_bps = 9;
        let c = torrent("c", Kind::Intake, StateName::Paused);
        let base = [&a, &b, &c];
        let names = |v: Vec<&Torrent>| v.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
        let down = Sort {
            col: Col::Down,
            desc: true,
            then: None,
        };
        assert_eq!(names(order(&base, down)), ["b", "a", "c"]);
        assert_eq!(names(order(&base, Sort::default())), ["a", "b", "c"]);
        let status = Sort {
            col: Col::Status,
            desc: false,
            then: None,
        };
        assert_eq!(names(order(&base, status)), ["a", "b", "c"]);
    }

    #[test]
    fn connected_seeds_are_counted_only_from_the_whole_peer_list() {
        use crate::api::Peer;
        let peer = |progress| Peer {
            progress,
            up_bps: 0,
        };
        let mut t = torrent("a", Kind::Intake, StateName::Downloading);
        t.seeders = Some(409);
        t.leechers = Some(25);
        t.peers_connected = 22;
        t.peers = vec![peer(Some(1.)), peer(Some(0.4)), peer(None)];
        assert_eq!(seeds(&t), (None, Some(409)), "a partial list says nothing");
        assert_eq!(leeches(&t), (22, Some(25)));
        assert_eq!(pair(seeds(&t)), "— (409)");
        t.peers_connected = 2;
        t.peers = vec![peer(Some(1.)), peer(Some(0.4))];
        assert_eq!(seeds(&t), (Some(1), Some(409)));
        assert_eq!(leeches(&t), (1, Some(25)));
        assert_eq!(pair(seeds(&t)), "1 (409)");
    }

    #[test]
    fn progress_reads_with_one_decimal() {
        let _g = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set_lang(Lang::En);
        assert_eq!(pct(0.642), "64.2%");
        assert_eq!(pct(1.0), "100%");
        assert_eq!(pct(0.0), "0%");
        crate::i18n::set_lang(Lang::Ru);
        assert_eq!(pct(0.094), "9,4 %");
        crate::i18n::set_lang(Lang::En);
    }
}
