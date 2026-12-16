//! qBittorrent's Statistics (5.3.1) for both sessions together: all-time traffic and share
//! ratio, the session's waste and peers, the disk queue, the request latency and the tracker
//! announces waiting for an answer. Only numbers the engine really counts: there is no read
//! cache in the engine, so qBittorrent's cache lines are not here. Opened from the status
//! bar's session totals (Tablo and Classic).

use std::{rc::Rc, time::Duration};

use gpui_kit::{
    AsyncApp, Context, Div, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, px,
};

use crate::{
    api::SessionStats,
    format::bytes,
    i18n::{L, Lang, lang},
    model::AppModel,
    theme::{self, Palette},
    views::dialogs::{Btn, DialogFocus, Frame, Shown, Size, btn, dialog},
};

pub struct SessionStatsView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    shown: Shown<()>,
    stats: Option<SessionStats>,
    /// The numbers are asked for while the dialog is open.
    polling: bool,
}

/// A number with its decimals in the reader's way.
fn dec(v: f64, digits: usize) -> String {
    let s = format!("{v:.digits$}");
    match lang() {
        Lang::Ru => s.replace('.', ","),
        Lang::En => s,
    }
}

/// Milliseconds: one decimal under ten.
fn ms(v: f64) -> String {
    let n = if v < 10. {
        dec(v, 1)
    } else {
        dec(v.round(), 0)
    };
    match lang() {
        Lang::Ru => format!("{n}\u{a0}мс"),
        Lang::En => format!("{n}\u{a0}ms"),
    }
}

/// The dialog's lines: a group's title, then its label and value pairs.
pub fn lines(s: &SessionStats) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    let ratio = if s.all_time_down == 0 {
        "∞".to_owned()
    } else {
        dec(s.all_time_up as f64 / s.all_time_down as f64, 2)
    };
    let avg_wait = if s.io_started_jobs == 0 {
        "—".to_owned()
    } else {
        ms(s.io_wait_us_total as f64 / s.io_started_jobs as f64 / 1000.)
    };
    let latency = if s.requests_answered == 0 {
        "—".to_owned()
    } else {
        ms(s.request_latency_ms_total as f64 / s.requests_answered as f64)
    };
    vec![
        (
            L("Traffic", "Трафик"),
            vec![
                (
                    L("All-time upload", "Отдано за всё время"),
                    bytes(s.all_time_up),
                ),
                (
                    L("All-time download", "Принято за всё время"),
                    bytes(s.all_time_down),
                ),
                (L("All-time share ratio", "Рейтинг за всё время"), ratio),
                (
                    L("Session waste", "Потери за сессию"),
                    bytes(s.wasted_bytes),
                ),
                (
                    L("Connected peers", "Пиров на связи"),
                    s.peers_live.to_string(),
                ),
            ],
        ),
        (
            L("Performance", "Производительность"),
            vec![
                (
                    L("Queued disk jobs", "Дисковых операций в очереди"),
                    s.io_queued_jobs.to_string(),
                ),
                (
                    L("Average time in queue", "Среднее ожидание в очереди"),
                    avg_wait,
                ),
                (
                    L("Total queued size", "Объём в очереди"),
                    bytes(s.io_queued_bytes),
                ),
                (L("Request latency", "Задержка ответа на запрос"), latency),
                (
                    L("Queued tracker announces", "Анонсов ждут ответа"),
                    s.announces_in_flight.to_string(),
                ),
            ],
        ),
    ]
}

impl SessionStatsView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            shown: Shown::default(),
            stats: None,
            polling: false,
        }
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model
            .update(cx, |m, cx| m.open_session_stats(false, cx));
    }

    /// Asks for the numbers every two seconds while the dialog is open.
    fn poll(&mut self, cx: &mut Context<Self>) {
        if self.polling {
            return;
        }
        self.polling = true;
        let backend = self.model.read(cx).backend();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let got = backend.session_stats().await.ok();
                let open = this.update(cx, |v, cx| {
                    let open = v.model.read(cx).session_stats_open;
                    if let Some(s) = got.filter(|s| v.stats.as_ref() != Some(s)) {
                        v.stats = Some(s);
                        cx.notify();
                    }
                    if !open {
                        v.polling = false;
                    }
                    open
                });
                if !matches!(open, Ok(true)) {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        })
        .detach();
    }
}

fn group(title: &str, rows: Vec<(&'static str, String)>, first: bool, p: &Palette) -> Div {
    let mut g = div().flex().flex_col().child(
        div()
            .mt(px(if first { 0. } else { 16. }))
            .mb(px(6.))
            .text_size(theme::fs(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text_2)
            .child(title.to_owned()),
    );
    for (k, v) in rows {
        g = g.child(
            div()
                .flex()
                .justify_between()
                .gap(px(16.))
                .py(px(5.))
                .border_b_1()
                .border_color(p.line)
                .text_size(theme::fs(13.))
                .child(div().text_color(p.text_3).child(k))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text)
                        .font_features(theme::tnum())
                        .whitespace_nowrap()
                        .child(v),
                ),
        );
    }
    g
}

impl Render for SessionStatsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::colors(cx);
        let open = self.model.read(cx).session_stats_open;
        self.focus.sync(open, window, cx);
        if open {
            self.poll(cx);
        }
        let Some(at) = self.shown.tick_open(open, window, cx) else {
            return div().into_any_element();
        };
        let mut body = div().flex().flex_col();
        match &self.stats {
            Some(s) => {
                for (i, (title, rows)) in lines(s).into_iter().enumerate() {
                    body = body.child(group(title, rows, i == 0, &p));
                }
                body = body.child(
                    div()
                        .mt(px(12.))
                        .text_size(theme::fs(12.))
                        .line_height(theme::fs(17.))
                        .text_color(p.text_3)
                        .child(L(
                            "Air and Intake together. All-time counts the days BoltTorrent has kept; waste is data downloaded and thrown away (failed checks, pieces another peer finished first).",
                            "Эфир и Приёмная вместе. «За всё время» — по дням, которые помнит BoltTorrent; потери — скачанное и выброшенное (не прошло проверку, кусок уже докачал другой пир).",
                        )),
                );
            }
            None => {
                body = body.child(
                    div()
                        .text_color(p.text_3)
                        .child(L("Loading…", "Загружаем…")),
                );
            }
        }
        let footer = vec![
            btn(
                "ss-close",
                Btn::Ghost,
                Size::Md,
                None,
                L("Close", "Закрыть"),
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element(),
        ];
        dialog(
            Frame {
                id: "session-stats",
                width: 460.,
                title: L("Statistics", "Статистика сессии").into(),
                sub: None,
                body: body.into_any_element(),
                footer: Some(footer),
                at,
                body_scrolls: false,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| this.close(window, cx)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_say_real_numbers_or_a_dash() {
        let _g = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set_lang(Lang::En);
        let s = SessionStats {
            uptime_secs: 0,
            downloaded_bytes: 0,
            uploaded_bytes: 0,
            peers_live: 7,
            peers_connecting: 0,
            peers_queued: 0,
            peers_seen: 0,
            peers_dead: 0,
            peers_not_needed: 0,
            tcp: Default::default(),
            utp: Default::default(),
            blocked_incoming: 0,
            blocked_outgoing: 0,
            dht: None,
            wasted_bytes: 0,
            requests_answered: 4,
            request_latency_ms_total: 1000,
            io_queued_jobs: 2,
            io_queued_bytes: 0,
            io_started_jobs: 0,
            io_wait_us_total: 0,
            announces_in_flight: 3,
            all_time_up: 300,
            all_time_down: 200,
        };
        let l = lines(&s);
        let find = |k: &str| {
            l.iter()
                .flat_map(|(_, r)| r.iter())
                .find(|(label, _)| *label == k)
                .map(|(_, v)| v.clone())
                .unwrap()
        };
        assert_eq!(find("All-time share ratio"), "1.50");
        assert_eq!(find("Request latency"), "250\u{a0}ms");
        assert_eq!(find("Average time in queue"), "—");
        assert_eq!(find("Queued tracker announces"), "3");
        assert_eq!(find("Connected peers"), "7");
        assert_eq!(ms(0.31), "0.3\u{a0}ms");
    }
}
