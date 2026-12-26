//! Updates of BoltTorrent itself (`bolttorrent_services::update`).

use std::path::PathBuf;

use super::{Call, Picture, UpdateView};

pub trait UpdatesApi: Send + Sync + 'static {
    fn view(&self) -> UpdateView;
    /// These three answer at once; how it goes comes as `BackendEvent::Update`.
    fn check(&self) -> Call<()>;
    fn download(&self) -> Call<()>;
    fn cancel(&self) -> Call<()>;
    /// Starts the installer of the downloaded version; the window then quits. `minimized`: where
    /// BoltTorrent comes back.
    fn install(&self, minimized: bool) -> Call<()>;
    /// The file of a picture of the news (`VersionNews`): downloaded once, checked and kept. An error
    /// is no matter for a message: the page is drawn without it.
    fn picture(&self, p: &Picture) -> Call<PathBuf>;
    /// A Mac (`UpdatePlace::Image`): BoltTorrent copies itself into Applications and starts from
    /// there once this window has quit, which it does after an Ok, as with `install_update`.
    fn move_to_applications(&self) -> Call<()>;
}
