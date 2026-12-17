//! The table view (`Table` and `columns` of List.tsx): one dense line per torrent, the columns of
//! the tab, a header that sorts by its column (always descending, as there).

use std::collections::HashSet;

use gpui_kit::{
    AnyElement, Context, DefiniteLength, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::{
    api::{Kind, StateName, Torrent},
    format::{bytes, duration, percent, ratio, speed, when},
    i18n::{L, Lang, lang},
    model::SortKey,
    present::{content_glyph, copies, state_word, tone},
    theme::{self, Palette, glyph},
    views::{
        health_mark::{SIDE, sign},
        tablo::anim,
    },
};

use super::{
    Frame, ListView,
    sort::share_of,
    ui::{icon, mix_over, text_width, tip, tone_bar, tone_text},
};

/// What a column shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    State,
    Size,
    Sent,
    Copies,
    Upload,
    Peers,
    Added,
    Done,
    Download,
    Left,
    Shared,
}

#[derive(Clone)]
struct Col {
    key: Key,
    label: &'static str,
    sort: Option<SortKey>,
    /// `.tt-wide`: a little wider than the plain ones.
    wide: bool,
    /// When the table is short of room: 1 goes first, then 2…; 0 always stays.
    gives_way: u8,
}

const NAME_W: f32 = 0.27;
const STATE_W: f32 = 0.14;
const WIDE_W: f32 = 0.10;
/// The name column keeps at least this much; below it a column gives way.
const NAME_MIN: f32 = 150.;

fn col(key: Key, label: &'static str, sort: Option<SortKey>, gives_way: u8) -> Col {
    Col {
        key,
        label,
        sort,
        wide: false,
        gives_way,
    }
}

/// The columns of a tab. Beside the details column or in a narrow window the least needed
/// ones step aside whole: when added, then the peers and the totals; the state, the copies or
/// the share done and the speed always stay.
fn columns(kind: Kind) -> Vec<Col> {
    match kind {
        Kind::Air => vec![
            col(Key::State, L("State", "Состояние"), Some(SortKey::State), 0),
            col(Key::Size, L("Size", "Размер"), Some(SortKey::Size), 4),
            col(Key::Sent, L("Sent", "Отдано"), None, 3),
            col(Key::Copies, L("Copies", "Копии"), Some(SortKey::Ratio), 0),
            col(Key::Upload, L("Upload", "Отдача"), Some(SortKey::Speed), 0),
            col(Key::Peers, L("Peers", "Пиры"), None, 2),
            col(Key::Added, L("Added", "Добавлено"), Some(SortKey::Added), 1),
        ],
        Kind::Intake => vec![
            col(Key::State, L("State", "Состояние"), Some(SortKey::State), 0),
            col(Key::Size, L("Size", "Размер"), Some(SortKey::Size), 6),
            col(Key::Done, L("Done", "Готово"), Some(SortKey::Progress), 0),
            col(
                Key::Download,
                L("Download", "Приём"),
                Some(SortKey::Speed),
                0,
            ),
            col(Key::Upload, L("Upload", "Отдача"), None, 3),
            col(Key::Left, L("Left", "Осталось"), None, 5),
            col(Key::Peers, L("Peers", "Пиры"), None, 4),
            Col {
                wide: true,
                ..col(Key::Shared, L("Shared", "Роздано"), Some(SortKey::Ratio), 2)
            },
            col(Key::Added, L("Added", "Добавлено"), Some(SortKey::Added), 1),
        ],
    }
}

/// The widest value a column of `key` shows, with figures as zeros (the widest in Inter).
fn widest(key: Key) -> String {
    match key {
        Key::State => String::new(),
        Key::Size | Key::Sent => bytes(99 * 1024 * 1024 * 1024 + 1024 * 1024 * 900),
        Key::Copies => ratio(0.05),
        Key::Upload | Key::Download => speed(99 * 1024 * 1024 + 1024 * 900),
        Key::Peers => "999".to_owned(),
        Key::Added => match lang() {
            Lang::En => "29 Nov".to_owned(),
            Lang::Ru => "29 ноя".to_owned(),
        },
        Key::Done => percent(0.99),
        Key::Left => duration(23 * 3600 + 59 * 60),
        Key::Shared => format!("{} / {}", ratio(9.9), ratio(9.9)),
    }
    .chars()
    .map(|c| if c.is_ascii_digit() { '0' } else { c })
    .collect()
}

/// The columns that fit a table `table_w` px wide (their indexes in `cols`), their widths and
/// the name's. Each takes its share of the table (`widths`) but never less than its least
/// (`mins`: its heading or its widest value); when the name would be left less than
/// `NAME_MIN`, the column that gives way first goes, whole, and the rest share its room.
fn fit_columns(cols: &[Col], mins: &[f32], table_w: f32) -> (Vec<usize>, Vec<f32>, f32) {
    let mut keep: Vec<usize> = (0..cols.len()).collect();
    loop {
        let kept: Vec<Col> = keep.iter().map(|&i| cols[i].clone()).collect();
        let ws: Vec<f32> = keep
            .iter()
            .zip(widths(&kept))
            .map(|(&i, share)| (share * table_w).max(mins[i]))
            .collect();
        let name = table_w - ws.iter().sum::<f32>();
        let next = keep
            .iter()
            .enumerate()
            .filter(|(_, i)| cols[**i].gives_way > 0)
            .min_by_key(|(_, i)| cols[**i].gives_way)
            .map(|(at, _)| at);
        match next {
            Some(at) if table_w > 0. && name < NAME_MIN => {
                keep.remove(at);
            }
            _ => return (keep, ws, name),
        }
    }
}

/// The widths of `table-layout: fixed`: the name, state and wide columns have theirs, the
/// others share what is left.
fn widths(cols: &[Col]) -> Vec<f32> {
    let fixed: f32 = cols
        .iter()
        .map(|c| match (c.key, c.wide) {
            (Key::State, _) => STATE_W,
            (_, true) => WIDE_W,
            _ => 0.0,
        })
        .sum();
    let plain = cols
        .iter()
        .filter(|c| c.key != Key::State && !c.wide)
        .count()
        .max(1) as f32;
    let rest = (1.0 - NAME_W - fixed) / plain;
    cols.iter()
        .map(|c| match (c.key, c.wide) {
            (Key::State, _) => STATE_W,
            (_, true) => WIDE_W,
            _ => rest,
        })
        .collect()
}

fn dash_or(n: u32) -> String {
    if n > 0 {
        n.to_string()
    } else {
        "—".to_owned()
    }
}

fn cell_text(key: Key, t: &Torrent, q: Option<u32>, now: u64) -> String {
    match key {
        Key::State => match q {
            Some(q) if t.state == StateName::Queued && q > 0 => match lang() {
                Lang::En => format!("queued #{q}"),
                Lang::Ru => format!("в очереди, {q}-я"),
            },
            _ => state_word(t).to_owned(),
        },
        Key::Size => bytes(if t.kind == Kind::Intake {
            t.selected_bytes
        } else {
            t.total_bytes
        }),
        Key::Sent => bytes(t.uploaded_bytes),
        Key::Copies => ratio(copies(t)),
        Key::Upload => speed(t.up_bps),
        Key::Peers => dash_or(t.peers_connected),
        Key::Added => when(t.added_unix, now),
        Key::Done => percent(share_of(t).0),
        Key::Download => speed(t.down_bps),
        Key::Left => match t.eta_secs {
            Some(s) if t.down_bps > 0 => crate::format::eta(s),
            _ => "—".to_owned(),
        },
        Key::Shared => {
            if t.finished {
                let mut s = ratio(copies(t));
                if let Some(l) = t.ratio_limit {
                    s.push_str(" / ");
                    s.push_str(&ratio(l as f64));
                }
                s
            } else {
                "—".to_owned()
            }
        }
    }
}

impl ListView {
    #[allow(clippy::too_many_arguments)]
    fn head_cell(
        &self,
        label: &'static str,
        key: Option<SortKey>,
        current: SortKey,
        width: DefiniteLength,
        right: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = key == Some(current);
        let (hover, press) = (p.text, p.raise_2);
        let inner = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(8.))
            .py(px(6.))
            .when(right, |s| s.justify_end())
            .text_size(theme::fs(12.))
            .line_height(theme::fs(15.6))
            .font_weight(FontWeight::SEMIBOLD)
            .whitespace_nowrap()
            .text_color(if on { p.text } else { p.text_3 })
            // The columns fit their headings (`fit_columns`); should one still be short, its
            // heading ends in "…" rather than losing its first letters.
            .child(div().min_w_0().truncate().child(label))
            .when(on, |s| {
                s.child(icon(glyph::CHEVRON_DOWN, 12.).flex_shrink_0())
            });
        let cell = div().w(width).flex_shrink_0().overflow_hidden();
        match key {
            Some(k) => cell
                .child(
                    inner
                        .id(SharedString::from(format!("th-{k:?}")))
                        .cursor_pointer()
                        .hover(move |s| s.text_color(hover))
                        .active(move |s| s.text_color(hover).bg(press))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.model.update(cx, |m, cx| m.set_sort(k, cx))
                        })),
                )
                .into_any_element(),
            None => cell.child(inner).into_any_element(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_table(
        &self,
        f: &Frame,
        picked: &HashSet<&str>,
        ring: bool,
        extra: Option<AnyElement>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The columns that fit the table and their widths: each at least as wide as its heading
        // (with room for the sort mark) and its widest value; the states as the rows have them.
        let all = columns(f.mode);
        let shown = super::viewport::Rows::new(&self.scroll, f.rows.len(), 34., window);
        let mut states: Vec<String> = f.rows[shown.range.clone()].iter()
            .map(|t| cell_text(Key::State, t, f.queue.get(&t.info_hash).copied(), f.now))
            .collect();
        states.sort();
        states.dedup();
        // The health mark stands before the state, where any row has one.
        let marked = f.rows[shown.range.clone()].iter().any(|t| crate::mark::mark(t).is_some());
        let mins: Vec<f32> = all
            .iter()
            .map(|c| {
                let head = text_width(window, c.label, theme::fs(12.), FontWeight::SEMIBOLD)
                    + if c.sort.is_some() { 4. + 12. } else { 0. };
                let value = if c.key == Key::State {
                    states
                        .iter()
                        .map(|s| {
                            14. + 2. + text_width(window, s, theme::fs(11.5), FontWeight::SEMIBOLD)
                        })
                        .fold(0., f32::max)
                        + if marked { SIDE + 6. } else { 0. }
                } else if c.key == Key::Done {
                    36. + 6.
                        + text_width(window, &widest(c.key), theme::fs(12.), FontWeight::NORMAL)
                } else {
                    text_width(window, &widest(c.key), theme::fs(13.), FontWeight::NORMAL)
                };
                // The cell's padding, and a pixel for the rounding of the layout.
                head.max(value) + 16. + 1.
            })
            .collect();
        let table_w = self.list_width(window, cx) - 2.;
        let (keep, ws, name_w) = fit_columns(&all, &mins, table_w);
        let cols: Vec<&Col> = keep.iter().map(|&i| &all[i]).collect();

        let mut head = div()
            .flex()
            .flex_shrink_0()
            .bg(p.bg_2)
            .rounded_t(theme::r_in(16., 1.))
            .border_b_1()
            .border_color(p.line_2)
            .child(self.head_cell(
                L("Name", "Название"),
                Some(SortKey::Name),
                f.sort,
                px(name_w).into(),
                false,
                p,
                cx,
            ));
        for (c, w) in cols.iter().zip(&ws) {
            head = head.child(self.head_cell(
                c.label,
                c.sort,
                f.sort,
                px(*w).into(),
                c.key != Key::State,
                p,
                cx,
            ));
        }

        let mut body = div()
            .id("list-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col();
        // The name column's room for the text: its width less the padding, the tone bar's air
        // and the type icon (a picked line's tick takes a little more).
        let name_room = name_w - 14. - 8. - 13. - 8.;
        let n_rows = f.rows.len();
        body = body.children(shown.before());
        for i in shown.range.clone() {
            let t = f.rows[i];
            // The last line's shade takes the panel's round corners when the list reaches them.
            let last = i + 1 == n_rows;
            let h = t.info_hash.clone();
            let key = |what: &str| SharedString::from(format!("tt-{what}-{h}"));
            let selected = f.selected.as_deref() == Some(h.as_str());
            let pk = picked.contains(h.as_str());
            let tn = tone(t);
            let q = f.queue.get(&h).copied();
            // As the rows': hover fades in briefly, a selection and a pick land at once.
            let hov = anim::fade(
                window,
                cx,
                key("hov"),
                self.hovered.as_ref() == Some(&h),
                false,
            );
            let sel: f32 = if selected { 1. } else { 0. };
            let pkv: f32 = if pk { 1. } else { 0. };
            let shades = [
                (p.raise, hov * (1. - sel.max(pkv))),
                (p.raise_3, sel * (1. - pkv)),
                (mix_over(p.k, p.raise, 0.12), pkv),
            ];
            let room = name_room - if pk { 17. } else { 0. };
            // No hint while a menu is open: it opens on the line, under the pointer.
            let cut = table_w > 0.
                && self.popup.is_none()
                && text_width(window, &t.name, theme::fs(13.), FontWeight::SEMIBOLD) > room;
            let mut line = div()
                .id(SharedString::from(format!("tt-{h}")))
                .relative()
                .flex()
                .flex_shrink_0()
                .h(px(34.))
                .text_size(theme::fs(13.))
                .font_features(theme::tnum())
                .border_b_1()
                .border_color(p.line)
                .children(
                    shades
                        .into_iter()
                        .filter(|(_, v)| *v > 0.001)
                        .map(|(c, v)| {
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                                .when(last, |d| d.rounded_b(theme::r_in(16., 1.)))
                                .bg(c.opacity(v))
                        }),
                )
                .when(ring && selected, |s| {
                    s.child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(2.))
                            .bg(p.k),
                    )
                })
                .child(
                    div()
                        .relative()
                        .w(px(name_w))
                        .flex_shrink_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .pl(px(14.))
                        .pr(px(8.))
                        .overflow_hidden()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(7.))
                                .bottom(px(7.))
                                .w(px(3.))
                                .rounded(theme::r(2.))
                                .bg(tone_bar(p, tn)),
                        )
                        .when(pk, |s| {
                            s.child(icon(glyph::CHECK, 12.).text_color(p.k).mr(px(6.)))
                        })
                        .child(
                            theme::icon(content_glyph(t.content), 16., tone_bar(p, tn)).mr(px(8.)),
                        )
                        .child(
                            div()
                                .id(key("name"))
                                .min_w_0()
                                .truncate()
                                .child(t.name.clone())
                                .when(cut, |d| d.tooltip(tip(t.name.clone()))),
                        ),
                );
            for (c, w) in cols.iter().zip(&ws) {
                let state = c.key == Key::State;
                let done = c.key == Key::Done;
                let txt = cell_text(c.key, t, q, f.now);
                let cell_body: AnyElement = if state {
                    let st_c = tone_text(p, tn);
                    let pill = div()
                        .min_w_0()
                        .max_w_full()
                        .truncate()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(st_c.opacity(0.13))
                        .border_1()
                        .border_color(st_c.opacity(0.24))
                        .text_size(theme::fs(11.5))
                        .line_height(theme::fs(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(st_c)
                        .child(txt);
                    let hk = h.clone();
                    div()
                        .max_w_full()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .children(crate::mark::mark(t).map(|m| {
                            sign(key("health"), m, self.popup.is_none(), selected, p).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.select(Some(hk.clone()), cx);
                                    this.model.update(cx, |x, cx| {
                                        x.open_details(Some(hk.clone()), Some(m.tab()), cx)
                                    });
                                }),
                            )
                        }))
                        .child(pill)
                        .into_any_element()
                } else if done {
                    // The bar shows the latest share as it comes.
                    let frac = share_of(t).0.clamp(0.0, 1.0) as f32;
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .w(px(36.))
                                .h(px(5.))
                                .rounded_full()
                                .bg(p.raise_3)
                                .overflow_hidden()
                                .child(div().h_full().rounded_full().bg(p.k).w(relative(frac))),
                        )
                        .child(
                            div()
                                .text_size(theme::fs(12.))
                                .text_color(p.text)
                                .child(txt),
                        )
                        .into_any_element()
                } else {
                    div().min_w_0().truncate().child(txt).into_any_element()
                };
                line = line.child(
                    div()
                        .w(px(*w))
                        .flex_shrink_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .px(px(8.))
                        .overflow_hidden()
                        .when(!state, |s| s.justify_end())
                        .text_color(if state { tone_text(p, tn) } else { p.text })
                        .child(cell_body),
                );
            }
            body = body.child(self.row_events(line, &h, cx));
        }

        body = body.children(shown.after());
        // Tablo: the same panel as the rows view.
        div()
            .flex_1()
            .min_h_0()
            .rounded(theme::r(16.))
            .bg(p.bg_2)
            .border_1()
            .border_color(p.line)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body.children(extra))
                    .children(crate::views::dialogs::scroll_thumb(&self.scroll, p.line_2)),
            )
            // A line scrolled half under a corner keeps it round.
            .child(crate::views::dialogs::round_corners(
                theme::r(16.),
                1.,
                Some(p.line),
                p.window_bg(),
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_fill_the_table() {
        for kind in [Kind::Air, Kind::Intake] {
            let cols = columns(kind);
            let total: f32 = NAME_W + widths(&cols).iter().sum::<f32>();
            assert!((total - 1.0).abs() < 1e-4, "{kind:?}: {total}");
        }
        assert_eq!(columns(Kind::Air).len(), 7);
        assert_eq!(columns(Kind::Intake).len(), 9);
    }

    #[test]
    fn a_narrow_table_lets_whole_columns_go_in_their_order() {
        let cols = columns(Kind::Air);
        let mins = vec![80.; cols.len()];
        // Wide: every column at its share, the name at its own.
        let (keep, ws, name) = fit_columns(&cols, &mins, 1400.);
        assert_eq!(keep.len(), 7);
        assert!((name - 1400. * NAME_W).abs() < 0.01);
        assert!((ws.iter().sum::<f32>() + name - 1400.).abs() < 0.01);
        // 7 × 80 + 150 = 710: below that the added date goes first, then the peers.
        let (keep, _, name) = fit_columns(&cols, &mins, 709.);
        assert!(!keep.iter().any(|&i| cols[i].key == Key::Added));
        assert!(keep.iter().any(|&i| cols[i].key == Key::Peers));
        assert!(name >= NAME_MIN);
        let (keep, _, _) = fit_columns(&cols, &mins, 620.);
        assert!(!keep.iter().any(|&i| cols[i].key == Key::Peers));
        // The state, the copies and the speed always stay.
        let (keep, _, _) = fit_columns(&cols, &mins, 100.);
        let left: Vec<Key> = keep.iter().map(|&i| cols[i].key).collect();
        assert_eq!(left, [Key::State, Key::Copies, Key::Upload]);
        // Not measured yet: all of them.
        assert_eq!(fit_columns(&cols, &mins, 0.).0.len(), 7);
    }
}
