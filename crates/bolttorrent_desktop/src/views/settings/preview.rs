//! «Оформление»'s live preview: a small drawing of the window in one theme. Tablo is the title
//! bar with the tabs, the tiles and the list; Classic is the menu, the tool bar, the side bar
//! and the table. The torrents are made up and nothing in it moves or reads live data, so it
//! costs one plain layout when the page is drawn. It takes the palette to show (the chosen
//! theme, or the one under the pointer) and the window's own fonts, text size, corners and
//! density, which `theme` already holds for every view.
//!
//! `pinned` keeps it at the top of the page's scrolled body while the groups slide under it.

use std::panic::Location;

use gpui_kit::{
    AnyElement, App, Bounds, Div, Element, ElementId, FontWeight, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, LayoutId, ParentElement as _, Pixels, ScrollHandle,
    Styled as _, Window, div, point, prelude::FluentBuilder as _, px, relative,
};

use crate::{
    brand,
    i18n::L,
    prefs::Look,
    tabs::TabId,
    theme::{self, Palette},
};

/// The size of the drawing.
pub(super) const W: f32 = 420.;
pub(super) const H: f32 = 196.;

/// A made-up torrent of the drawing.
struct Row {
    name: &'static str,
    line: (&'static str, &'static str),
    ratio: (&'static str, &'static str),
    up: (&'static str, &'static str),
    done: f32,
    err: bool,
}

const ROWS: [Row; 3] = [
    Row {
        name: "Blender Open Movies 4K",
        line: ("230 GB uploaded · 5 peers", "отдано 230 ГБ · 5 пиров"),
        ratio: ("3.6×", "3,6×"),
        up: ("1.7 MB/s", "1,7 МБ/с"),
        done: 0.72,
        err: false,
    },
    Row {
        name: "Ubuntu 24.04.1 Desktop amd64",
        line: ("70.8 GB uploaded · 4 peers", "отдано 70,8 ГБ · 4 пира"),
        ratio: ("12×", "12×"),
        up: ("316 KB/s", "316 КБ/с"),
        done: 0.95,
        err: false,
    },
    Row {
        name: "MIT 18.01 Calculus lectures, 2024",
        line: ("32.8 GB uploaded · 3 peers", "отдано 32,8 ГБ · 3 пира"),
        ratio: ("1.4×", "1,4×"),
        up: ("1.0 MB/s", "1,0 МБ/с"),
        done: 0.28,
        err: false,
    },
];

fn l(pair: (&'static str, &'static str)) -> &'static str {
    L(pair.0, pair.1)
}

/// How much the user's text size enlarges small text (1 at 100 %).
fn scale() -> f32 {
    f32::from(theme::fs(11.)) / 11.
}

/// A row height of the design at the user's density and text size.
fn row_h(h: f32) -> f32 {
    (h * theme::density() * scale()).round()
}

/// The panel colour of a picked segment or tab.
fn seg_on(q: &Palette) -> Hsla {
    if q.dark { q.raise_3 } else { gpui_kit::white() }
}

/// The window drawn in `q` as `look` shows it, `h` px high (`H`, or less in a low window: Tablo
/// then leaves out the tile's bars, so its list still shows).
pub(super) fn window(look: Look, q: &Palette, h: f32) -> Div {
    let root = div()
        .flex_shrink_0()
        .w(px(W))
        .h(px(h))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(theme::r(10.))
        .bg(q.bg)
        .border_1()
        .border_color(q.line_2)
        .shadow(vec![gpui_kit::BoxShadow {
            color: gpui_kit::black().opacity(if q.dark { 0.28 } else { 0.12 }),
            offset: point(px(0.), px(6.)),
            blur_radius: px(18.),
            spread_radius: px(0.),
            inset: false,
        }])
        .font_family(theme::font_text())
        .text_size(theme::fs(11.))
        .line_height(theme::fs(14.))
        .text_color(q.text)
        .whitespace_nowrap();
    match look {
        Look::Tablo => root
            .child(tablo_title(q))
            .child(tablo_tiles(q, h >= H - 20.))
            .child(tablo_list(q)),
        Look::Classic => root
            .child(classic_menu(q))
            .child(classic_tools(q))
            .child(classic_split(q)),
    }
}

// ---- Tablo -------------------------------------------------------------------------------------

fn tablo_title(q: &Palette) -> Div {

    let tab = |icon: &str, name: &str, n: &str, on: bool| {
        div()
            .h(px(20.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(theme::r(5.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if on { q.text } else { q.text_2 })
            .when(on, |d| d.bg(seg_on(q)).border_1().border_color(q.line))
            .child(theme::svg_icon(
                icon,
                10.,
                if on { q.text } else { q.text_2 },
            ))
            .child(name.to_owned())
            .when(!n.is_empty(), |d| {
                d.child(div().text_color(q.text_3).child(n.to_owned()))
            })
    };
    div()
        .flex_shrink_0()
        .h(px(30.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(7.))
        .child(brand::name(9.5, q.text, q.k))
        .child(
            div()
                .ml(px(6.))
                .p(px(2.))
                .flex()
                .gap(px(2.))
                .rounded(theme::r(7.))
                .bg(q.raise_2)
                .child(tab(TabId::All.icon(), TabId::All.default_name(), "8", true))
                .child(tab(TabId::Stats.icon(), TabId::Stats.default_name(), "", false)),
        )
        .child(
            div()
                .ml_auto()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(5.))
                .overflow_hidden()
                .text_size(theme::fs(10.))
                .text_color(q.text_2)
                .child(div().flex_shrink_0().size(px(6.)).rounded_full().bg(q.k))
                .child(L("Connected", "Подключено")),
        )
}

fn tablo_tiles(q: &Palette, with_bars: bool) -> Div {
    const BARS: [f32; 24] = [
        5., 7., 6., 9., 8., 6., 7., 10., 9., 7., 6., 8., 9., 7., 5., 6., 8., 9., 10., 8., 7., 6.,
        7., 9.,
    ];
    let tile = |w: Option<f32>| {
        div()
            .when_some(w, |d, w| d.flex_shrink_0().w(px(w)))
            .when(w.is_none(), |d| d.flex_1().min_w_0())
            .py(px(7.))
            .px(px(9.))
            .rounded(theme::r(10.))
            .bg(q.bg_2)
            .border_1()
            .border_color(q.line)
            .flex()
            .flex_col()
    };
    let small = |t: &str| {
        div()
            .text_size(theme::fs(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(t.to_owned())
    };
    let fig = |n: &str, unit: &str| {
        div()
            .mt(px(2.))
            .flex()
            .items_baseline()
            .gap(px(3.))
            .child(
                div()
                    .font_family(theme::font_display())
                    .text_size(theme::fs(22.))
                    .line_height(theme::fs(23.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(n.to_owned()),
            )
            .child(
                div()
                    .text_size(theme::fs(10.))
                    .text_color(q.text_2)
                    .child(unit.to_owned()),
            )
    };
    let mut bars = div().mt(px(4.)).h(px(20.)).flex().items_end().gap(px(2.));
    for (i, h) in BARS.iter().enumerate() {
        bars = bars.child(div().flex_1().h(px(h * 2.)).rounded(px(1.)).bg(if i == 18 {
            q.k
        } else {
            q.text_3
        }));
    }
    div()
        .flex_shrink_0()
        .px(px(10.))
        .pt(px(2.))
        .pb(px(8.))
        .flex()
        .gap(px(8.))
        .child(
            tile(Some(272.))
                .child(small(L("Upload", "Отдача")))
                .child(fig(L("4.9", "4,9"), L("MB/s", "МБ/с")))
                .when(with_bars, |d| d.child(bars)),
        )
        .child(
            tile(None)
                .child(small(L("Copies", "Копии")))
                .child(fig(L("1.4", "1,4"), "×")),
        )
}

fn meter(done: f32, q: &Palette) -> Div {
    let mut m = div().flex_shrink_0().w(px(64.)).flex().gap(px(2.));
    for i in 0..5 {
        let at = done * 5.;
        let c = if at > i as f32 + 0.5 {
            q.text_2
        } else if at > i as f32 {
            q.text_3
        } else {
            q.raise_3
        };
        m = m.child(div().flex_1().h(px(3.)).rounded(px(2.)).bg(c));
    }
    m
}

fn tablo_list(q: &Palette) -> Div {
    let h = row_h(42.);
    let mut list = div()
        .flex_1()
        .min_h_0()
        .mx(px(10.))
        .mb(px(10.))
        .overflow_hidden()
        .rounded(theme::r(10.))
        .bg(q.bg_2)
        .border_1()
        .border_color(q.line)
        .flex()
        .flex_col();
    for (i, r) in ROWS.iter().enumerate() {
        let sel = i == 0;
        let row = div()
            .relative()
            .flex_shrink_0()
            .h(px(h))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(8.))
            .when(i > 0, |d| d.border_t_1().border_color(q.line))
            .when(sel, |d| {
                d.bg(q.raise_2).child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(2.))
                        .bg(q.k),
                )
            })
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(14.))
                    .flex()
                    .justify_center()
                    .child(if r.err {
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(q.red)
                            .child("!")
                    } else {
                        theme::svg_icon("circle-arrow-up", 11., q.text_2)
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(r.name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(theme::fs(9.5))
                            .line_height(theme::fs(12.))
                            .text_color(if r.err { q.red } else { q.text_3 })
                            .child(l(r.line)),
                    ),
            )
            .child(meter(r.done, q))
            .child(
                div()
                    .flex_shrink_0()
                    .w(px(32.))
                    .flex()
                    .justify_end()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(q.text_2)
                    .child(l(r.ratio)),
            )
            .child(if sel {
                div()
                    .flex_shrink_0()
                    .h(px(18.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .bg(q.k)
                    .text_size(theme::fs(9.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(q.k_ink)
                    .child(L("Paused", "Пауза"))
            } else {
                div()
                    .flex_shrink_0()
                    .w(px(54.))
                    .flex()
                    .justify_end()
                    .text_color(q.text_2)
                    .child(l(r.up))
            });
        list = list.child(row);
    }
    // The picked first row keeps the list's round corners.
    list.relative().child(crate::views::dialogs::round_corners(
        theme::r(10.),
        1.,
        Some(q.line),
        q.bg,
    ))
}

// ---- Classic -----------------------------------------------------------------------------------

fn classic_menu(q: &Palette) -> Div {
    let mut menu = div()
        .flex_shrink_0()
        .h(px(25.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(10.))
        .overflow_hidden()
        .child(
            brand::tile(15.),
        )
        .child(div().font_weight(FontWeight::SEMIBOLD).child("BoltTorrent"));
    for (en, ru) in [
        ("File", "Файл"),
        ("Edit", "Правка"),
        ("Torrent", "Раздача"),
        ("View", "Вид"),
    ] {
        menu = menu.child(div().text_color(q.text_2).child(L(en, ru)));
    }
    menu
}

fn classic_tools(q: &Palette) -> Div {
    let tool = |icon: &str, text: &str| {
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_color(q.text_2)
            .child(theme::svg_icon(icon, 10., q.text_2))
            .child(text.to_owned())
    };
    div()
        .flex_shrink_0()
        .h(px(30.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(q.line)
        .child(
            div()
                .flex_shrink_0()
                .h(px(21.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(theme::r(5.))
                .bg(q.text)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(q.bg)
                .child(theme::svg_icon("plus", 11., q.bg))
                .child(L("Add torrent", "Добавить торрент")),
        )
        .child(tool("play", L("Start", "Старт")))
        .child(tool("pause", L("Pause", "Пауза")))
        .child(
            div()
                .ml_auto()
                .min_w_0()
                .w(px(120.))
                .h(px(21.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(4.))
                .overflow_hidden()
                .rounded(theme::r(5.))
                .border_1()
                .border_color(q.line_2)
                .text_color(q.text_3)
                .child(theme::svg_icon("search", 10., q.text_3))
                .child(L("Filter torrents", "Фильтр раздач")),
        )
}

fn classic_split(q: &Palette) -> Div {
    let item = |name: &str, n: &str, on: bool| {
        div()
            .flex_shrink_0()
            .h(px(row_h(20.)))
            .px(px(6.))
            .flex()
            .items_center()
            .justify_between()
            .rounded(theme::r(5.))
            .text_color(if on { q.text } else { q.text_2 })
            .when(on, |d| d.bg(q.card2).border_1().border_color(q.line))
            .child(name.to_owned())
            .child(div().text_color(q.text_3).child(n.to_owned()))
    };
    let side = div()
        .flex_shrink_0()
        .w(px(108.))
        .p(px(6.))
        .flex()
        .flex_col()
        .gap(px(1.))
        .bg(q.bg_2)
        .border_r_1()
        .border_color(q.line)
        .child(
            div()
                .px(px(6.))
                .pt(px(2.))
                .pb(px(3.))
                .text_size(theme::fs(8.5))
                .line_height(theme::fs(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(q.text_3)
                .child(L("STATUS", "СТАТУС")),
        )
        .child(item(L("All", "Все"), "8", true))
        .child(item(L("Downloading", "Качаются"), "3", false))
        .child(item(L("Seeding", "Раздаются"), "2", false))
        .child(item(L("Errors", "Ошибки"), "1", false));

    // The columns: the name takes what is left.
    let cols = |d: Div, a: AnyElement, b: AnyElement, c: AnyElement, e: AnyElement| {
        d.px(px(9.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(div().flex_1().min_w_0().truncate().child(a))
            .child(div().flex_shrink_0().w(px(96.)).child(b))
            .child(div().flex_shrink_0().w(px(56.)).child(c))
            .child(div().flex_shrink_0().w(px(30.)).child(e))
    };
    let text = |t: &'static str| div().child(t).into_any_element();
    let head = cols(
        div()
            .flex_shrink_0()
            .h(px(22.))
            .text_size(theme::fs(9.5))
            .text_color(q.text_3)
            .border_b_1()
            .border_color(q.line),
        text(L("Name", "Название")),
        text(L("Progress", "Прогресс")),
        text(L("Upload", "Отдача")),
        text(L("Ratio", "Рейт.")),
    );
    let mut table = div().flex_1().min_w_0().flex().flex_col().child(head);
    let h = row_h(42. * 0.74);
    for (i, r) in ROWS.iter().enumerate() {
        let fill = if r.err {
            q.red
        } else if r.done >= 0.95 {
            q.green
        } else {
            q.blue
        };
        let pct = (r.done * 100.).round() as u32;
        let bar = div()
            .relative()
            .h(theme::fs(13.))
            .overflow_hidden()
            .rounded(theme::r(3.))
            .bg(q.raise_2)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(relative(r.done.max(0.04)))
                    .bg(fill),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .justify_center()
                    .text_size(theme::fs(9.))
                    .line_height(theme::fs(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{pct}\u{a0}%")),
            );
        table = table.child(cols(
            div()
                .flex_shrink_0()
                .h(px(h))
                .border_b_1()
                .border_color(q.line)
                .when(i == 0, |d| d.bg(q.sel)),
            text(r.name),
            bar.into_any_element(),
            text(l(r.up)),
            text(l(r.ratio).trim_end_matches('×')),
        ));
    }
    div().flex_1().min_h_0().flex().child(side).child(table)
}

// ---- pinned to the top of a scrolled body ------------------------------------------------------

/// `child`, laid out where it stands in its parent (absolutely, at the top), but drawn as if
/// the box `scroll` moves had not moved: it stays at the top of the visible part while the rest
/// of the page slides under it. The offset is read while the frame is laid out, after the
/// scrolled box has clamped it, so the child never lags or overshoots by a frame. It paints
/// after the parent's earlier children, so it must be the last child of its parent; give it a
/// background and `block_mouse_except_scroll` so what slides under it is covered and the wheel
/// still scrolls.
pub(super) fn pinned(scroll: &ScrollHandle, child: impl IntoElement) -> Pinned {
    Pinned {
        scroll: scroll.clone(),
        child: Some(child.into_any_element()),
    }
}

pub(super) struct Pinned {
    scroll: ScrollHandle,
    child: Option<AnyElement>,
}

impl Element for Pinned {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let child = self.child.as_mut().expect("laid out once");
        (child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let back = -self.scroll.offset().y;
        if let Some(child) = self.child.as_mut() {
            window.with_element_offset(point(px(0.), back), |window| child.prepaint(window, cx));
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(child) = self.child.as_mut() {
            child.paint(window, cx);
        }
    }
}
