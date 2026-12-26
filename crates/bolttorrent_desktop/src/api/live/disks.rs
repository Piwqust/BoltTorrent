//! `DisksApi` over the services.

use super::*;

impl DisksApi for LiveCalls {
    fn free_space(&self, path: &str) -> Call<Option<u64>> {
        let path = PathBuf::from(path);
        self.call(async move |s| Ok(s.free_space(path).await))
    }

    fn disk_room(&self, path: &str) -> Call<Option<DiskRoom>> {
        let path = PathBuf::from(path);
        self.call(async move |s| Ok(s.disk_room(path).await))
    }

    fn look_at_dir(&self, path: &str, probe: bool) -> Call<DirLook> {
        let path = PathBuf::from(path);
        // The drive may take its time: a network one that went away, for seconds.
        self.call(async move |_| {
            Ok(tokio::task::spawn_blocking(move || super::dir_look::look(&path, probe)).await?)
        })
    }

    fn weigh(&self, path: &str) -> Call<(u64, u64)> {
        const MOST: std::time::Duration = std::time::Duration::from_secs(20);
        let path = PathBuf::from(path);
        self.call(async move |_| {
            let sum = tokio::task::spawn_blocking(move || super::dir_look::weigh(&path, MOST));
            sum.await?.ok_or_else(|| anyhow::anyhow!("Too many files to count"))
        })
    }

    fn already_there(
        &self,
        folder: String,
        files: Vec<(u32, Vec<String>)>,
        ending: String,
    ) -> Call<Vec<(u32, u64)>> {
        // The drive may take its time.
        self.call(async move |_| {
            Ok(tokio::task::spawn_blocking(move || super::already_there(&folder, files, &ending)).await?)
        })
    }

    fn program_there(&self, command: &str) -> Call<bool> {
        let command = command.to_owned();
        self.call(async move |s| Ok(s.program_there(command).await))
    }

    fn open_bin(&self) -> Call<()> {
        self.call(async move |s| s.open_bin().await)
    }

    fn reveal(&self, path: &str) -> Call<()> {
        let path = PathBuf::from(path);
        self.call(async move |s| s.reveal(path).await)
    }
}
