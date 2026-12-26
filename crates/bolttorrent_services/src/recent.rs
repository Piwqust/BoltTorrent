//! A map that holds at most so many things and lets go of the one nobody asked for the longest.

use std::{
    collections::HashMap,
    hash::Hash,
};

pub(crate) struct Recent<K, V> {
    max: usize,
    /// Counts what was asked for and put in: the lowest number is the oldest.
    turn: u64,
    kept: HashMap<K, (u64, V)>,
}

impl<K: Hash + Eq + Clone, V> Recent<K, V> {
    pub(crate) fn new(max: usize) -> Self {
        Self { max: max.max(1), turn: 0, kept: HashMap::new() }
    }

    pub(crate) fn get<Q: Hash + Eq + ?Sized>(&mut self, key: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        let (turn, value) = self.kept.get_mut(key)?;
        self.turn += 1;
        *turn = self.turn;
        Some(value)
    }

    /// Looks through all of them for the oldest once it is full: fine for some thousands of what took longer to find out.
    pub(crate) fn put(&mut self, key: K, value: V) {
        if self.kept.len() >= self.max
            && !self.kept.contains_key(&key)
            && let Some(oldest) = self.kept.iter().min_by_key(|(_, (turn, _))| *turn).map(|(key, _)| key.clone())
        {
            self.kept.remove(&oldest);
        }
        self.turn += 1;
        self.kept.insert(key, (self.turn, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_nobody_asked_for_the_longest_goes_first() {
        let mut r = Recent::new(3);
        for n in 1..=3 {
            r.put(n, n * 10);
        }
        assert_eq!(r.get(&1), Some(&10));
        r.put(3, 33);
        assert_eq!(r.kept.len(), 3, "it was there already");
        r.put(4, 40);
        assert_eq!(r.get(&2), None);
        assert_eq!((r.get(&1).copied(), r.get(&3).copied(), r.get(&4).copied()), (Some(10), Some(33), Some(40)));
        for n in 5..500 {
            r.put(n, n);
            assert_eq!(r.kept.len(), 3);
        }
        assert_eq!(r.get(&499), Some(&499));
    }
}
