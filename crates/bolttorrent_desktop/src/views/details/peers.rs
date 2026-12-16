//! The Peers tab (`Peers` of Details.tsx): the full peer table rqbit shows (address, client,
//! TCP/uTP, state, what it has, traffic both ways), sortable, live peers or all of them, a ban
//! per row and "Add peers…".

use crate::theme::KeyStop as _;
use std::cmp::Ordering;

use gpui_kit::{
    AnyElement, Context, Div, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, PeerDetail, StateName, Torrent},
    format::{bytes, percent, speed},
    i18n::L,
    theme::{self, Palette, glyph},
};

use super::{
    DetailsView, l2,
    ui::{self, Variant, button, icon},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerSort {
    Addr,
    Client,
    Progress,
    Down,
    Up,
    Got,
    Sent,
    Country,
    Flags,
    Relevance,
    Contribution,
    Files,
}

/// Column widths at 100 % text (`w` scales them); the table is wider than the drawer and
/// scrolls sideways (Shift+wheel, a touchpad), as in React. A cell cuts what does not fit
/// with "…" rather than running into the next one.
const W_ADDR: f32 = 168.;
const W_CLIENT: f32 = 112.;
const W_HAS: f32 = 52.;
const W_SPEED: f32 = 88.;
const W_TOTAL: f32 = 80.;
const W_ACT: f32 = 34.;
const W_CC: f32 = 58.;
const W_FLAGS: f32 = 100.;
const W_PCT: f32 = 76.;
const W_FILES: f32 = 150.;
const PAD: f32 = 6.;

/// A column's width at the user's text size.
fn w(base: f32) -> f32 {
    base * super::panel::text_scale()
}

fn state_word(s: &str) -> String {
    match s {
        "live" => L("connected", "на связи"),
        "connecting" => L("connecting", "подключается"),
        "queued" => L("queued", "ждёт"),
        "dead" => L("dropped", "отвалился"),
        "not_needed" => L("not needed", "не нужен"),
        other => other,
    }
    .to_owned()
}

/// The peers in the table's order: the chosen column, biggest first for numbers.
pub fn sorted(rows: &[PeerDetail], key: PeerSort, all: bool) -> Vec<PeerDetail> {
    let mut v: Vec<PeerDetail> = rows
        .iter()
        .filter(|p| all || p.state == "live")
        .cloned()
        .collect();
    let num = |p: &PeerDetail| -> f64 {
        match key {
            PeerSort::Progress => -(p.progress.map(|x| x as f64).unwrap_or(-1.)),
            PeerSort::Down => -(p.down_bps as f64),
            PeerSort::Up => -(p.up_bps as f64),
            PeerSort::Got => -(p.downloaded_bytes as f64),
            PeerSort::Sent => -(p.uploaded_bytes as f64),
            PeerSort::Relevance => -(p.relevance.map(|x| x as f64).unwrap_or(-1.)),
            PeerSort::Contribution => -(p.contribution as f64),
            PeerSort::Addr
            | PeerSort::Client
            | PeerSort::Country
            | PeerSort::Flags
            | PeerSort::Files => 0.,
        }
    };
    let text = |p: &PeerDetail| -> String {
        match key {
            PeerSort::Country => p.country.clone().unwrap_or_else(|| "~".to_owned()),
            PeerSort::Flags => p.flags.clone(),
            PeerSort::Files => p.files.join(", ").to_lowercase(),
            _ => String::new(),
        }
    };
    v.sort_by(|a, b| match key {
        PeerSort::Addr => a.addr.to_lowercase().cmp(&b.addr.to_lowercase()),
        PeerSort::Country | PeerSort::Flags | PeerSort::Files => text(a).cmp(&text(b)),
        PeerSort::Client => a
            .client
            .as_deref()
            .unwrap_or("")
            .to_lowercase()
            .cmp(&b.client.as_deref().unwrap_or("").to_lowercase()),
        _ => num(a).partial_cmp(&num(b)).unwrap_or(Ordering::Equal),
    });
    v
}

fn cell(width: f32, right: bool) -> Div {
    div()
        .w(px(width))
        .flex_shrink_0()
        .px(px(PAD))
        .flex()
        .flex_col()
        .when(right, |s| s.items_end())
        .whitespace_nowrap()
        .overflow_hidden()
}

fn sub(text: String, p: &Palette) -> Div {
    div()
        .mt(px(1.))
        .text_size(theme::fs(12.))
        .text_color(p.text_3)
        .child(text)
}

impl DetailsView {
    pub(super) fn render_peers(
        &mut self,
        t: &Torrent,
        window: &Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = div().pt(px(14.)).px(px(16.)).pb(px(20.)).flex().flex_col();
        let Some(rows) = self.peers.clone() else {
            return body
                .child(ui::note(L("Loading peers…", "Загружаем пиров…"), p))
                .into_any_element();
        };
        let live = rows.iter().filter(|x| x.state == "live").count();
        let known = rows.len();
        let all = self.peers_all;
        let h = t.info_hash.clone();
        let head = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .mb(px(10.))
            .text_size(theme::fs(12.))
            // The count gives way ("…") so the link and the button keep inside the drawer.
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_features(theme::tnum())
                    .text_color(p.text_3)
                    .child(l2(
                        format!("{live} connected, {known} known"),
                        format!("на связи {live}, всего известно {known}"),
                    )),
            )
            .child(
                div()
                    .id("dt-peers-all")
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .text_color(p.k)
                    .underline()
                    .cursor_pointer()
                    .key_stop()
                    .child(if all {
                        L("Show connected only", "Только на связи")
                    } else {
                        L("Show all", "Показать всех")
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.peers_all = !this.peers_all;
                        cx.notify();
                    })),
            )
            .child(
                button(
                    "dt-add-peers",
                    Variant::Ghost,
                    true,
                    Some(glyph::ADD_PEER),
                    L("Add peers…", "Добавить пиров…"),
                    false,
                    p,
                )
                .flex_shrink_0()
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.model.update(cx, |m, cx| m.ask_add_peers(Some(h), cx));
                })),
            );
        let shown = sorted(&rows, self.peer_sort, all);
        if shown.is_empty() {
            let text = if matches!(t.state, StateName::Seeding | StateName::Downloading) {
                L(
                    "No one has connected yet. The tracker is sharing our address — peers will come on their own.",
                    "Пока никто не подключился. Трекер раздаёт наш адрес — пиры придут сами.",
                )
            } else {
                L("The torrent isn't running.", "Раздача не запущена.")
            };
            return body.child(head).child(ui::note(text, p)).into_any_element();
        }

        let intake = t.kind == Kind::Intake;
        let sort = self.peer_sort;
        let th = |key: PeerSort, label: &str, width: f32, right: bool, cx: &mut Context<Self>| {
            let on = sort == key;
            cell(width, right).child(
                div()
                    .id(SharedString::from(format!("dt-th-{key:?}")))
                    .max_w_full()
                    .truncate()
                    .cursor_pointer()
                    .text_color(if on { p.text } else { p.text_3 })
                    .child(label.to_owned())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.peer_sort = key;
                        cx.notify();
                    })),
            )
        };
        let speed_key = if intake { PeerSort::Down } else { PeerSort::Up };
        let total_key = if intake {
            PeerSort::Got
        } else {
            PeerSort::Sent
        };
        let countries = rows.iter().any(|x| x.country.is_some());
        let header = div()
            .flex()
            .py(px(6.))
            .border_b_1()
            .border_color(p.line)
            .text_size(theme::fs(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .when(countries, |d| {
                d.child(th(
                    PeerSort::Country,
                    L("Country", "Страна"),
                    w(W_CC),
                    false,
                    cx,
                ))
            })
            .child(th(PeerSort::Addr, L("Address", "Адрес"), w(W_ADDR), false, cx))
            .child(th(
                PeerSort::Client,
                L("Client", "Клиент"),
                w(W_CLIENT),
                false,
                cx,
            ))
            .child(th(PeerSort::Progress, L("Has", "Есть"), w(W_HAS), true, cx))
            // The cells say ↓ and ↑ on their two lines; the heading only names the column.
            .child(th(speed_key, L("Speed", "Скорость"), w(W_SPEED), true, cx))
            .child(th(total_key, L("Total", "Всего"), w(W_TOTAL), true, cx))
            .child(th(PeerSort::Flags, L("Flags", "Флаги"), w(W_FLAGS), false, cx))
            .child(th(
                PeerSort::Relevance,
                L("Relevance", "Нужность"),
                w(W_PCT),
                true,
                cx,
            ))
            .child(th(
                PeerSort::Contribution,
                L("Contribution", "Наш вклад"),
                w(W_PCT + 14.),
                true,
                cx,
            ))
            .child(th(PeerSort::Files, L("Files", "Файлы"), w(W_FILES), false, cx))
            .child(cell(W_ACT, true));
        let extra_w = w(W_FLAGS + W_PCT * 2. + 14. + W_FILES + if countries { W_CC } else { 0. });

        let mut table = div()
            .w(px(w(W_ADDR + W_CLIENT + W_HAS + W_SPEED + W_TOTAL) + W_ACT + extra_w))
            .flex()
            .flex_col()
            .text_size(theme::fs(12.))
            .line_height(theme::fs(17.))
            .child(header);
        for (i, x) in shown.into_iter().enumerate() {
            table = table.child(self.peer_row(i, x, countries, p, cx));
        }
        let body = body.children(self.peer_menu_layer(window, p, cx));
        body.child(head)
            .child(
                div()
                    .id("dt-peers-wrap")
                    .mx(px(-16.))
                    .px(px(16.))
                    .overflow_x_scroll()
                    // The plain wheel scrolls the drawer, not the table sideways as well.
                    .restrict_scroll_to_axis()
                    .child(table),
            )
            .into_any_element()
    }

    fn peer_row(
        &self,
        i: usize,
        x: PeerDetail,
        countries: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let live = x.state == "live";
        let dash = |v: u64, f: fn(u64) -> String| if v > 0 { f(v) } else { "—".to_owned() };
        let kind = x
            .conn_kind
            .as_deref()
            .map(str::to_uppercase)
            .unwrap_or_default();
        let st = if live {
            String::new()
        } else {
            state_word(&x.state)
        };
        let addr = x.addr.clone();
        let mut first = div().flex().items_center().max_w_full().min_w_0();
        if x.encrypted {
            first = first.child(
                div()
                    .id(SharedString::from(format!("dt-enc-{i}")))
                    .flex_shrink_0()
                    .mr(px(4.))
                    .text_color(p.green)
                    .child(icon(glyph::ENCRYPTED, 12.))
                    .tooltip(ui::tip(L(
                        "Encrypted connection",
                        "Зашифрованное соединение",
                    ))),
            );
        }
        // A long host name is cut with "…": the tooltip has it whole, with the address.
        let addr_tip = match &x.host {
            Some(h) => format!("{h}\n{}", x.addr),
            None => x.addr.clone(),
        };
        first = first.child(
            div()
                .id(SharedString::from(format!("dt-addr-{i}")))
                .min_w_0()
                .truncate()
                .font_family(theme::font_mono())
                .text_size(theme::fs(12.))
                .child(x.host.clone().unwrap_or_else(|| x.addr.clone()))
                .tooltip(ui::tip(addr_tip)),
        );
        let client = match &x.client {
            Some(c) => div()
                .id(SharedString::from(format!("dt-client-{i}")))
                .truncate()
                .child(c.clone())
                .tooltip(ui::tip(c.clone()))
                .into_any_element(),
            None => div().text_color(p.text_3).child("—").into_any_element(),
        };
        let menu_peer = x.clone();
        let pct = |v: Option<f32>| match v {
            Some(v) => super::peer_extra::pct1(f64::from(v)),
            None => "—".to_owned(),
        };
        let files = super::peer_extra::files_text(&x);
        let flags = x.flags.clone();
        let tail = div()
            .flex()
            .child(
                cell(w(W_FLAGS), false).child(
                    div()
                        .id(SharedString::from(format!("dt-flags-{i}")))
                        .font_family(theme::font_mono())
                        .text_color(p.text_2)
                        .child(if flags.is_empty() {
                            "—".to_owned()
                        } else {
                            flags.clone()
                        })
                        .when(!flags.is_empty(), |d| {
                            d.tooltip(ui::tip(super::peer_extra::flags_legend(&flags)))
                        }),
                ),
            )
            .child(
                cell(w(W_PCT), true)
                    .font_features(theme::tnum())
                    .child(pct(x.relevance)),
            )
            .child(
                cell(w(W_PCT + 14.), true)
                    .font_features(theme::tnum())
                    .child(pct((x.uploaded_bytes > 0).then_some(x.contribution))),
            )
            .child(
                cell(w(W_FILES), false).overflow_hidden().child(
                    div()
                        .id(SharedString::from(format!("dt-files-{i}")))
                        .truncate()
                        .child(if files.is_empty() {
                            "—".to_owned()
                        } else {
                            files.clone()
                        })
                        .when(!files.is_empty(), |d| d.tooltip(ui::tip(files.clone()))),
                ),
            );
        div()
            .id(SharedString::from(format!("dt-peer-{i}")))
            .flex()
            .py(px(5.))
            .border_b_1()
            .border_color(p.line)
            .text_color(if live { p.text } else { p.text_3 })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.open_peer_menu(ev.position, &menu_peer, cx)
                }),
            )
            .when(countries, |d| {
                d.child(
                    cell(w(W_CC), false).child(match &x.country {
                        Some(c) => div()
                            .id(SharedString::from(format!("dt-cc-{i}")))
                            .font_family(theme::font_mono())
                            .child(c.clone())
                            .tooltip(ui::tip(super::peer_extra::country_tip(c)))
                            .into_any_element(),
                        None => div().text_color(p.text_3).child("—").into_any_element(),
                    }),
                )
            })
            .child(
                cell(w(W_ADDR), false)
                    .child(first)
                    .child(sub(format!("{kind} {st}").trim().to_owned(), p)),
            )
            .child(cell(w(W_CLIENT), false).overflow_hidden().child(client))
            .child(
                cell(w(W_HAS), true)
                    .font_features(theme::tnum())
                    .child(match x.progress {
                        Some(v) => percent(v as f64),
                        None => "—".to_owned(),
                    }),
            )
            .child(
                cell(w(W_SPEED), true)
                    .font_features(theme::tnum())
                    .child(format!("↓ {}", dash(x.down_bps, speed)))
                    .child(sub(format!("↑ {}", dash(x.up_bps, speed)), p)),
            )
            .child(
                cell(w(W_TOTAL), true)
                    .font_features(theme::tnum())
                    .child(format!("↓ {}", dash(x.downloaded_bytes, bytes)))
                    .child(sub(format!("↑ {}", dash(x.uploaded_bytes, bytes)), p)),
            )
            .child(tail)
            .child(
                // An I2P peer has no IP address to ban.
                cell(W_ACT, true).when(!addr.ends_with(".b32.i2p"), |c| {
                    c.child(
                    ui::icon_button_roomy(
                        SharedString::from(format!("dt-ban-{i}")),
                        glyph::BAN_PEER,
                        false,
                        &l2(format!("Ban {addr}"), format!("Заблокировать {addr}")),
                        5.,
                        p,
                    )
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
                    })),
                )
                }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(addr: &str, state: &str, up: u64) -> PeerDetail {
        PeerDetail {
            addr: addr.into(),
            conn_kind: Some("tcp".into()),
            state: state.into(),
            up_bps: up,
            ..Default::default()
        }
    }

    #[test]
    fn the_new_columns_sort_too() {
        let mut a = peer("1.1.1.1:1", "live", 0);
        a.relevance = Some(0.2);
        a.country = Some("SE".into());
        let mut b = peer("2.2.2.2:2", "live", 0);
        b.relevance = Some(0.9);
        b.country = Some("DE".into());
        let c = peer("3.3.3.3:3", "live", 0);
        let rows = vec![a, b, c];
        let by =
            |k| -> Vec<String> { sorted(&rows, k, true).into_iter().map(|p| p.addr).collect() };
        assert_eq!(
            by(PeerSort::Relevance),
            ["2.2.2.2:2", "1.1.1.1:1", "3.3.3.3:3"]
        );
        // A peer without a country goes last.
        assert_eq!(
            by(PeerSort::Country),
            ["2.2.2.2:2", "1.1.1.1:1", "3.3.3.3:3"]
        );
    }

    #[test]
    fn the_fastest_come_first_and_dead_ones_hide() {
        let rows = vec![
            peer("1.1.1.1:1", "live", 10),
            peer("2.2.2.2:2", "live", 30),
            peer("3.3.3.3:3", "dead", 99),
        ];
        let v = sorted(&rows, PeerSort::Up, false);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].addr, "2.2.2.2:2");
        assert_eq!(sorted(&rows, PeerSort::Up, true)[0].addr, "3.3.3.3:3");
        assert_eq!(sorted(&rows, PeerSort::Addr, true)[0].addr, "1.1.1.1:1");
    }
}
