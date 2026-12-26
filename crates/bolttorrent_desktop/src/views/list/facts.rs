//! What a row of the rows view says of its torrent, cell by cell, before any of it is drawn (`row.rs`):
//! the line under the name, the figure over the bar and what the bar goes to, what it moved in all, and what
//! goes on now or when it was taken last. A thing is said once and where one looks for it: a state at the row's
//! right end, trouble and reasons beside the size, the rest in the hints.

use crate::{
    api::{CheckPhase, Kind, StateName, Torrent},
    format::{NB, TimeLeft, bytes, clock, duration, percent, ratio, speed},
    i18n::{L, Lf, count},
    mark::{Mark, capital, mark},
    miles::{self, mile},
    model::DetailsTab,
    present::{
        asked_again, check_aside, copies, error_brief, line, place_in_line, rest_words, share_unknown, state_word,
        time_limit, tracker_fact,
    },
    stops::{Stop, limit_facts_short},
    views::tablo::figure::split_sign,
};

use super::{
    bar::{self, Fill},
    lately::Last,
    sort::{comes, moved, share_of},
};

/// What a list holds: the headings are the words for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Holds {
    #[default]
    Seeds,
    Downloads,
    Both,
}

impl Holds {
    pub fn of(all: &[&Torrent]) -> Holds {
        match (all.iter().any(|t| comes(t)), all.iter().any(|t| !comes(t))) {
            (true, true) => Holds::Both,
            (true, false) => Holds::Downloads,
            _ => Holds::Seeds,
        }
    }
}

/// It does nothing now: stopped, or waiting for its turn or for the network. Its row is paler.
pub(super) fn stands(t: &Torrent) -> bool {
    use StateName::*;
    matches!(t.state, Paused | Queued | Done | WaitingAdapter | WaitingNetwork | Loading) || t.check_waits()
}

/// It moves data the way it goes.
pub(super) fn moves(t: &Torrent) -> bool {
    match t.state {
        StateName::Seeding => t.up_bps > 0,
        StateName::Downloading => t.down_bps > 0,
        _ => false,
    }
}

// ---- under the name ----------------------------------------------------------------------------

/// The line under the name: how big it is, what it is labelled with, and words when it is out of the ordinary.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Second {
    pub size: String,
    pub labels: Vec<Label>,
    pub said: Option<Said>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Label {
    /// It goes past the queue.
    Forced,
    Category(String),
    Tag(String),
}

/// Words beside the size.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Said {
    /// The same in fewer and fewer letters, for the room there is.
    pub forms: Vec<String>,
    pub ink: Ink,
    /// Where a press on them leads.
    pub leads: Option<DetailsTab>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    /// A reason, or where it comes from.
    Quiet,
    /// It troubles the torrent and does not stop it.
    Amber,
    Red,
}

impl Label {
    pub fn text(&self) -> &str {
        match self {
            Label::Forced => L("forced", "вне очереди"),
            Label::Category(s) | Label::Tag(s) => s,
        }
    }
}

impl Second {
    pub fn of(t: &Torrent) -> Second {
        let unknown = t.direct.as_ref().is_some_and(|d| !d.size_known && !t.finished);
        let size = match unknown {
            true => L("size unknown", "размер неизвестен").to_owned(),
            false => bytes(t.selected_bytes),
        };
        let mut labels = Vec::new();
        if t.forced {
            labels.push(Label::Forced);
        }
        labels.extend(t.category.iter().cloned().map(Label::Category));
        labels.extend(t.tags.iter().cloned().map(Label::Tag));
        Second { size, labels, said: said(t) }
    }
}

impl Said {
    /// Which of its forms stands in `room` px beside a size `size` px wide (with the gap after it), and whether the size
    /// stands there too. Trouble is said in any room, also without the size; a reason that does not fit is left to the
    /// hint.
    pub fn fitting(&self, room: f32, size: f32, w: impl Fn(&str) -> f32) -> Option<(&str, bool)> {
        let first = |room: f32| self.forms.iter().find(|s| w(s) <= room);
        if let Some(s) = first(room - size) {
            return Some((s, true));
        }
        if self.ink == Ink::Quiet {
            return None;
        }
        first(room).or(self.forms.last()).map(|s| (s.as_str(), false))
    }
}

fn said(t: &Torrent) -> Option<Said> {
    if t.state == StateName::Error {
        // The whole of it where it fits, or its first sentence: never the beginning of a sentence whose end says what
        // to do.
        // Nothing is left to wait for: no time stands in it.
        let whole = line(t, None, TimeLeft::default());
        let first = whole.split_once(". ").map(|(first, _)| first.to_owned());
        let brief = t.error.as_deref().map(error_brief);
        let forms = [Some(whole), first, brief].into_iter().flatten().map(|s| capital(&s)).collect();
        return Some(Said { forms, ink: Ink::Red, leads: None });
    }
    let amber = |forms: Vec<String>, leads| {
        Some(Said { forms: forms.iter().map(|s| capital(s)).collect(), ink: Ink::Amber, leads })
    };
    if let Some(m) = mark(t) {
        return amber(trouble(&m), Some(m.tab()));
    }
    if tracker_fact(t).is_some() {
        return amber(silent(), Some(DetailsTab::Trackers));
    }
    if t.note.is_some() {
        let long = L("a moved file's original stays", "оригинал перенесённого файла остался");
        return amber(vec![long.to_owned(), L("original not deleted", "оригинал не удалён").to_owned()], None);
    }
    let why = reasons(t);
    // The last of several goes first.
    let forms: Vec<String> = (1..=why.len()).rev().map(|n| why[..n].join(" · ")).collect();
    (!forms.is_empty()).then_some(Said { forms, ink: Ink::Quiet, leads: None })
}

/// A mark in as few words as tell it: its hint has the rest.
fn trouble(m: &Mark) -> Vec<String> {
    match *m {
        Mark::WontFinish { .. } => vec![
            L("Nobody online has the rest", "Остального нет ни у кого").to_owned(),
            L("No seeds", "Нет раздающих").to_owned(),
        ],
        Mark::Silent { .. } => silent(),
        Mark::Stands { secs, .. } => {
            let d = duration(secs);
            vec![m.title(), Lf!("Stalled for {d}", "Стоит {d}")]
        }
        Mark::Few { .. } => vec![m.title()],
    }
}

fn silent() -> Vec<String> {
    vec![L("tracker not working", "трекер не работает").to_owned(), L("tracker silent", "трекер молчит").to_owned()]
}

/// Why it stands or what it waits for, where the word at the right end does not say it all; where a file from a
/// link comes from.
fn reasons(t: &Torrent) -> Vec<String> {
    let mut v = Vec::new();
    v.extend(check_aside(t).map(|(_, aside)| aside.to_owned()));
    match Stop::of(t) {
        Some(Stop::Limit) => v.extend(limit_facts_short(t)),
        Some(stop @ (Stop::LowDisk | Stop::PartFound)) => v.push(stop.aside(t)),
        _ => {}
    }
    if let Some(d) = &t.direct {
        v.extend(d.retry.as_ref().map(asked_again));
        v.push(d.host.clone());
    }
    v.extend(rest_words(t));
    if t.state == StateName::Seeding && miles::goal_limit(t).is_none() {
        v.extend(time_limit(t));
    }
    v
}

// ---- the bar -----------------------------------------------------------------------------------

/// The figure over the bar, its sign apart: the copies given away of what is whole, else how much is here or how
/// far its check is. A dash while its files wait for a check: the percent would be the one it had before.
pub(super) fn figure(t: &Torrent) -> (String, String) {
    let (share, seed) = share_of(t);
    if bar::whole(t) || !t.state.on_files() && seed.is_some() {
        split_sign(&ratio(copies(t)))
    } else if share_unknown(t) {
        ("—".to_owned(), String::new())
    } else {
        split_sign(&percent(share))
    }
}

/// How much of the bar is filled: of a seed its copies out of those it goes to, so that 83 of 100 is most of it.
pub(super) fn filled(t: &Torrent) -> f32 {
    match Fill::of(t) {
        Fill::Part(share) => share,
        Fill::Whole(_) if t.state == StateName::Done => 1.,
        Fill::Whole(given) => {
            let goal = miles::goal_limit(t).or(miles::Place::of(copies(t)).next.map(f64::from));
            goal.map_or(given, |goal| (copies(t) / goal) as f32)
        }
    }
}

/// What the bar goes to, at its right end: the time a download still takes, a seed's own limit, else its next
/// milestone.
pub(super) fn goal(t: &Torrent, left: TimeLeft) -> Option<String> {
    if t.state == StateName::Downloading {
        let time = left.text(t.eta_secs.filter(|_| t.down_bps > 0)?);
        return Some(Lf!("{time} left", "ещё {time}"));
    }
    if !bar::whole(t) || t.ratio_limit == Some(0.) {
        return None;
    }
    let reached = t.state == StateName::Done;
    let limit = t.ratio_limit.map(f64::from).filter(|_| reached && t.limits_hit.ratio);
    if let Some(limit) = limit.or_else(|| miles::goal_limit(t)) {
        return Some(Lf!("limit {ratio}", "предел {ratio}", ratio = trimmed(limit)));
    }
    if reached {
        return None;
    }
    miles::Place::of(copies(t)).next.map(mile)
}

/// "2×" and "1.5×": a limit is a round number oftener than not.
fn trimmed(limit: f64) -> String {
    if limit.fract() == 0. && limit < 10_000. { format!("{limit}×") } else { ratio(limit) }
}

/// What the figure and the bar say in words.
pub(super) fn bar_hint(t: &Torrent, now: u64, time_left: TimeLeft) -> String {
    if t.state != StateName::Downloading && (bar::whole(t) || !comes(t) || t.state.on_files() || share_unknown(t)) {
        return super::row::bar_words(t, time_left);
    }
    let left = t.selected_bytes.saturating_sub(t.progress_bytes);
    let (left, here, all) = (bytes(left), bytes(t.progress_bytes), bytes(t.selected_bytes));
    let how_much = match t.direct.as_ref().is_some_and(|d| !d.size_known) {
        true => super::row::bar_words(t, time_left),
        false => Lf!("{here} of {all} is here, {left} to go", "Скачано {here} из {all}, осталось {left}"),
    };
    // A clock says it better than a count of hours.
    match t.eta_secs.filter(|s| t.down_bps > 0 && *s < 86_400) {
        Some(secs) => {
            let at = clock(now + secs, false);
            format!("{how_much}\n{}", Lf!("Will be here at about {at}", "Будет здесь примерно в {at}"))
        }
        None => how_much,
    }
}

// ---- the day -----------------------------------------------------------------------------------

/// So many columns has the chart of a row.
pub(super) const COLUMNS: usize = 24;

/// `v`, the oldest first, as the heights of the chart's columns. A quiet hour beside a busy one is still seen: the
/// root lifts the small ones.
pub(super) fn columns(v: &[u64]) -> Vec<f32> {
    let v = spread(v, COLUMNS);
    let most = v.iter().copied().fold(0., f64::max);
    let high = |x: f64| if x > 0. { (x / most).sqrt().max(0.12) as f32 } else { 0. };
    v.into_iter().map(high).collect()
}

/// `v` in `n` columns; what falls on the border of two is shared between them, so nothing is lost.
fn spread(v: &[u64], n: usize) -> Vec<f64> {
    let mut out = vec![0.; n];
    let wide = n as f64 / v.len().max(1) as f64;
    for (i, x) in v.iter().enumerate() {
        let (mut from, to) = (i as f64 * wide, (i + 1) as f64 * wide);
        while from < to - 1e-6 {
            let k = ((from + 1e-6) as usize).min(n - 1);
            let end = to.min((k + 1) as f64);
            out[k] += *x as f64 * (end - from) / wide;
            from = end;
        }
    }
    out
}

/// What the chart tells, and who is there: `half_hour`: its columns are the last half hour of a download.
pub(super) fn day_hint(t: &Torrent, day: &[u64], half_hour: bool, now: u64) -> Option<String> {
    let sum: u64 = day.iter().sum();
    let first = match (sum, half_hour) {
        (0, true) => Some(L("Nothing came in the last half hour", "За последние полчаса ничего не пришло").to_owned()),
        (0, false) if comes(t) => {
            Some(L("Nothing came in the last 24 hours", "За последние сутки ничего не пришло").to_owned())
        }
        (0, false) => (t.kind == Kind::Air || t.state == StateName::Seeding)
            .then(|| L("Nobody has taken it in the last 24 hours", "За последние сутки её никто не качал").to_owned()),
        (_, true) => {
            let sum = bytes(sum);
            Some(Lf!("Received in the last half hour: {sum}", "Скачано за последние полчаса: {sum}"))
        }
        (_, false) => day.iter().enumerate().max_by_key(|(_, v)| **v).map(|(i, most)| {
            let back = (day.len() - 1 - i) as u64;
            let at = clock((now / 3600).saturating_sub(back) * 3600, false);
            let (sum, most) = (bytes(sum), bytes(*most));
            Lf!(
                "The columns are the last 24 hours: {sum}, most of it at {at} ({most})",
                "Столбики — последние сутки: {sum}, больше всего в {at} ({most})",
            )
        }),
    };
    let lines: Vec<String> = first.into_iter().chain(peers(t)).collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Who is connected, and how many of them matter: those that take from a seed now, those that have all of a
/// download.
fn peers(t: &Torrent) -> Option<String> {
    if t.peers_connected == 0 {
        return None;
    }
    let all = count(u64::from(t.peers_connected), ["peer", "peers"], ["пир", "пира", "пиров"]);
    let seeds = !comes(t);
    let some = (t.peers.iter())
        .filter(|x| if seeds { x.up_bps > 0 } else { x.progress.is_some_and(|v| v >= 0.999) })
        .count();
    Some(match (seeds, some) {
        (_, 0) => Lf!("{all} connected", "Подключено: {all}"),
        (true, _) => {
            Lf!("{all} connected, {some} of them downloading from you now", "Подключено: {all}, сейчас качают у вас: {some}")
        }
        (false, _) => Lf!("{all} connected, {some} of them have all of it", "Подключено: {all}, целиком есть у {some}"),
    })
}

// ---- in all, and now ---------------------------------------------------------------------------

/// What it moved the way it goes, its unit apart; None when nothing.
pub(super) fn total(t: &Torrent) -> Option<(String, String)> {
    let s = bytes(Some(moved(t)).filter(|v| *v > 0)?);
    Some(s.split_once(NB).map_or((s.clone(), String::new()), |(n, u)| (n.to_owned(), u.to_owned())))
}

/// `week`: what a seed gave in the last seven days.
pub(super) fn total_hint(t: &Torrent, week: u64) -> Option<String> {
    if comes(t) || t.uploaded_bytes == 0 {
        return None;
    }
    let sent = bytes(t.uploaded_bytes);
    let mut s = Lf!("{sent} sent in all", "Всего отдано {sent}");
    if week > 0 {
        let week = bytes(week);
        s = format!("{s}\n{}", Lf!("{week} this week", "{week} за неделю"));
    }
    Some(s)
}

/// What stands at the right end of a row.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Now {
    /// It moves so fast.
    Speed(String),
    /// What it does instead, or when it was taken last. Empty where nothing is known.
    Word(String),
    /// An error: the button to what mends it.
    Fix,
}

impl Now {
    /// `place`: its place among those that wait; `last`: when it was taken last.
    pub fn of(t: &Torrent, place: Option<u32>, last: Option<Last>) -> Now {
        if t.state == StateName::Error {
            return Now::Fix;
        }
        if let Some((word, _)) = check_aside(t) {
            return Now::Word(word.to_owned());
        }
        let word = |s: &str| Now::Word(capital(s));
        match t.state {
            StateName::Downloading if t.down_bps > 0 => Now::Speed(format!("↓ {}", speed(t.down_bps))),
            StateName::Seeding if t.up_bps > 0 => Now::Speed(format!("↑ {}", speed(t.up_bps))),
            StateName::Downloading if t.peers_connected == 0 && t.direct.is_none() => {
                word(L("no peers yet", "пиров пока нет"))
            }
            StateName::Downloading => word(L("waiting", "ждёт")),
            StateName::Seeding if t.uploaded_bytes == 0 => Now::Word(L("nobody yet", "пока никто").to_owned()),
            StateName::Seeding => Now::Word(last.map(Last::words).unwrap_or_default()),
            StateName::Queued if place == Some(1) => word(L("next in line", "следующая")),
            StateName::Queued => word(&place_in_line(place.unwrap_or(0))),
            StateName::Checking if t.check.as_ref().is_some_and(|c| matches!(c.phase, CheckPhase::Quick { .. })) => {
                word(L("Quick check", "Быстрая проверка"))
            }
            StateName::Checking => word(L("Checking", "Проверяется")),
            StateName::Moving => word(L("Moving", "Перенос")),
            StateName::Paused | StateName::Done => word(Stop::of(t).map_or("", Stop::word)),
            StateName::WaitingAdapter | StateName::WaitingNetwork | StateName::Loading | StateName::Error => {
                word(state_word(t))
            }
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Now::Speed(s) | Now::Word(s) => s,
            Now::Fix => L("Fix", "Починить"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::{Asked, PauseReason, Peer, Tracker},
        i18n::{Lang, own_lang, set_lang},
        views::list::sort::tests::torrent,
    };

    fn goal(t: &Torrent) -> Option<String> {
        super::goal(t, TimeLeft::default())
    }

    fn bar_hint(t: &Torrent, now: u64) -> String {
        super::bar_hint(t, now, TimeLeft::default())
    }

    const GB: u64 = 1 << 30;

    fn seed(copies: f64) -> Torrent {
        let mut t = torrent("t", Kind::Air, StateName::Seeding);
        (t.selected_bytes, t.total_bytes, t.progress_bytes) = (2 * GB, 2 * GB, 2 * GB);
        t.uploaded_bytes = (copies * 2. * GB as f64) as u64;
        t
    }

    fn plain(s: impl AsRef<str>) -> String {
        s.as_ref().replace('\u{a0}', " ")
    }

    #[test]
    fn a_seed_goes_from_its_copies_to_the_next_milestone() {
        let _g = own_lang();
        set_lang(Lang::En);
        let mut t = seed(83.);
        assert_eq!(figure(&t), ("83".into(), "×".into()));
        assert_eq!((goal(&t).as_deref(), filled(&t)), (Some("100×"), 0.83));
        assert_eq!(total(&t).unwrap(), ("166".into(), "GB".into()));
        assert_eq!(total_hint(&t, 3 * GB).map(plain).unwrap(), "166 GB sent in all\n3.0 GB this week");
        // Its own limit is the goal then, reached or not.
        t.uploaded_bytes = GB;
        t.ratio_limit = Some(2.);
        assert_eq!((goal(&t).as_deref(), filled(&t)), (Some("limit 2×"), 0.25));
        t.ratio_limit = Some(1.5);
        assert_eq!(goal(&t).as_deref(), Some("limit 1.5×"));
        (t.state, t.limits_hit.ratio, t.uploaded_bytes) = (StateName::Done, true, 3 * GB);
        assert_eq!((goal(&t).as_deref(), filled(&t)), (Some("limit 1.5×"), 1.));
        assert_eq!(Now::of(&t, None, None).text(), "Limit reached");
        // Told not to seed it has no way to go.
        t.ratio_limit = Some(0.);
        assert_eq!(goal(&t), None);
    }

    #[test]
    fn a_download_says_how_much_is_here_and_how_long_it_takes() {
        let _g = own_lang();
        set_lang(Lang::En);
        let mut t = torrent("t", Kind::Intake, StateName::Downloading);
        (t.selected_bytes, t.progress_bytes, t.downloaded_bytes) = (4 * GB, GB, GB);
        (t.down_bps, t.eta_secs, t.peers_connected) = (5 << 20, Some(90), 4);
        assert_eq!(figure(&t), ("25".into(), "%".into()));
        assert_eq!((goal(&t).map(plain).unwrap(), filled(&t)), ("1 min left".into(), 0.25));
        let hint = plain(bar_hint(&t, 0));
        assert!(hint.starts_with("1.0 GB of 4.0 GB is here, 3.0 GB to go\nWill be here at about"), "{hint}");
        assert_eq!(plain(Now::of(&t, None, None).text()), "↓ 5.0 MB/s");
        assert_eq!((total(&t).unwrap(), total_hint(&t, 9)), (("1.0".into(), "GB".into()), None));
        // It stands: no time, and a word for what it waits for.
        (t.down_bps, t.peers_connected) = (0, 0);
        assert_eq!((goal(&t), Now::of(&t, None, None).text()), (None, "No peers yet"));
        t.state = StateName::Queued;
        assert_eq!(Now::of(&t, Some(1), None).text(), "Next in line");
        assert_eq!(Now::of(&t, Some(2), None).text(), "2nd in line");
        assert_eq!(Now::of(&t, None, None).text(), "Queued");
    }

    #[test]
    fn a_seed_nobody_takes_now_says_when_it_was_taken() {
        let _g = own_lang();
        set_lang(Lang::En);
        let mut t = seed(35.);
        assert_eq!(Now::of(&t, None, Some(Last::Hours(3))).text(), "3 h ago");
        assert_eq!(Now::of(&t, None, None).text(), "", "nobody has told: it is not said that nobody took it");
        t.uploaded_bytes = 0;
        assert_eq!(Now::of(&t, None, None).text(), "nobody yet");
        t.up_bps = 3 << 20;
        assert!(matches!(Now::of(&t, None, None), Now::Speed(_)));
    }

    #[test]
    fn every_state_has_its_word_at_the_right_end_and_its_reason_under_the_name() {
        let _g = own_lang();
        set_lang(Lang::En);
        let now = |t: &Torrent| Now::of(t, None, None).text().to_owned();
        let why = |t: &Torrent| Second::of(t).said.map(|s| (s.forms[0].clone(), s.ink));
        let mut t = torrent("t", Kind::Intake, StateName::Paused);
        assert_eq!((now(&t), why(&t)), ("Paused".into(), None));
        t.pause_reason = Some(PauseReason::DiskGuard);
        assert_eq!((now(&t), why(&t)), ("Low disk space".into(), Some(("goes on once there is room".into(), Ink::Quiet))));
        t.asked = Some(Asked::Start);
        assert_eq!((now(&t).as_str(), why(&t).unwrap().0.as_str()), ("Starting…", "once BoltTorrent is free · goes on once there is room"));
        t.asked = None;
        t.state = StateName::Checking;
        assert_eq!((now(&t).as_str(), why(&t).unwrap().0.as_str()), ("Waiting for check", "in the line of checks"));
        t.check_fraction = Some(0.4);
        assert_eq!((now(&t).as_str(), why(&t), figure(&t).0.as_str()), ("Checking", None, "40"));
        for (state, word) in [
            (StateName::Moving, "Moving"),
            (StateName::WaitingAdapter, "Waiting for adapter"),
            (StateName::WaitingNetwork, "Waiting for network"),
            (StateName::Loading, "Waiting to load"),
        ] {
            t.state = state;
            assert_eq!(now(&t), word);
        }
        t.state = StateName::Error;
        t.error = Some("No space left on the disk".into());
        assert_eq!((now(&t).as_str(), why(&t)), ("Fix", Some(("No space left on the disk".into(), Ink::Red))));
    }

    #[test]
    fn trouble_is_said_in_a_few_words_that_lead_to_it() {
        let _g = own_lang();
        set_lang(Lang::En);
        let mut t = seed(41.);
        assert_eq!(Second::of(&t).said, None);
        t.trackers = vec![Tracker {
            host: "t.example".into(),
            seeders: None,
            leechers: None,
            last_ok_secs: None,
            next_announce_secs: None,
            error: Some("timed out".into()),
            contacted: true,
            updating: false,
            warning: None,
            sent_peers: None,
        }];
        // From the first moment, and the same words once it is long silent.
        for running in [10, 4 * 3600] {
            t.running_secs = running;
            let said = Second::of(&t).said.unwrap();
            assert_eq!((said.forms[0].as_str(), said.ink, said.leads), ("Tracker not working", Ink::Amber, Some(DetailsTab::Trackers)));
        }
    }

    #[test]
    fn trouble_finds_room_and_a_reason_gives_way() {
        let w = |s: &str| s.chars().count() as f32 * 7.;
        let of = |ink, forms: &[&str]| Said { forms: forms.iter().map(|s| s.to_string()).collect(), ink, leads: None };
        let amber = of(Ink::Amber, &["Receiving nothing for 2 h", "Stalled for 2 h"]);
        assert_eq!(amber.fitting(300., 60., w), Some(("Receiving nothing for 2 h", true)));
        assert_eq!(amber.fitting(180., 60., w), Some(("Stalled for 2 h", true)));
        assert_eq!(amber.fitting(150., 60., w), Some(("Stalled for 2 h", false)), "without the size");
        assert_eq!(amber.fitting(20., 60., w), Some(("Stalled for 2 h", false)), "it is cut at the very last");
        let quiet = of(Ink::Quiet, &["again in 5 s · example.org", "again in 5 s"]);
        assert_eq!(quiet.fitting(160., 60., w), Some(("again in 5 s", true)));
        assert_eq!(quiet.fitting(100., 60., w), None, "its hint has it");
    }

    #[test]
    fn labels_stand_in_their_order() {
        let mut t = seed(1.);
        (t.forced, t.category, t.tags) = (true, Some("Films".into()), vec!["a".into(), "b".into()]);
        let of = Second::of(&t);
        assert_eq!(of.labels, [Label::Forced, Label::Category("Films".into()), Label::Tag("a".into()), Label::Tag("b".into())]);
        assert_eq!(plain(of.size), "2.0 GB");
    }

    #[test]
    fn the_chart_keeps_everything_and_lifts_the_small() {
        let day: Vec<u64> = (1..=24).collect();
        assert_eq!(spread(&day, 24), day.iter().map(|v| *v as f64).collect::<Vec<_>>());
        // Half an hour by the minute.
        let minutes: Vec<u64> = vec![100; 30];
        let half = spread(&minutes, 24);
        assert!((half.iter().sum::<f64>() - 3000.).abs() < 0.01 && half.iter().all(|v| (v - 125.).abs() < 0.01), "{half:?}");
        let mut one = vec![0; 24];
        (one[3], one[4]) = (1_000_000, 1);
        let high = columns(&one);
        assert_eq!((high[3], high[4], high[5]), (1., 0.12, 0.));
        assert_eq!(columns(&[]), vec![0.; 24]);
    }

    #[test]
    fn the_hint_of_the_chart_tells_who_is_there() {
        let _g = own_lang();
        set_lang(Lang::En);
        let mut t = seed(3.);
        assert_eq!(day_hint(&t, &[0; 24], false, 0).unwrap(), "Nobody has taken it in the last 24 hours");
        t.peers_connected = 3;
        t.peers = [2, 0, 7].map(|up_bps| Peer { progress: Some(0.4), up_bps }).into();
        let hint = day_hint(&t, &[GB, 0], false, 7200).unwrap();
        assert!(hint.ends_with("3 peers connected, 2 of them downloading from you now"), "{hint}");
        let mut d = torrent("d", Kind::Intake, StateName::Downloading);
        assert_eq!(day_hint(&d, &[], true, 0).unwrap(), "Nothing came in the last half hour");
        d.state = StateName::Paused;
        assert_eq!(plain(day_hint(&d, &[GB, GB], true, 0).unwrap()), "Received in the last half hour: 2.0 GB");
    }

    #[test]
    fn a_list_knows_what_it_holds() {
        let (a, d) = (seed(1.), torrent("d", Kind::Intake, StateName::Queued));
        let mut whole = torrent("w", Kind::Intake, StateName::Seeding);
        whole.finished = true;
        assert_eq!(Holds::of(&[]), Holds::Seeds);
        assert_eq!(Holds::of(&[&a, &whole]), Holds::Seeds, "a finished download is a seed");
        assert_eq!(Holds::of(&[&d]), Holds::Downloads);
        assert_eq!(Holds::of(&[&d, &whole]), Holds::Both);
    }
}
