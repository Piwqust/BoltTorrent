//! The files of a torrent: which are chosen, checked, deleted or renamed, and the folder they lie in.

use std::path::PathBuf;

use super::{
    Call, CutFiles, DeletedFiles, FileDeletion, FileRow, FilesChecked, FolderLook, FoundFiles,
    Haves, Priority,
};

pub trait FilesApi: Send + Sync + 'static {
    fn rows(&self, hash: &str) -> Call<Vec<FileRow>>;
    fn haves(&self, hash: &str) -> Call<Haves>;
    fn set_files(&self, hash: &str, files: Vec<u32>) -> Call<()>;
    fn set_file_priority(&self, hash: &str, indices: Vec<u32>, priority: Priority) -> Call<()>;
    /// "Delete from disk…" of these files of a download as it would be done now (issue #34):
    /// what the question before it says. Nothing is changed.
    fn file_deletion(&self, hash: &str, indices: Vec<u32>) -> Call<FileDeletion>;
    /// Deletes the files from the disk and unticks them; the torrent keeps the rest.
    fn delete_files(&self, hash: &str, indices: Vec<u32>) -> Call<DeletedFiles>;
    /// Checks these files of a torrent and no others (issue #42). Answers when they are read, or
    /// the check ended before that.
    fn check_files(&self, hash: &str, indices: Vec<u32>) -> Call<FilesChecked>;
    fn stop_file_check(&self, hash: &str) -> Call<()>;
    /// Cuts off what is after the end of these files, once the person was asked.
    fn cut_extra(&self, hash: &str, indices: Vec<u32>) -> Call<CutFiles>;
    /// Renames a file, or a folder (every file under it): `from` is its path as `files` gives it.
    fn rename_path(&self, hash: &str, from: Vec<String>, new_name: String) -> Call<()>;
    /// Where the biggest chosen file of a torrent lies, once all of it is there: its picture is taken from it.
    fn main_path(&self, hash: &str) -> Call<Option<PathBuf>>;
    /// Opens the file (or, without an index, a playlist of the torrent) in the default player.
    fn open_in_player(&self, hash: &str, file_index: Option<u32>) -> Call<()>;
    /// Intake only: moves the files and carries on from the new folder.
    fn move_storage(&self, hash: &str, folder: String) -> Call<()>;
    /// "Use existing folder…": which of its files are in `folder` by their paths and sizes.
    /// Reads no file's content.
    fn look_at_folder(&self, hash: &str, folder: String) -> Call<FolderLook>;
    /// "Use existing folder…": the torrent goes on from `folder`, where its files already are,
    /// once every piece of them there is checked by reading only. Nothing is moved; refused, it
    /// stays where it was.
    fn use_folder(&self, hash: &str, folder: String) -> Call<FoundFiles>;
    /// "Download the rest here": a download that found only a part of its files in the folder
    /// it was pointed at downloads the rest there.
    fn download_rest(&self, hash: &str) -> Call<()>;
    /// A download that was complete and whose files are not found: the missing ones download again.
    fn download_again(&self, hash: &str) -> Call<()>;
}
