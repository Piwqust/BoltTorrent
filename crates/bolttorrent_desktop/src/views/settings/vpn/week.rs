//! «Последние 7 дней»: a strip with the times when the VPN was there and when it was gone and the torrents waited.
//! What is not known (BoltTorrent was closed, the computer slept) is an empty place. The strip is to scale, so that
//! an hour is as long as an hour. A loss stands out over the rest, by its height as well as by its colour, and one too
//! short to be seen is a little wider than it was. What a part says stands under it while the pointer is on it, and the
//! last loss while it is on none.
//!
//! It is drawn from what the service remembers (`bolttorrent_services::vpn`), and moves for the hand alone.

use std::{cell::Cell, rc::Rc, time::UNIX_EPOCH};

use gpui_kit::{
    AnyElement, Bounds, Context, Div, FontWeight, InteractiveElement as _, IntoElement as _, MouseMoveEvent, ParentElement as _,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, prelude::FluentBuilder as _, px,
};

use super::{SettingsView, ui};
use crate::{
    api::{Had, VpnSpan, WEEK_SECS},
    format,
    i18n::{L, Lf},
    motion,
    theme::{self, Palette, Words as _},
    views::tablo::meters::Snap,
};

/// How it was for a while, for those torrents that the window speaks of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Was {
    On,
    /// On, and peers saw the usual address.
    Open,
    /// The torrents waited: the downloads, the seeds or both.
    Gone(Whose),
    /// None was in use.
    Straight,
    /// BoltTorrent was closed, or the computer slept.
    Closed,
    /// Before anything was remembered.
    Before,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whose {
    All,
    Downloads,
    Seeds,
}

/// A part of the strip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Part {
    from: u64,
    to: u64,
    was: Was,
    /// It is so now.
    now: bool,
}

/// How far the pointer may be from a part too narrow to hit.
const REACH: f32 = 4.;
/// The least that a loss takes, and what goes on now: one that began a minute ago is seen.
const LEAST: f32 = 4.;
/// The strip, and how far a loss stands over it.
const HEIGHT: f32 = 28.;
const OVER: f32 = 7.;
const SPLINTER: f32 = 2.;
/// Two hours each, or a multiple of that where there is less room.
const CELLS: usize = 84;

#[derive(Default)]
pub(super) struct Strip {
    /// Where it was laid out.
    room: Rc<Cell<Option<Bounds<Pixels>>>>,
    pointed: Option<Part>,
    /// The part that was pointed at last: it stays lit while the light goes.
    last: Option<Part>,
}

fn of(span: &VpnSpan, air: bool) -> Was {
    let a = if air { span.air } else { Had::None };
    match (span.downloads, a) {
        (Had::Open, _) | (_, Had::Open) => Was::Open,
        (Had::Gone, Had::Gone) => Was::Gone(Whose::All),
        // Without Air the downloads are all there is.
        (Had::Gone, _) if !air => Was::Gone(Whose::All),
        (Had::Gone, _) => Was::Gone(Whose::Downloads),
        (_, Had::Gone) => Was::Gone(Whose::Seeds),
        (Had::None, Had::None) => Was::Straight,
        _ => Was::On,
    }
}

/// The week before `now` without a hole, oldest first. Empty: no VPN was used in it.
fn parts(week: &[VpnSpan], air: bool, now: u64) -> Vec<Part> {
    let begins = now.saturating_sub(WEEK_SECS);
    let mut out: Vec<Part> = Vec::new();
    let mut put = |part: Part| match out.last_mut() {
        Some(last) if last.was == part.was && last.to == part.from => (last.to, last.now) = (part.to, part.now),
        _ if part.to > part.from || part.now => out.push(part),
        _ => {}
    };
    let mut at = begins;
    let mut known = false;
    for span in week.iter().filter(|s| s.to.is_none_or(|to| to > begins)) {
        let to = span.to.unwrap_or(now).min(now);
        if span.from > at {
            let was = if known { Was::Closed } else { Was::Before };
            put(Part { from: at, to: span.from, was, now: false });
        }
        put(Part { from: span.from, to, was: of(span, air), now: span.to.is_none() });
        (at, known) = (to, true);
    }
    if known && at < now {
        put(Part { from: at, to: now, was: Was::Closed, now: false });
    }
    let used = |p: &Part| matches!(p.was, Was::On | Was::Open | Was::Gone(_));
    if out.iter().any(used) { out } else { Vec::new() }
}

/// Where `part` lies on a strip `w` wide.
fn place(part: &Part, w: f32, now: u64) -> (f32, f32) {
    let begins = now.saturating_sub(WEEK_SECS);
    let x = |t: u64| t.saturating_sub(begins) as f32 / WEEK_SECS as f32 * w;
    let (x0, x1) = (x(part.from), x(part.to));
    let least = if part.now || matches!(part.was, Was::Gone(_) | Was::Open) { LEAST } else { 0. };
    let more = ((least - (x1 - x0)) / 2.).max(0.);
    // At the end of the strip it grows to the left.
    let x1 = (x1 + more).min(w);
    ((x0 - more).min(x1 - least).max(0.), x1)
}

/// The part under `x`: a loss first, for it can be narrower than a pointer.
fn at(parts: &[Part], x: f32, w: f32, now: u64) -> Option<Part> {
    let far = |p: &Part| {
        let (x0, x1) = place(p, w, now);
        (x0 - x).max(x - x1).max(0.)
    };
    let bad = parts.iter().filter(|p| matches!(p.was, Was::Gone(_) | Was::Open) && far(p) <= REACH);
    let near = bad.min_by(|a, b| far(a).total_cmp(&far(b)));
    near.or_else(|| parts.iter().find(|p| far(p) <= 0.)).copied()
}

/// "13:05" today, "Thu, 24 Dec, 13:05" before.
fn moment(at: u64, now: u64) -> String {
    let (day, clock) = (format::local(at).date_naive(), format::clock(at, false));
    if day == format::local(now).date_naive() { clock } else { Lf!("{day}, {clock}", "{day}, {clock}", day = format::day(day)) }
}

fn when(part: &Part, now: u64) -> String {
    let day = |t| format::local(t).date_naive();
    let (from, to) = (moment(part.from, now), moment(part.to, now));
    if day(part.from) == day(part.to) {
        let to = format::clock(part.to, false);
        return format!("{from}–{to}");
    }
    format!("{from} – {to}")
}

/// What a part says.
fn says(part: &Part, now: u64) -> String {
    let time = format::duration(part.to.saturating_sub(part.from));
    if part.now {
        let from = moment(part.from, now);
        return match part.was {
            Was::On => Lf!("On since {from}, for {time}", "Работает с {from}, уже {time}"),
            Was::Open => Lf!("Since {from} peers see your usual address, for {time}", "С {from} пиры видят ваш обычный адрес, уже {time}"),
            Was::Gone(Whose::All) => Lf!("Gone since {from}, for {time}: the torrents wait", "Нет с {from}, уже {time}: торренты ждут"),
            Was::Gone(Whose::Downloads) => {
                Lf!("Gone since {from}, for {time}: your downloads wait", "Нет с {from}, уже {time}: ваши загрузки ждут")
            }
            Was::Gone(Whose::Seeds) => Lf!("Gone since {from}, for {time}: your seeds wait", "Нет с {from}, уже {time}: ваши раздачи ждут"),
            _ => Lf!("Off since {from}, for {time}", "Выключен с {from}, уже {time}"),
        };
    }
    let when = when(part, now);
    match part.was {
        Was::On => Lf!("{when} · on for {time}", "{when} · работал {time}"),
        Was::Open => Lf!("{when} · on for {time}, and peers saw your usual address", "{when} · работал {time}, но пиры видели ваш обычный адрес"),
        Was::Gone(Whose::All) => Lf!("{when} · gone for {time}, the torrents waited", "{when} · не было {time}, торренты ждали"),
        Was::Gone(Whose::Downloads) => {
            Lf!("{when} · gone for {time}, your downloads waited", "{when} · не было {time}, ваши загрузки ждали")
        }
        Was::Gone(Whose::Seeds) => Lf!("{when} · gone for {time}, your seeds waited", "{when} · не было {time}, ваши раздачи ждали"),
        Was::Straight => Lf!("{when} · no VPN was in use", "{when} · VPN был выключен"),
        Was::Closed => Lf!("{when} · BoltTorrent was closed, or the computer slept", "{when} · BoltTorrent был закрыт или компьютер спал"),
        Was::Before => Lf!("Nothing is remembered from before {to}", "До {to} ничего не записано", to = moment(part.to, now)),
    }
}

/// The week in a few words, and whether it is bad news.
fn sum(parts: &[Part], now: u64) -> (String, bool) {
    let long = |is: fn(&Was) -> bool| {
        let of = parts.iter().filter(|p| is(&p.was));
        of.fold((0u64, 0u64), |(n, secs), p| (n + 1, secs + p.to.saturating_sub(p.from)))
    };
    let (open, seen) = long(|w| *w == Was::Open);
    if open > 0 {
        let time = format::duration(seen);
        return (Lf!("Peers saw your usual address for {time}", "Пиры видели ваш обычный адрес {time}"), true);
    }
    let (n, secs) = long(|w| matches!(w, Was::Gone(_)));
    let time = format::duration(secs);
    let said = match n {
        0 => {
            // A VPN of an hour has an hour, and no more is claimed for it.
            let said = match parts.first().filter(|p| p.was == Was::Before) {
                Some(p) => Lf!("Since {from} it never went away", "С {from} ни разу не пропадал", from = moment(p.to, now)),
                None => L("It never went away", "Ни разу не пропадал").to_owned(),
            };
            return (said, false);
        }
        1 => Lf!("Gone once, for {time}", "Пропадал один раз, на {time}"),
        n => {
            let times = crate::i18n::count(n, ["time", "times"], ["раз", "раза", "раз"]);
            Lf!("Gone {times}, for {time} in all", "Пропадал {times}, всего на {time}")
        }
    };
    (said, false)
}

fn now_unix() -> u64 {
    crate::clock::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl SettingsView {
    /// The strip with its heading. None: no VPN was used in these days, so there is nothing to show.
    pub(super) fn vpn_week(&self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (now, air) = (now_unix(), self.air_on(cx));
        let parts = parts(&self.vpn.view.as_ref()?.week, air, now);
        if parts.is_empty() {
            return None;
        }
        let strip = &self.vpn.strip;
        // The clock went on since: the same part is a little longer now.
        let same = |a: &Part, b: &Part| a.from == b.from && a.was == b.was;
        let pointed = strip.pointed.and_then(|at| parts.iter().find(|p| same(p, &at)).copied());
        // Over a place where nothing is known nothing is lit, and so nothing steps back.
        let seen = |p: &Part| !matches!(p.was, Was::Closed | Was::Before);
        let lit = motion::tween(window, cx, "set-vpn-week-lit", if pointed.as_ref().is_some_and(seen) { 1. } else { 0. }, motion::HOVER);
        let shown = pointed.filter(seen).or(strip.last.filter(|_| lit > 0.));
        let (warn, red) = (ui::warn_color(p), p.red);
        let color = |was: Was| match was {
            Was::On => p.k.opacity(0.9),
            Was::Open => red,
            Was::Gone(_) => super::top::amber_ground(p),
            Was::Straight => p.text_3.opacity(0.45),
            Was::Closed | Was::Before => gpui_kit::transparent_black(),
        };
        // The one under the pointer keeps its colour, the others step back.
        let paint: Vec<(Part, gpui_kit::Hsla)> = parts
            .iter()
            .map(|part| {
                let back = shown.is_some_and(|at| !same(part, &at));
                (*part, color(part.was).opacity(if back { 1. - 0.6 * lit } else { 1. }))
            })
            .collect();
        let (room, ground) = (strip.room.clone(), p.raise_2);
        let bar = canvas(
            move |b, _, _| room.set(Some(b)),
            move |b, (), window, _| draw(b, &paint, ground, now, window),
        )
        .w_full()
        .h(px(HEIGHT + OVER));
        let of = parts.clone();
        let bar = div()
            .named("set-vpn-week")
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                let strip = &mut this.vpn.strip;
                let Some(b) = strip.room.get() else { return };
                let (x, w) = ((e.position.x - b.left()).as_f32(), b.size.width.as_f32());
                let at = at(&of, x, w, now);
                if at != strip.pointed {
                    strip.last = at.filter(|p| !matches!(p.was, Was::Closed | Was::Before)).or(strip.last);
                    strip.pointed = at;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                if !on && this.vpn.strip.pointed.take().is_some() {
                    cx.notify();
                }
            }))
            .child(bar);

        // At rest: the last time something was wrong.
        let bad = |p: &&Part| matches!(p.was, Was::Gone(_) | Was::Open);
        let told = pointed.or_else(|| parts.iter().rev().find(bad).copied());
        let tone = |part: &Part| match part.was {
            Was::Gone(_) => warn,
            Was::Open => red,
            _ => p.text_2,
        };
        let quiet = |text: String| div().flex_shrink_0().text(12., 17.).text_color(p.text_3).child(text);
        let first = quiet(format::day(format::local(now.saturating_sub(WEEK_SECS)).date_naive()));
        let last = quiet(L("now", "сейчас").to_owned());
        let words = div().text(12.5, 17.).children(told.map(|part| {
            let key = if pointed.is_some() { "set-vpn-week-at" } else { "set-vpn-week-last" };
            div().debug_selector(move || key.into()).text_color(tone(&part)).child(says(&part, now))
        }));
        // Beside the two ends where there is room, else on lines of its own; as many of them as the longest takes, so
        // nothing below moves with the pointer.
        let wide = f32::from(crate::chrome::room(window).width) / ui::text_scale();
        let under = if wide >= 1300. {
            div().row(16.).child(first).child(words.rest().text_center()).child(last)
        } else {
            let lines = if wide >= 900. { 1. } else { 2. };
            div()
                .col()
                .child(div().row(16.).justify_between().child(first).child(last))
                .child(words.mt(px(3.)).min_h(theme::fs(17. * lines)))
        };
        let (said, bad) = sum(&parts, now);
        let said = div()
            .debug_selector(|| "set-vpn-week-sum".into())
            .text(12.5, 18.)
            .when(bad, |d| d.font_weight(FontWeight::SEMIBOLD))
            .text_color(if bad { red } else { p.text_2 })
            .child(said);
        let title = SharedString::from(L("The last 7 days", "Последние 7 дней"));
        let card: Div = ui::card(
            vec![div().px(px(ui::ROW_X)).pt(px(12.)).pb(px(12.)).col().gap(px(8.)).child(bar).child(under).into_any_element()],
            p,
        );
        let frame = ui::group_frame_with(Some("history"), title.clone(), None, Some(said.into_any_element()), None, card, p);
        Some(ui::part(title, false, frame, p).into_any_element())
    }
}

/// The cells of a strip `w` wide, with a little air between them. The last one ends where the strip does: there is now.
fn cells(w: f32) -> Vec<(f32, f32)> {
    const AIR: f32 = 2.;
    let n = [CELLS, CELLS / 2, CELLS / 3].into_iter().find(|n| w / *n as f32 >= 6.).unwrap_or(CELLS / 6);
    let step = (w + AIR) / n as f32;
    (0..n).map(|i| (step * i as f32, step * (i + 1) as f32 - AIR)).collect()
}

/// The parts over the ground, in cells of two hours: what is seen through is not known.
fn draw(b: Bounds<Pixels>, parts: &[(Part, gpui_kit::Hsla)], ground: gpui_kit::Hsla, now: u64, window: &mut Window) {
    let snap = Snap::new(window);
    let (left, w) = (b.left().as_f32(), b.size.width.as_f32());
    let (top, bottom) = (b.top().as_f32(), b.bottom().as_f32());
    let cells = cells(w);
    let bad = |p: &Part| matches!(p.was, Was::Gone(_) | Was::Open);
    let losses: Vec<_> = parts.iter().filter(|(p, _)| bad(p)).map(|(p, ink)| (place(p, w, now), *ink)).collect();
    // What of a cell is not under a loss: a loss can be drawn wider than it was, with a little air at its sides.
    let mut put = |x0: f32, x1: f32, ink| {
        let mut from = x0;
        for ((a, b), _) in &losses {
            if *b > from && *a < x1 {
                if a - 1. > from {
                    snap.rect(window, [left + from, top + OVER, left + a - 1., bottom], [2.; 4], ink);
                }
                from = from.max(b + 1.);
            }
        }
        if x1 > from {
            snap.rect(window, [left + from, top + OVER, left + x1, bottom], [2.; 4], ink);
        }
    };
    let quiet: Vec<_> = parts.iter().filter(|(p, _)| !bad(p)).map(|(p, ink)| (place(p, w, now), *ink)).collect();
    for &(x0, x1) in &cells {
        put(x0, x1, ground);
        for ((from, to), ink) in &quiet {
            // Of a long part no splinter is left in the next cell.
            let least = if to - from <= LEAST { 0. } else { SPLINTER };
            if to.min(x1) - from.max(x0) > least {
                put(x0.max(*from), x1.min(*to), *ink);
            }
        }
    }
    for ((from, to), ink) in losses {
        // Shorter than a cell it is one piece, wherever the air between two cells is.
        if to - from <= w / cells.len() as f32 {
            snap.rect(window, [left + from, top, left + to, bottom], [2.; 4], ink);
            continue;
        }
        for (x0, x1) in cells.iter().filter(|(x0, x1)| to.min(*x1) - from.max(*x0) > SPLINTER) {
            snap.rect(window, [left + x0.max(from), top, left + x1.min(to), bottom], [2.; 4], ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, own_lang, set_lang};

    const HOUR: u64 = 3600;

    fn span(from: u64, to: Option<u64>, downloads: Had, air: Had) -> VpnSpan {
        VpnSpan { from, to, downloads, air }
    }

    #[test]
    fn the_week_has_no_hole_and_what_is_not_known_is_not_on() {
        let now = 2_000_000_000;
        let ago = |h: u64| now - h * HOUR;
        let week = [
            span(ago(50), Some(ago(40)), Had::On, Had::None),
            span(ago(40), Some(ago(36)), Had::Gone, Had::None),
            span(ago(36), Some(ago(30)), Had::On, Had::None),
            span(ago(20), Some(ago(10)), Had::On, Had::On),
            span(ago(10), None, Had::On, Had::Gone),
        ];
        let all = parts(&week, true, now);
        let was: Vec<_> = all.iter().map(|p| p.was).collect();
        let waited = |w| Was::Gone(w);
        assert_eq!(was, [Was::Before, Was::On, waited(Whose::Downloads), Was::On, Was::Closed, Was::On, waited(Whose::Seeds)]);
        assert!(all.windows(2).all(|p| p[0].to == p[1].from) && all[0].from == now - WEEK_SECS && all[6].to == now);
        // Without Air nothing is said of it, and what is alike is one part.
        let all = parts(&week, false, now);
        assert_eq!(all.last().unwrap(), &Part { from: ago(20), to: now, was: Was::On, now: true });
        assert_eq!(all[2].was, waited(Whose::All));
        // Closed since yesterday: the last day is empty.
        assert_eq!(parts(&week[..3], false, now).last().unwrap().was, Was::Closed);
        // Only Air had one, and the window does not speak of it.
        assert!(parts(&[span(ago(9), None, Had::None, Had::On)], false, now).is_empty() && parts(&[], true, now).is_empty());
    }

    #[test]
    fn a_short_loss_can_be_seen_and_pointed_at() {
        let now = 2_000_000_000;
        let week = [
            span(now - 100 * HOUR, Some(now - 50 * HOUR), Had::On, Had::None),
            span(now - 50 * HOUR, Some(now - 50 * HOUR + 20), Had::Gone, Had::None),
            span(now - 50 * HOUR + 20, None, Had::On, Had::None),
        ];
        let all = parts(&week, false, now);
        let gone = all.iter().find(|p| p.was == Was::Gone(Whose::All)).unwrap();
        let (x0, x1) = place(gone, 840., now);
        assert!((x1 - x0 - LEAST).abs() < 0.01);
        assert_eq!(at(&all, x0 - 3., 840., now).as_ref(), Some(gone));
        assert_eq!(at(&all, x0 - 30., 840., now).unwrap().was, Was::On);
        assert_eq!(at(&all, 10., 840., now).unwrap().was, Was::Before);
        // One that began this second is at the very end, and no wider than the strip.
        let new = Part { from: now, to: now, was: Was::Gone(Whose::All), now: true };
        assert_eq!(place(&new, 840., now), (836., 840.));
        // And so is one that was turned on a moment ago: the last cell ends with the strip.
        assert_eq!(place(&Part { was: Was::On, ..new }, 840., now), (836., 840.));
        for (w, n) in [(840., 84), (400., 42), (120., 14)] {
            let cells = cells(w);
            assert!(cells.len() == n && (cells.last().unwrap().1 - w).abs() < 0.01, "{w}: {}", cells.len());
        }
    }

    #[test]
    fn it_says_when_and_for_how_long() {
        let _g = own_lang();
        set_lang(Lang::En);
        let at = |s: &str| {
            use chrono::TimeZone as _;
            let t = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap();
            chrono::Local.from_local_datetime(&t).earliest().unwrap().timestamp() as u64
        };
        let now = at("2026-12-25 15:00");
        let gone = |from, to, now_| Part { from: at(from), to: at(to), was: Was::Gone(Whose::All), now: now_ };
        let short = gone("2026-12-24 13:05", "2026-12-24 17:17", false);
        assert_eq!(says(&short, now).replace('\u{a0}', " "), "Thu, 24 Dec, 13:05–17:17 · gone for 4 h 12 min, the torrents waited");
        let lasts = gone("2026-12-25 14:20", "2026-12-25 15:00", true);
        assert_eq!(says(&lasts, now).replace('\u{a0}', " "), "Gone since 14:20, for 40 min: the torrents wait");
        assert_eq!(sum(&[short, lasts], now).0.replace('\u{a0}', " "), "Gone 2 times, for 4 h 52 min in all");
        let on = Part { was: Was::On, ..short };
        assert_eq!(sum(&[on], now), ("It never went away".to_owned(), false));
        let new = [Part { from: at("2026-12-18 15:00"), to: at("2026-12-25 14:20"), was: Was::Before, now: false }, Part { was: Was::On, ..lasts }];
        assert_eq!(sum(&new, now).0, "Since 14:20 it never went away");
        assert!(sum(&[Part { was: Was::Open, ..short }, short], now).1, "what others saw comes first");
        set_lang(Lang::Ru);
        assert!(says(&short, now).contains("не было 4\u{a0}ч 12\u{a0}мин, торренты ждали"), "{}", says(&short, now));
        set_lang(Lang::En);
    }
}
