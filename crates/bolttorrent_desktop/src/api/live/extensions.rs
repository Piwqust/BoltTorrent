//! `ExtensionsApi` over the services.

use super::*;

impl ExtensionsApi for LiveCalls {
    fn extensions(&self) -> Call<Vec<ExtensionRow>> {
        self.call(async move |s| Ok(s.extensions()))
    }

    fn set_extension_enabled(&self, id: &str, on: bool) -> Call<()> {
        let id = id.to_owned();
        self.call(async move |s| s.set_extension_enabled(&id, on))
    }

    fn install_extension(&self, source: String) -> Call<ExtensionRow> {
        self.call(async move |s| s.install_extension(&source).await)
    }

    fn uninstall_extension(&self, id: String) -> Call<()> {
        self.call(async move |s| s.uninstall_extension(&id))
    }

    fn catalog(&self) -> Call<Vec<CatalogEntry>> {
        self.call(async move |s| Ok(s.extension_catalog()))
    }

    fn install_catalog(&self, id: String) -> Call<ExtensionRow> {
        self.call(async move |s| s.install_catalog_extension(&id).await)
    }
}
