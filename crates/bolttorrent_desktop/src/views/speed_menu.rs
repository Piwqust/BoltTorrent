//! The speed menu, one for both looks: Quiet mode, the common limits of the download and the
//! upload, and the way to Settings → Speed. Classic hangs it from the limits of its toolbar;
//! Tablo from the rocket of the title bar and from the limits of the status bar ([`SpeedMenu`]
//! keeps it on screen there).

use std::{cell::Cell, rc::Rc};

use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{
    Anchor, AnyElement, App, Bounds, Context, DismissEvent, Entity, FocusHandle,
    Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point,
    Styled as _, Subscription, Window, anchored, canvas, deferred, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::{
    api::{EngineSettings, SpeedMode},
    format::speed,
    i18n::{L, Lang, lang},
    model::{AppModel, SettingsSection},
    theme,
    views::tablo::anim,
};

/// The common limits it offers, KiB/s.
const DOWN_STEPS: [u32; 5] = [1024, 2048, 5120, 10240, 20480];
const UP_STEPS: [u32; 5] = [256, 512, 1024, 2048, 5120];

/// A limit as people say it: «2 МБ/с», «1,5 МБ/с».
pub fn kib(k: u32) -> String {
    let text = speed(u64::from(k) * 1024);
    let whole = text.replacen([',', '.'], "|", 1);
    match whole.split_once("|0") {
        Some((n, unit)) if !unit.starts_with(|c: char| c.is_ascii_digit()) => {
            format!("{n}{unit}")
        }
        _ => text,
    }
}

/// The limits in effect: «↓ 2 МБ/с · ↑ 512 КБ/с», only the one there is, or none.
pub fn limits_text(s: &EngineSettings) -> Option<String> {
    let (up, down) = s.limits_now();
    let parts: Vec<String> = [("↓", down), ("↑", up)]
        .into_iter()
        .filter_map(|(sign, k)| k.map(|k| format!("{sign} {}", kib(k))))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// What Quiet mode holds the speeds to.
fn quiet_text(s: &EngineSettings) -> String {
    let up = kib(s.quiet_up_kib());
    match (s.alt.down_kib, lang()) {
        (None, Lang::En) => format!("Quiet: upload up to {up}"),
        (None, Lang::Ru) => format!("Тихо: отдача до {up}"),
        (None, Lang::PtBr) => format!("Silencioso: upload até {up}"),
        (Some(d), Lang::En) => format!("Quiet: ↓ {} · ↑ {up}", kib(d)),
        (Some(d), Lang::Ru) => format!("Тихо: ↓ {} · ↑ {up}", kib(d)),
        (Some(d), Lang::PtBr) => format!("Silencioso: ↓ {} · ↑ {up}", kib(d)),
    }
}

/// The choices of one direction: no limit, the steps, and the limit set now when it is not a
/// step. `now` is none while Quiet mode holds this direction: none of them is in effect then.
fn choices(now: Option<Option<u32>>, steps: &[u32]) -> Vec<(String, Option<u32>, bool)> {
    let mut all = steps.to_vec();
    if let Some(Some(n)) = now
        && !steps.contains(&n)
    {
        all.push(n);
        all.sort_unstable();
    }
    std::iter::once(None)
        .chain(all.into_iter().map(Some))
        .map(|k| {
            let label = k.map_or_else(|| L("No limit", "Без предела").to_owned(), kib);
            (label, k, now == Some(k))
        })
        .collect()
}

/// The menu, and how many lines and rules it has; none before the engine said its settings.
pub fn build(
    model: &Entity<AppModel>,
    window: &mut Window,
    cx: &mut App,
) -> Option<(Entity<PopupMenu>, (usize, usize))> {
    let s = model.read(cx).engine_now()?;
    let quiet = s.speed_mode == SpeedMode::Quiet;
    let down = (!(quiet && s.alt.down_kib.is_some())).then_some(s.download_limit_kib);
    let up = (!quiet).then_some(s.upload_limit_kib);
    let lists = [
        (
            L("Download", "Загрузка"),
            false,
            choices(down, &DOWN_STEPS),
        ),
        (L("Upload", "Отдача"), true, choices(up, &UP_STEPS)),
    ];
    let lines = 2 + lists.iter().map(|(_, _, c)| c.len() + 1).sum::<usize>();
    let model = model.clone();
    let menu = PopupMenu::build(window, cx, move |menu, _, _| {
        let m = model.clone();
        // First, under the pointer that opened the menu: what is switched every evening.
        let mut menu = menu
            .item(
                theme::menu_hinted(quiet_text(&s), "Ctrl+Shift+Q", false)
                    .checked(quiet)
                    .icon(theme::menu_icon(None, quiet))
                    .on_click(move |_, _, cx| m.update(cx, |m, cx| m.toggle_quiet(cx))),
            )
            .separator();
        for (title, up, choices) in lists {
            menu = menu.item(theme::menu_title(title));
            for (label, k, on) in choices {
                let m = model.clone();
                menu = menu.item(
                    PopupMenuItem::new(label)
                        .checked(on)
                        .icon(theme::menu_icon(None, on))
                        .on_click(move |_, _, cx| {
                            m.update(cx, |m, cx| m.set_speed_limit(up, k, cx))
                        }),
                );
            }
            menu = menu.separator();
        }
        let m = model.clone();
        menu.item(
            PopupMenuItem::new(L("Speed settings…", "Настройки скорости…"))
                .icon(theme::menu_icon(Some("gauge"), false))
                .on_click(move |_, _, cx| {
                    m.update(cx, |m, cx| {
                        m.open_settings(true, Some(SettingsSection::Speed), cx)
                    })
                }),
        )
        .min_w(px(232.))
    });
    Some((menu, (lines, 3)))
}

/// The speed menu of one of Tablo's bars: where its button is, the menu while it is open, and
/// the one on its way out.
#[derive(Default)]
pub struct SpeedMenu {
    /// Its button, as it was drawn last.
    button: Rc<Cell<Bounds<Pixels>>>,
    open: Option<(Entity<PopupMenu>, Point<Pixels>, Subscription)>,
    gone: Option<(Entity<PopupMenu>, Point<Pixels>)>,
    /// What had the focus before the menu took it.
    back: Option<FocusHandle>,
}

impl SpeedMenu {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// For the button: says where it is drawn.
    pub fn probe(&self) -> impl IntoElement + use<> {
        let at = self.button.clone();
        canvas(move |b, _, _| at.set(b), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full()
    }

    /// A press on the button: the menu opens under it (`up`: over it, in a bar at the window's
    /// bottom), or goes when it was there (the press itself has closed it by then).
    pub fn press<V: 'static>(
        view: &mut V,
        of: fn(&mut V) -> &mut SpeedMenu,
        model: &Entity<AppModel>,
        up: bool,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let me = of(view);
        if me.gone.is_some() {
            return;
        }
        if let Some((menu, _, _)) = &me.open {
            let menu = menu.clone();
            menu.update(cx, |_, cx| cx.emit(DismissEvent));
            return;
        }
        let b = me.button.get();
        let Some((menu, _)) = build(model, window, cx) else {
            return;
        };
        let at = if up {
            point(b.right(), b.top() - px(4.))
        } else {
            point(b.right(), b.bottom() + px(4.))
        };
        let sub = cx.subscribe_in(&menu, window, move |view, _, _: &DismissEvent, window, cx| {
            let me = of(view);
            // It leaves as it was drawn; the subscription goes with it.
            me.gone = me.open.take().map(|(menu, at, _)| (menu, at));
            if let Some(back) = me.back.take() {
                window.focus(&back, cx);
            }
            cx.notify();
        });
        let fh = menu.read(cx).focus_handle(cx);
        let back = window.focused(cx);
        window.focus(&fh, cx);
        let me = of(view);
        me.back = back;
        me.open = Some((menu, at, sub));
        cx.notify();
    }

    /// Esc reaches the bar as the window's own key: it closes the menu. True when it was open.
    pub fn close(&self, cx: &mut App) -> bool {
        let Some((menu, _, _)) = &self.open else {
            return false;
        };
        menu.clone().update(cx, |_, cx| cx.emit(DismissEvent));
        true
    }

    /// The menu this frame, over everything; none once it has left.
    pub fn draw(
        &mut self,
        id: &'static str,
        up: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let v = anim::pop(window, cx, id, self.open.is_some());
        if v.is_none() {
            self.gone = None;
        }
        let open = self.open.as_ref().map(|(m, at, _)| (m.clone(), *at, true));
        let gone = self.gone.clone().map(|(m, at)| (m, at, false));
        let (v, (menu, at, live)) = v.zip(open.or(gone))?;
        let card = div()
            .relative()
            .debug_selector(|| "speed-menu".into())
            .child(menu)
            // On its way out it is only a picture: it takes no clicks.
            .when(!live, |d| d.child(div().absolute().inset_0().occlude()));
        Some(
            deferred(
                anchored()
                    .anchor(if up {
                        Anchor::BottomRight
                    } else {
                        Anchor::TopRight
                    })
                    .position(at)
                    .snap_to_window_with_margin(px(8.))
                    .child(anim::popped(card, v, up)),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{TEST_LOCK, set_lang};

    #[test]
    fn a_whole_limit_has_no_tenths() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::Ru);
        let said = |k| kib(k).replace('\u{a0}', " ");
        assert_eq!(said(20 * 1024), "20 МБ/с");
        assert_eq!(said(1536), "1,5 МБ/с");
        assert_eq!(said(512), "512 КБ/с");
        set_lang(Lang::PtBr);
        assert_eq!(said(20 * 1024), "20 MB/s");
        assert_eq!(said(1536), "1,5 MB/s");
        assert_eq!(said(512), "512 KB/s");
        set_lang(Lang::En);
        assert_eq!(kib(1024).replace('\u{a0}', " "), "1 MB/s");
    }

    #[test]
    fn a_limit_of_ones_own_stands_among_the_steps() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let on = |now| {
            choices(now, &UP_STEPS)
                .into_iter()
                .filter(|(_, _, on)| *on)
                .map(|(label, k, _)| (label, k))
                .collect::<Vec<_>>()
        };
        assert_eq!(on(Some(None)), [("No limit".to_owned(), None)]);
        assert_eq!(on(Some(Some(512))), [(kib(512), Some(512))]);
        let own = choices(Some(Some(700)), &UP_STEPS);
        let order: Vec<_> = own.iter().map(|(_, k, _)| *k).collect();
        assert_eq!(
            order,
            [None, Some(256), Some(512), Some(700), Some(1024), Some(2048), Some(5120)]
        );
        // Quiet mode holds it: none of these is in effect.
        assert!(on(None).is_empty());
    }
}
