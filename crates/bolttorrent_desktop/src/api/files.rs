//! The files of a torrent: which are chosen, checked, deleted or renamed, and the folder they lie in.

use std::{collections::BTreeMap, path::PathBuf};

use super::{
    Call, CutFiles, DeletedFiles, ExtraFiles, ExtraLine, ExtrasDone, ExtrasWay, FileDeletion, FileRow, FilesChecked, FolderLook, FoundFiles,
    Haves, Priority, RemoveMode,
};

pub trait FilesApi: Send + Sync + 'static {
    fn rows(&self, hash: &str) -> Call<Vec<FileRow>>;
    fn haves(&self, hash: &str) -> Call<Haves>;
    fn set_files(&self, hash: &str, files: Vec<u32>) -> Call<()>;
    fn set_file_priority(&self, hash: &str, indices: Vec<u32>, priority: Priority) -> Call<()>;
    /// "Delete from disk…" of these files of a download as it would be done now (issue #34):
    /// what the question before it says. Nothing is changed.
    fn file_deletion(&self, hash: &str, indices: Vec<u32>) -> Call<FileDeletion>;
    /// Deletes the files the user said yes to from the disk and unticks them; the torrent keeps the rest. Refused when
    /// one that was not there has come back meanwhile.
    fn delete_files(&self, hash: &str, asked: FileDeletion) -> Call<DeletedFiles>;
    /// What lies in the folder of a torrent and is not part of it (discussion #222). Nothing is changed.
    fn extra_files(&self, hash: &str) -> Call<ExtraFiles>;
    /// Ends that look: nobody waits for it any more.
    fn stop_looking(&self, hash: &str) -> Call<()>;
    /// Checks all files of a torrent, and answers when that is over, with what lies beside them if there is anything.
    fn check_and_look(&self, hash: &str) -> Call<Option<ExtraFiles>>;
    /// Moves or deletes what `extra_files` told of; what changed since stays and is named. `mode`: where
    /// deleted ones go, as the person was told; refused when the settings say something else by now.
    fn clear_extras(&self, hash: &str, asked: Vec<ExtraLine>, way: ExtrasWay, mode: RemoveMode) -> Call<ExtrasDone>;
    /// Checks these files of a torrent and no others (issue #42). Answers when they are read, or
    /// the check ended before that.
    fn check_files(&self, hash: &str, indices: Vec<u32>) -> Call<FilesChecked>;
    fn stop_file_check(&self, hash: &str) -> Call<()>;
    /// Cuts off what is after the end of these files, once the person was asked.
    fn cut_extra(&self, hash: &str, indices: Vec<u32>) -> Call<CutFiles>;
    /// Renames a file, or a folder (every file under it): `from` is its path as `files` gives it.
    fn rename_path(&self, hash: &str, from: Vec<String>, new_name: String) -> Call<()>;
    /// Gives many files new names, all of them or none (issue #170): `names` by the index of the file, without
    /// its folder, as `renaming::names` makes them.
    fn rename_files(&self, hash: &str, names: BTreeMap<u32, String>) -> Call<()>;
    /// "Put the original names back": every file and folder is called again as the torrent calls it.
    fn restore_names(&self, hash: &str) -> Call<()>;
    /// Whether one of them has another name now, so that there is something to put back.
    fn has_new_names(&self, hash: &str) -> Call<bool>;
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
