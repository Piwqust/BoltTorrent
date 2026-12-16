//! A torrent's share limits in its Options, as qBittorrent's Torrent Options has them: the ratio,
//! the seeding time and the inactive seeding time are each the general one (Settings), none or
//! its own value, and a choice of what happens at the limits. Air shows only its own limits and
//! the two actions that keep the files listed (stop, super seeding): the general limits never
//! apply to it and nothing of Air's is ever removed.

use std::rc::Rc;

use gpui_kit::Focusable as _;
use gpui_kit::component::input::InputState;
use gpui_kit::{
    Context, Div, Entity, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, LimitChoice, SeedLimits, ShareAction, Torrent},
    i18n::{L, Lang, lang},
    theme::Palette,
    views::explain::{Explain, Term},
};

use super::{
    DetailsView, OnPick, Popup, l2,
    options::num,
    ui::{self, Variant, button},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Which {
    Ratio,
    Time,
    Idle,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    Global,
    None,
    Own,
}

fn choice<T>(c: LimitChoice<T>) -> Choice {
    match c {
        LimitChoice::Global => Choice::Global,
        LimitChoice::Unlimited => Choice::None,
        LimitChoice::Own(_) => Choice::Own,
    }
}

/// `limits` with one limit changed; `own` is the value of an own limit.
fn with(mut l: SeedLimits, which: Which, c: Choice, own: f64) -> SeedLimits {
    let mins = |v: f64| v.round().clamp(1., u32::MAX as f64) as u32;
    match which {
        Which::Ratio => {
            l.ratio = match c {
                Choice::Global => LimitChoice::Global,
                Choice::None => LimitChoice::Unlimited,
                Choice::Own => LimitChoice::Own(own as f32),
            }
        }
        Which::Time | Which::Idle => {
            let v = match c {
                Choice::Global => LimitChoice::Global,
                Choice::None => LimitChoice::Unlimited,
                Choice::Own => LimitChoice::Own(mins(own)),
            };
            if which == Which::Time {
                l.seed_time_mins = v;
            } else {
                l.inactive_mins = v;
            }
        }
    }
    l
}

/// "2.0×" / "2,0×".
pub fn ratio_text(r: f32) -> String {
    let s = format!("{r:.1}×");
    match lang() {
        Lang::En => s,
        Lang::Ru => s.replace('.', ","),
    }
}

/// A ratio as typed: "1.5" or "1,5", above zero.
pub fn ratio_num(s: &str) -> Result<f32, ()> {
    match s.trim().replace(',', ".").parse::<f32>() {
        Ok(r) if r.is_finite() && r > 0. && r <= 10_000. => Ok(r),
        _ => Err(()),
    }
}

fn mins_text(m: u32) -> String {
    l2(format!("{m} min"), format!("{m} мин"))
}

pub fn action_label(a: ShareAction) -> &'static str {
    match a {
        ShareAction::Stop => L("Stop seeding", "Остановить раздачу"),
        ShareAction::Remove => L("Remove from the list", "Убрать из списка"),
        ShareAction::RemoveWithFiles => L("Remove with its files", "Убрать вместе с файлами"),
        ShareAction::SuperSeed => L("Switch on super seeding", "Включить суперсид"),
    }
}

/// An own limit as typed: a ratio above zero, or whole minutes from 1.
fn own_typed(which: Which, text: &str) -> Result<f64, ()> {
    match which {
        Which::Ratio => ratio_num(text).map(f64::from),
        Which::Time | Which::Idle => match num(text) {
            Ok(Some(m)) => Ok(f64::from(m)),
            _ => Err(()),
        },
    }
}

/// The own limit the torrent has now, or `fallback` when it has none of its own.
fn own_saved(limits: SeedLimits, which: Which, fallback: f64) -> f64 {
    match which {
        Which::Ratio => match limits.ratio {
            LimitChoice::Own(r) => f64::from(r),
            _ => fallback,
        },
        Which::Time | Which::Idle => match if which == Which::Time {
            limits.seed_time_mins
        } else {
            limits.inactive_mins
        } {
            LimitChoice::Own(m) => f64::from(m),
            _ => fallback,
        },
    }
}

/// What an own limit starts from: the one in effect.
fn fallback_of(t: &Torrent, which: Which) -> f64 {
    match which {
        Which::Ratio => t.ratio_limit.unwrap_or(2.0) as f64,
        Which::Time => t.seed_time_limit_mins.unwrap_or(1440) as f64,
        Which::Idle => t.inactive_limit_mins.unwrap_or(60) as f64,
    }
}

impl DetailsView {
    /// Applies an own share limit as its box has it (Enter, or its Apply), if it is valid and
    /// another than the one in effect.
    pub(super) fn apply_own_limit(&mut self, t: &Torrent, which: Which, cx: &mut Context<Self>) {
        let Some(i) = &self.inputs else { return };
        let input = match which {
            Which::Ratio => &i.ratio,
            Which::Time => &i.seed_time,
            Which::Idle => &i.idle,
        };
        let limits = t.share;
        let current = match which {
            Which::Ratio => choice(limits.ratio),
            Which::Time => choice(limits.seed_time_mins),
            Which::Idle => choice(limits.inactive_mins),
        };
        if current != Choice::Own {
            return;
        }
        let text = input.read(cx).value().to_string();
        let Ok(v) = own_typed(which, &text) else {
            return;
        };
        if (v - own_saved(limits, which, fallback_of(t, which))).abs() <= 1e-3 {
            return;
        }
        let h = t.info_hash.clone();
        let next = with(limits, which, Choice::Own, v);
        self.fire(
            L(
                "Couldn't change the share limits",
                "Не удалось сменить пределы раздачи",
            ),
            move |b| b.set_share_limits(&h, next),
            cx,
        );
    }

    pub(super) fn render_share(
        &mut self,
        t: &Torrent,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let air = t.kind == Kind::Air;
        let settings = self
            .model
            .read(cx)
            .snap
            .as_deref()
            .map(|s| s.settings.clone());
        let Some(settings) = settings else {
            return div();
        };
        let Some(i) = &self.inputs else {
            return div();
        };
        let (ratio_s, time_s, idle_s) = (i.ratio.clone(), i.seed_time.clone(), i.idle.clone());
        let note = if air {
            L(
                "Air seeds your releases until you say otherwise: the general limits never apply here, and nothing of Air's is removed.",
                "Эфир раздаёт ваши релизы, пока вы не решите иначе: общие пределы здесь не действуют, и ничего из Эфира не удаляется.",
            )
        } else if settings.share.match_all {
            L(
                "The action comes when every limit that is set is reached (Settings › Connections).",
                "Действие наступит, когда будут достигнуты все заданные пределы (Настройки › Соединения).",
            )
        } else {
            L(
                "The action comes at whichever limit is reached first.",
                "Действие наступит на том пределе, что будет достигнут первым.",
            )
        };
        let global_ratio = settings
            .default_ratio_limit
            .map_or_else(|| "∞".to_owned(), ratio_text);
        let global_time = settings
            .default_seed_time_mins
            .map_or_else(|| "∞".to_owned(), mins_text);
        let global_idle = settings
            .share
            .inactive_mins
            .map_or_else(|| "∞".to_owned(), mins_text);
        let mut body = div()
            .flex()
            .flex_col()
            .child(ui::h4(L("Share limits", "Пределы раздачи"), 18., p))
            .child(
                div()
                    .mt(px(-2.))
                    .mb(px(10.))
                    .text_size(crate::theme::fs(12.))
                    .line_height(crate::theme::fs(16.))
                    .text_color(p.text_3)
                    .child(note),
            );
        let rows = [
            (
                Which::Ratio,
                L("Ratio", "Рейтинг"),
                global_ratio,
                ratio_s,
                fallback_of(t, Which::Ratio),
            ),
            (
                Which::Time,
                L("Seeding time, minutes", "Время раздачи, минут"),
                global_time,
                time_s,
                fallback_of(t, Which::Time),
            ),
            (
                Which::Idle,
                L(
                    "Inactive seeding time, minutes",
                    "Раздача без отдачи, минут",
                ),
                global_idle,
                idle_s,
                fallback_of(t, Which::Idle),
            ),
        ];
        for (which, label, global, input, fallback) in rows {
            body = body.child(self.limit_row(
                t, which, label, &global, &input, fallback, air, window, p, cx,
            ));
        }
        if t.finished && t.idle_secs >= 60 {
            let m = t.idle_secs / 60;
            body = body.child(
                div()
                    .mb(px(10.))
                    .text_size(crate::theme::fs(12.))
                    .text_color(p.text_3)
                    .child(l2(
                        format!("Nothing uploaded for {m} min."),
                        format!("Ничего не отдано уже {m} мин."),
                    )),
            );
        }
        body.child(self.action_row(t, air, &settings.share.action, window, p, cx))
    }

    #[allow(clippy::too_many_arguments)]
    fn limit_row(
        &mut self,
        t: &Torrent,
        which: Which,
        label: &str,
        global: &str,
        input: &Entity<InputState>,
        fallback: f64,
        air: bool,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let limits = t.share;
        let current = match which {
            Which::Ratio => choice(limits.ratio),
            Which::Time => choice(limits.seed_time_mins),
            Which::Idle => choice(limits.inactive_mins),
        };
        // Air: the general limits never apply, so its "general" is none.
        let current = if air && current == Choice::Global {
            Choice::None
        } else {
            current
        };
        let id = match which {
            Which::Ratio => "ratio",
            Which::Time => "time",
            Which::Idle => "idle",
        };
        let mut options: Vec<(Choice, String)> = Vec::new();
        if !air {
            options.push((
                Choice::Global,
                l2(format!("General: {global}"), format!("Общий: {global}")),
            ));
        }
        options.push((Choice::None, L("None", "Нет").to_owned()));
        options.push((Choice::Own, L("Own", "Свой").to_owned()));
        let mut seg = ui::seg(p).flex_shrink_0();
        for (c, text) in options {
            let h = t.info_hash.clone();
            let input = input.clone();
            let on = c == current;
            let mut b = ui::seg_button(
                SharedString::from(format!("to-share-{id}-{text}")),
                &text,
                on,
                p,
            );
            if !on {
                b = b.on_click(cx.listener(move |this, _, window, cx| {
                    if c == Choice::Own {
                        // An own limit starts from the one in effect.
                        let shown = if which == Which::Ratio {
                            format!("{fallback:.1}")
                        } else {
                            format!("{}", fallback.round() as u64)
                        };
                        input.update(cx, |s, cx| s.set_value(shown, window, cx));
                    }
                    let h = h.clone();
                    let next = with(limits, which, c, fallback);
                    this.fire(
                        L(
                            "Couldn't change the share limits",
                            "Не удалось сменить пределы раздачи",
                        ),
                        move |b| b.set_share_limits(&h, next),
                        cx,
                    );
                }));
            }
            seg = seg.child(b);
        }
        let mut line = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(seg);
        let mut bad = false;
        if current == Choice::Own {
            let text = input.read(cx).value().to_string();
            let focused = input.read(cx).focus_handle(cx).is_focused(window);
            let typed = own_typed(which, &text);
            let saved = own_saved(limits, which, fallback);
            line = line.child(div().w(px(90.)).child(ui::input(input, focused, p)));
            match typed {
                Ok(v) if (v - saved).abs() > 1e-3 => {
                    let h = t.info_hash.clone();
                    line = line.child(
                        button(
                            SharedString::from(format!("to-share-{id}-apply")),
                            Variant::Primary,
                            true,
                            None,
                            L("Apply", "Применить"),
                            false,
                            p,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(t) = this.model.read(cx).torrent(&h).cloned() {
                                this.apply_own_limit(&t, which, cx);
                            }
                        })),
                    );
                }
                Ok(_) => {}
                Err(()) => bad = true,
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .mb(px(10.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(crate::theme::fs(12.))
                    .text_color(p.text_2)
                    .child(label.to_owned())
                    .when(which == Which::Ratio, |d| {
                        d.child(Explain::new("to-ratio", &[Term::Ratio], p))
                    }),
            )
            .child(line)
            .when(bad, |d| {
                d.child(
                    div()
                        .text_size(crate::theme::fs(12.))
                        .text_color(p.red)
                        .child(if which == Which::Ratio {
                            L(
                                "Enter a ratio above zero, such as 1.5.",
                                "Введите рейтинг больше нуля, например 1,5.",
                            )
                        } else {
                            L(
                                "Enter a whole number of minutes from 1 up.",
                                "Введите целое число минут от 1.",
                            )
                        }),
                )
            })
    }

    fn action_row(
        &mut self,
        t: &Torrent,
        air: bool,
        global: &ShareAction,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let limits = t.share;
        // Air: only the actions that keep its files listed; its "general" is stopping.
        let options: Vec<Option<ShareAction>> = if air {
            vec![Some(ShareAction::Stop), Some(ShareAction::SuperSeed)]
        } else {
            vec![
                None,
                Some(ShareAction::Stop),
                Some(ShareAction::Remove),
                Some(ShareAction::RemoveWithFiles),
                Some(ShareAction::SuperSeed),
            ]
        };
        let current = if air {
            Some(t.share_action)
        } else {
            limits.action
        };
        let text = |a: Option<ShareAction>| match a {
            None => l2(
                format!("As in Settings: {}", action_label(*global).to_lowercase()),
                format!("Как в настройках: {}", action_label(*global).to_lowercase()),
            ),
            Some(a) => action_label(a).to_owned(),
        };
        let choices: Vec<(String, bool)> =
            options.iter().map(|&a| (text(a), a == current)).collect();
        let h = t.info_hash.clone();
        let options = Rc::new(options);
        let pick: OnPick = Rc::new(move |this: &mut Self, i: usize, cx: &mut Context<Self>| {
            let Some(&action) = options.get(i) else {
                return;
            };
            let h = h.clone();
            let next = SeedLimits { action, ..limits };
            this.fire(
                L(
                    "Couldn't change what happens at the limits",
                    "Не удалось сменить действие на пределе",
                ),
                move |b| b.set_share_limits(&h, next),
                cx,
            );
        });
        let width = self.room.map_or(300., |r| r.min(300.)).max(200.);
        let select = self.select_with_popup(
            "to-share-action",
            &text(current),
            false,
            false,
            width,
            Popup::ShareAction,
            choices,
            pick,
            window,
            p,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .mb(px(6.))
            .child(
                div()
                    .text_size(crate::theme::fs(12.))
                    .text_color(p.text_2)
                    .child(L("At the limits", "На пределе")),
            )
            .child(select)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratios_take_a_comma_or_a_point_and_limits_change_one_at_a_time() {
        assert_eq!(ratio_num("1,5"), Ok(1.5));
        assert_eq!(ratio_num(" 2.0 "), Ok(2.0));
        assert!(ratio_num("0").is_err() && ratio_num("").is_err() && ratio_num("x").is_err());
        let l = with(SeedLimits::default(), Which::Time, Choice::Own, 90.4);
        assert_eq!(l.seed_time_mins, LimitChoice::Own(90));
        assert_eq!(l.ratio, LimitChoice::Global);
        let l = with(l, Which::Ratio, Choice::None, 0.);
        assert_eq!(l.ratio, LimitChoice::Unlimited);
        let l = with(l, Which::Idle, Choice::Own, 0.);
        assert_eq!(l.inactive_mins, LimitChoice::Own(1), "at least a minute");
    }
}
