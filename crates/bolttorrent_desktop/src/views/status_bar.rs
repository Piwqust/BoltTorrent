//! The status bar (components/StatusBar.tsx): the session at a glance, like rqbit's footer:
//! speeds, peers, connections, DHT, session totals, uptime, the speed limits and the Log
//! button, 30 px high. The session numbers come from `session_stats()` every 2 s; the view asks
//! for them itself, as the React footer does.

use crate::theme::KeyStop as _;
use std::time::Duration;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    App, AsyncApp, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{ConnStat, Link, SessionStats, SpeedMode},
    format::{bytes, duration, speed},
    i18n::{L, Lang, lang},
    model::{AppModel, SettingsSection},
    theme::{self, glyph, size},
    views::tablo::{anim::pressed, text_width},
};

/// The air between the parts, and the bar's padding left and right.
const GAP: f32 = 14.;
const PAD: f32 = 16. + 10.;
/// A part's icon and the gap after it; the padding of the parts that are buttons.
const ICON: f32 = 11. + 4.;
const BUTTON: f32 = 12.;

/// The parts that step aside when the bar is short of room (a narrow window, big text). The
/// speeds and the Log button always stay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Keep {
    peers: bool,
    connecting: bool,
    conn: bool,
    dht: bool,
    session: bool,
    uptime: bool,
    limits: bool,
}

/// How wide each part is drawn, 0 for a part the bar has nothing for.
#[derive(Clone, Copy, Debug, Default)]
struct Widths {
    /// The speeds and the Log button: they always stay.
    speeds: f32,
    log: f32,
    peers: f32,
    connecting: f32,
    conn: f32,
    dht: f32,
    session: f32,
    uptime: f32,
    limits: f32,
}

/// The bar's width with the parts of `k`, laid out as `render` lays them out.
fn total(w: &Widths, k: &Keep) -> f32 {
    let on = |keep: bool, width: f32| keep && width > 0.;
    // Down and up (`speeds`), the rule after them, the empty stretch and the Log button: five
    // parts, four gaps.
    let mut parts = vec![w.speeds, 4., 0., w.log];
    let mut gaps = 4.;
    if on(k.peers, w.peers) {
        parts.push(
            w.peers
                + if on(k.connecting, w.connecting) {
                    w.connecting
                } else {
                    0.
                },
        );
        gaps += 1.;
    }
    let conn = on(k.conn, w.conn);
    let dht = on(k.dht, w.dht);
    if conn || dht {
        parts.push(4.);
        gaps += 1.;
        for (shown, width) in [(conn, w.conn), (dht, w.dht)] {
            if shown {
                parts.push(width);
                gaps += 1.;
            }
        }
    }
    if on(k.session, w.session) {
        parts.extend([4., w.session]);
        gaps += 2.;
    }
    for (shown, width) in [(k.uptime, w.uptime), (k.limits, w.limits)] {
        if on(shown, width) {
            parts.push(width);
            gaps += 1.;
        }
    }
    PAD + parts.iter().sum::<f32>() + GAP * gaps
}

/// What fits in `room`: the parts go in this order, the least needed first.
fn keep(w: &Widths, room: f32) -> Keep {
    let mut k = Keep {
        peers: true,
        connecting: true,
        conn: true,
        dht: true,
        session: true,
        uptime: true,
        limits: true,
    };
    let steps: [fn(&mut Keep); 7] = [
        |k| k.session = false,
        |k| k.uptime = false,
        |k| k.conn = false,
        |k| k.dht = false,
        |k| k.connecting = false,
        |k| k.limits = false,
        |k| k.peers = false,
    ];
    for drop in steps {
        if total(w, &k) <= room {
            break;
        }
        drop(&mut k);
    }
    k
}

/// A live number keeps the width of its digits, not of their shapes: the parts that fit do not
/// change as a speed ticks.
fn steady(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c })
        .collect()
}

pub struct StatusBarView {
    model: Entity<AppModel>,
    stats: Option<SessionStats>,
}

impl StatusBarView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        let backend = model.read(cx).backend();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                // A failed call just leaves the last numbers (React: `() => {}`).
                if let Ok(s) = backend.session_stats().await {
                    let alive = this.update(cx, |v, cx| {
                        if v.stats.as_ref() != Some(&s) {
                            v.stats = Some(s);
                            cx.notify();
                        }
                    });
                    if alive.is_err() {
                        break;
                    }
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        })
        .detach();
        Self { model, stats: None }
    }
}

fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView {
    let text: SharedString = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

/// One part of the bar with its tooltip.
fn part(id: &'static str, hint: String) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .tooltip(tip(hint))
}

/// Tablo has no rules between the parts, only air.
fn sep(_: &theme::Palette) -> gpui_kit::Div {
    div().w(px(4.)).flex_shrink_0()
}

fn kib(n: u32) -> String {
    match lang() {
        Lang::En => format!("{n} KB/s"),
        Lang::Ru => format!("{n} КБ/с"),
    }
}

fn conn(c: &ConnStat) -> String {
    if c.attempts == 0 {
        return "—".to_owned();
    }
    match lang() {
        Lang::En => format!("{} of {}", c.successes, c.attempts),
        Lang::Ru => format!("{} из {}", c.successes, c.attempts),
    }
}

impl Render for StatusBarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("status_bar");
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let snap = m.snap.as_deref();
        let (down, up) = snap.map_or((0, 0), |s| (s.down_bps, s.up_bps));
        let up_link =
            snap.is_some_and(|s| matches!(s.link, Link::Up { .. }) || s.intake_link.is_up());
        let settings = snap.map(|s| s.settings.clone());
        let ru = lang() == Lang::Ru;

        // The texts of the parts first, then which of them fit (`keep`).
        let st = self.stats.as_ref();
        let peers = st.map(|st| format!("{} {}", L("peers", "пиры"), st.peers_live));
        let connecting = st.filter(|st| st.peers_connecting > 0).map(|st| {
            if ru {
                format!(" · подключаются {}", st.peers_connecting)
            } else {
                format!(" · connecting {}", st.peers_connecting)
            }
        });
        let tcp = st.map(|st| {
            let mut tcp = format!("TCP {}", conn(&st.tcp));
            if settings.as_ref().is_some_and(|s| s.utp) {
                tcp.push_str(&format!(" · uTP {}", conn(&st.utp)));
            }
            tcp
        });
        let dht = st.map(|st| match (&st.dht, ru) {
            (Some(d), false) => format!("DHT {} nodes", d.nodes),
            (Some(d), true) => format!("DHT {} узлов", d.nodes),
            (None, _) => L("DHT off", "DHT выкл").to_owned(),
        });
        let session = st.map(|st| {
            format!(
                "{} ↓ {} ↑ {}",
                L("session", "за сессию"),
                bytes(st.downloaded_bytes),
                bytes(st.uploaded_bytes)
            )
        });
        let uptime = st
            .filter(|_| up_link)
            .map(|st| format!("{} {}", L("up", "сессия"), duration(st.uptime_secs)));
        let limits = settings
            .as_ref()
            .filter(|s| {
                s.download_limit_kib.is_some()
                    || s.upload_limit_kib.is_some()
                    || s.speed_mode == SpeedMode::Quiet
            })
            .map(|s| {
                let down = s
                    .download_limit_kib
                    .map_or_else(|| L("none", "нет").to_owned(), kib);
                let up = if s.speed_mode == SpeedMode::Quiet {
                    let q = speed(s.quiet_upload_bps);
                    if ru {
                        format!("тихо, {q}")
                    } else {
                        format!("quiet, {q}")
                    }
                } else {
                    s.upload_limit_kib
                        .map_or_else(|| L("none", "нет").to_owned(), kib)
                };
                format!("{}: ↓ {down} · ↑ {up}", L("limits", "пределы"))
            });

        let keep = {
            let mut tw = |s: Option<&str>| {
                s.map_or(0., |s| {
                    text_width(window, &steady(s), theme::fs(11.5), FontWeight::NORMAL)
                })
            };
            // A speed is measured at its widest, so the bar does not change as it ticks.
            let widest = tw(Some(&speed(999 * 1024 * 1024)));
            let w = Widths {
                speeds: 2. * (ICON + widest),
                log: 16. + 11. + 6. + tw(Some(L("Log", "Журнал"))),
                peers: peers.as_deref().map_or(0., |s| ICON + tw(Some(s))),
                connecting: tw(connecting.as_deref()),
                conn: tcp.as_deref().map_or(0., |s| BUTTON + tw(Some(s))),
                dht: dht.as_deref().map_or(0., |s| BUTTON + ICON + tw(Some(s))),
                session: session.as_deref().map_or(0., |s| BUTTON + tw(Some(s))),
                uptime: uptime.as_deref().map_or(0., |s| ICON + tw(Some(s))),
                limits: limits
                    .as_deref()
                    .map_or(0., |s| BUTTON + ICON + tw(Some(s))),
            };
            // A few pixels of slack for the rounding of the layout.
            keep(&w, window.viewport_size().width.as_f32() - 4.)
        };

        // Cached by the window, laid out on its own: the whole width of the box it was given.
        let mut bar = div()
            .w_full()
            .h(px(size::STATUS_BAR))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(GAP))
            .pl(px(16.))
            .pr(px(10.))
            .border_t_1()
            .border_color(p.line)
            .text_size(theme::fs(11.5))
            .font_features(theme::tnum())
            .text_color(p.text_3)
            .whitespace_nowrap()
            .overflow_hidden()
            .child(
                part("sb-down", L("Download now", "Приём сейчас").to_owned())
                    .when(down > 0, |this| this.text_color(p.text_2))
                    .child(theme::icon_inherit(glyph::DOWN, 12.))
                    .child(speed(down)),
            )
            .child(
                part("sb-up", L("Upload now", "Отдача сейчас").to_owned())
                    .when(up > 0, |this| this.text_color(p.text_2))
                    .child(theme::icon_inherit(glyph::UP, 12.))
                    .child(speed(up)),
            )
            .child(sep(&p));

        if let Some(st) = st {
            // The bar keeps qBittorrent's short words; its tooltips say them plainly.
            let peers_tip = if ru {
                format!(
                    "Пиры — другие компьютеры с теми же раздачами.\nПодключены {}, подключаются {} (ещё не ответили), ждут очереди {}, отвалились {}, известны {}",
                    st.peers_live,
                    st.peers_connecting,
                    st.peers_queued,
                    st.peers_dead,
                    st.peers_seen
                )
            } else {
                format!(
                    "Peers are other computers with the same torrents.\nConnected {}, connecting {} (no answer yet), waiting their turn {}, dropped {}, known {}",
                    st.peers_live,
                    st.peers_connecting,
                    st.peers_queued,
                    st.peers_dead,
                    st.peers_seen
                )
            };
            let conn_tip = match lang() {
                Lang::Ru => format!(
                    "Попыток связаться с пирами: {}, удачных: {}. Если удачных мало, закрыт порт или пиры уже вне сети.\nЩёлкните, чтобы открыть настройки сети",
                    st.tcp.attempts, st.tcp.successes
                ),
                Lang::En => format!(
                    "Attempts to reach peers: {}, got through: {}. If few get through, the port is closed or the peers are gone.\nClick to open Network settings",
                    st.tcp.attempts, st.tcp.successes
                ),
            };
            let dht_tip = match (&st.dht, lang()) {
                (Some(d), Lang::Ru) => format!(
                    "DHT находит пиров без трекера. Сейчас известно узлов (компьютеров): {}; чем больше, тем быстрее находятся пиры.\nЩёлкните, чтобы открыть настройки сети",
                    d.nodes
                ),
                (Some(d), Lang::En) => format!(
                    "DHT finds peers without a tracker. Nodes (computers) known now: {}; the more, the quicker peers are found.\nClick to open Network settings",
                    d.nodes
                ),
                (None, _) => L(
                    "DHT finds peers without a tracker; it is off.\nClick to open Network settings",
                    "DHT находит пиров без трекера; он выключен.\nЩёлкните, чтобы открыть настройки сети",
                )
                .to_owned(),
            };
            if let Some(mut peers) = peers.filter(|_| keep.peers) {
                if let Some(c) = connecting.filter(|_| keep.connecting) {
                    peers.push_str(&c);
                }
                bar = bar.child(
                    part("sb-peers", peers_tip)
                        .child(theme::icon_inherit(glyph::PEOPLE, 12.))
                        .child(peers),
                );
            }
            let hover_bg = p.raise_2;
            let hover_fg = p.text;
            let press = pressed(hover_bg, hover_fg);
            let tcp = tcp.filter(|_| keep.conn);
            let dht = dht.filter(|_| keep.dht);
            if tcp.is_some() || dht.is_some() {
                bar = bar.child(sep(&p));
            }
            if let Some(tcp) = tcp {
                bar = bar.child(
                    part("sb-conn", conn_tip)
                    .px(px(6.))
                    .h(px(22.))
                    .rounded(theme::r(4.))
                    .cursor_pointer()
                    .key_stop()
                    .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                    .active(move |s| s.bg(press).text_color(hover_fg))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| {
                            m.open_settings(true, Some(SettingsSection::Network), cx)
                        });
                    }))
                    .child(tcp),
                );
            }
            if let Some(dht) = dht {
                bar = bar.child(
                    part("sb-dht", dht_tip)
                    .px(px(6.))
                    .h(px(22.))
                    .rounded(theme::r(4.))
                    .cursor_pointer()
                    .key_stop()
                    .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                    .active(move |s| s.bg(press).text_color(hover_fg))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| {
                            m.open_settings(true, Some(SettingsSection::Network), cx)
                        });
                    }))
                    .child(theme::icon_inherit(glyph::DHT, 12.))
                    .child(dht),
                );
            }
            if let Some(session) = session.filter(|_| keep.session) {
                bar = bar.child(sep(&p)).child(
                    part(
                        "sb-session",
                        L(
                            "During this session (click for the statistics)",
                            "За время текущей сессии (нажмите, чтобы открыть статистику)",
                        )
                        .to_owned(),
                    )
                    .px(px(6.))
                    .h(px(22.))
                    .rounded(theme::r(4.))
                    .cursor_pointer()
                    .key_stop()
                    .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                    .active(move |s| s.bg(press).text_color(hover_fg))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model
                            .update(cx, |m, cx| m.open_session_stats(true, cx));
                    }))
                    .child(session),
                );
            }
            if let Some(uptime) = uptime.filter(|_| keep.uptime) {
                bar = bar.child(
                    part(
                        "sb-uptime",
                        L("Time since the sessions started", "Сколько идут сессии").to_owned(),
                    )
                    .child(theme::icon_inherit(glyph::UPTIME, 12.))
                    .child(uptime),
                );
            }
        }

        bar = bar.child(div().flex_1());

        if let Some(limits) = limits.filter(|_| keep.limits) {
            let amber_hover = p.amber.opacity(0.14);
            let amber_press = pressed(amber_hover, p.amber);
            bar = bar.child(
                part(
                    "sb-limits",
                    L(
                        "Speed limits are in Settings, under Speed (click to open)",
                        "Пределы скорости — в настройках, раздел «Скорость» (нажмите, чтобы открыть)",
                    )
                    .to_owned(),
                )
                .px(px(6.))
                .h(px(22.))
                .rounded(theme::r(4.))
                .text_color(p.amber)
                .cursor_pointer()
                .key_stop()
                .hover(move |s| s.bg(amber_hover))
                .active(move |s| s.bg(amber_press))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.update(cx, |m, cx| {
                        m.open_settings(true, Some(SettingsSection::Speed), cx)
                    });
                }))
                .child(theme::svg_icon("gauge", 12., p.amber))
                .child(limits),
            );
        }

        let (hover_bg, hover_fg) = (p.raise_2, p.text);
        let press = pressed(hover_bg, hover_fg);
        bar.child(
            div()
                .id("sb-log")
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(6.))
                .h(px(24.))
                .px_2()
                .rounded(theme::r(5.))
                .text_color(p.text_2)
                .cursor_pointer()
                .key_stop()
                .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                .active(move |s| s.bg(press).text_color(hover_fg))
                .child(theme::icon_inherit(glyph::LOGS, 12.))
                .child(L("Log", "Журнал"))
                .tooltip(tip(L("App log (Ctrl+L)", "Журнал программы (Ctrl+L)")))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.update(cx, |m, cx| m.open_logs(true, cx));
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths() -> Widths {
        Widths {
            speeds: 150.,
            log: 70.,
            peers: 60.,
            connecting: 90.,
            conn: 90.,
            dht: 100.,
            session: 160.,
            uptime: 100.,
            limits: 0.,
        }
    }

    #[test]
    fn the_parts_step_aside_in_their_order() {
        let w = widths();
        let all = keep(&w, 2000.);
        assert!(all.session && all.uptime && all.conn && all.dht && all.peers);
        // Everything: the padding, the speeds, three rules, the Log button, the peers, TCP,
        // DHT, the totals and the uptime, with eleven gaps between the twelve parts.
        let full = total(&w, &all);
        let parts = 150. + 4. + 70. + 150. + 4. + 90. + 100. + 4. + 160. + 100.;
        assert_eq!(full, PAD + parts + 11. * GAP);
        assert_eq!(keep(&w, full), all);
        let k = keep(&w, full - 1.);
        assert!(!k.session && k.uptime);
        let k = keep(&w, full - 320.);
        assert!(!k.session && !k.uptime && !k.conn && k.dht);
        // At the least the speeds and the Log button stay.
        let k = keep(&w, 100.);
        assert!(!k.peers && !k.dht && !k.conn);
        assert_eq!(total(&w, &k), PAD + 150. + 4. + 70. + 4. * GAP);
    }

    #[test]
    fn live_numbers_measure_steady() {
        assert_eq!(steady("8,3 МБ/с"), "0,0 МБ/с");
        assert_eq!(steady("пиры 57"), "пиры 00");
    }
}
