//! The status bar (components/StatusBar.tsx): the session at a glance, like rqbit's footer:
//! speeds, peers, session totals, the speed limits, the room left on the downloads' disk and the
//! Log button, 30 px high. What only an engineer reads (TCP attempts, DHT nodes, the uptime)
//! stands in the tooltips (round 25). The session numbers come from `session_stats()` every 2 s;
//! the view asks for them itself, as the React footer does.

use crate::theme::KeyStop as _;
use std::time::Duration;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::{
    App, AsyncApp, ClickEvent, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{ConnStat, Link, SessionStats, SpeedMode},
    app::CloseTop,
    format::{bytes, duration, speed},
    i18n::{L, Lang, lang},
    model::AppModel,
    theme::{self, glyph, size},
    views::{
        classic::drive_of,
        speed_menu::{SpeedMenu, kib},
        tablo::{anim::pressed, text_width},
    },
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
    session: bool,
    limits: bool,
    free: bool,
}

/// How wide each part is drawn, 0 for a part the bar has nothing for.
#[derive(Clone, Copy, Debug, Default)]
struct Widths {
    /// The speeds and the Log button: they always stay.
    speeds: f32,
    log: f32,
    peers: f32,
    connecting: f32,
    session: f32,
    limits: f32,
    free: f32,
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
    if on(k.session, w.session) {
        parts.extend([4., w.session]);
        gaps += 2.;
    }
    for (shown, width) in [(k.limits, w.limits), (k.free, w.free)] {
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
        session: true,
        limits: true,
        free: true,
    };
    let steps: [fn(&mut Keep); 5] = [
        |k| k.connecting = false,
        |k| k.session = false,
        |k| k.free = false,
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
    /// The disk of the downloads' folder and the room left on it, asked every 30 s.
    free: Option<(String, u64)>,
    /// The speed menu over the limits.
    speed: SpeedMenu,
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
        let (backend, m) = (model.read(cx).backend(), model.clone());
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let dir = cx.update(|cx| {
                    m.read(cx).app.as_ref().map(|a| a.download_dir.clone())
                });
                let mut wait = Duration::from_secs(2);
                if let Some(dir) = dir {
                    wait = Duration::from_secs(30);
                    if let Ok(Some(free)) = backend.free_space(&dir).await {
                        let now = Some((drive_of(&dir), free));
                        let alive = this.update(cx, |v, cx| {
                            if v.free != now {
                                v.free = now;
                                cx.notify();
                            }
                        });
                        if alive.is_err() {
                            break;
                        }
                    }
                }
                if this.upgrade().is_none() {
                    break;
                }
                cx.background_executor().timer(wait).await;
            }
        })
        .detach();
        Self { model, stats: None, free: None, speed: SpeedMenu::default() }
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


fn conn(c: &ConnStat) -> String {
    if c.attempts == 0 {
        return "—".to_owned();
    }
    match lang() {
        Lang::En => format!("{} of {}", c.successes, c.attempts),
        Lang::Ru => format!("{} из {}", c.successes, c.attempts),
        Lang::PtBr => format!("{} de {}", c.successes, c.attempts),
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
        // With a change that is still on its way: the limits answer their menu at once.
        let settings = m.engine_now();

        // The texts of the parts first, then which of them fit (`keep`).
        let st = self.stats.as_ref();
        let peers = st.map(|st| format!("{} {}", L("peers", "пиры"), st.peers_live));
        let connecting = st.filter(|st| st.peers_connecting > 0).map(|st| match lang() {
            Lang::En => format!(" · connecting {}", st.peers_connecting),
            Lang::Ru => format!(" · подключаются {}", st.peers_connecting),
            Lang::PtBr => format!(" · conectando {}", st.peers_connecting),
        });
        let tcp = st.map(|st| {
            let mut tcp = format!("TCP {}", conn(&st.tcp));
            if settings.as_ref().is_some_and(|s| s.utp) {
                tcp.push_str(&format!(" · uTP {}", conn(&st.utp)));
            }
            tcp
        });
        let dht = st.map(|st| match &st.dht {
            Some(d) => format!(
                "DHT {} {}",
                d.nodes,
                crate::i18n::plural(
                    d.nodes as u64,
                    ["node", "nodes"],
                    ["узел", "узла", "узлов"],
                )
            ),
            None => L("DHT off", "DHT выкл").to_owned(),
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
            .map(|st| format!("{} {}", L("Running for", "Работает"), duration(st.uptime_secs)));
        let limits = settings
            .as_ref()
            .filter(|s| {
                let (up, down) = s.limits_now();
                up.is_some() || down.is_some()
            })
            .map(|s| {
                let (up, down) = s.limits_now();
                let show = |k: Option<u32>| k.map_or_else(|| L("none", "нет").to_owned(), kib);
                let (mut up, down) = (show(up), show(down));
                if s.speed_mode == SpeedMode::Quiet {
                    up = match lang() {
                        Lang::En => format!("quiet, {up}"),
                        Lang::Ru => format!("тихо, {up}"),
                        Lang::PtBr => format!("silencioso, {up}"),
                    };
                }
                format!("{}: ↓ {down} · ↑ {up}", L("limits", "пределы"))
            });

        let free = self.free.as_ref().map(|(disk, n)| {
            let n = bytes(*n);
            match (disk.is_empty(), lang()) {
                (true, Lang::En) => format!("{n} free"),
                (true, Lang::Ru) => format!("свободно {n}"),
                (true, Lang::PtBr) => format!("{n} livres"),
                (false, Lang::En) => format!("{n} free on {disk}"),
                (false, Lang::Ru) => format!("свободно на {disk} {n}"),
                (false, Lang::PtBr) => format!("{n} livres em {disk}"),
            }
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
                session: session.as_deref().map_or(0., |s| BUTTON + tw(Some(s))),
                free: free.as_deref().map_or(0., |s| BUTTON + tw(Some(s))),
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
            .h(px(size::status_bar()))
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
            let peers_tip = match lang() {
                Lang::En => format!(
                    "Peers are other computers with the same torrents.\nConnected {}, connecting {} (no answer yet), waiting their turn {}, dropped {}, known {}",
                    st.peers_live,
                    st.peers_connecting,
                    st.peers_queued,
                    st.peers_dead,
                    st.peers_seen
                ),
                Lang::Ru => format!(
                    "Пиры — другие компьютеры с теми же раздачами.\nПодключены {}, подключаются {} (ещё не ответили), ждут очереди {}, отвалились {}, известны {}",
                    st.peers_live,
                    st.peers_connecting,
                    st.peers_queued,
                    st.peers_dead,
                    st.peers_seen
                ),
                Lang::PtBr => format!(
                    "Peers são outros computadores com os mesmos torrents.\nConectados: {}, conectando: {} (ainda sem resposta), na fila: {}, desconectados: {}, conhecidos: {}",
                    st.peers_live,
                    st.peers_connecting,
                    st.peers_queued,
                    st.peers_dead,
                    st.peers_seen
                ),
            };
            // How they are reached and found: numbers to look at when something is wrong.
            let peers_tip = [Some(peers_tip), tcp, dht]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n");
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
            if let Some(session) = session.filter(|_| keep.session) {
                bar = bar.child(sep(&p)).child(
                    part(
                        "sb-session",
                        {
                            let text = L(
                                "Since BoltTorrent started. Click for the statistics",
                                "С запуска BoltTorrent. Щёлкните, чтобы открыть статистику",
                            );
                            match uptime {
                                Some(up) => format!("{text}\n{up}"),
                                None => text.to_owned(),
                            }
                        },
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
        }

        bar = bar.child(div().flex_1());

        if let Some(limits) = limits.filter(|_| keep.limits) {
            let amber_hover = p.amber.opacity(0.14);
            let amber_press = pressed(amber_hover, p.amber);
            let open = self.speed.is_open();
            bar = bar.child(
                div()
                    .id("sb-limits")
                    .debug_selector(|| "sb-limits".into())
                    .relative()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1()
                    .px(px(6.))
                    .h(px(22.))
                    .rounded(theme::r(4.))
                    .text_color(p.amber)
                    .cursor_pointer()
                    .key_stop()
                    .when(open, |s| s.bg(amber_press))
                    .when(!open, |s| {
                        s.hover(move |s| s.bg(amber_hover)).tooltip(tip(L(
                            "Speed limits: click to change them",
                            "Пределы скорости: щёлкните, чтобы сменить",
                        )))
                    })
                    .active(move |s| s.bg(amber_press))
                    // On the press, so that a second one puts the menu away.
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            cx.stop_propagation();
                            window.prevent_default();
                            let model = this.model.clone();
                            SpeedMenu::press(this, |v| &mut v.speed, &model, true, window, cx);
                        }),
                    )
                    .on_click(cx.listener(|this, e: &ClickEvent, window, cx| {
                        if matches!(e, ClickEvent::Keyboard(_)) {
                            let model = this.model.clone();
                            SpeedMenu::press(this, |v| &mut v.speed, &model, true, window, cx);
                        }
                    }))
                    .child(self.speed.probe())
                    .child(theme::svg_icon("gauge", 12., p.amber))
                    .child(limits),
            );
        }
        let menu = self.speed.draw("sb-speed-menu", true, window, cx);

        let (hover_bg, hover_fg) = (p.raise_2, p.text);
        let press = pressed(hover_bg, hover_fg);
        if let Some(free) = free.filter(|_| keep.free) {
            bar = bar.child(
                part(
                    "sb-free",
                    L(
                        "Room on the disk new downloads go to. Click to open the folder",
                        "Место на диске, куда идут новые загрузки. Щёлкните, чтобы открыть папку",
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
                    this.model.update(cx, |m, cx| {
                        let Some(dir) = m.app.as_ref().map(|a| a.download_dir.clone()) else {
                            return;
                        };
                        let call = m.backend().reveal(&dir);
                        m.act(
                            L("Couldn't open the folder", "Не удалось открыть папку"),
                            call,
                            cx,
                        )
                        .detach();
                    });
                }))
                .child(free),
            );
        }
        let bar = bar.child(
            div()
                .id("sb-log")
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(6.))
                .h(theme::ctl(24.))
                .px_2()
                .rounded(theme::r(5.))
                .text_color(p.text_2)
                .cursor_pointer()
                .key_stop()
                .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                .active(move |s| s.bg(press).text_color(hover_fg))
                .child(theme::icon_inherit(glyph::LOGS, 12.))
                .child(L("Log", "Журнал"))
                .debug_selector(|| "sb-log".into())
                .tooltip(tip(L(
                    "What happened: downloads, uploads, errors (Ctrl+Shift+E)",
                    "Что происходило: скачано, отдано, ошибки (Ctrl+Shift+E)",
                )))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.update(cx, |m, cx| m.open_events(cx));
                })),
        );
        // The bar cuts what runs past its edge; the menu stands over the window.
        div()
            .id("status-bar")
            .w_full()
            .flex_shrink_0()
            .on_action(cx.listener(|this, _: &CloseTop, _, cx| {
                if !this.speed.close(cx) {
                    cx.propagate();
                }
            }))
            .child(bar)
            .children(menu)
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
            session: 160.,
            limits: 0.,
            free: 120.,
        }
    }

    #[test]
    fn the_parts_step_aside_in_their_order() {
        let w = widths();
        let all = keep(&w, 2000.);
        assert!(all.session && all.free && all.connecting && all.peers);
        // Everything: the padding, the speeds, two rules, the Log button, the peers, the totals
        // and the free space, with eight gaps between the nine parts.
        let full = total(&w, &all);
        let parts = 150. + 4. + 70. + 150. + 4. + 160. + 120.;
        assert_eq!(full, PAD + parts + 8. * GAP);
        assert_eq!(keep(&w, full), all);
        let k = keep(&w, full - 1.);
        assert!(!k.connecting && k.session && k.free);
        let k = keep(&w, full - 100.);
        assert!(!k.connecting && !k.session && k.free);
        // At the least the speeds and the Log button stay.
        let k = keep(&w, 100.);
        assert!(!k.peers && !k.free && !k.session);
        assert_eq!(total(&w, &k), PAD + 150. + 4. + 70. + 4. * GAP);
    }

    #[test]
    fn live_numbers_measure_steady() {
        assert_eq!(steady("8,3 МБ/с"), "0,0 МБ/с");
        assert_eq!(steady("пиры 57"), "пиры 00");
    }
}
