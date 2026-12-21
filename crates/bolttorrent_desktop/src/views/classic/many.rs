//! Classic's details pane while several rows are picked: what they come to together (how many of
//! each state, how much of them is here, their speeds and ratio) and what can be done to all of
//! them at once. The other tabs stay the selected torrent's own.

use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, relative,
};

use crate::{
    api::{Kind, Torrent},
    format::{bytes, percent, speed},
    i18n::{L, Lang, lang},
    model::AppModel,
    theme::{self, Palette},
    views::{
        list::{actions as row_actions, menu::RowAct, sort::starts},
        tablo::state_solid,
    },
};

use super::ui::{self, Btn, look_of, tok, two};

/// The picked torrents added up.
#[derive(Debug, Default, PartialEq)]
pub struct Sum {
    pub n: usize,
    pub size: u64,
    pub here: u64,
    pub left: u64,
    pub sent: u64,
    pub received: u64,
    pub down: u64,
    pub up: u64,
    pub peers: u64,
}

impl Sum {
    pub fn of(list: &[&Torrent]) -> Sum {
        let mut s = Sum::default();
        for t in list {
            let done = t.finished || t.kind == Kind::Air;
            let here = if done { t.selected_bytes } else { t.progress_bytes.min(t.selected_bytes) };
            s.n += 1;
            s.size += t.selected_bytes;
            s.here += here;
            s.left += t.selected_bytes - here;
            s.sent += t.uploaded_bytes;
            s.received += t.downloaded_bytes;
            s.down += t.down_bps;
            s.up += t.up_bps;
            s.peers += u64::from(t.peers_connected);
        }
        s
    }

    /// What was given away for each byte of them.
    pub fn ratio(&self) -> f64 {
        if self.size == 0 {
            0.
        } else {
            self.sent as f64 / self.size as f64
        }
    }
}

/// The states of the picked ones with their counts, the commonest first.
fn states<'a>(list: &[&'a Torrent], p: &Palette) -> Vec<(&'a Torrent, &'static str, usize)> {
    let mut out: Vec<(&Torrent, &'static str, usize)> = Vec::new();
    for t in list {
        let word = look_of(t, p).word;
        match out.iter_mut().find(|x| x.1 == word) {
            Some(x) => x.2 += 1,
            None => out.push((t, word, 1)),
        }
    }
    out.sort_by_key(|x| std::cmp::Reverse(x.2));
    out
}

/// The pane's content for the picked torrents, in a pane `width` px wide.
pub fn render<V: 'static>(
    model: &Entity<AppModel>,
    list: &[&Torrent],
    width: f32,
    p: &Palette,
    cx: &mut Context<V>,
) -> AnyElement {
    let s = Sum::of(list);
    let share = if s.size == 0 { 0. } else { s.here as f64 / s.size as f64 };
    let title = match lang() {
        Lang::En => format!("{} torrents selected", s.n),
        Lang::Ru => format!("Выбрано раздач: {}", s.n),
        Lang::PtBr if s.n == 1 => "1 torrent selecionado".to_owned(),
        Lang::PtBr => format!("{} torrents selecionados", s.n),
    };
    let mut chips = div().flex().flex_wrap().gap(px(6.));
    for (t, word, n) in states(list, p) {
        let lk = look_of(t, p);
        chips = chips.child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .h(px(24.))
                .px(px(8.))
                .rounded(theme::r(6.))
                .bg(lk.color.opacity(if p.dark { 0.14 } else { 0.1 }))
                .text_size(theme::fs(12.))
                .text_color(p.text)
                .child(theme::svg_icon_as(lk.icon, 12., lk.color, state_solid(t.state)))
                .child(word)
                .child(div().text_color(p.text_2).child(n.to_string())),
        );
    }

    // One button does one thing to all of them; what would change nothing is asleep.
    let button = |id: &'static str, icon: &'static str, label: &str, act: RowAct, on: bool, cx: &mut Context<V>| {
        let m = model.clone();
        ui::tool_button(id, Btn::Outline, icon, Some(label), on, p)
            .debug_selector(move || id.to_owned())
            .when(on, |b| {
                b.on_click(cx.listener(move |_, _, _, cx| row_actions::run(&m, act, None, cx)))
            })
    };
    let can_start = list.iter().any(|t| starts(t));
    let can_pause = list.iter().any(|t| !starts(t));
    let buttons = div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .child(button("cl-many-start", "play", L("Start", "Старт"), RowAct::Resume, can_start, cx))
        .child(button("cl-many-pause", "pause", L("Pause", "Пауза"), RowAct::Pause, can_pause, cx))
        .child(button(
            "cl-many-edit",
            "square-pen",
            L("Category, tags, limits…", "Категория, метки, пределы…"),
            RowAct::Edit,
            true,
            cx,
        ))
        .child(button(
            "cl-many-check",
            "file-check",
            L("Check files", "Проверить файлы"),
            RowAct::Check,
            true,
            cx,
        ))
        .child(button(
            "cl-many-magnets",
            "magnet",
            L("Copy magnet links", "Скопировать magnet-ссылки"),
            RowAct::CopyMagnet,
            true,
            cx,
        ))
        .child(button(
            "cl-many-remove",
            "trash",
            L("Remove…", "Удалить…"),
            RowAct::Remove,
            true,
            cx,
        ));

    let facts = [
        (L("Size", "Размер"), bytes(s.size)),
        (L("Left to download", "Осталось скачать"), if s.left > 0 { bytes(s.left) } else { "—".into() }),
        (L("Connections", "Соединения"), s.peers.to_string()),
        (L("Received", "Принято"), bytes(s.received)),
        (L("Sent", "Отдано"), bytes(s.sent)),
        (L("Ratio", "Рейтинг"), two(s.ratio())),
        (L("Download", "Приём"), speed(s.down)),
        (L("Upload", "Отдача"), speed(s.up)),
    ];
    let cols = if width >= 860. * ui::text_scale() {
        4
    } else if width >= 440. * ui::text_scale() {
        2
    } else {
        1
    };
    let mut grid = div().flex().gap(px(26.));
    for col in 0..cols {
        let mut c = div().flex_1().min_w_0().flex().flex_col();
        for (name, value) in facts.iter().skip(col).step_by(cols) {
            c = c.child(fact(name, value, p));
        }
        grid = grid.child(c);
    }

    div()
        .id("cl-many")
        .debug_selector(|| "cl-many".to_owned())
        .size_full()
        .overflow_y_scroll()
        .child(
            div()
                .px(px(16.))
                .py(px(14.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x(px(14.))
                        .gap_y(px(8.))
                        .child(
                            div()
                                .text_size(theme::fs(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(title),
                        )
                        .child(chips),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .flex_1()
                                .h(px(8.))
                                .rounded_full()
                                .bg(tok(p).track)
                                .child(
                                    div()
                                        .h_full()
                                        .rounded_full()
                                        .w(relative(share as f32))
                                        .bg(if share >= 1. { p.green } else { p.blue }),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_features(theme::tnum())
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text)
                                .child(percent(share)),
                        ),
                )
                .child(grid)
                .child(buttons),
        )
        .into_any_element()
}

fn fact(name: &str, value: &str, p: &Palette) -> Div {
    div()
        .flex()
        .justify_between()
        .gap(px(10.))
        .py(px(4.))
        .border_b_1()
        .border_color(p.line)
        .child(div().flex_shrink_0().text_color(p.text_3).child(name.to_owned()))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .font_features(theme::tnum())
                .text_color(p.text)
                .child(value.to_owned()),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::StateName, views::list::sort::tests::torrent};

    #[test]
    fn the_picked_add_up() {
        let mut a = torrent("a", Kind::Intake, StateName::Downloading);
        (a.selected_bytes, a.progress_bytes, a.uploaded_bytes) = (1000, 400, 100);
        let mut b = torrent("b", Kind::Intake, StateName::Done);
        (b.selected_bytes, b.uploaded_bytes, b.finished) = (1000, 900, true);
        let s = Sum::of(&[&a, &b]);
        assert_eq!((s.n, s.size, s.here, s.left, s.sent), (2, 2000, 1400, 600, 1000));
        assert_eq!(s.ratio(), 0.5);
        assert_eq!(Sum::default().ratio(), 0.);
    }
}
