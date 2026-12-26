//! `DisksApi` of the demo.

use super::*;

impl DisksApi for DemoCalls {
    fn free_space(&self, path: &str) -> Call<Option<u64>> {
        if unreached::on_the_drive_away(path) && self.state.lock().opts.scenario == Scenario::Unreached {
            return ready(Ok(None));
        }
        self.now(|s| Ok(Some(s.disk_room(path).free)))
    }

    fn disk_room(&self, path: &str) -> Call<Option<DiskRoom>> {
        if unreached::on_the_drive_away(path) && self.state.lock().opts.scenario == Scenario::Unreached {
            return ready(Ok(None));
        }
        self.now(|s| Ok(Some(s.disk_room(path))))
    }

    fn look_at_dir(&self, path: &str, probe: bool) -> Call<DirLook> {
        self.now(|s| {
            let look = dirs::look(path);
            Ok(DirLook {
                free: look.drive.then(|| s.disk_room(path).free),
                writable: look.writable.filter(|_| probe),
                ..look
            })
        })
    }

    /// As much as the demo's `create_torrent` hashes.
    fn weigh(&self, path: &str) -> Call<(u64, u64)> {
        let file = path.rsplit(['\\', '/']).next().is_some_and(|n| n.contains('.'));
        ready(Ok((if file { 1 } else { 128 }, (23.4 * GB) as u64)))
    }

    /// The real disk is looked at, not made up: tests and pictures put files into a folder.
    fn already_there(
        &self,
        folder: String,
        files: Vec<(u32, Vec<String>)>,
        ending: String,
    ) -> Call<Vec<(u32, u64)>> {
        ready(Ok(crate::api::already_there(&folder, files, &ending)))
    }

    fn program_there(&self, command: &str) -> Call<bool> {
        ready(Ok(!command.contains("gone")))
    }

    fn open_bin(&self) -> Call<()> {
        ready(Ok(()))
    }

    fn reveal(&self, _path: &str) -> Call<()> {
        ready(Ok(()))
    }
}
