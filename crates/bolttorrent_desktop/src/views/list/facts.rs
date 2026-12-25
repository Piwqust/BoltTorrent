//! What a row says of its torrent under the name and at its right end (round 44: «слишком пусто»): a few
//! facts, each a small icon and a figure, and only what the torrent has to say now. A torrent out of the
//! ordinary (paused, queued, in error, its files being checked) keeps its words: why it stands is
//! no figure. The facts give way one by one when the row has no room for them, the least needed
//! first; the row's hint has them all.

use gpui_kit::{
    FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, StateName, Torrent},
    format::{bytes, clock, speed},
    i18n::{L, Lf, count},
    miles::{self, Rank, mile},
    motion::touch::Touch as _,
    present::{copies, place_in_line, rest_words, tracker_fact},
    theme::{self, Palette, Words as _},
    views::tablo::meters,
};

use super::{bar, lately::Last, ui::{text_width, tip}};

/// One fact: its icon, its figure, and what its hint says.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fact {
    pub what: What,
    pub icon: &'static str,
    pub text: String,
    pub hint: String,
}

/// The facts there are, the ones a narrow row keeps longest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum What {
    /// How much is still to come of a download.
    Left,
    /// How much is still to give until the next milestone, or its limit.
    Way,
    /// Who is connected.
    Peers,
    /// All it gave.
    Sent,
    /// Where a download comes from.
    From,
}

/// The second line of a row: words, then facts.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Story {
    pub words: String,
    pub facts: Vec<Fact>,
}

impl Story {
    pub fn of(t: &Torrent, now: u64) -> Story {
        let plain = t.asked.is_none() && t.direct.is_none() && t.note.is_none();
        let limited = t.ratio_limit == Some(0.)
            || miles::goal_limit(t).is_none()
                && (t.seed_time_limit_mins.is_some() || t.inactive_limit_mins.is_some());
        match t.state {
            StateName::Seeding if plain && !limited => Story { words: odd(t), facts: seeding(t, now) },
            StateName::Downloading if plain => Story { words: odd(t), facts: downloading(t) },
            _ => Story { words: super::row::story(t), facts: Vec::new() },
        }
    }

    /// All of it on one line, for the hint of a row that has no room for it.
    pub fn whole(&self) -> String {
        let words = (!self.words.is_empty()).then(|| self.words.clone());
        words.into_iter().chain(self.facts.iter().map(|f| f.hint.clone())).collect::<Vec<_>>().join("\n")
    }

    /// The facts that fit in `room` beside the words, in the order they stand.
    pub fn fitting(&self, room: f32, window: &Window) -> Vec<Fact> {
        let mut left = room - self.words_w(window);
        let mut some = !self.words.is_empty();
        let mut wanted: Vec<&Fact> = self.facts.iter().collect();
        wanted.sort_by_key(|f| f.what);
        let mut kept = Vec::new();
        for f in wanted {
            let w = f.width(window) + if some { GAP } else { 0. };
            if w > left {
                break;
            }
            (left, some) = (left - w, true);
            kept.push(f.what);
        }
        self.facts.iter().filter(|f| kept.contains(&f.what)).cloned().collect()
    }

    fn words_w(&self, window: &Window) -> f32 {
        if self.words.is_empty() { 0. } else { line_w(window, &self.words) }
    }

    /// How wide it is with the facts nobody should miss: the first two.
    pub fn need(&self, window: &Window) -> f32 {
        let mut w = self.words_w(window);
        let mut wanted: Vec<&Fact> = self.facts.iter().collect();
        wanted.sort_by_key(|f| f.what);
        for f in wanted.into_iter().take(2) {
            w += f.width(window) + if w > 0. { GAP } else { 0. };
        }
        w
    }
}

/// Between two facts, and between an icon and its figure.
pub(super) const GAP: f32 = 14.;
pub(super) const INNER: f32 = 5.;
const ICON: f32 = 12.;
/// The dots of the peers: so many at most, so wide, so far apart.
const DOTS: usize = 8;
const DOT: f32 = 5.;
const DOT_GAP: f32 = 3.;

fn line_w(window: &Window, s: &str) -> f32 {
    text_width(window, s, theme::fs(12.), FontWeight::NORMAL)
}

impl Fact {
    fn width(&self, window: &Window) -> f32 {
        // A pixel for the rounding of the layout.
        ICON + INNER + line_w(window, &self.text) + 1.
    }

    pub fn draw(&self, t: &Torrent, tips: bool, p: &Palette) -> gpui_kit::Stateful<gpui_kit::Div> {
        let id = SharedString::from(format!("row-{:?}-{}", self.what, t.info_hash));
        let name = id.to_string();
        div()
            .id(id)
            .debug_selector(move || name)
            .flex_shrink_0()
            .row(INNER)
            .whitespace_nowrap()
            .feels()
            .child(theme::svg_icon(self.icon, ICON, p.text_3))
            .child(self.text.clone())
            .when(tips, |d| d.tooltip(tip(self.hint.clone())))
    }
}

/// How wide these stand side by side.
pub(super) fn width(facts: &[Fact], window: &Window) -> f32 {
    facts.iter().map(|f| f.width(window)).sum::<f32>() + facts.len().saturating_sub(1) as f32 * GAP
}

/// What is out of the ordinary in a torrent that runs: said in words, before the figures.
fn odd(t: &Torrent) -> String {
    tracker_fact(t).into_iter().chain(rest_words(t)).collect::<Vec<_>>().join(" · ")
}

fn seeding(t: &Torrent, now: u64) -> Vec<Fact> {
    let mut out = Vec::new();
    if t.uploaded_bytes > 0 {
        let sent = bytes(t.uploaded_bytes);
        out.push(Fact {
            what: What::Sent,
            icon: "arrow-up",
            text: sent.clone(),
            hint: Lf!("{sent} sent in all", "Всего отдано {sent}"),
        });
    }
    out.extend(way(t, now));
    out.extend(peers(t));
    out
}

/// The way on: to its own limit, else to the next milestone. The mark is the rank that opens there,
/// a flag at a step between two ranks.
fn way(t: &Torrent, now: u64) -> Option<Fact> {
    let hint = miles::title(t, now);
    if let Some(limit) = miles::goal_limit(t) {
        let left = ((limit - copies(t)) * t.selected_bytes as f64).max(0.) as u64;
        let left = bytes(left);
        let text = Lf!("{left} to its limit", "{left} до предела");
        return Some(Fact { what: What::Way, icon: "flag", text, hint });
    }
    let next = miles::Place::of(copies(t)).next?;
    let left = bytes(miles::left_to(next, t.selected_bytes, t.uploaded_bytes));
    let text = match next {
        1 => Lf!("{left} to a full copy", "{left} до целой копии"),
        _ => Lf!("{left} to {ratio}", "{left} до {ratio}", ratio = mile(next)),
    };
    let icon = Rank::opened_by(next).map_or("flag", Rank::icon);
    Some(Fact { what: What::Way, icon, text, hint })
}

fn downloading(t: &Torrent) -> Vec<Fact> {
    let mut out = Vec::new();
    let left = t.selected_bytes.saturating_sub(t.progress_bytes);
    if left > 0 {
        let (left, here, all) = (bytes(left), bytes(t.progress_bytes), bytes(t.selected_bytes));
        out.push(Fact {
            what: What::Left,
            icon: "arrow-down-to-line",
            text: Lf!("{left} left", "ещё {left}"),
            hint: Lf!("{here} of {all} is here, {left} to go", "Скачано {here} из {all}, осталось {left}"),
        });
    }
    out.extend(peers(t));
    if let Some(from) = t.trackers.first().map(|x| crate::views::classic::site(&x.host))
        && !from.is_empty()
    {
        out.push(Fact {
            what: What::From,
            icon: "server",
            hint: Lf!("Its peers come from the tracker {from}", "Пиров подсказывает трекер {from}"),
            text: from,
        });
    }
    out
}

/// Whether a peer's dot is bright: it takes a seed's pieces now, or has all of a download.
fn bright(t: &Torrent, peer: &crate::api::Peer) -> bool {
    if bar::whole(t) { peer.up_bps > 0 } else { peer.progress.is_some_and(|v| v >= 0.999) }
}

fn peers(t: &Torrent) -> Option<Fact> {
    let n = t.peers_connected;
    if n == 0 {
        return None;
    }
    let all = count(u64::from(n), ["peer", "peers"], ["пир", "пира", "пиров"]);
    let some = t.peers.iter().filter(|x| bright(t, x)).count();
    let hint = match (bar::whole(t), some) {
        (_, 0) => Lf!("{all} connected", "Подключено: {all}"),
        (true, _) => Lf!("{all} connected, {some} of them downloading from you now", "Подключено: {all}, сейчас качают у вас: {some}"),
        (false, _) => Lf!("{all} connected, {some} of them have all of it", "Подключено: {all}, целиком есть у {some}"),
    };
    Some(Fact { what: What::Peers, icon: "users", text: n.to_string(), hint })
}

/// The peers as dots, the bright ones first: a seed's that take from it now, a download's that have
/// all of it. As many as fit; the figure beside them has the number.
pub(super) fn dots(t: &Torrent, p: &Palette) -> Option<gpui_kit::Canvas<()>> {
    let n = (t.peers_connected as usize).min(DOTS);
    if n == 0 {
        return None;
    }
    let lit = t.peers.iter().filter(|x| bright(t, x)).count().min(n);
    let (on, off) = (p.text, meters::ink_soft(p));
    Some(meters::dots(n, lit, DOT, DOT_GAP, on, off).w(px(dots_w(n))))
}

fn dots_w(n: usize) -> f32 {
    n as f32 * DOT + n.saturating_sub(1) as f32 * DOT_GAP
}

/// The room of the dots of `t` with the gap before them.
pub(super) fn dots_room(t: &Torrent) -> f32 {
    match (t.peers_connected as usize).min(DOTS) {
        0 => 0.,
        n => 8. + dots_w(n),
    }
}

/// What stands at the right end of a row: what goes on now, and under it how it was lately or how
/// long it will be.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Side {
    pub now: Option<String>,
    pub ink: Ink,
    pub under: Option<String>,
    pub hint: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Ink {
    /// It moves: what one looks for.
    Moves,
    /// A word that matters though nothing moves.
    Word,
    #[default]
    Quiet,
}

impl Side {
    /// `week`: what it gave in seven days; `last`: when it was taken last; `place`: its place in
    /// the queue.
    pub fn of(t: &Torrent, week: u64, last: Option<Last>, place: Option<u32>, now: u64) -> Side {
        let week_words = (week > 0).then(|| {
            let week = bytes(week);
            Lf!("{week} this week", "{week} за неделю")
        });
        let last_words = last.map(Last::words);
        let quiet = |now: Option<String>, under: Option<String>| Side { now, under, ..Side::default() };
        match t.state {
            StateName::Error | StateName::Checking | StateName::Moving => Side::default(),
            StateName::Queued => {
                let (whole, short) = place_in_line(place.unwrap_or(0));
                Side { now: Some(short), ink: Ink::Word, hint: Some(whole), under: None }
            }
            StateName::Downloading if t.down_bps > 0 => {
                let eta = t.eta_secs;
                let time = eta.map(crate::format::eta);
                Side {
                    now: Some(format!("↓ {}", speed(t.down_bps))),
                    ink: Ink::Moves,
                    under: time.map(|time| Lf!("{time} left", "ещё {time}")),
                    // A clock says it better than a count of hours.
                    hint: eta.filter(|s| *s < 86_400).map(|s| {
                        let at = clock(now + s, false);
                        Lf!("Will be here at about {at}", "Будет здесь примерно в {at}")
                    }),
                }
            }
            StateName::Downloading if t.peers_connected == 0 => {
                quiet(Some(L("no peers yet", "пиров пока нет").to_owned()), None)
            }
            StateName::Downloading => quiet(Some(L("waiting", "ждёт").to_owned()), None),
            StateName::Paused => quiet(Some(L("paused", "пауза").to_owned()), last_words.filter(|_| bar::whole(t))),
            _ if t.up_bps > 0 && t.state == StateName::Seeding => Side {
                now: Some(format!("↑ {}", speed(t.up_bps))),
                ink: Ink::Moves,
                under: week_words,
                hint: None,
            },
            _ if !bar::whole(t) || t.direct.is_some() => Side::default(),
            _ if last_words.is_none() && t.state == StateName::Seeding => {
                quiet(Some(L("nobody yet", "пока никто").to_owned()), None)
            }
            _ => quiet(last_words, week_words),
        }
    }
}

/// Under the figure of a row: what it is of. «21×» and «65 %» are both a share of the torrent's size.
pub(super) fn goal(t: &Torrent) -> Option<String> {
    if t.direct.is_some() || t.state == StateName::Error || crate::present::share_unknown(t) {
        return None;
    }
    if t.state.on_files() {
        return None;
    }
    let all = bytes(t.selected_bytes);
    Some(Lf!("of {all}", "из {all}"))
}

/// What the columns over a bar tell, for its hint: the day of a seed.
pub(super) fn day_words(t: &Torrent, now: u64) -> Option<String> {
    if !bar::whole(t) {
        return None;
    }
    let sum: u64 = t.up_hours.iter().sum();
    if sum == 0 {
        return (t.kind == Kind::Air || t.state == StateName::Seeding)
            .then(|| L("Nobody has taken it in the last 24 hours", "За последние сутки её никто не качал").to_owned());
    }
    let (i, most) = t.up_hours.iter().enumerate().max_by_key(|(_, v)| **v)?;
    let back = (t.up_hours.len() - 1 - i) as u64;
    let at = clock((now / 3600).saturating_sub(back) * 3600, false);
    let (sum, most) = (bytes(sum), bytes(*most));
    Some(Lf!(
        "The columns are the last 24 hours: {sum}, most of it at {at} ({most})",
        "Столбики — последние сутки: {sum}, больше всего в {at} ({most})",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::Peer,
        i18n::{Lang, own_lang, set_lang},
        views::list::sort::tests::torrent,
    };

    const GB: u64 = 1 << 30;

    fn seed(copies: f64) -> Torrent {
        let mut t = torrent("t", Kind::Air, StateName::Seeding);
        (t.selected_bytes, t.total_bytes, t.progress_bytes) = (2 * GB, 2 * GB, 2 * GB);
        t.uploaded_bytes = (copies * 2. * GB as f64) as u64;
        t
    }

    #[test]
    fn a_seed_says_what_it_gave_how_far_it_is_and_who_is_here() {
        let _g = own_lang();
        set_lang(Lang::En);
        let mut t = seed(35.);
        let s = Story::of(&t, 0);
        assert_eq!(s.words, "");
        let said = |s: &Story| s.facts.iter().map(|f| (f.what, f.icon, f.text.replace('\u{a0}', " "))).collect::<Vec<_>>();
        assert_eq!(
            said(&s),
            [(What::Sent, "arrow-up", "70.0 GB".into()), (What::Way, "flag", "30.0 GB to 50×".into())]
        );
        // The next step makes it a grove: its mark stands there.
        t.uploaded_bytes = 60 * 2 * GB;
        assert_eq!(said(&Story::of(&t, 0))[1].1, "grove");
        t.peers_connected = 3;
        t.peers = [2, 0, 7].map(|up_bps| Peer { progress: Some(0.4), up_bps }).into();
        let s = Story::of(&t, 0);
        assert_eq!(s.facts[2].text, "3");
        assert!(s.facts[2].hint.contains("2 of them downloading from you now"), "{}", s.facts[2].hint);
        assert_eq!(goal(&t).unwrap().replace('\u{a0}', " "), "of 2.0 GB");
        // Its own limit is the goal then.
        t.uploaded_bytes = GB;
        t.ratio_limit = Some(2.);
        assert_eq!(said(&Story::of(&t, 0))[1].2, "3.0 GB to its limit");
    }

    #[test]
    fn what_stands_keeps_its_words() {
        let _g = own_lang();
        set_lang(Lang::En);
        for state in [StateName::Paused, StateName::Queued, StateName::Done, StateName::Checking] {
            let t = torrent("t", Kind::Intake, state);
            let s = Story::of(&t, 0);
            assert!(s.facts.is_empty() && s.words == super::super::row::story(&t), "{state:?}");
        }
        // A limit of time has no figure of its own on the road: words again.
        let mut t = seed(1.5);
        t.seed_time_limit_mins = Some(60);
        assert!(Story::of(&t, 0).words.contains("at most"));
    }

    #[test]
    fn the_right_end_is_never_a_dash() {
        let _g = own_lang();
        set_lang(Lang::En);
        let mut t = seed(35.);
        let of = |t: &Torrent, week, last| Side::of(t, week, last, None, 0);
        let quiet = of(&t, 3 * GB, Some(Last::Hours(3)));
        assert_eq!(quiet.now.as_deref(), Some("taken 3 h ago"));
        assert_eq!((quiet.under.unwrap().replace('\u{a0}', " "), quiet.ink), ("3.0 GB this week".into(), Ink::Quiet));
        assert_eq!(of(&t, 0, None).now.as_deref(), Some("nobody yet"));
        t.up_bps = 3 << 20;
        assert_eq!(of(&t, 0, Some(Last::Hour)).ink, Ink::Moves);
        // What stands has no speed, whatever its last second was.
        t.state = StateName::Paused;
        assert_eq!(of(&t, 0, None).now.as_deref(), Some("paused"));
        let mut d = torrent("d", Kind::Intake, StateName::Downloading);
        assert_eq!(of(&d, 0, None).now.as_deref(), Some("no peers yet"));
        (d.down_bps, d.eta_secs, d.peers_connected) = (1 << 20, Some(90), 4);
        let s = of(&d, 0, None);
        assert_eq!((s.ink, s.under.unwrap().replace('\u{a0}', " ")), (Ink::Moves, "1 min left".into()));
        assert!(s.hint.unwrap().starts_with("Will be here at about"));
        d.state = StateName::Queued;
        assert_eq!(Side::of(&d, 0, None, Some(2), 0).ink, Ink::Word);
    }
}
