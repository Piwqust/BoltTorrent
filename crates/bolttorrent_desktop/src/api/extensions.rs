//! Extensions: programs in the data folder that react to the torrents' events.

use super::{Call, CatalogEntry, ExtensionRow};

pub trait ExtensionsApi: Send + Sync + 'static {
    /// The extension folders found in the data folder and which of them are switched on.
    fn extensions(&self) -> Call<Vec<ExtensionRow>>;
    /// Switches one on or off; the permissions its manifest lists are granted with it.
    fn set_extension_enabled(&self, id: &str, on: bool) -> Call<()>;
    /// Installs from a folder holding extension.json, or an https link to a .zip of one.
    fn install_extension(&self, source: String) -> Call<ExtensionRow>;
    /// Removes an extension and its folder.
    fn uninstall_extension(&self, id: String) -> Call<()>;
    /// The extensions on offer, as cards on the Plugins page.
    fn catalog(&self) -> Call<Vec<CatalogEntry>>;
    /// Installs one of the cards by its id.
    fn install_catalog(&self, id: String) -> Call<ExtensionRow>;
}
