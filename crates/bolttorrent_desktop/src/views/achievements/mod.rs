//! Achievements («Награды») in the window: the gallery (Ctrl+P → «Награды», the «Награды» tile
//! of Statistics, `--open achievements`), the toasts of new unlocks and the trophies themselves
//! (`art`: where they are kept and shown, `lottie`: their player, `play`: which act is on when, `stage`: who
//! plays and why). The window is `gallery`, with `paths` for the order in it and `detail` for its panel.
//!
//! The rules and the record of what was earned are in bolttorrent_services; the model keeps the list
//! (`AppModel::awards`) and tells of unlocks it has not shown yet, as the settings want it: in the line of
//! the status bar (`line`), or by toasts, one each or one summary for a batch or for the history counted on
//! the first run.

pub mod art;
pub mod copy;
mod detail;
mod gallery;
pub mod line;
mod lottie;
mod paths;
pub mod play;
pub mod stage;

use crate::views::after::After as _;
use crate::theme::Words as _;
use std::{collections::HashSet, time::Instant};

use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Hsla, ParentElement as _, SharedString, Styled as _, div,
    px,
};

use crate::{
    api::{Award, AwardState, Tier},
    i18n::{L, Lf},
    model::{AppModel, Toast, ToastAction, ToastTone},
    motion,
    prefs::{AwardNews, Look},
    theme::{self, Palette},
    views::tablo::meters,
};

pub use gallery::AchievementsView;

use art::{Frame, Place, Shown, badge, playing};
use play::Play;

/// The trophies in a toast, px: the only one, one of several, and how far apart those stand.
const TOAST_ONE: f32 = 96.;
const TOAST_MANY: f32 = 58.;
const TOAST_STEP: f32 = 46.;

// ---- the model's part -------------------------------------------------------------------------

/// The achievements as the window has them.
#[derive(Default)]
pub struct AwardsState {
    /// Every achievement and its progress.
    pub states: Vec<AwardState>,
    /// Unlocks whose toast was shown in this run.
    pub told: HashSet<Award>,
}

/// When a list of awards comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// The program has started.
    Start,
    /// The window is on the screen again.
    Back,
    Now,
}

/// An award nobody looked at is new for so long after it was earned, if the program starts anew meanwhile; seconds.
const STALE: u64 = 24 * 60 * 60;

/// How a batch of unlocks is greeted.
#[derive(Debug, PartialEq, Eq)]
pub enum Greeting {
    /// One toast per award.
    Each(Vec<Award>),
    /// One toast for all of them; `past`: the history counted on the first run.
    Summary { awards: Vec<Award>, past: bool },
}

/// Unlocks of the history, or three and more at once, make one toast; one or two come one by one.
pub fn greeting(fresh: &[&AwardState]) -> Option<Greeting> {
    if fresh.is_empty() {
        return None;
    }
    let mut awards: Vec<&AwardState> = fresh.to_vec();
    // The newest first, the rarest first among the same moment.
    awards.sort_by(|a, b| {
        b.earned_unix
            .cmp(&a.earned_unix)
            .then_with(|| b.tier.cmp(&a.tier))
    });
    let past = awards.iter().any(|s| s.past);
    let awards: Vec<Award> = awards.into_iter().map(|s| s.award).collect();
    Some(if past || awards.len() >= 3 {
        Greeting::Summary { awards, past }
    } else {
        Greeting::Each(awards)
    })
}

/// An award that only seeding through a VPN can bring.
fn of_air(a: Award) -> bool {
    use Award::*;
    matches!(a, FirstIncoming | AirDay | AirWeek | AirMonth | Phoenix)
}

impl AppModel {
    /// The awards to show: without Air, not those of Air; none while they are switched off.
    pub fn awards(&self) -> Vec<AwardState> {
        let (air, on) = (self.air_on(), self.awards_on());
        (self.awards.states.iter().filter(|_| on))
            .filter(|s| air || !of_air(s.award))
            .cloned()
            .collect()
    }

    /// Asks the engine for the list once (at start); later lists come as events.
    pub fn load_achievements(&mut self, cx: &mut Context<Self>) {
        let call = self.backend().achievements().list();
        // What is still new at a start was earned while nobody saw the window.
        cx.after_ok(call, move |m, list, cx| m.take_achievements(list, When::Start, cx));
    }

    /// Opens or closes the gallery, at `focus` or where it chooses.
    pub fn open_achievements(&mut self, open: bool, focus: Option<Award>, cx: &mut Context<Self>) {
        self.dialogs.achievements_open = open;
        self.dialogs.achievements_focus = focus;
        if open {
            self.drop_cup(cx);
            let call = self.backend().achievements().opened();
            let failed = L("Couldn't save the awards", "Не удалось сохранить награды");
            self.act(failed, call, cx).detach();
        }
        cx.notify();
    }

    /// Keeps a fresh list and tells what it unlocked that this window has not shown.
    pub fn set_achievements(&mut self, list: Vec<AwardState>, cx: &mut Context<Self>) {
        self.take_achievements(list, When::Now, cx);
    }

    /// While the window is in the tray nobody would see it told: it waits, and the awards stay new,
    /// until the window is back (`set_shown`).
    pub(crate) fn take_achievements(&mut self, list: Vec<AwardState>, when: When, cx: &mut Context<Self>) {
        if !self.shown {
            self.awards.states = list;
            cx.notify();
            return;
        }
        let air = self.air_on();
        let fresh: Vec<&AwardState> = list
            .iter()
            .filter(|s| air || !of_air(s.award))
            .filter(|s| s.earned() && !s.seen && !self.awards.told.contains(&s.award))
            .collect();
        let greeting = greeting(&fresh);
        let ids: Vec<Award> = fresh.iter().map(|s| s.award).collect();
        // New at a start, and older than that: they stood in the bar already and nobody looked. Statistics has them.
        let stale = crate::model::unix_now().saturating_sub(STALE);
        let old: Vec<Award> = (fresh.iter())
            .filter(|s| when == When::Start && s.earned_unix.is_some_and(|at| at < stale))
            .map(|s| s.award)
            .collect();
        self.awards.states = list;
        if let Some(g) = greeting {
            self.awards.told.extend(ids.iter().copied());
            // Switched off or silent they are told all the same as far as the record goes: nothing piles up
            // for the day they are switched on again.
            let mut seen = ids;
            match self.prefs.awards.news {
                _ if !self.awards_on() => {}
                AwardNews::Silent => {}
                AwardNews::Card => self.greet(g, cx),
                AwardNews::Line => {
                    let (mut awards, past) = match g {
                        Greeting::Each(awards) => (awards, false),
                        Greeting::Summary { awards, past } => (awards, past),
                    };
                    // What the history shows is told of once. The others stay new until somebody has looked, also
                    // over a start.
                    if !past {
                        awards.retain(|a| !old.contains(a));
                        seen.retain(|a| !awards.contains(a));
                    }
                    self.cup_of(awards, past || when != When::Now, cx);
                }
            }
            self.seen_awards(seen, cx);
        }
        cx.notify();
    }

    fn greet(&mut self, g: Greeting, cx: &mut Context<Self>) {
        match g {
            Greeting::Each(awards) => {
                for a in awards {
                    let open = ToastAction::new(L("Open", "Открыть"), move |m, cx| {
                        m.open_achievements(true, Some(a), cx)
                    });
                    let text = L("New award", "Новая награда");
                    let id = self.toast(text, ToastTone::Ok, Some(9), Some(open), cx);
                    self.badge_toast(id, vec![a]);
                }
            }
            Greeting::Summary { awards, past } => {
                let all = ToastAction::new(L("See all", "Смотреть все"), |m, cx| {
                    m.open_achievements(true, None, cx)
                });
                let text = copy::summary(awards.len(), past);
                let id = self.toast(text, ToastTone::Ok, Some(12), Some(all), cx);
                self.badge_toast(id, awards);
            }
        }
    }

    fn badge_toast(&mut self, id: u64, awards: Vec<Award>) {
        if let Some(t) = self.toaster.get_mut(id) {
            t.awards = awards;
        }
    }

    /// `--toast achievement`: a fresh unlock and the summary of the first run, for pictures. The
    /// list is asked for first: at start it may not be here yet.
    pub fn demo_achievement_toasts(&mut self, cx: &mut Context<Self>) {
        let call = self.backend().achievements().list();
        cx.after_ok(call, move |m, list, cx| m.demo_greet(&list, cx));
    }

    fn demo_greet(&mut self, list: &[AwardState], cx: &mut Context<Self>) {
        let mut earned: Vec<&AwardState> = list.iter().filter(|s| s.earned()).collect();
        earned.sort_by_key(|s| std::cmp::Reverse(s.earned_unix));
        let summary = earned.iter().map(|s| s.award).collect::<Vec<_>>();
        let single = earned
            .iter()
            .find(|s| s.award == Award::Up1T)
            .or(earned.first())
            .map(|s| s.award);
        if !summary.is_empty() {
            self.greet(
                Greeting::Summary {
                    awards: summary,
                    past: true,
                },
                cx,
            );
        }
        if let Some(a) = single {
            self.greet(Greeting::Each(vec![a]), cx);
        }
    }
}

// ---- shared looks ---------------------------------------------------------------------------------

/// Progress and the picked card: Tablo's lime (ink on paper), Classic's blue.
pub fn accent(p: &Palette) -> Hsla {
    match p.look {
        Look::Tablo => p.k,
        Look::Classic => p.blue,
    }
}

/// The mark of an earned award: Tablo's lime, Classic's green.
pub fn done_color(p: &Palette) -> Hsla {
    match p.look {
        Look::Tablo => p.k,
        Look::Classic => p.green,
    }
}

/// A see-through colour laid over an opaque one, as one opaque colour.
pub fn flat(top: Hsla, under: Hsla) -> Hsla {
    theme::mix(Hsla { a: 1., ..top }, under, top.a)
}

/// The colour of a tier, as its badges' outline has it, for dots and words.
pub fn tier_color(t: Tier, p: &Palette) -> Hsla {
    gpui_kit::rgb(art::tier_hex(Some(t), p.dark)).into()
}

/// What a badge says under its name: the date, or a bar and the numbers.
pub fn status_line(s: &AwardState, w: f32, p: &Palette) -> Div {
    let mut d = div().col().items_center().gap(px(4.)).w_full();
    if let Some(at) = s.earned_unix {
        d = d.child(
            div()
                .text(11., 14.)
                .text_color(p.text_2)
                .whitespace_nowrap()
                .child(copy::earned_on(at)),
        );
    } else if let Some(text) = copy::progress(s) {
        d = d
            .child(meters::meter(s.fraction(), 4., accent(p), p.piece_miss).w(px(w)).max_w_full())
            .child(
                div()
                    .max_w_full()
                    .text(11., 14.)
                    .text_color(p.text_2)
                    .truncate()
                    .child(text),
            );
    } else {
        // A secret teases; what is simply done or not says that it is not.
        let hint = copy::hint(s);
        d = d.child(
            div()
                .max_w_full()
                .text(11., 14.)
                .text_color(if hint.is_some() { p.text_2 } else { p.text_3 })
                .line_clamp(2)
                .text_ellipsis()
                .child(hint.unwrap_or(L("Not yet", "Пока нет"))),
        );
    }
    d
}

// ---- the toast ----------------------------------------------------------------------------------

/// The inside of an achievement toast: its trophies, what happened and what it was, and the
/// toast's button under the words. In a narrow toast the trophies stand over the words. The
/// trophy of a single unlock comes as the toast does, lives for a loop and rests.
pub fn toast_line(t: &Toast, narrow: bool, p: &Palette, action: Option<AnyElement>) -> Div {
    let single = t.awards.len() == 1;
    let mut stack = div().relative().flex_shrink_0();
    if single {
        let play = Play::enter(t.born + motion::d(motion::TOAST_IN)).loops(1);
        let frame = Frame::of(&play, Instant::now());
        let (a, place) = (t.awards[0], Place::Toast(t.id));
        stack = stack
            .my(px(-2.))
            .child(playing(a, Shown::Earned, TOAST_ONE, place, frame));
    } else {
        let n = t.awards.len().min(3);
        stack = stack
            .w(px(TOAST_MANY + TOAST_STEP * (n as f32 - 1.)))
            .h(px(TOAST_MANY));
        // The first award on top: drawn last.
        for (i, a) in t.awards.iter().take(n).enumerate().rev() {
            stack = stack.child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(TOAST_STEP * i as f32))
                    .child(badge(*a, Shown::Earned, TOAST_MANY)),
            );
        }
    }
    // A rare moment: the badges rise once the toast is half in, all done within 300 ms.
    let stack = motion::enter_staggered(
        stack,
        SharedString::from(format!("toast-badge-{}", t.id)),
        6.,
        motion::POP_IN,
        motion::TOAST_IN / 2,
    );
    let text = if single {
        let (name, rule) = copy::text(t.awards[0]);
        div()
            .rest()
            .col()
            .gap(px(1.))
            .child(
                div()
                    .text_size(theme::fs(11.))
                    .text_color(done_color(p))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t.text.clone()),
            )
            .child(
                div()
                    .text_size(theme::fs(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(name),
            )
            .child(
                div()
                    .text(12., 16.)
                    .text_color(p.text_2)
                    .child(rule),
            )
            .children(action.map(|a| div().mt(px(7.)).flex().child(a)))
    } else {
        let names: Vec<&str> = t.awards.iter().take(3).map(|a| copy::text(*a).0).collect();
        let more = t.awards.len().saturating_sub(3);
        let mut list = names.join(crate::i18n::comma());
        if more > 0 {
            list = Lf!("{list} and {more} more", "{list} и ещё {more}");
        }
        div()
            .rest()
            .col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(theme::fs(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .child(t.text.clone()),
            )
            .child(
                div()
                    .text(12., 16.)
                    .text_color(p.text_2)
                    .child(list),
            )
            .children(action.map(|a| div().mt(px(6.)).flex().child(a)))
    };
    let line = div().rest().flex();
    if narrow {
        let text = text.flex_none().w_full();
        line.flex_col().gap(px(6.)).child(stack).child(text)
    } else {
        line.items_start().gap(px(12.)).child(stack).child(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(award: Award, earned: Option<u64>, past: bool) -> AwardState {
        let r = award.rule();
        AwardState {
            award,
            group: r.group,
            tier: r.tier,
            unit: r.metric.unit(),
            value: 0,
            target: r.target,
            earned_unix: earned,
            past,
            seen: false,
        }
    }

    #[test]
    fn a_batch_or_the_history_makes_one_toast() {
        assert_eq!(greeting(&[]), None);
        let a = state(Award::Streak7, Some(5), false);
        let b = state(Award::Up1T, Some(9), false);
        let c = state(Award::Crowd25, Some(7), false);
        assert_eq!(
            greeting(&[&a, &b]),
            Some(Greeting::Each(vec![Award::Up1T, Award::Streak7]))
        );
        assert_eq!(
            greeting(&[&a, &b, &c]),
            Some(Greeting::Summary {
                awards: vec![Award::Up1T, Award::Crowd25, Award::Streak7],
                past: false
            })
        );
        let old = state(Award::FirstCopy, Some(1), true);
        assert_eq!(
            greeting(&[&old]),
            Some(Greeting::Summary {
                awards: vec![Award::FirstCopy],
                past: true
            })
        );
    }

    #[test]
    fn the_icons_are_in_the_assets() {
        for name in ["trophy", "circle-check"] {
            let path = format!("icons/{name}.svg");
            assert!(crate::icons::find(&path).is_some(), "the icon set has no {path}");
        }
    }
}
