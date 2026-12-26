//! The folders and drives of this computer.

use super::{Call, DirLook, DiskRoom};

pub trait DisksApi: Send + Sync + 'static {
    fn free_space(&self, path: &str) -> Call<Option<u64>>;
    /// The drive `path` is on: its size and what is left; None when it does not answer.
    fn disk_room(&self, path: &str) -> Call<Option<DiskRoom>>;
    /// A folder before anything is put into it: whether it and its drive are there and what is
    /// free. `probe`: also whether files can be made in it (it makes one, gone at once).
    fn look_at_dir(&self, path: &str, probe: bool) -> Call<DirLook>;
    /// How many files a folder (or a file) is, and how many bytes they are.
    fn weigh(&self, path: &str) -> Call<(u64, u64)>;
    /// Which of `files` (index, path) lie in `folder` already, by these names or by the ones of
    /// unfinished files, with their size there (`bolttorrent_core::names::already_there`).
    fn already_there(
        &self,
        folder: String,
        files: Vec<(u32, Vec<String>)>,
        ending: String,
    ) -> Call<Vec<(u32, u64)>>;
    /// Whether the program of a command line ("C:\\Tools\\x.exe" \"%F\") is where it says.
    fn program_there(&self, command: &str) -> Call<bool>;
    /// Opens the Recycle Bin (the Trash).
    fn open_bin(&self) -> Call<()>;
    /// Opens the folder (or selects the file) in Explorer.
    fn reveal(&self, path: &str) -> Call<()>;
}

/// `DisksApi::already_there`: what is on the disk. Waits for the drive.
pub(super) fn already_there(folder: &str, files: Vec<(u32, Vec<String>)>, ending: &str) -> Vec<(u32, u64)> {
    let files: Vec<(usize, Vec<String>)> =
        files.into_iter().map(|(index, path)| (index as usize, path)).collect();
    let there = bolttorrent_core::names::already_there(folder.as_ref(), &files, ending);
    there.into_iter().map(|(index, size)| (index as u32, size)).collect()
}
