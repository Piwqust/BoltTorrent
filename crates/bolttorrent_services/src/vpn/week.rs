//! When the VPN was there in the last seven days, and when it was gone and the torrents waited: whichever VPN it
//! was, for the downloads and for Air apart.
//!
//! Nobody else remembers it. The journal has the losses of Air's adapter alone, among a thousand events of every
//! kind, and nothing says there that the program was closed meanwhile. So the times are kept here, in
//! `vpn-week.json`: when, and how it was. No name, no address and no torrent is among them, and they go nowhere,
//! not into a copy of the settings either.
//!
//! What was not seen is not there: while BoltTorrent was closed or the computer slept, no span covers the time.
//! Nothing at all is written until a VPN is used.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

pub(super) const FILE: &str = "vpn-week.json";
/// How far back it goes.
pub const WEEK_SECS: u64 = 7 * 24 * 60 * 60;
/// Two looks further apart than this know nothing of the time between them. A restart takes less.
const LONGEST_STEP: u64 = 60;
/// The file is written so often at most, and when BoltTorrent closes: a power cut costs an hour of the strip.
const WRITE_EVERY: Duration = Duration::from_secs(60 * 60);
/// A VPN that comes and goes all week long does not fill the disk: past this the shortest spans go into their
/// neighbours. Each of them is then less than half an hour of the week.
const MOST: usize = 400;

/// How it was with the VPN of the downloads, or of Air.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Had {
    /// None was chosen.
    #[default]
    None,
    On,
    /// It was on, and peers saw the usual address all the same (`Hides::No`, `Hides::Past`).
    Open,
    /// It was chosen and not there: the torrents waited.
    Gone,
}

impl Had {
    fn none(&self) -> bool {
        *self == Self::None
    }
}

/// A time in which nothing changed, in Unix seconds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpnSpan {
    pub from: u64,
    /// None: it goes on.
    pub to: Option<u64>,
    pub downloads: Had,
    pub air: Had,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Span {
    from: u64,
    /// The last time it was seen so.
    to: u64,
    #[serde(default, skip_serializing_if = "Had::none")]
    downloads: Had,
    #[serde(default, skip_serializing_if = "Had::none")]
    air: Had,
}

impl Span {
    fn had(&self) -> (Had, Had) {
        (self.downloads, self.air)
    }
}

/// What a look finds: how it is, or that the VPN is on its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Look {
    Is(Had),
    /// At a start that is no loss; after it was there it is one.
    Connects,
}

#[derive(Default)]
pub(super) struct Week {
    spans: Vec<Span>,
    written: Vec<Span>,
    /// When it was read or written last.
    at: Option<Instant>,
    /// This run has seen how it is.
    seen: bool,
}

impl Week {
    pub fn load(dir: &Path) -> Self {
        let mut spans: Vec<Span> = crate::files::load(&dir.join(FILE));
        spans.retain(|s| s.from <= s.to);
        spans.sort_by_key(|s| s.from);
        Self { written: spans.clone(), spans, at: Some(Instant::now()), seen: false }
    }

    /// How it is at `now`, for the downloads and for Air.
    pub fn note(&mut self, now: u64, downloads: Look, air: Look) {
        // The clock was set back: what is ahead of it did not happen yet.
        self.spans.retain(|s| s.from <= now);
        if let Some(last) = self.spans.last_mut() {
            last.to = last.to.min(now);
        }
        self.spans.retain(|s| s.to + WEEK_SECS > now);
        if !self.spans.iter().any(|s| s.had() != (Had::None, Had::None)) {
            self.spans.clear();
        }
        let last = self.spans.last().copied().filter(|s| now - s.to <= LONGEST_STEP);
        let was = last.filter(|_| self.seen).map_or((Had::None, Had::None), |s| s.had());
        let had = |look: Look, was: Had| match look {
            Look::Is(had) => Some(had),
            Look::Connects if was.none() => None,
            Look::Connects => Some(Had::Gone),
        };
        let Some(had) = had(downloads, was.0).zip(had(air, was.1)) else { return };
        self.seen = true;
        if self.spans.is_empty() && had == (Had::None, Had::None) {
            return;
        }
        match last {
            Some(s) if s.had() == had => self.spans.last_mut().expect("there is a last one").to = now,
            _ => self.spans.push(Span { from: last.map_or(now, |s| s.to), to: now, downloads: had.0, air: had.1 }),
        }
        while self.spans.len() > MOST {
            self.shorten();
        }
    }

    /// Gives the time of the shortest span to the one before it.
    fn shorten(&mut self) {
        let joined = |i: &usize| self.spans[*i].from == self.spans[*i - 1].to;
        let shortest = (1..self.spans.len() - 1).filter(joined).min_by_key(|&i| self.spans[i].to - self.spans[i].from);
        let Some(i) = shortest else {
            self.spans.remove(0);
            return;
        };
        self.spans[i - 1].to = self.spans.remove(i).to;
        if self.spans[i].from == self.spans[i - 1].to && self.spans[i].had() == self.spans[i - 1].had() {
            self.spans[i - 1].to = self.spans.remove(i).to;
        }
    }

    /// The spans of the seven days before `now`, oldest first. Empty: no VPN was used in them.
    pub fn spans(&self, now: u64) -> Vec<VpnSpan> {
        let n = self.spans.len();
        let here = |(i, s): (usize, &Span)| {
            let goes_on = i + 1 == n && self.seen && now.saturating_sub(s.to) <= LONGEST_STEP;
            VpnSpan { from: s.from, to: (!goes_on).then_some(s.to), downloads: s.downloads, air: s.air }
        };
        self.spans.iter().enumerate().filter(|(_, s)| s.to + WEEK_SECS > now).map(here).collect()
    }

    /// What is to be written now, if anything. `closes`: BoltTorrent ends, and there is no later.
    fn due(&mut self, closes: bool) -> Option<Vec<Span>> {
        let early = !closes && self.at.is_some_and(|at| at.elapsed() < WRITE_EVERY);
        if early || self.spans == self.written {
            return None;
        }
        self.at = Some(Instant::now());
        self.written.clone_from(&self.spans);
        Some(self.spans.clone())
    }
}

/// Writes what is new, if it is time. The disk is waited for with nothing locked.
pub(super) fn write(week: &parking_lot::Mutex<Week>, dir: &Path, closes: bool) {
    let Some(spans) = week.lock().due(closes) else { return };
    let file = dir.join(FILE);
    let done = crate::files::writable(&file).and_then(|()| bolttorrent_core::store::save_json(&file, &spans));
    if let Err(e) = done {
        tracing::warn!("Could not save {FILE}: {e:#}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: u64 = 1_800_000_000;
    const HOUR: u64 = 3600;

    /// Looks every ten seconds from `from` to `to`, both times among them.
    fn looks(w: &mut Week, from: u64, to: u64, downloads: Look, air: Look) {
        for at in (from..=to).step_by(10) {
            w.note(at, downloads, air);
        }
    }

    fn told(w: &Week, now: u64) -> Vec<(u64, Option<u64>, Had)> {
        w.spans(now).into_iter().map(|s| (s.from - T, s.to.map(|t| t - T), s.downloads)).collect()
    }

    const NO: Look = Look::Is(Had::None);
    const ON: Look = Look::Is(Had::On);
    const GONE: Look = Look::Is(Had::Gone);

    #[test]
    fn it_remembers_when_the_vpn_was_there_and_when_it_was_not() {
        let mut w = Week::default();
        looks(&mut w, T, T + HOUR, NO, NO);
        assert!(told(&w, T + HOUR).is_empty(), "nobody used one: nothing to tell and nothing to write");
        assert!(w.due(true).is_none());
        looks(&mut w, T + HOUR, T + 3 * HOUR, ON, NO);
        assert_eq!(told(&w, T + 3 * HOUR), [(HOUR, None, Had::On)], "an hour ago it was chosen: it has an hour");
        looks(&mut w, T + 3 * HOUR + 10, T + 4 * HOUR, GONE, NO);
        looks(&mut w, T + 4 * HOUR + 10, T + 5 * HOUR, ON, NO);
        // BoltTorrent is closed for the night, and nothing of it is «on».
        looks(&mut w, T + 15 * HOUR, T + 16 * HOUR, ON, NO);
        assert_eq!(
            told(&w, T + 16 * HOUR),
            [
                (HOUR, Some(3 * HOUR), Had::On),
                (3 * HOUR, Some(4 * HOUR), Had::Gone),
                (4 * HOUR, Some(5 * HOUR), Had::On),
                (15 * HOUR, None, Had::On),
            ]
        );
        // Turned off: that is told as long as the week remembers a VPN.
        looks(&mut w, T + 16 * HOUR + 10, T + 17 * HOUR, NO, NO);
        assert_eq!(told(&w, T + 17 * HOUR).last(), Some(&(16 * HOUR, None, Had::None)));
        looks(&mut w, T + 16 * HOUR + WEEK_SECS, T + 17 * HOUR + WEEK_SECS, NO, NO);
        assert!(told(&w, T + 17 * HOUR + WEEK_SECS).is_empty());
    }

    #[test]
    fn a_start_that_connects_is_no_loss_and_a_drop_that_reconnects_is_one() {
        let mut w = Week::default();
        looks(&mut w, T, T + 30, Look::Connects, NO);
        assert!(told(&w, T + 30).is_empty());
        looks(&mut w, T + 40, T + 100, ON, NO);
        looks(&mut w, T + 110, T + 130, Look::Connects, NO);
        looks(&mut w, T + 140, T + 200, ON, NO);
        assert_eq!(
            told(&w, T + 200),
            [(40, Some(100), Had::On), (100, Some(130), Had::Gone), (130, None, Had::On)]
        );
        // The next start, seconds later: the tunnel connects again, and that is no loss either.
        let mut w = Week { seen: false, ..w };
        assert_eq!(told(&w, T + 210).last(), Some(&(130, Some(200), Had::On)), "not known to go on yet");
        w.note(T + 210, Look::Connects, NO);
        looks(&mut w, T + 220, T + 300, ON, NO);
        assert_eq!(told(&w, T + 300).last(), Some(&(130, None, Had::On)));
    }

    #[test]
    fn the_two_networks_are_told_apart() {
        let mut w = Week::default();
        looks(&mut w, T, T + 100, NO, ON);
        looks(&mut w, T + 110, T + 200, NO, GONE);
        looks(&mut w, T + 210, T + 300, ON, GONE);
        let all: Vec<_> = w.spans(T + 300).into_iter().map(|s| (s.downloads, s.air)).collect();
        assert_eq!(all, [(Had::None, Had::On), (Had::None, Had::Gone), (Had::On, Had::Gone)]);
    }

    #[test]
    fn a_clock_that_is_set_back_and_a_vpn_that_never_rests() {
        let mut w = Week::default();
        looks(&mut w, T, T + HOUR, ON, NO);
        looks(&mut w, T + 600, T + 900, GONE, NO);
        assert_eq!(told(&w, T + 900), [(0, Some(600), Had::On), (600, None, Had::Gone)]);
        for i in 0..4000 {
            w.note(T + HOUR + i * 10, if i % 2 == 0 { ON } else { GONE }, NO);
        }
        assert!(w.spans.len() <= MOST);
        assert!(w.spans.windows(2).all(|p| p[0].to <= p[1].from && p[0].from <= p[0].to));
        assert_eq!(w.spans.last().unwrap().to, T + HOUR + 39_990, "the newest is never lost");
    }

    #[test]
    fn it_is_written_seldom_and_read_again() {
        let dir = tempfile::tempdir().unwrap();
        let week = parking_lot::Mutex::new(Week::load(dir.path()));
        looks(&mut week.lock(), T, T + HOUR, ON, NO);
        write(&week, dir.path(), false);
        assert!(!dir.path().join(FILE).exists(), "not every time");
        week.lock().at = Instant::now().checked_sub(WRITE_EVERY);
        write(&week, dir.path(), false);
        let text = std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(text.contains("\"on\"") && !text.contains("air"), "{text}");
        looks(&mut week.lock(), T + HOUR + 10, T + 2 * HOUR, GONE, NO);
        write(&week, dir.path(), true);
        assert!(week.lock().due(true).is_none(), "nothing is new");
        let again = Week::load(dir.path());
        let ended = [(0, Some(HOUR), Had::On), (HOUR, Some(2 * HOUR), Had::Gone)];
        assert_eq!(told(&again, T + 2 * HOUR), ended, "it is not known to go on");
        std::fs::write(dir.path().join(FILE), "nonsense").unwrap();
        assert!(told(&Week::load(dir.path()), T).is_empty());
    }
}
