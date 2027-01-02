//! `FilesApi` over the services.

use std::collections::BTreeMap;

use super::*;

impl FilesApi for LiveCalls {
    fn rows(&self, hash: &str) -> Call<Vec<FileRow>> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.files(&hash)?.into_iter().map(Into::into).collect()))
    }

    fn haves(&self, hash: &str) -> Call<Haves> {
        let hash = hash.to_owned();
        self.call(async move |s| {
            let (bits, pieces) = s.haves(&hash)?;
            Ok(Haves { bits, pieces })
        })
    }

    fn set_files(&self, hash: &str, files: Vec<u32>) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.set_files(&hash, indices(files)).await)
    }

    fn set_file_priority(&self, hash: &str, files: Vec<u32>, priority: Priority) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| {
            s.set_file_priority(&hash, indices(files), priority.into())
                .await
        })
    }

    fn file_deletion(&self, hash: &str, files: Vec<u32>) -> Call<FileDeletion> {
        let hash = hash.to_owned();
        self.call(async move |s| s.file_deletion(&hash, indices(files)).await)
    }

    fn delete_files(&self, hash: &str, asked: FileDeletion) -> Call<DeletedFiles> {
        let hash = hash.to_owned();
        self.call(async move |s| s.delete_files(&hash, asked).await)
    }

    fn extra_files(&self, hash: &str) -> Call<ExtraFiles> {
        let hash = hash.to_owned();
        self.call(async move |s| s.extra_files(&hash).await)
    }

    fn stop_looking(&self, hash: &str) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| {
            s.stop_looking(&hash);
            Ok(())
        })
    }

    fn check_and_look(&self, hash: &str) -> Call<Option<ExtraFiles>> {
        let hash = hash.to_owned();
        self.call(async move |s| s.check_and_look(&hash).await)
    }

    fn clear_extras(&self, hash: &str, asked: Vec<ExtraLine>, way: ExtrasWay, mode: RemoveMode) -> Call<ExtrasDone> {
        let hash = hash.to_owned();
        self.call(async move |s| s.clear_extras(&hash, asked, way, mode).await)
    }

    fn check_files(&self, hash: &str, files: Vec<u32>) -> Call<FilesChecked> {
        let hash = hash.to_owned();
        self.call(async move |s| s.check_files(&hash, indices(files)).await)
    }

    fn stop_file_check(&self, hash: &str) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| {
            s.stop_file_check(&hash);
            Ok(())
        })
    }

    fn cut_extra(&self, hash: &str, files: Vec<u32>) -> Call<CutFiles> {
        let hash = hash.to_owned();
        self.call(async move |s| s.cut_extra(&hash, indices(files)).await)
    }

    fn rename_path(&self, hash: &str, from: Vec<String>, new_name: String) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.rename_path(&hash, from, new_name).await)
    }

    fn rename_files(&self, hash: &str, names: BTreeMap<u32, String>) -> Call<()> {
        let hash = hash.to_owned();
        let names = names.into_iter().map(|(i, name)| (i as usize, name)).collect();
        self.call(async move |s| s.rename_files(&hash, names).await)
    }

    fn restore_names(&self, hash: &str) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.restore_names(&hash).await)
    }

    fn has_new_names(&self, hash: &str) -> Call<bool> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.has_new_names(&hash)))
    }

    fn main_path(&self, hash: &str) -> Call<Option<PathBuf>> {
        let hash = hash.to_owned();
        self.call(async move |s| Ok(s.main_path(&hash)))
    }

    fn open_in_player(&self, hash: &str, file_index: Option<u32>) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| {
            s.open_in_player(&hash, file_index.map(|i| i as usize))
                .await
        })
    }

    fn move_storage(&self, hash: &str, folder: String) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.move_storage(&hash, folder.into()).await)
    }

    fn look_at_folder(&self, hash: &str, folder: String) -> Call<FolderLook> {
        let hash = hash.to_owned();
        self.call(async move |s| s.look_at_folder(&hash, folder.into()).await)
    }

    fn use_folder(&self, hash: &str, folder: String) -> Call<FoundFiles> {
        let hash = hash.to_owned();
        self.call(async move |s| s.use_folder(&hash, folder.into()).await)
    }

    fn download_rest(&self, hash: &str) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.download_rest(&hash).await)
    }

    fn download_again(&self, hash: &str) -> Call<()> {
        let hash = hash.to_owned();
        self.call(async move |s| s.download_again(&hash).await)
    }
}
