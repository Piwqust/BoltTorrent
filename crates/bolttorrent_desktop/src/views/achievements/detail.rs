//! The panel on the right of the window of awards: the picked one, large, in full. Earned: when, which
//! it was, and what that day brought. Not earned yet: how far it is, and when it comes if
//! things go on as they do. Under that the path it is a step of, each step a way to that one.

use chrono::{Days, NaiveDate};
use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px,
};

use super::{
    accent,
    art::{self, Place, Shown},
    copy, done_color,
    gallery::{AchievementsView, PANEL_PAD, Room, dress},
    paths, stage::Stage, tier_color,
};
use crate::{
    api::{AwardState, DayTotal, Metric},
    format,
    i18n::{L, Lf},
    model::AppModel,
    prefs::Look,
    theme::{self, KeyStop as _, Palette, Words as _},
    views::{dialogs, stats::shelf::Ahead, tablo::meters},
};

/// A step's trophy in the panel, and the air round it.
const STEP_TROPHY: f32 = 52.;
const STEP_PAD: f32 = 3.;
/// The empty edge of the big trophy's square: what is round it comes nearer by that.
const EDGE: f32 = 12.;
/// The pace is that of so many last days.
const LATELY: u64 = 30;

/// The award, and the list it is in.
pub struct Of<'a> {
    pub s: &'a AwardState,
    pub list: &'a [AwardState],
    pub ahead: &'a [Ahead<'a>],
    pub room: Room,
    /// How far its words have faded in.
    pub fade: f32,
}

/// What an award not earned yet waits for, if things go on as they do. None: nobody can tell.
fn forecast(s: &AwardState, value: u64, days: &[DayTotal], today: NaiveDate) -> Option<String> {
    let left = s.target.saturating_sub(value);
    if left == 0 || s.secret() {
        return None;
    }
    let on = |n: u64| Some(format::day_month_year(today.checked_add_days(Days::new(n))?));
    match s.award.rule().metric {
        Metric::Age => Some(Lf!("It comes on {day}", "Придёт {day}", day = on(left)?)),
        // A year of days is no forecast.
        Metric::Streak if left <= 400 => {
            Some(Lf!("Without a missed day, on {day}", "Без пропусков — {day}", day = on(left)?))
        }
        m @ (Metric::Uploaded | Metric::Downloaded) => {
            let from = (today - Days::new(LATELY)).to_string();
            let lately = days.iter().filter(|d| d.date > from);
            let sum: u64 = lately.map(|d| if m == Metric::Uploaded { d.up } else { d.down }).sum();
            // The first day of the history may be nearer than that.
            let first = days.first().and_then(|d| format::parse_ymd(&d.date))?;
            let known = ((today - first).num_days().max(0) as u64 + 1).min(LATELY);
            if known < 7 || sum == 0 {
                return None;
            }
            let n = (left as f64 / (sum as f64 / known as f64)).ceil() as u64;
            let when = match n {
                0..=60 => format::count(n.max(1), ["day", "days"], ["день", "дня", "дней"]),
                61..=720 => format::count(n / 30, ["month", "months"], ["месяц", "месяца", "месяцев"]),
                721..=7200 => format::count(n / 365, ["year", "years"], ["год", "года", "лет"]),
                _ => return None,
            };
            Some(Lf!("At the pace of this month, in about {when}", "Если и дальше так, примерно через {when}"))
        }
        _ => None,
    }
}

/// Which award it was, by the day it came: 1 is the first of all.
fn nth(s: &AwardState, list: &[AwardState]) -> usize {
    let at = |s: &AwardState| (s.earned_unix, s.award as usize);
    1 + list.iter().filter(|o| o.earned() && at(o) < at(s)).count()
}

/// The little things that are known of an earned one.
fn facts(s: &AwardState, list: &[AwardState], days: &[DayTotal]) -> Vec<(&'static str, String)> {
    let Some(at) = s.earned_unix else {
        return Vec::new();
    };
    let (n, all) = (nth(s, list), list.iter().filter(|s| s.earned()).count());
    let mut out = vec![("trophy", if n == 1 {
        L("The first of all your awards", "Самая первая ваша награда").to_owned()
    } else {
        Lf!("Number {n} of your {all} awards", "Ваша награда №\u{a0}{n} из {all}")
    })];
    let date = format::local(at).date_naive().to_string();
    if let Some(day) = days.iter().find(|d| d.date == date).filter(|d| d.up + d.down > 0) {
        let (up, down) = (format::bytes(day.up), format::bytes(day.down));
        out.push(("chart-column", Lf!("That day: ↑ {up}, ↓ {down}", "В тот день: ↑ {up}, ↓ {down}")));
    }
    out
}

/// `s` says it, small, with its icon.
fn fact(icon: &'static str, text: String, p: &Palette) -> Div {
    div()
        .flex()
        .justify_center()
        .gap(px(7.))
        .text(12., 17.)
        .text_color(p.text_2)
        .child(theme::svg_icon(icon, 16., p.text_3).flex_shrink_0().mt(px(0.5)))
        .child(div().min_w_0().child(text))
}

fn state(of: &Of, days: &[DayTotal], today: NaiveDate, p: &Palette) -> Div {
    let s = of.s;
    let hidden = copy::hidden(s);
    let column = div().w_full().col().gap(px(6.));
    if let Some(at) = s.earned_unix {
        let when = copy::earned_on(at);
        let text = if s.past {
            Lf!("Earned from history, {when}", "Получено по истории, {when}")
        } else {
            Lf!("Earned {when}", "Получено {when}")
        };
        // The words wrap under a bigger text instead of running out of the panel.
        let earned = div()
            .middle()
            .gap(px(8.))
            .text_size(theme::fs(12.5))
            .text_color(p.text)
            .child(theme::svg_icon("circle-check", 16., done_color(p)).flex_shrink_0())
            .child(div().min_w_0().child(text));
        return column.child(earned).children(facts(s, of.list, days).into_iter().map(|(icon, t)| fact(icon, t, p)));
    }
    let ahead = of.ahead.iter().find(|a| a.state.award == s.award);
    let value = ahead.map_or(s.value, |a| a.value);
    if let Some(progress) = copy::progress(s) {
        return column
            .child(meters::meter(s.fraction(), 6., accent(p), p.piece_miss).w_full())
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(theme::fs(12.))
                    .text_color(p.text_2)
                    .child(progress)
                    .child(format::percent(f64::from(s.fraction()))),
            )
            .children(forecast(s, value, days, today).map(|t| fact("calendar-days", t, p)));
    }
    column.child(
        div()
            .text_center()
            .text_size(theme::fs(12.5))
            .text_color(p.text_2)
            .child(if hidden {
                L("Not found yet", "Ещё не найдена")
            } else {
                L("Not earned yet", "Ещё не получена")
            }),
    )
}

/// The path of the picked one, its steps side by side.
fn steps(of: &Of, stage: &Entity<Stage>, p: &Palette, cx: &mut Context<AchievementsView>) -> Option<Div> {
    let path = paths::path_of(of.list, of.s)?;
    let classic = p.look == Look::Classic;
    let press = p.raise_3;
    let radius = theme::r(if classic { 4. } else { 8. });
    // All in one row: a long path's steps are a little smaller.
    let n = path.steps.len() as f32;
    let w = ((of.room.panel - 2. * PANEL_PAD - 2. - 2. * (n - 1.)) / n - 2. * STEP_PAD).min(STEP_TROPHY).floor();
    let mut row = div().flex().justify_center().gap(px(2.));
    for s in &path.steps {
        let a = s.award;
        let place = Place::Step(a);
        let on_stage = stage.clone();
        let picked = a == of.s.award;
        let light = (!picked).then(|| stage.read(cx).slots.ground(place, radius));
        row = row.child(
            div()
                .id(SharedString::from(format!("ach-step-{}", a.rule().key)))
                .debug_selector(|| format!("ach-step-{}", a.rule().key))
                .relative()
                .p(px(STEP_PAD))
                .rounded(radius)
                .map(|d| if picked { d.bg(p.raise_3) } else { d.active(move |d| d.bg(press)) })
                .children(light)
                .cursor_pointer()
                .key_stop()
                .child(stage.read(cx).slots.slot(place, a, dress(s, of.ahead), w))
                .on_hover(move |over, _, cx| on_stage.update(cx, |s, cx| s.hover(place, *over, cx)))
                .on_click(cx.listener(move |this, _, _, cx| this.pick(a, cx))),
        );
    }
    let at = path.steps.iter().position(|s| s.award == of.s.award).map_or(1, |i| i + 1);
    let said = Lf!("Step {at} of {all}", "Ступень {at} из {all}", all = path.steps.len());
    // What comes after the one picked, where that one is behind.
    let next = path.next().filter(|_| of.s.earned()).map(|i| {
        let s = path.steps[i];
        let value = of.ahead.iter().find(|a| a.state.award == s.award).map_or(s.value, |a| a.value);
        Lf!("Next: {name}. {left}", "Дальше: {name}. {left}", name = copy::name(s), left = copy::left(s, value))
    });
    let line = |text: String| div().text_center().text(12., 16.).text_color(p.text_3).child(text);
    Some(div().w_full().col().gap(px(6.)).child(line(said)).child(row).children(next.map(line)))
}

pub fn panel(
    of: &Of,
    model: &Entity<AppModel>,
    stage: &Entity<Stage>,
    scroll: &ScrollHandle,
    p: &Palette,
    cx: &mut Context<AchievementsView>,
) -> AnyElement {
    let s = of.s;
    let classic = p.look == Look::Classic;
    let hidden = copy::hidden(s);
    let mut kicker = vec![copy::group_name(s.group).to_owned()];
    if let Some(t) = s.tier
        && !hidden
    {
        kicker.insert(0, copy::tier_name(t).to_owned());
    }
    let state = {
        let today = crate::clock::local().date_naive();
        state(of, &model.read(cx).charts.daily, today, p)
    };
    let steps = steps(of, stage, p, cx);
    let (on_hover, on_press) = (stage.clone(), stage.clone());
    let plays = art::plays(s.award, Shown::of(s)) > 0 && !cx.reduce_motion();
    let trophy = div()
        .id("ach-trophy")
        .debug_selector(|| format!("ach-picked-{}", s.award.rule().key))
        .mb(px(-EDGE))
        .flex_shrink_0()
        .rounded(theme::r(if classic { 6. } else { 14. }))
        .child(stage.read(cx).slots.slot(Place::Panel, s.award, dress(s, of.ahead), of.room.trophy))
        .on_hover(move |over, _, cx| on_hover.update(cx, |s, cx| s.hover(Place::Panel, *over, cx)))
        // A press or Enter: another of its plays.
        .when(plays, |d| {
            d.cursor_pointer().key_stop().on_click(move |_, _, cx| on_press.update(cx, |s, cx| s.touch(Place::Panel, cx)))
        });
    let words = div()
        .opacity(of.fade)
        .col()
        .items_center()
        .gap(px(4.))
        .text_center()
        .child(
            div()
                .text_size(theme::fs(12.))
                .text_color(match s.tier {
                    Some(t) if !hidden => tier_color(t, p),
                    _ => p.text_3,
                })
                .font_weight(FontWeight::MEDIUM)
                .child(kicker.join(" · ")),
        )
        .child(
            div()
                .font_family(theme::font_display())
                .text(22., 28.)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .child(copy::name(s)),
        )
        .child(div().text(13.5, 19.).text_color(p.text_2).child(copy::rule_text(s)));
    div()
        .relative()
        .w(px(of.room.panel))
        .flex_shrink_0()
        .min_h_0()
        .col()
        .rounded(theme::r(if classic { 6. } else { 14. }))
        .bg(p.bg_2)
        .border_1()
        .border_color(p.line)
        .overflow_hidden()
        .child(
            div()
                .id("ach-detail")
                .track_scroll(scroll)
                .key_scroll(scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .col()
                .items_center()
                .gap(px(12.))
                .px(px(PANEL_PAD))
                .pb(px(PANEL_PAD))
                // Not a margin above the trophy: the scroll would count it as something to scroll to.
                .pt(px(PANEL_PAD - EDGE))
                // Picking another award is quick and frequent: the panel's words only fade in. The
                // trophies change at once: a big picture that dims and comes back is a blink.
                .child(trophy)
                .child(words)
                .child(state.opacity(of.fade))
                // At the foot of the panel, whatever is over it.
                .children(steps.map(|d| d.mt_auto())),
        )
        .children(dialogs::scroll_thumb(scroll, p.line_2))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::Award,
        i18n::{Lang, own_lang, set_lang},
    };

    fn state(award: Award, value: u64, earned: Option<u64>) -> AwardState {
        let r = award.rule();
        AwardState {
            award,
            group: r.group,
            tier: r.tier,
            unit: r.metric.unit(),
            value,
            target: r.target,
            earned_unix: earned,
            past: false,
            seen: true,
        }
    }

    #[test]
    fn it_tells_when_an_award_comes_only_where_it_can() {
        let _g = own_lang();
        set_lang(Lang::En);
        let today = format::parse_ymd("2026-12-25").unwrap();
        let day = |back: u64, up: u64| DayTotal {
            date: (today - Days::new(back)).to_string(),
            up,
            ..DayTotal::default()
        };
        let days: Vec<DayTotal> = (0..60).rev().map(|b| day(b, 10 << 30)).collect();
        let said = |a: Award, v: u64, days: &[DayTotal]| forecast(&state(a, v, None), v, days, today);
        assert_eq!(said(Award::Veteran, 364, &days).as_deref(), Some("It comes on 26 Dec 2026"));
        assert_eq!(said(Award::Streak30, 20, &days).as_deref(), Some("Without a missed day, on 4 Jan 2027"));
        // 100 GB to go at 10 GB a day.
        let near = said(Award::Up1T, 924 << 30, &days);
        assert_eq!(near.as_deref(), Some("At the pace of this month, in about 10 days"));
        let far = said(Award::Up10T, 0, &days);
        assert_eq!(far.as_deref(), Some("At the pace of this month, in about 2 years"));
        // A history of five days, nothing sent, a hundred of something that has no pace, a secret.
        assert_eq!(said(Award::Up1T, 0, &days[55..]), None);
        assert_eq!(said(Award::Down1T, 0, &days), None);
        assert_eq!(said(Award::Copies100, 50, &days), None);
        assert_eq!(said(Award::Jackpot, 0, &days), None);
        set_lang(Lang::Ru);
    }

    #[test]
    fn an_earned_one_knows_its_number_and_its_day() {
        let _g = own_lang();
        set_lang(Lang::En);
        let at = 1_782_000_000;
        let list = [
            state(Award::Feeds, 2, Some(at)),
            state(Award::FirstCopy, 100, Some(at - 9)),
            state(Award::Up1T, 0, None),
        ];
        let date = format::local(at).date_naive().to_string();
        let days = [DayTotal { date, up: 3 << 30, down: 1 << 30, ..DayTotal::default() }];
        let said = |i: usize| facts(&list[i], &list, &days).into_iter().map(|(_, t)| t).collect::<Vec<_>>();
        assert_eq!(said(0), ["Number 2 of your 2 awards", "That day: ↑ 3.0\u{a0}GB, ↓ 1.0\u{a0}GB"]);
        assert_eq!(said(1)[0], "The first of all your awards");
        assert!(said(2).is_empty());
        set_lang(Lang::Ru);
    }
}
