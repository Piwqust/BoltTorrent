//! The rows view (round 49, «типо как таблица, но лучше»): a table one reads and does not study. A line has a
//! picture of what is in it, the name over a line of words, and four columns under headings that sort: the
//! copies (or how much is here) over a bar, the last day, what it moved in all, and what goes on now or when it
//! was taken last. `facts.rs` says what stands in each cell, `plan.rs` where; the dense table with columns of
//! one's own choice is `table.rs`.
//!
//! Downloads and seeds stand in one list, without headings between them: a download is blue and points down, a
//! seed is white with the accent and points up, and what stands is paler in its own colour. The accent marks
//! only what goes out now.
//!
//! What comes under the pointer is no part of a row: `over.rs` lays it over the list, so that the hand moves
//! through the list without the list being drawn anew. That is why the «⋯» here is a drawing and no button.

use std::{collections::HashSet, time::{Duration, Instant}};

use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, StateName, Torrent},
    format::{NB, bytes, percent},
    i18n::{L, Lf},
    layout::Column,
    model::SortKey,
    motion,
    present::{line, share_unknown},
    theme::{self, Palette, Words as _, glyph},
    views::{classic::{cat_color, table::head_height}, health_mark, tablo::meters},
};

use super::{
    Frame, ListView, Shown,
    bar, face,
    facts::{self, Holds, Ink, Label, Now, Second},
    menu::{RowAct, pause_label, playable},
    plan::{self, Need, Plan},
    queue_drag::QueueList as _,
    sort::{comes, key_of, rests, share_of, starts},
    ui::{Variant, button, mix_over, quiet_icon, text_width, tip},
};

/// The look of a row from its marks, in the order app.css settles them.
pub(super) struct Marks {
    pub selected: bool,
    pub picked: bool,
    pub hl: bool,
    pub dim: bool,
}

impl Marks {
    /// The colour a row lies on: the panel's, a shade lighter where it is selected, tinted where it is
    /// picked or in the chosen stretch of the chart. A selection and a pick land at once: rows are
    /// picked all day long.
    pub fn ground(&self, p: &Palette) -> Hsla {
        if self.picked {
            mix_over(p.k, p.bg_2, 0.11)
        } else if self.hl {
            mix_over(p.k, p.bg_2, 0.08)
        } else if self.selected {
            theme::over(p.text.opacity(0.07), p.bg_2)
        } else {
            p.bg_2
        }
    }
}

/// The columns after the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    Name,
    Way,
    Day,
    Total,
    Now,
}

impl Cell {
    /// Its heading: the words for what the list holds.
    fn label(self, holds: Holds) -> &'static str {
        match (self, holds) {
            (Cell::Name, _) => L("Name", "Название"),
            (Cell::Way, Holds::Seeds) => L("Copies", "Копии"),
            (Cell::Way, Holds::Downloads) => L("Done", "Готово"),
            (Cell::Way, Holds::Both) => L("Done · copies", "Готово · копии"),
            (Cell::Day, Holds::Downloads) => L("Last half hour", "За полчаса"),
            (Cell::Day, _) => L("Last 24 hours", "За сутки"),
            (Cell::Total, Holds::Seeds) => L("Sent", "Отдано"),
            (Cell::Total, Holds::Downloads) => L("Received", "Скачано"),
            (Cell::Total, Holds::Both) => L("Total", "Всего"),
            (Cell::Now, Holds::Seeds) => L("Last taken", "Качали"),
            (Cell::Now, Holds::Downloads) => L("Speed", "Скорость"),
            (Cell::Now, Holds::Both) => L("Activity", "Активность"),
        }
    }

    /// What a press on it sorts by; None where a column of two things has no one order.
    fn key(self, holds: Holds, scope: Option<Kind>) -> Option<SortKey> {
        Some(match (self, holds) {
            (Cell::Name, _) => SortKey::Name,
            (Cell::Way, _) => key_of(Column::Progress, scope),
            (Cell::Day, Holds::Seeds) => SortKey::Col(Column::Day),
            (Cell::Day, _) => return None,
            (Cell::Total, Holds::Seeds) => SortKey::Col(Column::Uploaded),
            (Cell::Total, Holds::Downloads) => SortKey::Col(Column::Downloaded),
            (Cell::Total, Holds::Both) => SortKey::Moved,
            (Cell::Now, _) => SortKey::Speed,
        })
    }

    /// Whether the list stands in its order, whoever asked for it.
    fn marked(self, holds: Holds, scope: Option<Kind>, by: SortKey) -> bool {
        self.key(holds, scope) == Some(by) || self == Cell::Way && matches!(by, SortKey::Ratio | SortKey::Progress)
    }

    fn right(self) -> bool {
        matches!(self, Cell::Total | Cell::Now)
    }
}

impl ListView {
    /// Click, double click and the right-click menu of a row or a table line. What is under the
    /// pointer `over.rs` tells.
    pub(super) fn row_events(
        &self,
        el: Stateful<Div>,
        hash: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (h1, h2) = (hash.to_owned(), hash.to_owned());
        let el = el.debug_selector(|| format!("torrent-row-{hash}"));
        el.on_click(cx.listener(move |this, ev, window, cx| this.click_row(&h1, ev, window, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                this.kbd = false;
                this.select(Some(h2.clone()), cx);
                // The ground of the list has a menu too.
                cx.stop_propagation();
                this.open_row_menu(h2.clone(), ev.position, window, cx);
                // The list around the row takes the focus on any mouse down unless told not
                // to: the menu keeps it, so ↑ ↓ Enter Esc work in the menu.
                window.prevent_default();
            }),
        )
    }

    pub(super) fn render_rows(
        &mut self,
        f: &Frame,
        picked: &HashSet<&str>,
        extra: Option<AnyElement>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let n = f.rows.len();
        let (shown, above, below) = self.steps.part(&self.scroll, window);
        self.ask_lately(&f.rows[shown.clone()], cx);
        let told: Vec<Told> = {
            let given = self.model.read(cx).given.clone();
            f.rows[shown.clone()].iter().map(|t| self.tell(t, f, &given)).collect()
        };
        // One plan for every row, so the figures stand in columns.
        self.plan = self.plan_rows(f, &told, window, cx);
        let plan = self.plan;
        if let Some(side) = plan.pic {
            self.ask_pictures(&f.rows[shown.clone()], side, window, cx);
        }
        let look = Look { p, tips: !self.menu_open(), come: self.come(window, cx), holds: f.holds };
        let travel = self.travel(shown.start, &f.rows[shown.clone()], window, cx);
        self.shown.clear();
        let spare = |h: f32| (h > 0.).then(|| div().flex_shrink_0().h(px(h)));
        let mut list = div()
            .id("list-scroll")
            .debug_selector(|| "list-scroll".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .children(spare(above));
        for (k, (i, told)) in shown.clone().zip(&told).enumerate() {
            let t = f.rows[i];
            let share = f.shares.as_ref().and_then(|s| s.get(&t.info_hash));
            let marks = Marks {
                selected: f.selected.as_deref() == Some(t.info_hash.as_str()),
                picked: picked.contains(t.info_hash.as_str()),
                hl: f.brush && share.is_some(),
                dim: f.brush && share.is_none(),
            };
            let amount = share.map_or(0, |s| if t.kind == Kind::Air { s.up } else { s.down });
            let last = i + 1 == n;
            self.shown.push(Shown {
                hash: t.info_hash.clone(),
                line: i,
                ground: marks.ground(p),
                selected: marks.selected,
                edge: (false, last),
            });
            let row = self.row(t, &marks, amount, told, (k, last), &plan, &look, window, cx);
            list = list.child(match travel.get(k) {
                Some(dy) if *dy != 0. => row.top(px(*dy)),
                _ => row,
            });
        }
        let head = (n > 0).then(|| self.rows_head(f, &plan, p, cx));
        // A short list is a short card: what is left of the window is the window's.
        let height = 2. + head_h() + self.steps.height();
        div()
            .relative()
            .min_h_0()
            .map(|d| if extra.is_some() { d.flex_1() } else { d.h(px(height)) })
            .rounded(theme::r(16.))
            .bg(p.bg_2)
            .border_1()
            .border_color(p.line)
            .overflow_hidden()
            .col()
            .children(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .col()
                    .child(list.children(spare(below)).children(extra))
                    .children(self.landing(p.k))
                    .children(crate::views::dialogs::scroll_thumb(&self.scroll, p.line_2)),
            )
            // A row scrolled half under a corner keeps it round.
            .child(crate::views::dialogs::round_corners(
                theme::r(16.),
                1.,
                Some(p.line),
                p.window_bg(),
            ))
            .into_any_element()
    }

    /// What a row says of its torrent now.
    fn tell(&self, t: &Torrent, f: &Frame, given: &crate::api::GivenBy) -> Told {
        let week = given.days[1].by.get(&t.info_hash).copied().unwrap_or(0);
        let place = f.queue.get(&t.info_hash).copied();
        // One heading over all of them means one thing: only a list of downloads has minutes there.
        let half_hour = f.holds == Holds::Downloads;
        let day = if comes(t) { self.lately.came(t, half_hour) } else { &t.up_hours };
        Told {
            second: Second::of(t),
            now: Now::of(t, place, self.lately.last(t, f.now)),
            total: facts::total(t),
            total_hint: facts::total_hint(t, week),
            columns: facts::columns(day),
            day_hint: facts::day_hint(t, day, half_hour, f.now),
            at: f.now,
        }
    }

    /// Where the parts of every row stand now. The column at the end is as wide as the longest words seen in it so
    /// far: so far, and not in sight, or the columns of a long list would shift as it is scrolled.
    fn plan_rows(&mut self, f: &Frame, told: &[Told], window: &mut Window, cx: &mut Context<Self>) -> Plan {
        use std::hash::{BuildHasher as _, BuildHasherDefault, DefaultHasher};
        let list = BuildHasherDefault::<DefaultHasher>::default().hash_one((
            self.order_for.map(|x| (x.asked.0, x.asked.3, x.set)),
            f.holds as u8,
            theme::font_text(),
            theme::fs(TEXT).as_f32().to_bits(),
        ));
        if self.needs.list != list {
            self.needs = Needs { list, name: longest(f, window), now: 0. };
        }
        // Figures change all the time: their room goes by whole steps.
        for x in told {
            let w = match &x.now {
                Now::Speed(_) => 0.,
                Now::Fix => FIX,
                Now::Word(s) => (width(window, s, TEXT, FontWeight::NORMAL) / 8.).ceil() * 8.,
            };
            self.needs.now = self.needs.now.max(w.min(grown(NOW_MOST)));
        }
        let head = |window: &Window, c: Cell| {
            let arrow = if c.key(f.holds, f.scope).is_some() { ARROW_GAP + ARROW } else { 0. };
            width(window, c.label(f.holds), HEAD, FontWeight::MEDIUM) + arrow + 1.
        };
        // The widest figure with the widest unit; both ways in a list of both.
        let unit = (1..5).map(|i| bytes(1 << (10 * i))).filter_map(|s| s.split_once(NB).map(|(_, u)| u.to_owned()));
        let unit = unit.map(|u| width(window, &u, UNIT, FontWeight::MEDIUM)).fold(0., f32::max);
        let number = ["00.0", "000"].map(|s| width(window, s, TEXT, FontWeight::MEDIUM)).into_iter().fold(0., f32::max);
        let arrow = if f.holds == Holds::Both { WAY_MARK + 3. } else { 0. };
        let pill = width(window, &format!("↓ 00.0{NB}{}{}", bytes(1 << 20).split_once(NB).map_or("", |x| x.1), crate::format::per_second()), SPEED, FontWeight::MEDIUM);
        let need = Need {
            name: self.needs.name,
            way: grown(WAY_LEAST).max(head(window, Cell::Way)).ceil(),
            sum: (number + UNIT_GAP + unit + arrow).max(head(window, Cell::Total)).ceil(),
            now: self.needs.now.max(pill + 8.).max(head(window, Cell::Now)).max(grown(NOW_LEAST)).ceil(),
            pic: face::side(self.steps.row),
            grow: grown(1.),
        };
        plan::fit(self.list_width(window, cx) - 2., &need)
    }

    // ---- the headings --------------------------------------------------------------------------

    /// The headings, over the columns they are of. A press sorts by one, another turns the order round.
    fn rows_head(&self, f: &Frame, plan: &Plan, p: &Palette, cx: &mut Context<Self>) -> Div {
        let one = |c: Cell, cx: &mut Context<Self>| {
            let on = c.marked(f.holds, f.scope, f.order.by);
            let key = c.key(f.holds, f.scope);
            // Down from the biggest, up from the smallest or from «А».
            let down = (c != Cell::Name) != f.order.turned;
            let arrow = on.then(|| theme::svg_icon_inherit(if down { "arrow-down" } else { "arrow-up" }, ARROW));
            // The arrow stands on the free side, so that a heading and the figures under it keep one edge.
            let (before, after) = if c.right() { (arrow, None) } else { (None, arrow) };
            let hover = p.text;
            div()
                .id(SharedString::from(format!("rh-{c:?}")))
                .debug_selector(move || format!("rh-{c:?}"))
                .h_full()
                .flex_shrink_0()
                .row(ARROW_GAP)
                .when(c.right(), |d| d.justify_end())
                .whitespace_nowrap()
                .when(on, |d| d.text_color(p.text))
                .children(before)
                .child(div().min_w_0().truncate().child(c.label(f.holds)))
                .children(after)
                .when_some(key, |d, key| {
                    d.cursor_pointer()
                        .when(!on, |d| d.hover(move |s| s.text_color(hover)))
                        .active(move |s| s.opacity(0.7))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.update(cx, |m, cx| m.set_sort(key, cx))
                        }))
                })
        };
        let mut head = div()
            .flex_shrink_0()
            .h(px(head_h()))
            .flex()
            .bg(p.text.opacity(if p.dark { 0.018 } else { 0.025 }))
            .rounded_t(theme::r_in(16., 1.))
            .border_b_1()
            .border_color(p.line)
            .text(HEAD, 16.)
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text_3)
            .pl(px(plan::PAD_L))
            .child(one(Cell::Name, cx).w(px(plan.name_x() - plan::PAD_L + plan.name)))
            .child(one(Cell::Way, cx).ml(px(plan.way_gap())).w(px(plan.way)));
        if let Some(w) = plan.day {
            head = head.child(one(Cell::Day, cx).ml(px(plan.day_gap())).w(px(w)));
        }
        if let Some(w) = plan.sum {
            head = head.child(one(Cell::Total, cx).ml(px(plan.sum_gap())).w(px(w)));
        }
        head.child(one(Cell::Now, cx).ml(px(plan.now_gap())).w(px(plan.now)))
    }

    // ---- a row ---------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        t: &Torrent,
        marks: &Marks,
        amount: u64,
        told: &Told,
        (nth, last): (usize, bool),
        plan: &Plan,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        #[cfg(test)]
        super::DRAWN.set(super::DRAWN.get() + 1);
        let p = look.p;
        let h = t.info_hash.clone();
        let row_h = self.steps.row;
        let el = div()
            .id(SharedString::from(format!("row-{h}")))
            .relative()
            .flex_shrink_0()
            .h(px(row_h))
            .row(0.)
            .pl(px(plan::PAD_L))
            .bg(marks.ground(p))
            .when(last, |s| s.rounded_b(theme::r_in(16., 1.)))
            .when(marks.dim, |s| s.opacity(0.45))
            // From the name on: the pictures stand in a column of their own.
            .when(!last, |s| {
                let line = div().absolute().left(px(plan.name_x())).right_0().bottom_0().h(px(1.));
                s.child(line.bg(p.line.opacity(0.75)))
            })
            // The name stands where its plan says, with the picture before it or without.
            .children(plan.pic.map(|side| face::picture(t, side, self.shelf.art(t), p).mr(px(plan.name_x() - plan::PAD_L - side))))
            .child(self.words(t, marks, amount, told, plan.name, look, window, cx).w(px(plan.name)))
            .child(self.way(t, told, plan, look, nth, window))
            .children(plan.day.map(|w| self.day(t, told, w, look, nth).ml(px(plan.day_gap()))))
            .children(plan.sum.map(|w| total(t, told, w, look).ml(px(plan.sum_gap()))))
            .child(self.now(t, marks, told, plan, look, cx))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .pr(px(plan::PAD_R))
                    .child(div().size(px(plan::TOOL)).middle().child(still_icon("ellipsis", false, 16., p.text_3))),
            );
        self.row_events(self.queue_row(el, t, cx), &h, cx)
    }

    /// The name, and under it the size, the labels and the words.
    #[allow(clippy::too_many_arguments)]
    fn words(
        &self,
        t: &Torrent,
        marks: &Marks,
        amount: u64,
        told: &Told,
        room: f32,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, tips) = (look.p, look.tips);
        let h = &t.info_hash;
        let key = |what: &str| SharedString::from(format!("row-{what}-{h}"));
        // What it moved in the chosen stretch of the chart, beside the name.
        let stretch = (marks.hl && amount > 0).then(|| {
            let what = if t.kind == Kind::Air { L("sent", "ушло") } else { L("received", "пришло") };
            format!("{what} {}", bytes(amount))
        });
        let taken = stretch.as_ref().map_or(0., |s| 8. + 14. + width(window, s, 10.5, FontWeight::NORMAL));
        // Cut in the middle, as in the table: names often differ at the end alone.
        let left = (room - taken).max(0.);
        let whole = width(window, &t.name, NAME, FontWeight::MEDIUM) <= left;
        let cut = (!whole).then(|| self.table.cut_as(window, &t.name, (NAME, FontWeight::MEDIUM), left)).flatten();
        let name = div()
            .row(8.)
            .min_w_0()
            .child(
                div()
                    .id(key("name"))
                    .debug_selector(|| format!("row-name-{}{h}", if whole { "whole-" } else { "" }))
                    .min_w_0()
                    .truncate()
                    .text(NAME, NAME_LINE)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if facts::stands(t) { p.text_2 } else { p.text })
                    .child(cut.unwrap_or_else(|| t.name.clone().into()))
                    .when(!whole && tips, |d| d.tooltip(tip(t.name.clone()))),
            )
            .children(stretch.map(|s| {
                div()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px(px(7.))
                    .rounded(theme::r(5.))
                    .text(10.5, 17.)
                    .text_color(p.k_ink)
                    .bg(p.k)
                    .child(s)
            }));
        div().flex_shrink_0().col().gap(px(1.)).child(name).child(self.second(t, &told.second, room, look, window, cx))
    }

    /// The line under the name. Short of room the labels are counted from the last one («+2»), and the words are cut
    /// last: they are why one looks there.
    fn second(
        &self,
        t: &Torrent,
        second: &Second,
        room: f32,
        look: &Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (p, tips) = (look.p, look.tips);
        let h = &t.info_hash;
        let key = |what: &str| SharedString::from(format!("row-{what}-{h}"));
        // A pixel for the rounding of the layout.
        let w = |s: &str| width(window, s, SECOND, FontWeight::NORMAL) + 1.;
        let size = w(&second.size) + SECOND_GAP;
        let said = second.said.as_ref();
        let shown = said.and_then(|s| s.fitting(room, size, w));
        let sized = shown.is_none_or(|(_, sized)| sized);
        let left = if sized { room - size - shown.map_or(0., |(s, _)| w(s)) } else { 0. };
        let label = |l: &Label| DOT + DOT_GAP + w(l.text()) + SECOND_GAP;
        let (kept, rest) = labels_in(&second.labels, left, label, |n| w(&format!("+{n}")) + SECOND_GAP);
        // A hint says what the row could not, and why one stands (issue #39).
        let short = said.is_some_and(|s| shown.is_none_or(|(on, _)| on != s.forms[0]));
        let hint = match (short, crate::stops::hint(t)) {
            (true, why) => Some([Some(line(t, None)), why].into_iter().flatten().collect::<Vec<_>>().join("\n")),
            (false, why) => why,
        };
        let said = said.zip(shown);
        div()
            .id(key("l"))
            .row(SECOND_GAP)
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text(SECOND, SECOND_LINE)
            .text_color(p.text_3)
            .children(sized.then(|| div().flex_shrink_0().child(second.size.clone())))
            .children(second.labels[..kept].iter().map(|l| {
                let dot = match l {
                    Label::Forced => p.text_2,
                    Label::Category(c) => cat_color(c, p),
                    Label::Tag(_) => p.text_3.opacity(0.75),
                };
                div()
                    .flex_shrink_0()
                    .row(DOT_GAP)
                    .child(div().flex_shrink_0().size(px(DOT)).rounded(theme::r(2.5)).bg(dot))
                    .child(l.text().to_owned())
            }))
            .children((!rest.is_empty()).then(|| {
                let names = second.labels[kept..].iter().map(Label::text).collect::<Vec<_>>().join(", ");
                div().id(key("labels")).flex_shrink_0().child(rest).when(tips, |d| d.tooltip(tip(names)))
            }))
            .children(said.map(|(s, (text, _))| {
                let ink = match s.ink {
                    Ink::Quiet => p.text_3,
                    Ink::Amber => p.amber,
                    Ink::Red => p.red,
                };
                let words = div().min_w_0().truncate().text_color(ink).child(text.to_owned());
                let Some(tab) = s.leads else { return words.into_any_element() };
                // A press leads to where the reason is seen.
                let hash = h.clone();
                let el = words
                    .named(key("health"))
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.select(Some(hash.clone()), cx);
                        this.model.update(cx, |m, cx| m.open_details(Some(hash.clone()), Some(tab), cx));
                    }));
                match (tips, crate::mark::mark(t)) {
                    (true, Some(m)) => el.tooltip(health_mark::words(m)).into_any_element(),
                    (true, None) => {
                        let said = crate::present::tracker_status_tip(t).unwrap_or_default();
                        let press = L("Click to open Trackers", "Щёлкните — откроются «Трекеры»");
                        el.tooltip(tip(format!("{said}\n{press}"))).into_any_element()
                    }
                    _ => el.into_any_element(),
                }
            }))
            // The words of trouble have a hint of their own, and a press.
            .when_some(hint.filter(|_| tips && second.said.as_ref().is_none_or(|s| s.leads.is_none())), |d, s| {
                d.tooltip(tip(s))
            })
    }

    /// The figure and what it goes to, over a thin bar.
    fn way(&self, t: &Torrent, told: &Told, plan: &Plan, look: &Look, nth: usize, window: &Window) -> Stateful<Div> {
        let p = look.p;
        let h = &t.info_hash;
        let (num, sign) = facts::figure(t);
        let (off, bad) = (facts::stands(t), t.state == StateName::Error);
        let ink = match () {
            _ if bad => p.red,
            // A download that gets nothing is as pale as one that stands.
            _ if comes(t) && (off || !facts::moves(t) && !t.state.on_files()) => {
                theme::over(p.down().opacity(0.5), p.bg_2)
            }
            _ if comes(t) => p.down(),
            _ if off => p.text.opacity(0.45),
            _ => p.text.opacity(0.95),
        };
        let taken = width(window, &num, FIGURE, FontWeight::SEMIBOLD) + SIGN_GAP + width(window, &sign, UNIT, FontWeight::MEDIUM);
        // What it goes to says less than how far it is: a narrow bar has the figure alone.
        let goal = facts::goal(t).filter(|s| taken + 8. + width(window, s, UNIT, FontWeight::NORMAL) <= plan.way);
        let grown_to = look.come.map_or(1., |c| c.bar(nth));
        div()
            .id(SharedString::from(format!("row-bar-{h}")))
            .debug_selector(|| format!("row-bar-{h}"))
            .ml(px(plan.way_gap()))
            .w(px(plan.way))
            .flex_shrink_0()
            .col()
            .pb(px(BAR_AIR))
            .when(look.tips, |d| d.tooltip(tip(facts::bar_hint(t, told.at))))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .justify_between()
                    .whitespace_nowrap()
                    .font_features(theme::tnum())
                    .child(
                        div()
                            .debug_selector(|| format!("row-figure-{h}"))
                            .flex()
                            .items_baseline()
                            .text(FIGURE, NAME_LINE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if off { p.text_2 } else { p.text })
                            .child(num)
                            .child(small(sign, p).ml(px(SIGN_GAP))),
                    )
                    .children(goal.map(|s| div().text(UNIT, NAME_LINE).text_color(p.text_3).child(s))),
            )
            .child(
                meters::thin(facts::filled(t) * grown_to, BAR, ink, p.text.opacity(0.1)).w_full().mt(px(BAR_AIR)),
            )
    }

    /// The last day (or half an hour) as columns, on the line of the bar.
    fn day(&self, t: &Torrent, told: &Told, w: f32, look: &Look, nth: usize) -> Stateful<Div> {
        let p = look.p;
        let h = &t.info_hash;
        let on = if facts::stands(t) { p.text.opacity(0.35) } else { p.text_2 };
        let last = facts::moves(t).then(|| if comes(t) { p.down() } else { p.k });
        let heights = match look.come {
            Some(c) => told.columns.iter().enumerate().map(|(i, v)| v * c.column(nth, i)).collect(),
            None => told.columns.clone(),
        };
        div()
            .id(SharedString::from(format!("row-day-{h}")))
            .debug_selector(|| format!("row-day-{h}"))
            .w(px(w))
            .flex_shrink_0()
            // As high as the figure with its bar: the columns stand on the line the bar lies on.
            .h(theme::fs(NAME_LINE) + px(2. * BAR_AIR + BAR))
            .col()
            .justify_end()
            .pb(px(BAR_AIR))
            .when_some(told.day_hint.clone().filter(|_| look.tips), |d, s| d.tooltip(tip(s)))
            .child(meters::day(heights, on, p.text.opacity(0.12), last).w_full().h(px(DAY_H)))
    }

    /// The right end: how fast it moves, a word, or the way to mend it. Under the pointer the row's buttons come
    /// there.
    fn now(&self, t: &Torrent, marks: &Marks, told: &Told, plan: &Plan, look: &Look, cx: &mut Context<Self>) -> Div {
        let p = look.p;
        let h = &t.info_hash;
        let text = told.now.text().to_owned();
        let inside = match &told.now {
            Now::Fix => button(SharedString::from(format!("row-fix-{h}")), Variant::Ghost, true, None, text, p)
                .debug_selector(|| format!("row-fix-{h}"))
                .tab_stop(marks.selected)
                .when(look.tips, |d| {
                    d.tooltip(tip(L("What is wrong and what mends it", "Что не так и чем это починить")))
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.model.update(cx, |m, cx| m.open_fixes(true, cx));
                }))
                .into_any_element(),
            Now::Speed(_) => {
                let (tint, ink) = if comes(t) { (p.down(), p.down_text()) } else { (p.k, p.k_text()) };
                div()
                    .flex_shrink_0()
                    .px(px(PILL_PAD))
                    // Its words end on the line of the others.
                    .mr(px(-PILL_PAD))
                    .rounded(theme::r(7.))
                    .bg(tint.opacity(if p.dark { 0.13 } else { 0.12 }))
                    .text(SPEED, 24.)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink)
                    .child(text)
                    .into_any_element()
            }
            Now::Word(_) => div().min_w_0().truncate().text(TEXT, NAME_LINE).text_color(p.text_2).child(text).into_any_element(),
        };
        div()
            .debug_selector(|| format!("row-speed-{h}"))
            .ml(px(plan.now_gap()))
            .w(px(plan.now))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_end()
            .whitespace_nowrap()
            .font_features(theme::tnum())
            .child(inside)
    }

    /// The buttons that come under the pointer in the place of the last column: pause or resume, play what can be
    /// played, the folder. The menu's stands at the row's end all the time (`row_more`).
    pub(super) fn row_tools(&self, t: &Torrent, stop: bool, p: &Palette, cx: &mut Context<Self>) -> Div {
        let h = &t.info_hash;
        let (hp, hv, hf) = (h.clone(), h.clone(), h.clone());
        let go = if starts(t) { glyph::PLAY } else { glyph::PAUSE };
        div()
            .row(2.)
            .children((!rests(t)).then(|| {
                self.row_tool("pause", go, pause_label(t), t, stop, p).on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.select(Some(hp.clone()), cx);
                    if let Some(t) = this.model.read(cx).torrent(&hp).cloned() {
                        this.toggle_pause(&t, cx);
                    }
                }))
            }))
            .children(playable(t).then(|| {
                let title = L("Play in your player", "Смотреть в плеере");
                self.row_tool("play", glyph::PLAYER, title, t, stop, p).on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.select(Some(hv.clone()), cx);
                    this.run_row(RowAct::Play, &hv, cx);
                }))
            }))
            .child(
                self.row_tool("folder", glyph::FOLDER_OPEN, L("Open folder", "Открыть папку"), t, stop, p).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.select(Some(hf.clone()), cx);
                        if let Some(t) = this.model.read(cx).torrent(&hf).cloned() {
                            this.reveal(&t, cx);
                        }
                    }),
                ),
            )
    }

    /// The «⋯» of the row under the pointer, over the drawn one.
    pub(super) fn row_more(&self, t: &Torrent, stop: bool, p: &Palette, cx: &mut Context<Self>) -> Stateful<Div> {
        let hash = t.info_hash.clone();
        self.row_tool("more", glyph::MORE, L("More", "Ещё"), t, stop, p).text_color(p.text).on_click(cx.listener(
            move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                cx.stop_propagation();
                // A second click on «⋯» closes the menu it opened.
                if crate::views::popup::pressed_again(ev, window, cx) {
                    return;
                }
                this.select(Some(hash.clone()), cx);
                let at = ev.position();
                let at = gpui_kit::point(at.x, at.y + px(8.));
                this.open_row_menu(hash.clone(), at, window, cx);
            },
        ))
    }

    fn row_tool(&self, what: &str, g: char, title: &'static str, t: &Torrent, stop: bool, p: &Palette) -> Stateful<Div> {
        let id = SharedString::from(format!("row-{what}-{}", t.info_hash));
        let name = id.to_string();
        quiet_icon(id, g, p)
            .debug_selector(move || name)
            .size(px(plan::TOOL))
            .text_color(p.text)
            .tab_stop(stop)
            .when(!self.menu_open(), |d| d.tooltip(tip(title)))
    }

    // ---- what moves by itself, once --------------------------------------------------------------

    /// The bars grow and the columns rise when the window first shows the list, and never again.
    fn come(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Come> {
        let began = *self.came.get_or_insert_with(Instant::now);
        if cx.reduce_motion() {
            return None;
        }
        let come = Come(began.elapsed());
        (come.0 < motion::d(Come::ALL)).then(|| {
            window.request_animation_frame();
            come
        })
    }

    /// How far each row in sight is from its place, while the rows go to where another order puts them. Only an order
    /// that was asked for moves them so: the speeds change it all the time.
    fn travel(&mut self, first: usize, rows: &[&Torrent], window: &mut Window, cx: &mut Context<Self>) -> Vec<f32> {
        let Some(t) = &self.travel else { return Vec::new() };
        let gone = t.at.elapsed().as_secs_f32() / motion::d(Travel::TAKES).as_secs_f32();
        if gone >= 1. || cx.reduce_motion() {
            self.travel = None;
            return Vec::new();
        }
        window.request_animation_frame();
        let left = 1. - motion::ease_out(gone);
        let from = |(k, row): (usize, &&Torrent)| {
            let was = t.was.iter().find(|w| w.0 == row.info_hash)?.1;
            // One from far away comes the last of its way: all of it left the top of a long list empty meanwhile.
            let away = (was as f32 - (first + k) as f32).clamp(-Travel::FAR, Travel::FAR);
            Some(away * self.steps.row * left)
        };
        rows.iter().enumerate().map(|x| from(x).unwrap_or(0.)).collect()
    }

    /// The list `was` is about to stand in another order: from there its rows set off.
    pub(super) fn set_off(&mut self, was: &[String], now: &[&Torrent]) {
        // Only what comes into sight, with some around it: a long list is not gone through for the rest.
        let (seen, high) = (self.scroll.bounds().size.height.as_f32(), self.steps.row.max(1.));
        let first = (-self.scroll.offset().y.as_f32() / high).max(0.) as usize;
        let rows = now.iter().skip(first.saturating_sub(8)).take((seen / high) as usize + 20);
        let wanted: HashSet<&str> = rows.map(|t| t.info_hash.as_str()).collect();
        let was = was.iter().enumerate().filter(|(_, h)| wanted.contains(h.as_str())).map(|(i, h)| (h.clone(), i));
        self.travel = Some(Travel { at: Instant::now(), was: was.collect() });
    }
}

/// What a row says, worked out once a frame.
struct Told {
    second: Second,
    now: Now,
    total: Option<(String, String)>,
    total_hint: Option<String>,
    columns: Vec<f32>,
    day_hint: Option<String>,
    /// Now, in unix seconds.
    at: u64,
}

/// What every row of a frame is drawn with.
struct Look<'a> {
    p: &'a Palette,
    /// A menu opens under the pointer, right on the row: a row's hint would cover it.
    tips: bool,
    come: Option<Come>,
    holds: Holds,
}

/// The widest things of the list so far, which `list` it is.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Needs {
    list: u64,
    name: f32,
    now: f32,
}

/// So long ago the list was first shown.
#[derive(Clone, Copy)]
struct Come(Duration);

impl Come {
    const BAR: f32 = 0.5;
    const COLUMN: f32 = 0.35;
    /// The last of a dozen rows is there by then.
    const ALL: Duration = Duration::from_millis(1000);

    fn part(self, waits: f32, takes: f32) -> f32 {
        motion::ease_out((self.0.as_secs_f32() / motion::slow() - waits) / takes)
    }

    /// How much of its length the bar of the row `nth` in sight has.
    fn bar(self, nth: usize) -> f32 {
        self.part(nth.min(14) as f32 * 0.03, Self::BAR)
    }

    fn column(self, nth: usize, i: usize) -> f32 {
        self.part(nth.min(14) as f32 * 0.03 + i as f32 * 0.006, Self::COLUMN)
    }
}

/// The rows on their way to another order.
pub(super) struct Travel {
    at: Instant,
    /// Where each of those in sight stood.
    was: Vec<(String, usize)>,
}

impl Travel {
    const TAKES: Duration = Duration::from_millis(260);
    /// So many rows at the most.
    const FAR: f32 = 2.;
}

/// The letters: of a name, of a figure over its bar and of its sign, of a word and of a speed at the right end, of
/// the line under the name, of a heading; and their lines.
const NAME: f32 = 14.;
const NAME_LINE: f32 = 20.;
const FIGURE: f32 = 14.;
const UNIT: f32 = 12.;
const TEXT: f32 = 13.5;
const SPEED: f32 = 13.;
const SECOND: f32 = 12.5;
const SECOND_LINE: f32 = 17.;
const HEAD: f32 = 12.;
/// Between a figure and its sign, its unit, the arrow of its way.
const SIGN_GAP: f32 = 0.5;
const UNIT_GAP: f32 = 4.;
const WAY_MARK: f32 = 12.;
/// The arrow of the heading the list is sorted by.
const ARROW: f32 = 12.;
const ARROW_GAP: f32 = 3.;
/// The bar, and the air over and under it.
const BAR: f32 = 4.;
const BAR_AIR: f32 = 7.;
const DAY_H: f32 = 24.;
/// Between the things of the second line, the dot of a label and the air after it.
const SECOND_GAP: f32 = 11.;
const DOT: f32 = 7.;
const DOT_GAP: f32 = 6.;
/// The bar is never shorter, the last column never narrower nor wider; «Fix» is so wide.
const WAY_LEAST: f32 = 96.;
const NOW_LEAST: f32 = 88.;
const NOW_MOST: f32 = 150.;
const FIX: f32 = 56.;
const PILL_PAD: f32 = 9.;

/// How high the headings are.
pub(super) fn head_h() -> f32 {
    head_height() + 6.
}

/// A width of words in the design, at the user's text size.
fn grown(w: f32) -> f32 {
    w * theme::fs(16.).as_f32() / 16.
}

fn width(window: &Window, s: &str, size: f32, weight: FontWeight) -> f32 {
    text_width(window, s, theme::fs(size), weight)
}

/// The longest name of the list: only the few with the most letters are measured.
fn longest(f: &Frame, window: &Window) -> f32 {
    let mut names: Vec<(usize, &str)> = f.all.iter().map(|t| (t.name.chars().count(), t.name.as_str())).collect();
    if names.len() > 12 {
        names.select_nth_unstable_by(11, |a, b| b.0.cmp(&a.0));
        names.truncate(12);
    }
    names.iter().map(|(_, s)| width(window, s, NAME, FontWeight::MEDIUM).ceil()).fold(0., f32::max)
}

/// How many of `labels` stand in `room`, and what is said of the rest.
fn labels_in(labels: &[Label], room: f32, w: impl Fn(&Label) -> f32, more: impl Fn(usize) -> f32) -> (usize, String) {
    let n = labels.len();
    let wide: Vec<f32> = labels.iter().map(w).collect();
    // One more is written out rather than counted.
    let most = if n == LABELS + 1 { n } else { n.min(LABELS) };
    let kept = (0..=most).rev().find(|&k| {
        let rest = if k < n { more(n - k) } else { 0. };
        wide[..k].iter().sum::<f32>() + rest <= room
    });
    match kept {
        Some(k) if k == n => (n, String::new()),
        // A number alone says nothing, and the words need the room.
        Some(0) | None => (0, String::new()),
        Some(k) => (k, format!("+{}", n - k)),
    }
}

/// So many labels are written out; the rest are counted.
const LABELS: usize = 3;

/// A unit or a sign beside its figure.
fn small(s: String, p: &Palette) -> Div {
    div().text(UNIT, NAME_LINE).font_weight(FontWeight::MEDIUM).text_color(p.text_3).child(s)
}

/// What it moved in all, with the arrow of its way in a list of both ways.
fn total(t: &Torrent, told: &Told, w: f32, look: &Look) -> Stateful<Div> {
    let p = look.p;
    let h = &t.info_hash;
    let ink = if facts::stands(t) { p.text_2 } else { p.text };
    let inside = told.total.clone().map(|(num, unit)| {
        let way = if comes(t) { "arrow-down" } else { "arrow-up" };
        div()
            .row(3.)
            .children((look.holds == Holds::Both).then(|| still_icon(way, false, WAY_MARK, p.text_3)))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .text(TEXT, NAME_LINE)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink)
                    .child(num)
                    .child(small(unit, p).ml(px(UNIT_GAP))),
            )
    });
    div()
        .id(SharedString::from(format!("row-total-{h}")))
        .debug_selector(|| format!("row-total-{h}"))
        .w(px(w))
        .flex_shrink_0()
        .flex()
        .justify_end()
        .whitespace_nowrap()
        .font_features(theme::tnum())
        .children(inside)
        .when_some(told.total_hint.clone().filter(|_| look.tips), |d, s| d.tooltip(tip(s)))
}

/// An icon that is part of a row's drawing, solid where it is `filled`: it does not answer the pointer, or the list
/// would be drawn anew for every one that is passed.
pub(super) fn still_icon(name: &str, filled: bool, size: f32, ink: Hsla) -> gpui_kit::Svg {
    gpui_kit::svg().path(theme::icon_path(name, filled)).size(px(size)).flex_shrink_0().text_color(ink)
}

/// What the bar of a torrent says in words, in the table too.
pub(super) fn bar_words(t: &Torrent) -> String {
    if bar::whole(t) && t.state != StateName::Error {
        crate::miles::title(t, crate::model::unix_now())
    } else {
        progress_title(t)
    }
}

/// How much of a download is here, or what its check or its error says.
fn progress_title(t: &Torrent) -> String {
    // A check is no share of the pieces here: its line says how far it is, or why it waits.
    if t.state.on_files() || share_unknown(t) {
        return line(t, None);
    }
    let share = percent(share_of(t).0);
    Lf!("{share} of it is here", "Скачано {share}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_that_find_no_room_are_counted() {
        let of = |n: usize, room: f32| {
            let labels: Vec<Label> = (0..n).map(|i| Label::Tag(format!("{i}"))).collect();
            labels_in(&labels, room, |_| 40., |_| 20.)
        };
        assert_eq!(of(2, 400.), (2, String::new()));
        assert_eq!(of(4, 400.), (4, String::new()), "no «+1» in the room of a label");
        assert_eq!(of(6, 400.), (3, "+3".into()));
        assert_eq!(of(6, 105.), (2, "+4".into()));
        assert_eq!(of(3, 30.), (0, String::new()), "a number alone says nothing");
        assert_eq!(of(3, 10.), (0, String::new()));
        assert_eq!(of(0, -5.), (0, String::new()));
    }

    #[test]
    fn every_order_of_the_list_is_marked_on_the_heading_it_is_of() {
        use Holds::*;
        for (holds, scope) in [(Seeds, Some(Kind::Air)), (Downloads, Some(Kind::Intake)), (Both, Some(Kind::Intake)), (Both, None)] {
            for c in [Cell::Name, Cell::Way, Cell::Day, Cell::Total, Cell::Now] {
                if let Some(key) = c.key(holds, scope) {
                    let on = [Cell::Name, Cell::Way, Cell::Day, Cell::Total, Cell::Now].map(|x| x.marked(holds, scope, key));
                    assert_eq!(on.iter().filter(|x| **x).count(), 1, "{holds:?} {c:?}");
                    assert!(c.marked(holds, scope, key));
                }
            }
        }
        // The menu's «by amount shared» and «by progress» are seen in the bars; the state has no column.
        assert!(Cell::Way.marked(Both, None, SortKey::Ratio) && Cell::Way.marked(Seeds, None, SortKey::Progress));
        assert!(!Cell::Now.marked(Seeds, None, SortKey::State));
    }

    #[test]
    fn the_first_look_ends() {
        let end = Come(Come::ALL);
        for nth in [0, 5, 40] {
            assert_eq!((end.bar(nth), end.column(nth, 23)), (1., 1.));
        }
        let begun = Come(Duration::from_millis(60));
        assert!(begun.bar(0) > 0. && begun.bar(0) < 1. && begun.bar(9) == 0.);
    }
}
