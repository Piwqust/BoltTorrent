//! Versions as Settings > Apps shows them: `2.0.0+<commit>` (`-dirty` for a build from a tree with
//! edits). The numbers decide; the part after `+` names a build and has no order of its own, so two
//! builds of the same number are told apart by the commit time the payload carries.

use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub text: String,
    numbers: Vec<u64>,
    build: Option<String>,
}

impl Version {
    pub fn parse(text: &str) -> Version {
        let text = text.trim();
        let (core, build) = match text.split_once('+') {
            Some((c, b)) => (c, Some(b.to_owned())),
            None => (text, None),
        };
        // "2.0.0-beta" counts as 2.0.0
        let core = core.split('-').next().unwrap_or_default();
        let numbers = core
            .split('.')
            .map(|n| n.trim().parse::<u64>().unwrap_or(0))
            .collect();
        Version {
            text: text.to_owned(),
            numbers,
            build,
        }
    }

    fn cmp_numbers(&self, other: &Version) -> Ordering {
        let n = self.numbers.len().max(other.numbers.len());
        for i in 0..n {
            let (a, b) = (
                self.numbers.get(i).copied().unwrap_or(0),
                other.numbers.get(i).copied().unwrap_or(0),
            );
            match a.cmp(&b) {
                Ordering::Equal => continue,
                o => return o,
            }
        }
        Ordering::Equal
    }
}

/// How the installed BoltTorrent stands to the one in this setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    /// The very same build.
    Same,
    /// The installed one is older: this setup updates it.
    Older,
    /// The installed one is newer: installing would go back.
    Newer,
    /// Another build of the same number whose order is not known (no commit times), or an
    /// installed copy with no version at all: installing it is allowed.
    Other,
}

/// `installed` and `ours`: the version text and the commit time, if known.
pub fn relation(installed: Option<(&str, Option<u64>)>, ours: (&str, Option<u64>)) -> Relation {
    let Some((inst, inst_built)) = installed else {
        return Relation::Other;
    };
    let (a, b) = (Version::parse(inst), Version::parse(ours.0));
    match a.cmp_numbers(&b) {
        Ordering::Less => Relation::Older,
        Ordering::Greater => Relation::Newer,
        Ordering::Equal if a.build == b.build => Relation::Same,
        Ordering::Equal => match (inst_built, ours.1) {
            (Some(x), Some(y)) if x < y => Relation::Older,
            (Some(x), Some(y)) if x > y => Relation::Newer,
            _ => Relation::Other,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_decide() {
        assert_eq!(
            relation(Some(("1.9.3+aaa", None)), ("2.0.0+bbb", None)),
            Relation::Older
        );
        assert_eq!(
            relation(Some(("2.1.0", None)), ("2.0.9+x", Some(5))),
            Relation::Newer
        );
        assert_eq!(
            relation(Some(("2.0", None)), ("2.0.0", None)),
            Relation::Same
        );
        assert_eq!(
            relation(Some(("2.0.10", None)), ("2.0.9", None)),
            Relation::Newer
        );
    }

    #[test]
    fn builds_of_one_number_go_by_commit_time() {
        assert_eq!(
            relation(Some(("2.0.0+aaa", Some(10))), ("2.0.0+bbb", Some(20))),
            Relation::Older
        );
        assert_eq!(
            relation(Some(("2.0.0+aaa", Some(30))), ("2.0.0+bbb", Some(20))),
            Relation::Newer
        );
        // deploy.ps1 wrote no commit time: the order is unknown, an install is allowed
        assert_eq!(
            relation(Some(("2.0.0+aaa-dirty", None)), ("2.0.0+bbb", Some(20))),
            Relation::Other
        );
        assert_eq!(
            relation(Some(("2.0.0+bbb", Some(20))), ("2.0.0+bbb", Some(20))),
            Relation::Same
        );
        assert_eq!(relation(None, ("2.0.0", None)), Relation::Other);
    }
}
