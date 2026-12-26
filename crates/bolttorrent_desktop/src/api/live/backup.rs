//! `BackupApi` over the services.

use super::*;

impl BackupApi for LiveCalls {
    fn export(&self, to: PathBuf, parts: BackupParts, secrets: bool) -> Call<BackupMade> {
        self.call(async move |s| s.backup_export(to, parts, secrets).await)
    }

    fn look(&self, file: PathBuf, folders: Vec<(String, PathBuf)>) -> Call<BackupLook> {
        self.call(async move |s| s.backup_look(BackupSource::File(file), folders).await)
    }

    fn import(
        &self,
        file: PathBuf,
        fingerprint: String,
        take: BackupTake,
    ) -> Call<BackupDone> {
        self.call(async move |s| {
            s.backup_import(BackupSource::File(file), Some(fingerprint), take).await
        })
    }

    fn qb_look(&self) -> Call<QbLook> {
        self.call(async move |s| s.qb_look().await)
    }

    fn qb_progress(&self) -> Option<(usize, usize)> {
        self.services.qb_progress()
    }

    fn qb_import(&self, take: QbTake) -> Call<QbImported> {
        self.call(async move |s| s.qb_import(take).await)
    }
}
