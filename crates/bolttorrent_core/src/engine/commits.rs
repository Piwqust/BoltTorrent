//! How a command changes the list: in memory with the list locked, then on the disk with nobody waiting for that lock,
//! and back in memory when the disk does not take it (issue #87).

use super::*;
use crate::share::SeedShare;

/// What the edit of a command did (`Shared::commit`).
pub(super) enum Change<T, U> {
    /// Nothing that has to be saved.
    Nothing(T),
    /// What the command goes on with, and the way back for when it cannot be saved.
    Made(T, U),
}

impl Shared {
    /// Changes the list for a command and answers once the change is on the disk.
    ///
    /// `edit` changes it in memory; when it refuses, it leaves everything as it was. The lock of the list is let go
    /// of before the disk is waited for, so the window and the Web API go on however slow that is.
    /// What cannot be saved is taken back. Others may have written into the same records meanwhile (a counter, the
    /// mark of a move that is over), so the way back undoes what the command changed and nothing else: `Was` for
    /// records.
    ///
    /// One at a time, `op_lock` held or not: nobody builds on a change that may still vanish, and no save for the
    /// counters takes it to the disk after its own has failed (`save_list` waits for its turn too).
    pub(super) async fn commit<T, U>(
        &self,
        edit: impl FnOnce(&mut Store) -> anyhow::Result<Change<T, U>>,
    ) -> anyhow::Result<T>
    where
        U: FnOnce(&mut Store, T),
    {
        let _turn = self.commits.lock().await;
        let (out, undo, receipt) = {
            let mut store = self.store.lock();
            let (out, undo) = match edit(&mut store)? {
                Change::Nothing(out) => return Ok(out),
                Change::Made(out, undo) => (out, undo),
            };
            match store.enqueue() {
                Ok(receipt) => (out, undo, receipt),
                Err(e) => {
                    undo(&mut store, out);
                    return Err(e);
                }
            }
        };
        let saved = receipt.await.context("List writer stopped before confirming the save");
        if let Err(e) = saved.and_then(|saved| saved) {
            undo(&mut self.store.lock(), out);
            // A snapshot made meanwhile shows what is not so.
            self.publish();
            return Err(e);
        }
        Ok(out)
    }

    /// The list as it is goes to the disk. Not in the middle of a command (`commit`), whose change may be taken back.
    pub(super) async fn save_list(&self) -> anyhow::Result<()> {
        let receipt = {
            let _turn = self.commits.lock().await;
            self.store.lock().enqueue()?
        };
        receipt.await.context("Torrent list writer stopped")?.context("Could not save seeds.json")
    }

    /// Changes the settings and saves them. What `edit` refuses, or what cannot be saved, leaves
    /// them as they were. Returns them before and after.
    pub(super) async fn edit_settings(
        &self,
        edit: impl FnOnce(&mut EngineSettings) -> anyhow::Result<()>,
    ) -> anyhow::Result<(EngineSettings, EngineSettings)> {
        self.commit(|store| {
            let before = store.settings.clone();
            if let Err(e) = edit(&mut store.settings) {
                store.settings = before;
                return Err(e);
            }
            let after = store.settings.clone();
            // Whole: nobody changes them but here.
            Ok(Change::Made((before, after), |store: &mut Store, (before, _)| store.settings = before))
        })
        .await
    }

    /// Changes one torrent's record and saves the list, on the terms of `edit_settings`. Returns
    /// the record as it is now.
    pub(super) async fn edit_seed(
        &self,
        hash: &str,
        update: impl FnOnce(&mut Seed) -> anyhow::Result<()>,
    ) -> anyhow::Result<Seed> {
        self.commit(|store| {
            let seed = store
                .find_mut(hash)
                .context("Torrent not found in the list")?;
            let mut was = Was::default();
            was.edit(seed, update)?;
            Ok(Change::Made(seed.clone(), |store: &mut Store, _| was.put_back(store)))
        })
        .await
    }
}

/// Puts one field of a record back.
type Back = Box<dyn FnOnce(&mut Seed) + Send>;

/// Records as they were before a command, by their hash: only what it changed in them, so the way back leaves alone
/// what others wrote there meanwhile, and "Pause all" on a long list keeps no second copy of it.
#[derive(Default)]
pub(super) struct Was(HashMap<String, Vec<Back>>);

impl Was {
    /// Changes one record. What `change` refuses leaves it as it was.
    pub(super) fn edit(
        &mut self,
        seed: &mut Seed,
        change: impl FnOnce(&mut Seed) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        let before = seed.clone();
        if let Err(e) = change(seed) {
            *seed = before;
            return Err(e);
        }
        self.note(before, seed);
        Ok(())
    }

    /// The record was `before` and is `now`.
    pub(super) fn note(&mut self, before: Seed, now: &Seed) {
        let back = way_back(before, now);
        if !back.is_empty() {
            self.0.entry(now.info_hash.clone()).or_default().extend(back);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn put_back(mut self, store: &mut Store) {
        for seed in &mut store.seeds {
            if let Some(back) = self.0.remove(&seed.info_hash) {
                // One changed twice goes back the same way.
                back.into_iter().rev().for_each(|put_back| put_back(seed));
            }
        }
    }
}

/// What turns `now` into `before` again.
fn way_back(before: Seed, now: &Seed) -> Vec<Back> {
    let mut back: Vec<Back> = Vec::new();
    macro_rules! note {
        ($was:ident, $($field:ident).+) => {
            if now.$($field).+ != $was {
                back.push(Box::new(move |seed| seed.$($field).+ = $was));
            }
        };
    }
    // Every field by its name: a new one does not compile until it stands here.
    macro_rules! fields {
        ($share:ident; $($field:ident)*) => {
            let Seed { $share, $($field),* } = before;
            $(note!($field, $field);)*
        };
    }
    fields! {
        share;
        info_hash name total_bytes folder torrent_file added_unix uploaded_total paused kind only_files queue_pos
        ratio_limit downloaded_total finished_unix first_copy_unix copy_marks copy_marks_since up_hours pause_reason
        magnet up_limit_kib down_limit_kib peer_limit high_files trackers seed_time_limit_mins seeding_secs forced
        display_name category tags super_seeding web_seeds http_seeds sequential first_last_pieces renames
        deleted_files final_folder move_due done_due layout auto_tmm stop_when_checked session_paused paused_with_all
        stalled_secs split names root folder_by_hand found_part marked_complete incomplete_suffix suffixes_before
        fetch_again looked_aside parts
    }
    // A counter among the limits.
    let SeedShare {
        ratio_global,
        seed_time_global,
        inactive_global,
        inactive_mins,
        action,
        idle_secs,
    } = share;
    note!(ratio_global, share.ratio_global);
    note!(seed_time_global, share.seed_time_global);
    note!(inactive_global, share.inactive_global);
    note!(inactive_mins, share.inactive_mins);
    note!(action, share.action);
    note!(idle_secs, share.idle_secs);
    back
}

#[cfg(test)]
#[path = "commits_tests.rs"]
mod tests;
