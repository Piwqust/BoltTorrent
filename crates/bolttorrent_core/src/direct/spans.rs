//! What of a file is on the disk while several connections bring it (issue #226), and which of them
//! brings what next.

/// Ranges `[from, to)` of a file, in order, none of which touches another.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Spans(Vec<(u64, u64)>);

impl Spans {
    /// The beginning of a file and the parts behind it.
    pub fn of(have: u64, parts: &[(u64, u64)]) -> Self {
        let mut all = Self::default();
        all.add(0, have);
        for &(from, to) in parts {
            all.add(from, to);
        }
        all
    }

    pub fn add(&mut self, mut from: u64, mut to: u64) {
        if from >= to {
            return;
        }
        self.0.retain(|&(a, b)| {
            let touches = a <= to && from <= b;
            if touches {
                (from, to) = (from.min(a), to.max(b));
            }
            !touches
        });
        let at = self.0.partition_point(|&(a, _)| a < from);
        self.0.insert(at, (from, to));
    }

    /// The whole beginning of the file.
    pub fn have(&self) -> u64 {
        self.0.first().filter(|s| s.0 == 0).map_or(0, |s| s.1)
    }

    /// What lies behind the first gap.
    pub fn parts(&self) -> Vec<(u64, u64)> {
        self.0.iter().filter(|s| s.0 > 0).copied().collect()
    }

    pub fn bytes(&self) -> u64 {
        self.0.iter().map(|(a, b)| b - a).sum()
    }

    /// Where the last of them ends.
    pub fn end(&self) -> u64 {
        self.0.last().map_or(0, |s| s.1)
    }

    pub fn holds(&self, at: u64) -> bool {
        self.0.iter().any(|&(a, b)| a <= at && at < b)
    }

    /// Whether the byte `at` is here, and where that changes (`u64::MAX`: nowhere).
    pub fn run_from(&self, at: u64) -> (bool, u64) {
        match self.0.iter().find(|s| at < s.1) {
            Some(&(a, b)) if a <= at => (true, b),
            Some(&(a, _)) => (false, a),
            None => (false, u64::MAX),
        }
    }

    /// What a file of `total` bytes lacks.
    pub fn gaps(&self, total: u64) -> Vec<(u64, u64)> {
        let mut out = Vec::new();
        let mut at = 0;
        for &(a, b) in &self.0 {
            if at < a.min(total) {
                out.push((at, a.min(total)));
            }
            at = b;
        }
        if at < total {
            out.push((at, total));
        }
        out
    }
}

/// A part is not cut into smaller ones than this: a connection of its own takes longer to open.
pub(crate) const LEAST_PART: u64 = 2 << 20;
/// A part that is done sooner than this is left to the one that brings it.
const SOON: f64 = 3.;
/// Parts begin where a drive gives a file its room.
const STEP: u64 = 64 << 10;

/// A connection at its work: it has come to `at` and is to go on to `end`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Runs {
    pub at: u64,
    pub end: u64,
    /// Bytes a second, once that can be told.
    pub speed: Option<f64>,
}

/// What `idle` more connections should ask for. First what nobody brings (`free`), then the further
/// part of what would take longest, cut evenly among all who are sent there. `asked`: what is asked
/// for and not answered yet; the one that brings it meanwhile is not cut again before the answer.
pub(crate) fn share_out(free: &[(u64, u64)], runs: &[Runs], asked: &[(u64, u64)], idle: usize) -> Vec<(u64, u64)> {
    struct Work {
        from: u64,
        to: u64,
        secs: f64,
        /// Who is on it or is sent there.
        hands: u64,
        is_free: bool,
        knows_speed: bool,
    }
    let known: Vec<f64> = runs.iter().filter_map(|r| r.speed).collect();
    let usual = if known.is_empty() { 1. } else { known.iter().sum::<f64>() / known.len() as f64 };
    let secs = |bytes: u64, speed: Option<f64>| bytes as f64 / speed.unwrap_or(usual).max(1.);
    let mut work: Vec<Work> = free
        .iter()
        .map(|&(from, to)| Work { from, to, secs: secs(to - from, None), hands: 0, is_free: true, knows_speed: false })
        .collect();
    let untouched = |r: &&Runs| !asked.iter().any(|&(a, b)| a < r.end && r.at < b);
    work.extend(runs.iter().filter(untouched).map(|r| Work {
        from: r.at,
        to: r.end.max(r.at),
        secs: secs(r.end.saturating_sub(r.at), r.speed),
        hands: 1,
        is_free: false,
        knows_speed: r.speed.is_some(),
    }));
    for _ in 0..idle {
        let takes_one_more = |w: &&mut Work| {
            w.hands == 0
                || (w.to - w.from) / (w.hands + 1) >= LEAST_PART && !(w.knows_speed && w.secs / (w.hands as f64) < SOON)
        };
        let rank = |w: &Work| if w.hands == 0 { f64::INFINITY } else { w.secs / w.hands as f64 };
        let Some(w) = work.iter_mut().filter(takes_one_more).max_by(|a, b| rank(a).total_cmp(&rank(b))) else { break };
        w.hands += 1;
    }
    let mut out = Vec::new();
    for w in work {
        // The first piece of one that runs is its own.
        let cut = |i: u64| match i {
            0 => w.from,
            i if i == w.hands => w.to,
            i => (w.from + (w.to - w.from) / w.hands * i) / STEP * STEP,
        };
        out.extend((u64::from(!w.is_free)..w.hands).map(|i| (cut(i), cut(i + 1))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: u64 = 1 << 20;

    #[test]
    fn spans_join_and_know_their_gaps() {
        let mut s = Spans::of(10, &[(20, 30), (40, 50)]);
        assert_eq!((s.have(), s.parts(), s.bytes(), s.end()), (10, vec![(20, 30), (40, 50)], 30, 50));
        assert_eq!(s.gaps(60), [(10, 20), (30, 40), (50, 60)]);
        assert_eq!(s.gaps(45), [(10, 20), (30, 40)], "nothing past the end of the file");
        assert!(s.holds(20) && !s.holds(30) && !s.holds(15));
        assert_eq!([0, 10, 29, 50].map(|at| s.run_from(at)), [(true, 10), (false, 20), (true, 30), (false, u64::MAX)]);
        s.add(10, 20);
        assert_eq!((s.have(), s.parts()), (30, vec![(40, 50)]), "touching ones are one");
        s.add(25, 45);
        assert_eq!((s.have(), s.parts(), s.gaps(50)), (50, vec![], vec![]));
        s.add(7, 7);
        assert_eq!(Spans::of(0, &[(5, 6)]).gaps(6), [(0, 5)]);
        // What a damaged list could hold is still a list of ranges in order.
        assert_eq!(Spans::of(5, &[(9, 3), (30, 40), (2, 8), (8, 9)]), Spans::of(9, &[(30, 40)]));
    }

    #[test]
    fn a_file_is_cut_evenly_at_the_start() {
        let whole = Runs { at: 0, end: 100 * MB, speed: None };
        let parts = share_out(&[], &[whole], &[], 3);
        assert_eq!(parts, [(25 * MB, 50 * MB), (50 * MB, 75 * MB), (75 * MB, 100 * MB)]);
        // Small ones are left whole, and a middling one gets fewer hands.
        assert!(share_out(&[], &[Runs { end: 4 * MB - 1, ..whole }], &[], 15).is_empty());
        assert_eq!(share_out(&[], &[Runs { end: 7 * MB, ..whole }], &[], 15).len(), 2);
    }

    #[test]
    fn the_slowest_is_helped_first() {
        let fast = Runs { at: 0, end: 90 * MB, speed: Some(30. * MB as f64) };
        let slow = Runs { at: 100 * MB, end: 110 * MB, speed: Some(MB as f64 / 2.) };
        assert_eq!(share_out(&[], &[fast, slow], &[], 1), [(105 * MB, 110 * MB)]);
        // One nobody has comes before that, and what is about to end is left alone.
        assert_eq!(share_out(&[(95 * MB, 96 * MB)], &[fast, slow], &[], 1), [(95 * MB, 96 * MB)]);
        assert!(share_out(&[], &[Runs { at: 40 * MB, ..fast }], &[], 1).is_empty());
        // Nor is one cut again while the answer for its half is awaited.
        assert!(share_out(&[], &[slow], &[(105 * MB, 110 * MB)], 1).is_empty());
    }

    /// Whatever is shared out, no byte is asked for twice and none is asked for that somebody has.
    #[test]
    fn what_is_shared_out_never_overlaps() {
        for idle in 0..16 {
            let runs = [
                Runs { at: 3 * MB + 17, end: 50 * MB, speed: Some(1e6) },
                Runs { at: 60 * MB, end: 60 * MB, speed: None },
            ];
            let free = [(50 * MB, 60 * MB), (70 * MB + 1, 99 * MB + 5)];
            let mut all = share_out(&free, &runs, &[], idle);
            assert!(all.len() <= idle);
            all.sort_unstable();
            assert!(all.iter().all(|(a, b)| a < b && *a > runs[0].at), "{all:?}");
            assert!(all.windows(2).all(|w| w[0].1 <= w[1].0), "{all:?}");
        }
    }
}
