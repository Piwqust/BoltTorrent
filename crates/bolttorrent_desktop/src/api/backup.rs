//! The settings as a file, and what a qBittorrent on this computer has.

use std::path::PathBuf;

use super::{BackupDone, BackupLook, BackupMade, BackupParts, BackupTake, Call, QbImported, QbLook, QbTake};

pub trait BackupApi: Send + Sync + 'static {
    /// Writes a copy of the settings to a file; `secrets`: with the passwords, as plain text.
    fn export(&self, to: PathBuf, parts: BackupParts, secrets: bool) -> Call<BackupMade>;
    /// What such a file holds and what bringing it in would change; `folders`: the ones here in the
    /// place of the file's.
    fn look(&self, file: PathBuf, folders: Vec<(String, PathBuf)>) -> Call<BackupLook>;
    /// Brings it in, if it is still the file that was looked at.
    fn import(&self, file: PathBuf, fingerprint: String, take: BackupTake) -> Call<BackupDone>;
    /// What a qBittorrent on this computer has that is not here yet.
    fn qb_look(&self) -> Call<QbLook>;
    /// Torrents done and all of them, while `qb_import` runs.
    fn qb_progress(&self) -> Option<(usize, usize)>;
    /// Adds qBittorrent's torrents to Intake where their files are.
    fn qb_import(&self, take: QbTake) -> Call<QbImported>;
}
