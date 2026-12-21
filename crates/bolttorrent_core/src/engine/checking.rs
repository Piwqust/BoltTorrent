//! Issue #9: a check of a torrent's files, file by file. librqbit reads the pieces in their order
//! and says where it is; here that becomes the file it reads now and, for each file, whether the
//! check went past it and what it found whole of it.

use librqbit::{CheckFiles, CheckStats};

use super::PreviewFile;
use crate::status::{CheckPhase, CheckRow, CheckingFile, FileCheck};

/// The check of a torrent that is initializing, for its row in the list: what it does and the
/// file it reads, named by its path in the torrent (`files`, in their order, padding left out).
pub(super) fn check_row(stats: &CheckStats, files: &[PreviewFile]) -> CheckRow {
    let path = |index: usize| {
        files
            .binary_search_by_key(&index, |f| f.index)
            .map(|at| files[at].path.clone())
            .unwrap_or_default()
    };
    CheckRow {
        phase: match stats.phase {
            librqbit::CheckPhase::Waiting => CheckPhase::Waiting,
            librqbit::CheckPhase::Sample => CheckPhase::Quick {
                done: stats.sample_done,
                total: stats.sample_total,
            },
            librqbit::CheckPhase::Full => CheckPhase::Full,
        },
        file: stats.file.map(|f| CheckingFile {
            index: f.index,
            path: path(f.index),
            checked: f.checked,
            length: f.length,
        }),
    }
}

/// Whether the row and the file list show the check. A torrent paused before its check began
/// (every paused one after a start) shows its files as they were last known: nothing was read to
/// say otherwise. `paused`: by someone ([`held`]), not only in the line of checks.
pub(super) fn shows_check(s: &CheckStats, paused: bool) -> bool {
    !(paused && s.phase == librqbit::CheckPhase::Waiting && s.position == 0)
}

/// Whether a torrent whose files are to be checked stands paused by someone (the user, the queue,
/// the disk guard), its check where it stopped. librqbit holds the ones waiting in the line of
/// checks paused as well (`SeedState::CheckWaiting`): their check reads every file again, from
/// the first, once its turn comes.
pub(super) fn held(state: librqbit::TorrentStatsState, paused_by_someone: bool) -> bool {
    matches!(state, librqbit::TorrentStatsState::Initializing { paused: true }) && paused_by_someone
}

/// A file of a torrent in its check: where the check is with it, and the bytes of it found whole
/// so far (none before the check comes to it).
pub(super) fn file_in_check(
    c: &CheckFiles,
    paused: bool,
    index: usize,
    length: u64,
) -> (FileCheck, u64) {
    let s = &c.stats;
    let checked = c.checked.get(index).copied().unwrap_or(0);
    let state = if s.phase == librqbit::CheckPhase::Waiting && !paused {
        // It waits for its turn and then reads every file again, from the first.
        FileCheck::Waiting
    } else if s.file.is_some_and(|f| f.index == index) {
        FileCheck::Reading {
            checked: (s.phase == librqbit::CheckPhase::Full).then_some(checked),
        }
    } else if checked >= length {
        FileCheck::Checked {
            unreadable: c.unreadable.get(index).copied().unwrap_or(false),
        }
    } else {
        FileCheck::Waiting
    };
    let have = match state {
        FileCheck::Waiting => 0,
        _ => c.good.get(index).copied().unwrap_or(0).min(length),
    };
    (state, have)
}

#[cfg(test)]
mod tests {
    use librqbit::CheckedFile;

    use super::*;

    /// Three files of 10, 20 and 30 bytes; the check went `position` bytes into them.
    fn check(phase: librqbit::CheckPhase, position: u64, reading: Option<usize>) -> CheckFiles {
        let lens = [10u64, 20, 30];
        let offsets = [0u64, 10, 30];
        CheckFiles {
            stats: CheckStats {
                phase,
                position,
                sample_done: 3,
                sample_total: 7,
                file: reading.map(|index| CheckedFile {
                    index,
                    checked: position.saturating_sub(offsets[index]).min(lens[index]),
                    length: lens[index],
                }),
            },
            checked: (0..3)
                .map(|i| position.saturating_sub(offsets[i]).min(lens[i]))
                .collect(),
            good: vec![10, 4, 0],
            unreadable: vec![false, true, false],
        }
    }

    fn all(c: &CheckFiles, paused: bool) -> Vec<(FileCheck, u64)> {
        [10, 20, 30]
            .iter()
            .enumerate()
            .map(|(i, &len)| file_in_check(c, paused, i, len))
            .collect()
    }

    #[test]
    fn a_full_check_reads_the_files_one_after_another() {
        use FileCheck::*;
        let c = check(librqbit::CheckPhase::Full, 35, Some(2));
        assert_eq!(
            all(&c, false),
            [
                (Checked { unreadable: false }, 10),
                (Checked { unreadable: true }, 4),
                (Reading { checked: Some(5) }, 0),
            ]
        );
        // A quick check reads a few pieces of the file: how much of it, it does not say.
        let c = check(librqbit::CheckPhase::Sample, 12, Some(1));
        assert_eq!(
            all(&c, false),
            [
                (Checked { unreadable: false }, 10),
                (Reading { checked: None }, 4),
                (Waiting, 0),
            ]
        );
    }

    #[test]
    fn a_paused_check_keeps_what_it_found_and_a_waiting_one_reads_all_again() {
        use FileCheck::*;
        // Paused in the second file: the first is checked, the rest wait.
        let c = check(librqbit::CheckPhase::Waiting, 15, None);
        assert!(shows_check(&c.stats, true));
        assert_eq!(
            all(&c, true),
            [
                (Checked { unreadable: false }, 10),
                (Waiting, 0),
                (Waiting, 0)
            ]
        );
        // Started again, it waits for its turn: it reads every file again.
        assert_eq!(all(&c, false), [(Waiting, 0); 3]);
        // Paused before it began: the files are shown as they were last known.
        let never = check(librqbit::CheckPhase::Waiting, 0, None);
        assert!(!shows_check(&never.stats, true));
        assert!(shows_check(&never.stats, false));
    }

    /// librqbit holds a download waiting in the line of checks paused, as one the user paused:
    /// only the second stands where it stopped. The first waits for its turn (all its files wait).
    #[test]
    fn the_line_of_checks_is_no_pause() {
        use librqbit::TorrentStatsState as S;
        let held_back = S::Initializing { paused: true };
        assert!(held(held_back, true), "paused by the user, the queue or the disk guard");
        assert!(!held(held_back, false), "only waiting for its turn");
        assert!(!held(S::Initializing { paused: false }, true), "its check runs");
        assert!(!held(S::Paused, true), "checked already");
        // In the line, after the user had paused it midway: every file waits again.
        let c = check(librqbit::CheckPhase::Waiting, 15, None);
        let paused = held(held_back, false);
        assert!(shows_check(&c.stats, paused));
        assert_eq!(all(&c, paused), [(FileCheck::Waiting, 0); 3]);
    }

    #[test]
    fn the_row_names_the_file_being_read_and_the_quick_check_counts_its_pieces() {
        // A padding file (1) is not among the files of the .torrent shown.
        let files: Vec<PreviewFile> = [(0, "a.mkv"), (2, "b.mkv")]
            .iter()
            .map(|&(index, name)| PreviewFile {
                index,
                path: vec!["Show".to_owned(), name.to_owned()],
                length: 1,
            })
            .collect();
        let full = check(librqbit::CheckPhase::Full, 35, Some(2));
        let row = check_row(&full.stats, &files);
        assert_eq!(row.phase, CheckPhase::Full);
        assert_eq!(
            row.file,
            Some(CheckingFile {
                index: 2,
                path: vec!["Show".to_owned(), "b.mkv".to_owned()],
                checked: 5,
                length: 30,
            })
        );
        let quick = check(librqbit::CheckPhase::Sample, 12, Some(1));
        let row = check_row(&quick.stats, &[]);
        assert_eq!(row.phase, CheckPhase::Quick { done: 3, total: 7 });
        assert_eq!(row.file.map(|f| f.path), Some(Vec::new()));
    }
}
