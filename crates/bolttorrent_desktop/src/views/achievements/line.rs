//! How a new award is told of without a card over the window (discussion #200: «They're really annoying»).
//!
//! The status bar says it in words for a few seconds, then folds them into a small cup. The cup stands there until
//! somebody has looked, a day at most, also over a start of the program: under the pointer the trophy comes with its scene, large, in a card over the
//! bar. What was earned while nobody saw the window, and what the history already showed, is only the cup, without a
//! word or a movement. A torrent that has grown is told of in the same line and leaves nothing behind.
//!
//! Here are the model's part, the line both status bars have in the stretch between their parts (it takes only the
//! room that is free there, nothing steps aside for it), and the card. `prefs::AwardNews` says whether it is this, the
//! old card or nothing.

use std::{
    cell::Cell,
    collections::VecDeque,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    AnyElement, AsyncApp, Bounds, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Render, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, canvas, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    art::{Frame, Place, Shown, badge, playing},
    copy,
    play::Play,
};
use crate::{
    api::Award,
    i18n::{L, Lf},
    miles::{self, Grown},
    model::{AppModel, DetailsTab, ToastAction, ToastTone},
    motion,
    prefs::{AwardNews, AwardPrefs},
    theme::{self, KeyStop as _, Palette, TextFont as _, Words as _},
    views::{
        dialogs::rich,
        popup::RightMenu as _,
        right,
        tablo::text_width,
        tip::tip,
    },
};

/// So long the words stand.
const SAID_FOR: Duration = Duration::from_secs(5);
/// A cup nobody looked at goes by itself.
pub const KEPT: Duration = Duration::from_secs(if cfg!(test) { 60 } else { 24 * 60 * 60 });
/// The pointer rests on the cup for so long before the card comes, and may be away for so long on its way into it.
const OPENS: Duration = Duration::from_millis(120);
const CLOSES: Duration = Duration::from_millis(240);

/// The trophy before the words, the cup, and the gap after either.
const SIGN: f32 = 18.;
const CUP: f32 = 14.;
const GAP: f32 = 6.;
/// The padding of the line, as the other parts of the bar that are buttons have.
const PAD: f32 = 6.;
/// A torrent's name is not begun with less.
const LEAST: f32 = 64.;
/// What a cup with a number takes of a bar that is short of room.
pub const CUP_ROOM: f32 = SIGN + 2. * PAD + 16.;

/// The card: its width, its trophy, those of the others, how many of them, and its distance from the bar and the edges.
const CARD: f32 = 264.;
const TROPHY: f32 = 150.;
const SMALL: f32 = 36.;
const SMALLS: usize = 6;
/// So many calm loops of three seconds after its scene.
const LOOPS: u32 = 10;
const OVER: f32 = 8.;
const EDGE: f32 = 8.;

/// What the line says at one time.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Awards(Vec<Award>),
    Grown(Vec<Grown>),
}

/// What the pointer can be over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Line,
    Card,
}

/// The line, as the model has it.
#[derive(Default)]
pub struct Cup {
    /// Nobody has looked at them yet, the newest first.
    pub awards: Vec<Award>,
    /// The first of these is being said, the others wait for their turn.
    pub said: VecDeque<Said>,
    /// The card is over the bar, and these are in it: what comes meanwhile is not looked at yet.
    pub open: bool,
    shown: Vec<Award>,
    /// Where the line stands, as drawn last.
    at: Rc<Cell<Option<Bounds<Pixels>>>>,
    over: [bool; 2],
    /// A clock that finds another number here than it was set with has nothing to do.
    clocks: [u64; 3],
}

impl Cup {
    /// The window left the screen: nobody reads the words any more, the cup stays. Returns the torrents that have
    /// grown: who sees the window next is told of them, once more at worst.
    pub(crate) fn hush(&mut self) -> Vec<Grown> {
        self.clocks[Clock::Said as usize] += 1;
        let said = std::mem::take(&mut self.said).into_iter();
        said.flat_map(|s| if let Said::Grown(list) = s { list } else { Vec::new() }).collect()
    }
}

#[derive(Clone, Copy)]
enum Clock {
    Said,
    Kept,
    Pointer,
}

impl AppModel {
    /// There are awards in this window.
    pub fn awards_on(&self) -> bool {
        !self.prefs.awards.hidden
    }

    /// How a new one is told of from now on.
    pub fn tell_awards(&mut self, news: AwardNews, cx: &mut Context<Self>) {
        self.set_award_prefs(AwardPrefs { news, ..self.prefs.awards }, cx);
    }

    /// Awards at all or not, and how a new one is told of. Without them nothing of them is left on screen.
    pub fn set_award_prefs(&mut self, next: AwardPrefs, cx: &mut Context<Self>) {
        if next == self.prefs.awards {
            return;
        }
        self.keep(move |path| next.save_to(path), cx);
        self.prefs.awards = next;
        self.awards_changed(cx);
    }

    /// From the menus of the line and of the card: silent, and the way back for who did not mean it.
    pub fn silence_awards(&mut self, cx: &mut Context<Self>) {
        let was = self.prefs.awards.news;
        self.tell_awards(AwardNews::Silent, cx);
        let back = ToastAction::new(L("Undo", "Отменить"), move |m, cx| m.tell_awards(was, cx));
        let text = L(
            "BoltTorrent no longer tells of new awards. They are in Statistics.",
            "О новых наградах BoltTorrent больше не сообщает. Они есть в статистике",
        );
        self.toast(text, ToastTone::Info, None, Some(back), cx);
    }

    /// These are new. `quiet`: nobody saw them come, so there is only the cup.
    pub(super) fn cup_of(&mut self, new: Vec<Award>, quiet: bool, cx: &mut Context<Self>) {
        if new.is_empty() {
            return;
        }
        self.cup.awards.retain(|a| !new.contains(a));
        self.cup.awards.splice(0..0, new.iter().copied());
        if !quiet {
            self.say_in_line(Said::Awards(new), cx);
        }
        self.cup_clock(Clock::Kept, KEPT, cx, |m, cx| m.drop_cup(cx));
        cx.notify();
    }

    /// These torrents have grown.
    pub(crate) fn grown_line(&mut self, news: Vec<Grown>, cx: &mut Context<Self>) {
        self.say_in_line(Said::Grown(news), cx);
    }

    fn say_in_line(&mut self, what: Said, cx: &mut Context<Self>) {
        let first = self.cup.said.is_empty();
        // What waits for its turn takes in what is new of the same kind; a torrent is named once, as it is now.
        match (self.cup.said.iter_mut().skip(1).next_back(), what) {
            (Some(Said::Awards(old)), Said::Awards(new)) => {
                old.splice(0..0, new);
            }
            (Some(Said::Grown(old)), Said::Grown(new)) => {
                old.retain(|g| !new.iter().any(|n| n.hash == g.hash));
                old.extend(new);
            }
            (_, what) => self.cup.said.push_back(what),
        }
        if first {
            self.next_word(cx);
        }
        cx.notify();
    }

    fn next_word(&mut self, cx: &mut Context<Self>) {
        self.cup_clock(Clock::Said, SAID_FOR, cx, |m, cx| {
            m.cup.said.pop_front();
            if !m.cup.said.is_empty() {
                m.next_word(cx);
            }
            cx.notify();
        });
    }

    fn cup_clock(
        &mut self,
        which: Clock,
        after: Duration,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        self.cup.clocks[which as usize] += 1;
        let set = self.cup.clocks[which as usize];
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(after).await;
            let _ = this.update(cx, |m, cx| {
                if m.cup.clocks[which as usize] == set {
                    then(m, cx);
                }
            });
        })
        .detach();
    }

    /// All of them were looked at, or had their time.
    pub fn drop_cup(&mut self, cx: &mut Context<Self>) {
        let all = self.cup.awards.clone();
        self.looked_at(&all, cx);
    }

    fn open_cup(&mut self, cx: &mut Context<Self>) {
        self.cup.open = true;
        self.cup.shown.clone_from(&self.cup.awards);
        cx.notify();
    }

    /// The card goes: what was in it was looked at.
    fn close_cup(&mut self, cx: &mut Context<Self>) {
        let shown = std::mem::take(&mut self.cup.shown);
        self.looked_at(&shown, cx);
    }

    /// These are not new any more. What else the line has to say it goes on saying.
    fn looked_at(&mut self, at: &[Award], cx: &mut Context<Self>) {
        let cup = &mut self.cup;
        if at.is_empty() && !cup.open {
            return;
        }
        (cup.open, cup.over) = (false, [false; 2]);
        cup.clocks[Clock::Pointer as usize] += 1;
        cup.awards.retain(|a| !at.contains(a));
        let first = cup.said.front().cloned();
        cup.said.retain_mut(|s| match s {
            Said::Awards(list) => {
                list.retain(|a| !at.contains(a));
                !list.is_empty()
            }
            Said::Grown(_) => true,
        });
        if cup.said.front() != first.as_ref() {
            cup.clocks[Clock::Said as usize] += 1;
            if !cup.said.is_empty() {
                self.next_word(cx);
            }
        }
        self.seen_awards(at.to_vec(), cx);
        cx.notify();
    }

    /// The record: what was told of or looked at is not told of again, in no later run either.
    pub(super) fn seen_awards(&mut self, awards: Vec<Award>, cx: &mut Context<Self>) {
        if !awards.is_empty() {
            let call = self.backend().achievements().seen(awards);
            self.act(L("Couldn't save the awards", "Не удалось сохранить награды"), call, cx).detach();
        }
    }

    /// The settings of the awards are others than they were: what is out the old way goes.
    pub(crate) fn awards_changed(&mut self, cx: &mut Context<Self>) {
        self.drop_cup(cx);
        self.cup.said.clear();
        self.cup.clocks[Clock::Said as usize] += 1;
        self.toaster.toasts.retain(|t| t.awards.is_empty());
        self.dialogs.achievements_open &= self.awards_on();
        cx.notify();
    }

    /// The pointer came over the cup or its card, or left it.
    pub fn over_cup(&mut self, part: Part, over: bool, cx: &mut Context<Self>) {
        self.cup.over[part as usize] = over;
        let wants = self.cup.over.contains(&true) && !self.cup.awards.is_empty();
        if wants == self.cup.open {
            self.cup.clocks[Clock::Pointer as usize] += 1;
            return;
        }
        self.cup_clock(Clock::Pointer, if wants { OPENS } else { CLOSES }, cx, move |m, cx| {
            if !wants {
                m.close_cup(cx);
            } else if !m.modal_open() {
                m.open_cup(cx);
            }
        });
    }

    /// A press on the line: the gallery at the award, or the torrent that has grown.
    fn press_cup(&mut self, cx: &mut Context<Self>) {
        if let Some(Said::Grown(list)) = self.cup.said.front() {
            if let [one] = list.as_slice()
                && self.torrent(&one.hash).is_some()
            {
                let hash = one.hash.clone();
                self.open_details(Some(hash), Some(DetailsTab::Overview), cx);
            }
            return;
        }
        let at = match self.cup.awards.as_slice() {
            [one] => Some(*one),
            _ => None,
        };
        self.open_achievements(true, at, cx);
    }

    /// `--toast award`, `cup` and `trophy`: the line with an award just come, the cup of several nobody saw, and the
    /// card over it.
    pub fn demo_cup(&mut self, which: &str, cx: &mut Context<Self>) {
        let (quiet, open) = (which != "award", which == "trophy");
        let call = self.backend().achievements().list();
        crate::views::after::After::after_ok(cx, call, move |m, list, cx| {
            let earned = list.iter().filter(|s| s.earned()).map(|s| s.award);
            let some: Vec<Award> = if quiet {
                earned.take(6).collect()
            } else {
                vec![Award::Up1T]
            };
            m.cup_of(some, quiet, cx);
            if open {
                m.open_cup(cx);
            }
        });
    }
}

/// The words, and the part of them that stands out.
fn words(said: &Said) -> (String, Option<String>) {
    match said {
        Said::Awards(list) => match list.as_slice() {
            [one] => {
                let name = copy::text(*one).0.to_owned();
                (Lf!("New award: {name}", "Новая награда: {name}"), Some(name))
            }
            many => (copy::summary(many.len(), false), None),
        },
        Said::Grown(list) => match list.as_slice() {
            [one] => {
                let (name, rank) = (miles::short(&one.name), one.rank.name());
                (Lf!("{name}: now a {rank}", "{name}: теперь {rank}"), Some(name))
            }
            many => (miles::grown_head(many.len()), None),
        },
    }
}

/// The line in a status bar: it fills the stretch between the bar's parts and stands at its right end.
pub struct CupLine {
    model: Entity<AppModel>,
    presence: motion::Presence,
    there: bool,
    /// What was said last: it is still there while it folds.
    last: Option<Said>,
    /// How much room the stretch had, as drawn last.
    room: Rc<Cell<f32>>,
}

impl CupLine {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self { model, presence: motion::Presence::default(), there: false, last: None, room: Rc::default() }
    }

    fn line(&mut self, v: f32, arrives: bool, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let m = self.model.read(cx);
        let (said, n, at) = (m.cup.said.front().cloned(), m.cup.awards.len(), m.cup.at.clone());
        let live = self.there;
        if said.is_some() {
            self.last = said.clone();
        }
        let size = theme::fs(11.5);
        let grown = match &self.last {
            Some(Said::Grown(list)) => list.iter().map(|g| g.rank).max(),
            _ => None,
        };
        // The words take what is free and no more. With too little of it there is the name alone, and with less
        // than that only the sign: an award's name cut short tells nothing. That of a torrent is known by its
        // beginning.
        let free = self.room.get() - SIGN - GAP - 2. * PAD;
        let (mut text, strong) = self.last.as_ref().map(words).unwrap_or_default();
        let wide = |s: &str| (text_width(window, s, size, FontWeight::SEMIBOLD) + 2.).ceil();
        if let Some(name) = strong.as_ref().filter(|_| wide(&text) > free) {
            text.clone_from(name);
        }
        let whole = wide(&text);
        let wide = whole.min(free);
        let speaks = said.is_some() && (whole <= free || grown.is_some() && free >= LEAST);
        let count = if n > 1 { n.to_string() } else { String::new() };
        let count_w = if count.is_empty() { 0. } else { (text_width(window, &count, size, FontWeight::SEMIBOLD) + 1.).ceil() + GAP - 1. };
        let target = if speaks { 1. } else { 0. };
        // Come from nowhere it rises with its words; a cup that is there unfolds them.
        let out = if arrives {
            motion::tween_unless(window, cx, "cup-words", target, motion::GLIDE, true)
        } else {
            motion::tween_with(window, cx, "cup-words", target, motion::GLIDE, motion::ease_in_out)
        };
        // Without a cup to turn into, the sign of what has grown stands by itself.
        let face_v = if n > 0 { out } else { 1. };
        let sign = div()
            .relative()
            .flex_shrink_0()
            .size(px(SIGN))
            .when(face_v > 0., |d| {
                let face = match (grown, &self.last) {
                    (Some(rank), _) => div().size_full().middle().child(theme::svg_icon_as(rank.icon(), 16., p.k, true)),
                    (None, Some(Said::Awards(list))) if !list.is_empty() => badge(list[0], Shown::Earned, SIGN),
                    _ => div(),
                };
                d.child(div().absolute().top_0().left_0().size(px(SIGN)).opacity(face_v).child(face))
            })
            .when(out < 1. && n > 0, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(px(SIGN))
                        .middle()
                        .opacity(1. - out)
                        .child(theme::svg_icon_inherit("trophy", CUP))
                        .child(div().absolute().top(px(0.)).right(px(0.)).size(px(5.)).rounded_full().bg(p.k)),
                )
            });
        let parts = match strong.as_deref().and_then(|s| text.split_once(s).map(|(a, b)| (a, s, b))) {
            Some((a, s, b)) => rich(&[(a, None), (s, Some((p.text, FontWeight::SEMIBOLD))), (b, None)], p.text_2),
            None => rich(&[(&text, Some((p.text, FontWeight::SEMIBOLD)))], p.text_2),
        };
        // What was folded away for want of room, and the torrents behind a number, are told under the pointer.
        let hint = match &said {
            Some(Said::Grown(list)) => Some(miles::grown_text(list)),
            _ => None,
        };
        let leads = match &said {
            Some(Said::Grown(list)) => list.len() == 1,
            _ => true,
        };
        let (hover, press) = (p.raise_2, p.raise_3);
        let line = div()
            .id("cup-line")
            .debug_selector(|| "cup-line".into())
            .relative()
            .flex_shrink_0()
            .h(px(22.))
            .px(px(PAD))
            .rounded(theme::r(5.))
            .flex()
            .items_center()
            .text_color(p.text_2)
            .child(
                canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                    .cover(),
            )
            .child(sign)
            .when(out > 0., |d| {
                d.child(
                    div()
                        .debug_selector(|| "cup-words".into())
                        .overflow_hidden()
                        .w(px((wide + GAP).max(0.) * out))
                        .opacity(out)
                        .child(div().pl(px(GAP)).w(px(wide + GAP)).truncate().child(parts)),
                )
            })
            .when(!count.is_empty() && out < 1., |d| {
                d.child(
                    div()
                        .overflow_hidden()
                        .w(px(count_w * (1. - out)))
                        .opacity(1. - out)
                        .pl(px(GAP - 1.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(count),
                )
            })
            .when(live, |d| {
                d.when(leads, |d| {
                        d.key_stop()
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .active(move |s| s.bg(press))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.model.update(cx, |m, cx| m.press_cup(cx));
                            }))
                    })
                    .right_menu(right::of(&self.model, right::cup))
                    .on_hover(cx.listener(|this, over: &bool, _, cx| {
                        this.model.update(cx, |m, cx| m.over_cup(Part::Line, *over, cx));
                    }))
                    .when_some(hint, |d, hint| d.tooltip(tip(hint)))
            });
        motion::rise_by(div().flex_shrink_0().child(line), v, motion::DROP).into_any_element()
    }
}

impl Render for CupLine {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let there = !m.cup.awards.is_empty() || !m.cup.said.is_empty();
        let arrives = there && !self.there;
        self.there = there;
        let v = self.presence.tick(there, motion::TOAST_IN, motion::TOAST_OUT, window, cx);
        let line = match v {
            Some(v) => Some(self.line(v, arrives, &p, window, cx)),
            None => {
                self.last = None;
                None
            }
        };
        let room = self.room.clone();
        let shown = line.is_some();
        div()
            .relative()
            .size_full()
            .flex()
            .items_center()
            .justify_end()
            .overflow_hidden()
            .child(
                canvas(
                    move |b, window, _| {
                        let w = b.size.width.as_f32();
                        if (room.replace(w) - w).abs() > 0.5 && shown {
                            window.on_next_frame(|window, _| window.refresh());
                        }
                    },
                    |_, _, _, _| {},
                )
                .cover(),
            )
            .children(line)
    }
}

/// The card over the cup, in the window's own layer.
pub struct CupCard {
    model: Entity<AppModel>,
    presence: motion::Presence,
    open: bool,
    born: Instant,
    /// What it showed last, to leave the way it was.
    last: Vec<Award>,
}

impl CupCard {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |this, model, cx| {
            let m = model.read(cx);
            let open = m.cup.open;
            // A dialog has come over it.
            if open && m.modal_open() {
                model.update(cx, |m, cx| m.close_cup(cx));
            }
            if open || this.open {
                cx.notify();
            }
        })
        .detach();
        Self { model, presence: motion::Presence::default(), open: false, born: Instant::now(), last: Vec::new() }
    }

    fn card(&self, live: bool, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some((first, others)) = self.last.split_first() else { return div().into_any_element() };
        let (first, n) = (*first, self.last.len());
        let (name, rule) = copy::text(first);
        // It rests in the end, should the pointer stay there for the night.
        let frame = Frame::of(&Play::enter(self.born).loops(LOOPS), Instant::now());
        let (face, hover, press) = (p.raise_2, p.raise_3, theme::mix(p.raise_3, p.text, 0.94));
        let all = match n {
            1 => L("All awards", "Все награды").to_owned(),
            n => Lf!("All the new ones: {n}", "Все новые: {n}"),
        };
        div()
            .id("cup-card")
            .debug_selector(|| "cup-card".into())
            .occlude()
            .w_full()
            .p(px(14.))
            .rounded(theme::r(16.))
            .border_1()
            .border_color(p.line_2)
            .bg(p.menu)
            .shadow(p.shadow())
            .text_font()
            .col()
            .items_center()
            .text_center()
            .child(playing(first, Shown::Earned, TROPHY, Place::Cup, frame))
            .child(div().mt(px(4.)).text(15., 20.).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(name))
            .child(div().mt(px(1.)).text(12., 17.).text_color(p.text_2).child(rule))
            .when(!others.is_empty(), |d| {
                let small = others.iter().take(SMALLS).map(|a| badge(*a, Shown::Earned, SMALL));
                d.child(div().mt(px(8.)).flex().justify_center().children(small))
            })
            .child(
                div()
                    .id("cup-all")
                    .debug_selector(|| "cup-all".into())
                    .mt(px(10.))
                    .min_h(px(28.))
                    .px(px(12.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .bg(face)
                    .text(12., 16.)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text)
                    .when(live, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .active(move |s| s.bg(press))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let at = (n == 1).then_some(first);
                                this.model.update(cx, |m, cx| m.open_achievements(true, at, cx));
                            }))
                    })
                    .child(all),
            )
            .when(live, |d| {
                d.right_menu(right::of(&self.model, right::cup)).on_hover(cx.listener(|this, over: &bool, _, cx| {
                    this.model.update(cx, |m, cx| m.over_cup(Part::Card, *over, cx));
                }))
            })
            .into_any_element()
    }
}

/// Where the card stands over the line: its left edge and its distance from the foot of a window `vw` by `vh`.
fn place(line: Bounds<Pixels>, vw: f32, vh: f32) -> (f32, f32) {
    // Over the sign and the words, as far as the edge lets it.
    let middle = line.center().x.as_f32();
    let left = (middle - CARD / 2.).clamp(EDGE, (vw - CARD - EDGE).max(EDGE));
    (left, vh - line.top().as_f32() + OVER)
}

impl Render for CupCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = self.model.read(cx);
        let (open, at) = (m.cup.open, m.cup.at.get());
        if open && !self.open {
            self.born = Instant::now();
        }
        if open {
            self.last.clone_from(&m.cup.shown);
        }
        self.open = open;
        let Some((v, at)) = self.presence.tick(open, motion::POP_IN, motion::POP_OUT, window, cx).zip(at) else {
            return div().into_any_element();
        };
        let p = theme::colors(cx);
        let room = crate::chrome::room(window);
        let at = Bounds { origin: crate::chrome::inside(at.origin, window), size: at.size };
        let (left, foot) = place(at, room.width.as_f32(), room.height.as_f32());
        let card = self.card(open, &p, cx);
        motion::drop(div().absolute().left(px(left)).bottom(px(foot)).w(px(CARD)).child(card), v, true).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_stays_in_the_window() {
        let line = |x: f32, w: f32| Bounds {
            origin: gpui_kit::point(px(x), px(775.)),
            size: gpui_kit::size(px(w), px(22.)),
        };
        // Over the middle of a cup, and no further right than the edge lets it.
        assert_eq!(place(line(700., 30.), 1430., 800.), (715. - CARD / 2., 25. + OVER));
        assert_eq!(place(line(1390., 30.), 1430., 800.).0, 1430. - CARD - EDGE);
        assert_eq!(place(line(4., 30.), 1430., 800.).0, EDGE);
    }

    #[test]
    fn the_words_name_one_and_count_many() {
        let (text, strong) = words(&Said::Awards(vec![Award::Up1T]));
        assert!(text.contains(strong.as_deref().unwrap()), "{text}");
        let (text, strong) = words(&Said::Awards(vec![Award::Up1T, Award::Ratio2]));
        assert!(text.contains('2') && strong.is_none(), "{text}");
    }
}
