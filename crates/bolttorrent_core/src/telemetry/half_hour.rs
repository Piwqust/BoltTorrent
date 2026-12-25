//! The last half hour, second by second, with who moved what in each of them.
//!
//! On a busy day a second names a hundred torrents, and there are 1800 seconds: with the hash and the name of each in
//! every one, that was forty megabytes. So a torrent is written down once, and a second has its number.

use std::collections::{HashMap, VecDeque};

use crate::{
    status::{Sample, WindowShare, largest_first},
    trend::Part,
};

pub(super) const MINUTES: usize = 30;
const SECONDS_PER_MINUTE: usize = 60;
const SECONDS: usize = MINUTES * SECONDS_PER_MINUTE;

#[derive(Default)]
pub(super) struct HalfHour {
    /// A second each, without holes.
    frames: VecDeque<Frame>,
    names: Names,
}

struct Frame {
    sample: Sample,
    /// BoltTorrent ran in this second; false for the time it was closed or the computer slept.
    ran: bool,
    shares: Box<[Share]>,
}

/// What one torrent moved in a second.
#[derive(Clone, Copy)]
struct Share {
    who: u32,
    peers: u32,
    up: u64,
    down: u64,
}

/// The torrents of the half hour, by their numbers.
#[derive(Default)]
struct Names {
    all: Vec<Name>,
    /// Numbers nobody has now.
    free: Vec<u32>,
    by_hash: HashMap<String, u32>,
}

#[derive(Default)]
struct Name {
    info_hash: String,
    name: String,
    air: bool,
    /// Seconds of the half hour it is in; its number is free when the last of them is gone.
    seconds: u32,
}

impl Names {
    /// The number of this torrent, which is in one more second now.
    fn number(&mut self, part: &Part) -> u32 {
        let who = match self.by_hash.get(part.info_hash) {
            Some(who) => *who,
            None => {
                let who = self.free.pop().unwrap_or_else(|| {
                    self.all.push(Name::default());
                    u32::try_from(self.all.len() - 1).unwrap_or(u32::MAX)
                });
                self.by_hash.insert(part.info_hash.to_owned(), who);
                self.all[who as usize].info_hash = part.info_hash.to_owned();
                who
            }
        };
        let name = &mut self.all[who as usize];
        if name.name != part.name {
            name.name = part.name.to_owned();
        }
        name.air = part.air;
        name.seconds += 1;
        who
    }

    fn one_second_less(&mut self, who: u32) {
        let name = &mut self.all[who as usize];
        name.seconds -= 1;
        if name.seconds == 0 {
            self.by_hash.remove(&std::mem::take(name).info_hash);
            self.free.push(who);
        }
    }
}

impl HalfHour {
    /// The last second counted.
    pub fn last(&self) -> Option<Sample> {
        self.frames.back().map(|f| f.sample)
    }

    /// Each second, oldest first, and whether BoltTorrent ran in it.
    pub fn seconds(&self) -> impl Iterator<Item = (Sample, bool)> {
        self.frames.iter().map(|f| (f.sample, f.ran))
    }

    pub fn push(&mut self, sample: Sample, ran: bool, parts: &[Part]) {
        if self.frames.len() == SECONDS
            && let Some(gone) = self.frames.pop_front()
        {
            gone.shares.iter().for_each(|s| self.names.one_second_less(s.who));
        }
        let share = |p: &Part| Share { who: self.names.number(p), peers: p.peers, up: p.up, down: p.down };
        let shares = parts.iter().map(share).collect();
        self.frames.push_back(Frame { sample, ran, shares });
    }

    /// The seconds between the last one and `at_unix`, with nothing moved in them.
    pub fn pad(&mut self, at_unix: u64, ran: bool) {
        let Some(last) = self.last() else { return };
        let start = (last.at_unix + 1).max(at_unix.saturating_sub(SECONDS as u64 - 1));
        for at_unix in start..at_unix {
            self.push(Sample { at_unix, up: 0, air_up: 0, down: 0, disk: 0 }, ran, &[]);
        }
    }

    /// More was moved in the last second.
    pub fn add_to_last(&mut self, sample: Sample, parts: &[Part]) {
        let Some(last) = self.frames.back_mut() else { return };
        for (all, more) in [
            (&mut last.sample.up, sample.up),
            (&mut last.sample.air_up, sample.air_up),
            (&mut last.sample.down, sample.down),
            (&mut last.sample.disk, sample.disk),
        ] {
            *all = all.saturating_add(more);
        }
        last.ran = true;
        let mut shares = std::mem::take(&mut last.shares).into_vec();
        for part in parts {
            let known = self.names.by_hash.get(part.info_hash);
            match shares.iter_mut().find(|s| Some(&s.who) == known) {
                Some(share) => {
                    share.up = share.up.saturating_add(part.up);
                    share.down = share.down.saturating_add(part.down);
                    share.peers = share.peers.max(part.peers);
                }
                None => {
                    let who = self.names.number(part);
                    shares.push(Share { who, peers: part.peers, up: part.up, down: part.down });
                }
            }
        }
        last.shares = shares.into();
    }

    /// The clock was set back by so many seconds.
    pub fn set_back(&mut self, secs: u64) {
        for frame in &mut self.frames {
            frame.sample.at_unix = frame.sample.at_unix.saturating_sub(secs);
        }
    }

    /// What came down in the last `secs` seconds, bytes: in all, and by torrent (or file from a
    /// link). None until BoltTorrent has run that many in a row.
    pub fn down_of_late(&self, secs: usize) -> Option<(u64, HashMap<&str, u64>)> {
        let late = || self.frames.iter().rev().take(secs);
        if late().filter(|f| f.ran).count() < secs {
            return None;
        }
        let mut came: HashMap<&str, u64> = HashMap::new();
        for share in late().flat_map(|f| &f.shares) {
            *came.entry(&self.names.all[share.who as usize].info_hash).or_default() += share.down;
        }
        Some((late().map(|f| f.sample.down).sum(), came))
    }

    /// What a torrent sent and received in each of the minutes since `since`, oldest first; the last runs now.
    pub fn minutes(&self, hash: &str, since: u64) -> [Vec<u64>; 2] {
        let mut minutes = [vec![0u64; MINUTES], vec![0u64; MINUTES]];
        let Some(who) = self.names.by_hash.get(hash) else { return minutes };
        let late = self.frames.iter().rev().take_while(|f| f.sample.at_unix >= since);
        for (age, frame) in late.enumerate() {
            if let Some(share) = frame.shares.iter().find(|s| s.who == *who) {
                let minute = MINUTES - 1 - age / SECONDS_PER_MINUTE;
                for (of, moved) in minutes.iter_mut().zip([share.up, share.down]) {
                    of[minute] = of[minute].saturating_add(moved);
                }
            }
        }
        minutes
    }

    /// Who moved the most between two moments.
    pub fn window(&self, from_unix: u64, to_unix: u64) -> Vec<WindowShare> {
        let mut totals: HashMap<u32, Share> = HashMap::new();
        let within = self.frames.iter().filter(|f| (from_unix..=to_unix).contains(&f.sample.at_unix));
        for share in within.flat_map(|f| &f.shares) {
            let total = totals.entry(share.who).or_insert(Share { up: 0, down: 0, ..*share });
            total.up = total.up.saturating_add(share.up);
            total.down = total.down.saturating_add(share.down);
            total.peers = total.peers.max(share.peers);
        }
        let named = |s: Share| {
            let who = &self.names.all[s.who as usize];
            WindowShare {
                info_hash: who.info_hash.clone(),
                name: who.name.clone(),
                air: who.air,
                up: s.up,
                down: s.down,
                peers_max: s.peers,
            }
        };
        let mut shares: Vec<_> = totals.into_values().filter(|s| s.up > 0 || s.down > 0).map(named).collect();
        largest_first(&mut shares);
        shares
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part<'a>(info_hash: &'a str, name: &'a str, up: u64, down: u64) -> Part<'a> {
        Part { info_hash, name, air: false, up, down, peers: 1 }
    }

    fn at(at_unix: u64) -> Sample {
        Sample { at_unix, up: 0, air_up: 0, down: 0, disk: 0 }
    }

    /// A torrent that moved nothing for half an hour is forgotten, and its number goes to the next one.
    #[test]
    fn a_torrent_is_written_down_once_and_for_as_long_as_it_is_there() {
        let mut half = HalfHour::default();
        for i in 0..10 {
            half.push(at(i), true, &[part("a", "First", 1, 0), part("b", "Second", 0, 2)]);
        }
        half.push(at(10), true, &[part("a", "Renamed", 5, 0)]);
        assert_eq!((half.names.all.len(), half.names.all[0].seconds, half.names.all[1].seconds), (2, 11, 10));
        let shares = half.window(0, 10);
        let said: Vec<_> = shares.iter().map(|s| (s.name.as_str(), s.up, s.down)).collect();
        assert_eq!(said, [("Second", 0, 20), ("Renamed", 15, 0)]);
        half.pad(SECONDS as u64 + 10, true);
        assert_eq!(half.frames.len(), SECONDS);
        assert_eq!((half.names.by_hash.len(), half.names.free.len()), (1, 1), "Second is gone");
        half.push(at(SECONDS as u64 + 10), true, &[part("c", "Third", 7, 0)]);
        assert_eq!((half.names.all.len(), half.names.free.len()), (2, 1), "Third has its number, and the first is gone");
        assert_eq!(half.window(0, u64::MAX).len(), 1);
        assert_eq!(half.minutes("c", 0)[0].last(), Some(&7));
        assert_eq!(half.minutes("a", 0), [vec![0; MINUTES], vec![0; MINUTES]]);
        assert!(size_of::<Share>() <= 24 && size_of::<Frame>() <= 64);
    }

    #[test]
    fn a_second_that_is_counted_twice_is_one_second() {
        let mut half = HalfHour::default();
        half.push(at(5), true, &[part("a", "First", 1, 0)]);
        half.add_to_last(Sample { up: 9, ..at(5) }, &[part("a", "First", 2, 3), part("b", "Second", 7, 0)]);
        assert_eq!(half.last(), Some(Sample { up: 9, ..at(5) }));
        let said: Vec<_> = half.window(5, 5).into_iter().map(|s| (s.name, s.up, s.down)).collect();
        assert_eq!(said, [("Second".to_owned(), 7, 0), ("First".to_owned(), 3, 3)]);
        assert_eq!(half.names.all[0].seconds, 1);
        let (all, by) = half.down_of_late(1).unwrap();
        assert_eq!((all, by["a"], by["b"]), (0, 3, 0));
        assert!(half.down_of_late(2).is_none());
    }
}
