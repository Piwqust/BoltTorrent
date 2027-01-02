//! «Пиры» of the pane: the table and its lines.

use super::*;
use super::peer_columns::Laid;
use super::super::peers_picked::{Peers, bannable};
use crate::layout::PeerColumn;
use crate::theme::Words as _;

impl DetailsView {
    pub(super) fn render_peer_table(
        &mut self,
        t: &Torrent,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.extra.panel_peers_by = None;
        self.settle_peer_columns(cx);
        let body = div().col();
        let find = self.peers_find(window, p, cx);
        let ask = self.peers_ask(cx);
        let Some(rows) = &self.peers else {
            return body
                .p(px(16.))
                .text_color(p.text_3)
                .child(L("Loading peers…", "Загружаем пиров…"))
                .into_any_element();
        };
        let room = self.pane_width(window, cx) - 32.;
        let live = rows.iter().filter(|x| x.state == "live").count();
        let all = self.peers_all;
        let h = t.info_hash.clone();
        let k = p.k_text();
        let head = div()
            .min_h(px(34.))
            .px(px(16.))
            .flex()
            // The two links go under the count in a narrow right pane.
            .flex_wrap()
            .items_center()
            .gap_x(px(14.))
            .text_size(theme::fs(11.5))
            .text_color(p.text_3)
            .child(Lf!(
                "{live} connected, {rows} known",
                "на связи {live}, известно {rows}",
                rows = rows.len(),
            ))
            // It gives way before the two links go to a line of their own.
            .children(find.map(|f| {
                f.h(px(28.)).w_auto().flex_1().min_w(px(110. * text_scale())).max_w(px(250. * text_scale()))
            }))
            .child(div().flex_1())
            .child(
                div()
                    .named("pane-peers-all")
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
            .child(
                div()
                    .id("pane-add-peers")
                    .child(L("Add peers…", "Добавить пиров…"))
                    .map(|d| match crate::views::list::menu::no_peers_by_hand(t) {
                        Some(why) => d.text_color(p.faint).tooltip(crate::views::tip::tip(why)),
                        None => d
                            .text_color(k)
                            .cursor_pointer()
                            .key_stop()
                            .hover(|s| s.underline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let h = h.clone();
                                this.model.update(cx, |m, cx| m.ask_add_peers(Some(h), cx));
                            })),
                    }),
            );
        let shown = sorted(rows.iter().filter(|x| ask.finds(x)), self.peer_sort, self.peer_back, all);
        if shown.is_empty() {
            // Without headings there is no menu of them, and it does not come back with the peers.
            self.extra.peer_columns.close();
        }
        if shown.is_empty() && !ask.is_empty() {
            let nobody = self.nobody_found(&ask, p, cx).px(px(16.)).py(px(8.));
            return body.child(head).child(nobody).into_any_element();
        }
        if shown.is_empty() {
            let text = if matches!(t.state, StateName::Seeding | StateName::Downloading) {
                L(
                    "No one has connected yet. The tracker shares our address; peers come by themselves.",
                    "Пока никто не подключился. Трекер раздаёт наш адрес — пиры придут сами.",
                )
            } else {
                L("The torrent isn't running.", "Раздача не запущена.")
            };
            return body
                .child(head)
                .child(
                    div()
                        .px(px(16.))
                        .py(px(8.))
                        .text_color(p.text_3)
                        .child(text),
                )
                .into_any_element();
        }

        let countries = rows.iter().any(|x| x.country.is_some());
        let providers = rows.iter().any(|x| x.provider.is_some());
        let told = |c: PeerColumn| match c {
            PeerColumn::Country => countries,
            PeerColumn::Provider => providers,
            _ => true,
        };
        let laid = self.lay_peer_columns(t, told, &shown, room, window, cx);
        (self.peers_wide_w, self.peer_name_w) = (laid.wide, laid.name_w);
        let room = laid.wide.map_or(room, |w| w - 32.);
        let edges = self.peer_edges(&laid, room, cx);
        let cols = laid.cols;
        let cell = |w: f32, right: bool| {
            div()
                .h_full()
                .flex()
                .items_center()
                .whitespace_nowrap()
                .overflow_hidden()
                .when(right, |d| d.justify_end())
                .map(|d| {
                    if w == 0. {
                        d.rest()
                    } else {
                        d.w(px(w)).flex_shrink_0()
                    }
                })
        };
        let line = |d: Div| {
            d.h(px(30.))
                .row(10.)
                .px(px(16.))
                .border_b_1()
                .border_color(p.line)
        };
        let sort = self.peer_sort;
        let mut header = line(div())
            .text_size(theme::fs(11.5))
            .text_color(p.text_3)
            .child(cell(16., false));
        // Where each of them stands, for the mark of one that is moved.
        let (mut places, mut x) = (Vec::new(), 16. + 16. + 10.);
        let left = room - peer_columns_need(&cols);
        for &(c, w) in &cols {
            let drawn = if w == 0. { left } else { w };
            places.push((c, x, drawn));
            x += drawn + 10.;
            let key = PeerSort::of(c);
            // The sorted column says so in colour, not weight: its name keeps its width.
            let on = key == Some(sort);
            let (hover, press) = (p.text_2, p.text);
            let head = cell(w, c.right())
                .child(c.label())
                .when(on, |d| d.text_color(p.text))
                .when(!on, |d| d.hover(move |s| s.text_color(hover)))
                .named(format!("pane-th-{c:?}"))
                .active(move |s| s.text_color(press))
                .when_some(key, |d, key| {
                    d.on_click(cx.listener(move |this, _, _, cx| this.sort_peers(key, on, cx)))
                });
            header = header.child(self.peer_heading(c, head, cx));
        }
        header = header.child(cell(24., false));
        let edges = if self.moves_peer_column() { Vec::new() } else { edges };
        header = self.with_edges(header, "pane-th", edges, p, cx);
        header = self.peer_headings(header, &places, p, cx);

        let rows = self.peer_list(&shown, 30., window, cx, |i, x, cx| {
            self.peer_line(i, x, &cols, p, cx, &cell, &line)
        });
        let table = div().col().child(header).child(rows);
        // Wider than the pane it scrolls sideways, the headings with the lines; the wheel stays the pane's.
        let table = match laid.wide {
            Some(w) => div().child(
                div()
                    .id("pane-peers-wide")
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.peers_wide)
                    .child(table.w(px(w))),
            ),
            None => table,
        };
        let table = self.pick_keys::<Peers>(table, cx);
        let menu = self.peer_menu_layer(window, p, cx);
        let columns = self.peer_columns_menu(&laid.dropped, window, p, cx);
        body.child(head.child(self.peer_columns_button(&laid.dropped, p, cx)))
            .child(table)
            .children(menu)
            .children(columns)
            .into_any_element()
    }

    /// The columns and their widths: lock | address | client | progress | down | up | got | sent | link | ban, in the
    /// user's order. The widths grow with the text size. The columns that do not fit the pane go, the least needed
    /// first (a right dock is narrower than the table they were made for): the totals, the link, the other
    /// direction's speed; then the progress bar narrows. With `PeerTable::wide` none goes and the table is as wide
    /// as they need.
    fn lay_peer_columns(
        &self,
        t: &Torrent,
        told: impl Fn(PeerColumn) -> bool,
        shown: &[&PeerDetail],
        room: f32,
        window: &mut Window,
        cx: &Context<Self>,
    ) -> Laid {
        use PeerColumn as Col;
        let s = text_scale();
        let (ours, theirs) = if t.kind == Kind::Intake && !t.finished { (Col::Down, Col::Up) } else { (Col::Up, Col::Down) };
        let table = self.peer_table_of(cx);
        let wide = table.wide;
        let usual = |c: Col| c.usual_width() * s;
        let mut cols: Vec<(Col, f32)> =
            table.shown().into_iter().filter(|c| told(*c)).map(|c| (c, usual(c))).collect();
        let all: Vec<Col> = cols.iter().map(|c| c.0).collect();
        // One of them has what is left: the client, and without it the address.
        let stretch = if all.contains(&Col::Client) { Col::Client } else { Col::Addr };
        let client = if wide { 140. } else { 100. } * s;
        let need = |cols: &[(Col, f32)]| {
            peer_columns_need(cols) + if cols.iter().any(|c| c.0 == Col::Client) { client } else { 0. }
        };
        // What the user made them (issue #81).
        for c in cols.iter_mut().filter(|c| c.0 != Col::Client && (wide || c.0 != stretch)) {
            c.1 = self.own_width(c.0.width_key(), cx).map_or(c.1, |w| w.max(c.0.least_width() * s));
        }
        if !wide {
            let drops = [
                Col::Files,
                Col::Contribution,
                Col::Relevance,
                Col::Sent,
                Col::Got,
                Col::Flags,
                Col::Link,
                Col::Provider,
                theirs,
                Col::Country,
            ];
            // The columns that stay to the last. In a pane narrower than the one they were dragged in they
            // give back what the user added, before they push anything out.
            for key in [Col::Addr, Col::Progress, ours, Col::Country] {
                let stay: Vec<_> = cols.iter().filter(|c| stays(c.0, theirs)).copied().collect();
                let over = (need(&stay) - room).max(0.);
                if let Some(c) = cols.iter_mut().find(|c| c.0 == key) {
                    c.1 -= over.min((c.1 - usual(key)).max(0.));
                }
            }
            for d in drops {
                let over = need(&cols) - room;
                if over <= 0. {
                    break;
                }
                if let Some(c) = cols.iter_mut().find(|c| c.0 == d)
                    && c.1 - over >= usual(d)
                {
                    c.1 -= over;
                    break;
                }
                cols.retain(|c| c.0 != d);
            }
            if need(&cols) > room {
                for c in cols.iter_mut() {
                    match c.0 {
                        Col::Progress => c.1 = c.1.min(76. * s),
                        Col::Addr => c.1 = c.1.min(136. * s),
                        _ => {}
                    }
                }
            }
            // Still too narrow (a right pane in a small window): the client goes as a whole
            // rather than shrink to nothing under its name, and the address takes what is left.
            if need(&cols) > room {
                cols.retain(|c| c.0 != Col::Client);
            }
        }
        // A long name of a host has the room that nobody else needs, not three dots. Without the client
        // the address has all that is left as it is.
        let has_client = cols.iter().any(|c| c.0 == Col::Client);
        let total = need(&cols).max(room);
        let spare = room - need(&cols);
        let mut name_w = self.peer_name_w;
        if has_client {
            if let Some(c) = cols.iter_mut().find(|c| c.0 == Col::Addr)
                && spare > 0.
            {
                let own = self.own_width(c.0.width_key(), cx);
                c.1 += own.map_or_else(
                    || {
                        let names = shown.iter().map(|x| x.host.as_ref().unwrap_or(&x.addr));
                        let longest = names.max_by_key(|x| x.chars().count());
                        let size = theme::fs(13.);
                        let asks = longest.map_or(0., |x| {
                            crate::views::tablo::text_width(window, x, size, FontWeight::NORMAL) + 4.
                        });
                        // Peers come and go every second: the widest stays, or the columns would move
                        // under the eye with each of them.
                        name_w = name_w.max(asks / s);
                        (name_w * s - c.1).clamp(0., spare * 0.7)
                    },
                    |own| (own - c.1).clamp(0., spare),
                );
            }
        } else {
            for c in cols.iter_mut().filter(|c| c.0 == Col::Addr) {
                c.1 = 0.;
            }
            // An address of two figures tells nothing: the bar goes for it.
            if !wide && room - peer_columns_need(&cols) < 110. * s {
                cols.retain(|c| c.0 != Col::Progress);
            }
        }
        let dropped = all.into_iter().filter(|c| !cols.iter().any(|x| x.0 == *c)).collect();
        Laid { cols, dropped, theirs, name_w, wide: (wide && total > room + 0.5).then_some(total + 32.) }
    }

    /// The edges that resize. Left of the column that has what is left (the client, else the address) a column is
    /// dragged by its right edge, right of it by its left one: that one gives the difference. In a table wider than
    /// the pane every column is dragged by its right edge, and the table grows.
    fn peer_edges(&self, laid: &Laid, room: f32, cx: &Context<Self>) -> Vec<super::edges::Edge> {
        use PeerColumn as Col;
        let (s, wide) = (text_scale(), self.peer_table_of(cx).wide);
        let cols = &laid.cols;
        let Some(mid) = cols.iter().position(|c| c.1 == 0.) else { return Vec::new() };
        let left = room - peer_columns_need(cols);
        let least = if cols[mid].0 == Col::Client { 100. } else { 110. } * s;
        let spare = left - least;
        // The address may push the others out, the least needed first: a host's name is long, and
        // all the columns together leave it no room to be read in full.
        let out: f32 = cols.iter().filter(|c| !stays(c.0, laid.theirs)).map(|c| c.1 + 10.).sum();
        let mut edges = Vec::new();
        let mut x = 16. + 16. + 10.;
        for (i, &(c, w)) in cols.iter().enumerate() {
            let drawn = if i == mid { left } else { w };
            if i != mid || (laid.wide.is_some() && c == Col::Addr) {
                let (x, sign) = if i <= mid || laid.wide.is_some() { (x + drawn + 5., 1.) } else { (x - 5., -1.) };
                let room = match c {
                    _ if wide => f32::INFINITY,
                    Col::Addr => spare + out,
                    _ => spare,
                };
                edges.push(super::edges::Edge { key: c.width_key(), x, sign, w: drawn, least: c.least_width() * s, room });
            }
            x += drawn + 10.;
        }
        edges
    }

    #[allow(clippy::too_many_arguments)]
    fn peer_line(
        &self,
        i: usize,
        x: PeerDetail,
        cols: &[(PeerColumn, f32)],
        p: &Palette,
        cx: &mut Context<Self>,
        cell: &dyn Fn(f32, bool) -> Div,
        line: &dyn Fn(Div) -> Div,
    ) -> AnyElement {
        let live = x.state == "live";
        let fg = if live { p.text } else { p.text_3 };
        let dash = |v: u64, f: fn(u64) -> String| {
            if v > 0 {
                div().child(f(v))
            } else {
                div().text_color(p.text_3).child("—")
            }
        };
        let row = line(div())
            .id(SharedString::from(format!("pane-peer-{i}")))
            .debug_selector(|| format!("pane-peer-{}", x.addr));
        let mut row = self
            .picks::<Peers>(row, x.addr.clone(), p, cx)
            .text_color(fg)
            .child(cell(16., false).child(if x.encrypted {
                theme::svg_icon("lock-keyhole", 12., p.green).into_any_element()
            } else {
                div().into_any_element()
            }));
        // When it is called back (issue #51), in the place of the bar and the speeds, which say
        // nothing of a peer that is gone.
        let call = super::super::peers::call_words(&x, false);
        let of_call = |c: PeerColumn| {
            call.is_some() && matches!(c, PeerColumn::Progress | PeerColumn::Down | PeerColumn::Up)
        };
        // The user may have moved them apart: the words have the most of them that stand side by side.
        let mut i_col = 0;
        let mut runs = Vec::new();
        for run in cols.chunk_by(|a, b| of_call(a.0) && of_call(b.0)) {
            let room = run.iter().map(|c| c.1 + 10.).sum::<f32>() - 10.;
            if of_call(run[0].0) {
                runs.push((i_col..i_col + run.len(), room));
            }
            i_col += run.len();
        }
        let words = runs.iter().max_by(|a, b| a.1.total_cmp(&b.1)).map(|r| r.0.start);
        for (at, &(key, w)) in cols.iter().enumerate() {
            if let Some(call) = call.as_ref().filter(|_| of_call(key)) {
                if let Some((run, room)) = runs.iter().find(|r| r.0.start == at) {
                    let short = super::super::peers::call_words(&x, true).filter(|_| *room < 220. * text_scale());
                    let id = SharedString::from(format!("pane-call-{i}"));
                    row = row.child(cell(*room, false).when(words == Some(run.start), |d| {
                        d.child(
                            div()
                                .named(id.clone())
                                .truncate()
                                .child(short.unwrap_or_else(|| call.clone()))
                                .tooltip(ui::tip(call.clone())),
                        )
                    }));
                }
                continue;
            }
            let c = cell(w, key.right());
            let content: AnyElement = match key {
                PeerColumn::Addr => match &x.host {
                    // A resolved name in the address's place, as qBittorrent shows it.
                    Some(h) => div()
                        .id(SharedString::from(format!("pane-host-{i}")))
                        .truncate()
                        .child(h.clone())
                        .tooltip(ui::tip(format!("{h}\n{}", x.addr)))
                        .into_any_element(),
                    None => div().truncate().child(x.addr.clone()).into_any_element(),
                },
                PeerColumn::Country => match &x.country {
                    Some(c) => div()
                        .id(SharedString::from(format!("pane-cc-{i}")))
                        .font_family(theme::font_mono())
                        .child(c.clone())
                        .tooltip(ui::tip(super::super::peer_extra::country_tip(c)))
                        .into_any_element(),
                    None => div().text_color(p.text_3).child("—").into_any_element(),
                },
                PeerColumn::Provider => match &x.provider {
                    Some(name) => div()
                        .id(SharedString::from(format!("pane-provider-{i}")))
                        .truncate()
                        .child(name.clone())
                        .tooltip(ui::tip(super::super::peer_extra::provider_tip(name)))
                        .into_any_element(),
                    None => div().text_color(p.text_3).child("—").into_any_element(),
                },
                PeerColumn::Flags => div()
                    .id(SharedString::from(format!("pane-flags-{i}")))
                    .truncate()
                    .font_family(theme::font_mono())
                    .text_color(p.text_2)
                    .child(x.flags.clone())
                    .when(!x.flags.is_empty(), |d| {
                        d.tooltip(ui::tip(super::super::peer_extra::flags_legend(&x.flags)))
                    })
                    .into_any_element(),
                PeerColumn::Relevance => match x.relevance {
                    Some(v) => div()
                        .child(super::super::peer_extra::pct1(f64::from(v)))
                        .into_any_element(),
                    None => div().text_color(p.text_3).child("—").into_any_element(),
                },
                PeerColumn::Contribution => {
                    if x.uploaded_bytes > 0 {
                        div()
                            .child(super::super::peer_extra::pct1(f64::from(x.contribution)))
                            .into_any_element()
                    } else {
                        div().text_color(p.text_3).child("—").into_any_element()
                    }
                }
                PeerColumn::Files => {
                    let f = super::super::peer_extra::files_text(&x);
                    if f.is_empty() {
                        div().text_color(p.text_3).child("—").into_any_element()
                    } else {
                        div()
                            .id(SharedString::from(format!("pane-files-{i}")))
                            .truncate()
                            .child(f.clone())
                            .tooltip(ui::tip(f))
                            .into_any_element()
                    }
                }
                PeerColumn::Client => div()
                    .truncate()
                    .when(x.client.is_none(), |d| d.text_color(p.text_3))
                    .child(x.client.clone().unwrap_or_else(|| "—".to_owned()))
                    .into_any_element(),
                PeerColumn::Progress => {
                    let v = x.progress.unwrap_or(0.).clamp(0., 1.);
                    div()
                        .row(8.)
                        .w_full()
                        .child(
                            div()
                                .flex_1()
                                .h(px(5.))
                                .rounded_full()
                                .bg(p.piece_miss)
                                .overflow_hidden()
                                .child(div().h_full().rounded_full().w(relative(v)).bg(p.green)),
                        )
                        .child(
                            div()
                                .w(px(38.))
                                .flex()
                                .justify_end()
                                .text_size(theme::fs(11.5))
                                .text_color(p.text_2)
                                .whitespace_nowrap()
                                .child(match x.progress {
                                    Some(v) => crate::format::percent(f64::from(v)),
                                    None => "—".to_owned(),
                                }),
                        )
                        .into_any_element()
                }
                PeerColumn::Down => dash(x.down_bps, speed).into_any_element(),
                PeerColumn::Up => dash(x.up_bps, speed).into_any_element(),
                PeerColumn::Got => dash(x.downloaded_bytes, bytes).into_any_element(),
                PeerColumn::Sent => dash(x.uploaded_bytes, bytes).into_any_element(),
                PeerColumn::Link => {
                    let kind = x
                        .conn_kind
                        .as_deref()
                        .map(str::to_uppercase)
                        .unwrap_or_default();
                    div()
                        .text_color(p.text_3)
                        .child(if live { kind } else { peer_state(&x.state) })
                        .into_any_element()
                }
            };
            row = row.child(c.child(content));
        }
        let addr = x.addr.clone();
        let bannable = bannable(&addr);
        let (hover, press, ink) = (p.raise_2, p.raise_3, p.text);
        row.child(cell(24., false).when(bannable, |c| {
            c.child(
                div()
                    .id(SharedString::from(format!("pane-ban-{i}")))
                    .size(px(22.))
                    .rounded(theme::r(5.))
                    .middle()
                    .text_color(p.text_3)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover).text_color(ink))
                    .active(move |s| s.bg(press).text_color(ink))
                    .child(theme::svg_icon_inherit("user-x", 12.))
                    .tooltip(ui::tip(Lf!("Ban {addr}", "Заблокировать {addr}")))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // Not the line's click as well.
                        cx.stop_propagation();
                        this.ban_peers(vec![addr.clone()], cx);
                    })),
            )
        }))
        .into_any_element()
    }
}

/// What the columns and the 10 px between them take of the line, with the lock and the ban button: all but the one
/// that has what is left.
fn peer_columns_need(cols: &[(PeerColumn, f32)]) -> f32 {
    16. + 24. + 10. * (cols.len() + 1) as f32 + cols.iter().map(|c| c.1).sum::<f32>()
}

/// Whether a column stays to the last in a pane that gets narrower; `theirs`: the speed that matters less.
fn stays(c: PeerColumn, theirs: PeerColumn) -> bool {
    use PeerColumn as Col;
    matches!(c, Col::Country | Col::Addr | Col::Client | Col::Progress | Col::Down | Col::Up) && c != theirs
}
