//! Lines picked in a list of the details, as in the list of torrents: Ctrl with a click adds one or takes it
//! away, Shift reaches from the last one touched.

/// The picked lines of one list, by what each is known by.
pub(super) struct Pick<K> {
    /// In the order they were picked.
    pub(super) lines: Vec<K>,
    /// The fixed end of a Shift range.
    from: Option<K>,
    /// Its other end, where the arrows go on from.
    at: Option<K>,
}

impl<K> Default for Pick<K> {
    fn default() -> Self {
        Self { lines: Vec::new(), from: None, at: None }
    }
}

impl<K: Clone + PartialEq> Pick<K> {
    pub(super) fn has(&self, line: &K) -> bool {
        self.lines.contains(line)
    }

    /// Lets go of all; false when there were none.
    pub(super) fn drop_all(&mut self) -> bool {
        let had = !self.lines.is_empty();
        *self = Self::default();
        had
    }

    /// This line and no other.
    pub(super) fn only(&mut self, line: K) {
        self.lines = vec![line.clone()];
        (self.from, self.at) = (Some(line.clone()), Some(line));
    }

    /// Ctrl adds a line or takes it away, Shift takes everything from the last one on; `order` is
    /// the list as it stands now. False: a plain click, not for this.
    pub(super) fn click(&mut self, line: &K, ctrl: bool, shift: bool, order: &[K]) -> bool {
        if shift {
            self.reach(line, order);
        } else if ctrl {
            match self.lines.iter().position(|x| x == line) {
                Some(at) => {
                    self.lines.remove(at);
                }
                None => self.lines.push(line.clone()),
            }
            (self.from, self.at) = (Some(line.clone()), Some(line.clone()));
        } else {
            return false;
        }
        true
    }

    fn reach(&mut self, line: &K, order: &[K]) {
        let place = |k: &K| order.iter().position(|x| x == k);
        let from = self.from.as_ref().and_then(place).or_else(|| place(line));
        if let (Some(a), Some(b)) = (from, place(line)) {
            self.lines = order[a.min(b)..=a.max(b)].to_vec();
            self.from.get_or_insert_with(|| line.clone());
            self.at = Some(line.clone());
        }
    }

    pub(super) fn all(&mut self, order: Vec<K>) {
        self.from = order.first().cloned();
        self.at = order.last().cloned();
        self.lines = order;
    }

    /// An arrow: the next line down or up, `more` (Shift): as well as the picked ones. Its place, to bring it in
    /// sight. Nothing is picked: None, the arrow is somebody else's.
    pub(super) fn step(&mut self, down: bool, more: bool, order: &[K]) -> Option<usize> {
        let at = self.at.as_ref().filter(|_| !self.lines.is_empty())?;
        let to = match order.iter().position(|x| x == at) {
            Some(i) if down => (i + 1).min(order.len() - 1),
            Some(i) => i.saturating_sub(1),
            // It left the list meanwhile.
            None if order.is_empty() => return None,
            None => 0,
        };
        let line = order[to].clone();
        if more {
            self.reach(&line, order);
        } else {
            self.only(line);
        }
        Some(to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_and_shift_pick_lines_as_in_the_list() {
        let lines = [4, 0, 2, 7, 1];
        let mut p = Pick::default();
        assert!(!p.click(&0, false, false, &lines), "a plain click is the list's own");
        assert!(p.click(&0, true, false, &lines) && p.click(&7, true, false, &lines));
        assert_eq!(p.lines, [0, 7]);
        p.click(&0, true, false, &lines);
        assert_eq!(p.lines, [7]);
        // From the last one touched, in the order the lines stand in, either way.
        p.click(&1, false, true, &lines);
        assert_eq!(p.lines, [0, 2, 7, 1]);
        p.click(&4, false, true, &lines);
        assert_eq!(p.lines, [4, 0]);
        // One that a filter has hidden since: the range is the line itself.
        p.click(&2, false, true, &[2, 7]);
        assert_eq!(p.lines, [2]);
    }

    #[test]
    fn the_arrows_go_on_from_the_last_line_touched() {
        let lines = [4, 0, 2, 7, 1];
        let mut p = Pick::default();
        assert_eq!(p.step(true, false, &lines), None, "nothing is picked");
        p.only(0);
        assert_eq!((p.step(true, false, &lines), p.lines.clone()), (Some(2), vec![2]));
        assert_eq!((p.step(true, true, &lines), p.lines.clone()), (Some(3), vec![2, 7]));
        // Back over where it began, and past the first line it stays.
        for _ in 0..5 {
            p.step(false, true, &lines);
        }
        assert_eq!(p.lines, [4, 0, 2]);
        // The line is gone from the list.
        p.only(9);
        assert_eq!((p.step(true, false, &lines), p.lines.clone()), (Some(0), vec![4]));
        assert_eq!(p.step(true, false, &[]), None);
        assert!(p.drop_all() && !p.drop_all());
    }
}
