//! The rules new downloads go by, each changed right here: how many run at once, how long the finished
//! ones are shared, and the disk they land on with the room left there.

use super::*;
use crate::{
    api::ShareTry,
    model::Lane,
    views::{after::After as _, removals, tablo::meters::meter},
};

/// How many may download at once (as in Settings, and as the engine takes it).
const AT_ONCE: std::ops::RangeInclusive<u32> = 1..=10;
/// The steps of "seed up to"; past the last there is no limit. The ones Settings offers.
const RATIOS: [f32; 5] = [0., 1., 1.5, 2., 3.];

/// The next limit up or down; a value of somebody's own goes to the step beside it.
fn ratio_step(now: Option<f32>, up: bool) -> Option<Option<f32>> {
    const NEAR: f32 = 0.001;
    match (now, up) {
        (None, true) => None,
        (None, false) => Some(RATIOS.last().copied()),
        (Some(v), true) => Some(RATIOS.iter().copied().find(|r| *r > v + NEAR)),
        (Some(v), false) => RATIOS.iter().rev().copied().find(|r| *r < v - NEAR).map(Some),
    }
}

fn ratio_word(limit: Option<f32>) -> String {
    match limit {
        None => L("no limit", "без\u{a0}предела").to_owned(),
        Some(0.) => L("don't seed", "не\u{a0}раздавать").to_owned(),
        Some(r) => ratio(f64::from(r)),
    }
}

/// Saves the limit, after asking about the downloads it would remove at once (`views::removals`).
fn set_ratio(m: &mut AppModel, limit: Option<f32>, cx: &mut Context<AppModel>) {
    let Some(s) = m.snap.as_deref().map(|s| &s.settings) else { return };
    let next = ShareTry {
        share: s.share.clone(),
        ratio: limit,
        seed_time_mins: s.default_seed_time_mins,
        categories: None,
    };
    let save = move |m: &mut AppModel, cx: &mut Context<AppModel>| {
        let _ = m.save_engine_settings(
            Lane::Settings,
            L("Couldn't change the ratio limit", "Не удалось сменить предел раздачи"),
            move |s| s.default_ratio_limit = limit,
            move |b| b.settings().set_default_ratio(limit),
            cx,
        );
    };
    if !removals::possible(m, &next) {
        return save(m, cx);
    }
    let answer = removals::ask(m, next, false, cx);
    cx.after(answer, move |m, go, cx| {
        if go {
            save(m, cx);
        }
    });
}

fn set_at_once(m: &mut AppModel, n: u32, cx: &mut Context<AppModel>) {
    let _ = m.save_engine_settings(
        Lane::Settings,
        L("Couldn't change the queue", "Не удалось изменить очередь"),
        move |s| s.max_active_downloads = n,
        move |b| b.settings().set_max_active(n),
        cx,
    );
}

/// A press on − or +.
type Turn = std::rc::Rc<dyn Fn(&mut AppModel, &mut Context<AppModel>)>;

impl SideView {
    pub(super) fn rules_card(
        &self,
        r: &Rules,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let settings = action("side-rules", L("Settings", "Настройки"), p)
            .on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, |m, cx| {
                    m.open_settings_at(SettingsSection::Connections, "set-num-Downloads", cx)
                });
            }))
            .into_any_element();
        let n = r.at_once;
        let at_once = |to: Option<u32>| {
            let to = to.filter(|to| AT_ONCE.contains(to))?;
            Some(std::rc::Rc::new(move |m: &mut AppModel, cx: &mut Context<AppModel>| set_at_once(m, to, cx)) as Turn)
        };
        let seed = |up: bool| {
            let to = ratio_step(r.ratio, up)?;
            Some(std::rc::Rc::new(move |m: &mut AppModel, cx: &mut Context<AppModel>| set_ratio(m, to, cx)) as Turn)
        };
        card(L("New downloads", "Новые загрузки"), Some("list-ordered"), Some(settings), p)
            .right_menu(right::of(&self.model, right::queue))
            .child(
                div()
                    .col()
                    .gap(px(6.))
                    .text(12.5, 17.)
                    .child(self.stepper(
                        "side-at-once",
                        L("At a time", "Качать по"),
                        n.to_string(),
                        [at_once(n.checked_sub(1)), at_once(n.checked_add(1))],
                        p,
                        cx,
                    ))
                    .child(self.stepper(
                        "side-ratio",
                        L("Seed up to", "Раздавать до"),
                        ratio_word(r.ratio),
                        [seed(false), seed(true)],
                        p,
                        cx,
                    ))
                    .children(r.disk.as_ref().map(|d| self.disk_row(d, p, cx))),
            )
    }

    /// A name, and its value between − and +.
    fn stepper(
        &self,
        id: &'static str,
        name: &'static str,
        value: String,
        [less, more]: [Option<Turn>; 2],
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let button = |icon: &'static str, end: &'static str, turn: Option<Turn>, cx: &mut Context<Self>| {
            let on = turn.is_some();
            div()
                .named(format!("{id}-{end}"))
                .size(px(24.))
                .middle()
                .rounded(theme::r(6.))
                .text_color(if on { p.text_2 } else { p.faint })
                .when(on, |d| {
                    d.cursor_pointer().key_stop().touch(p.raise_2, p.text, theme::r(6.))
                })
                .child(theme::svg_icon_inherit(icon, 12.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(turn) = turn.clone() {
                        this.model.update(cx, |m, cx| turn(m, cx));
                    }
                }))
        };
        div()
            .row(8.)
            .child(div().rest().text_color(p.text_2).child(name))
            .child(
                div()
                    .flex_shrink_0()
                    .row(0.)
                    .p(px(1.))
                    .rounded(theme::r(8.))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.line)
                    .child(button("minus", "less", less, cx))
                    .child(
                        div()
                            .min_w(theme::fs(76.))
                            .px(px(4.))
                            .middle()
                            .whitespace_nowrap()
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_features(theme::tnum())
                            .text_color(p.text)
                            .child(value),
                    )
                    .child(button("plus", "more", more, cx)),
            )
    }

    /// Where they land: the folder, the room left, and how full the disk is. A press frees some.
    fn disk_row(&self, d: &Room, p: &Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (ink, fill) = if d.short { (p.amber, p.amber) } else { (p.text, p.text_3) };
        let disk = d.disk.clone();
        self.pressable("side-disk", p)
            .mx(px(-6.))
            .py(px(5.))
            .col()
            .gap(px(5.))
            .child(
                div()
                    .row(8.)
                    .child(theme::svg_icon("hard-drive", 16., p.text_3))
                    .child(div().rest().truncate().text_color(p.text_2).child(d.folder.clone()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .font_features(theme::tnum())
                            .text_color(ink)
                            .child(d.left.clone()),
                    ),
            )
            .children(d.full.map(|full| meter(f32::from(full) / 100., 4., fill, p.piece_miss).w_full()))
            .tooltip(tip(L("Free up space", "Освободить место")))
            .on_click(cx.listener(move |this, _, _, cx| {
                let disk = Some(disk.clone()).filter(|d| !d.is_empty());
                this.model.update(cx, |m, cx| m.open_space(disk, cx));
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_goes_by_the_steps_of_settings() {
        let up = |v| ratio_step(v, true);
        let down = |v| ratio_step(v, false);
        assert_eq!(up(Some(2.)), Some(Some(3.)));
        assert_eq!(up(Some(3.)), Some(None), "then there is no limit");
        assert_eq!((up(None), down(None)), (None, Some(Some(3.))));
        assert_eq!((down(Some(1.)), down(Some(0.))), (Some(Some(0.)), None));
        // One typed in Settings.
        assert_eq!((up(Some(2.4)), down(Some(2.4))), (Some(Some(3.)), Some(Some(2.))));
        assert_eq!((up(Some(7.)), down(Some(7.))), (Some(None), Some(Some(3.))));
    }
}
