//! `ExtensionsApi` of the demo.

use super::*;

impl ExtensionsApi for DemoCalls {
    fn extensions(&self) -> Call<Vec<ExtensionRow>> {
        ready(Ok(self.extensions.lock().clone()))
    }

    fn set_extension_enabled(&self, id: &str, on: bool) -> Call<()> {
        let mut list = self.extensions.lock();
        match list.iter_mut().find(|e| e.manifest.id == id) {
            Some(row) => {
                row.enabled = on;
                row.error = None;
                ready(Ok(()))
            }
            None => ready(Err(anyhow!("no extension {id}"))),
        }
    }

    fn install_extension(&self, source: String) -> Call<ExtensionRow> {
        if source.starts_with("http") {
            return ready(Err(anyhow!(
                "the demo installs from a folder only"
            )));
        }
        let manifest = match ExtensionManifest::load(std::path::Path::new(&source)) {
            Ok(m) => m,
            Err(e) => return ready(Err(e)),
        };
        let mut list = self.extensions.lock();
        if list.iter().any(|r| r.manifest.id == manifest.id) {
            return ready(Err(anyhow!("{} is already installed", manifest.name)));
        }
        let row = ExtensionRow {
            manifest,
            enabled: false,
            error: None,
        };
        list.push(row.clone());
        list.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        ready(Ok(row))
    }

    fn uninstall_extension(&self, id: String) -> Call<()> {
        let mut list = self.extensions.lock();
        let before = list.len();
        list.retain(|r| r.manifest.id != id);
        if list.len() == before {
            ready(Err(anyhow!("no extension {id}")))
        } else {
            ready(Ok(()))
        }
    }

    fn catalog(&self) -> Call<Vec<CatalogEntry>> {
        let installed = self.extensions.lock();
        let mut list = bolttorrent_services::extension_catalog();
        // What the demo already has on its list is added to the catalogue's cards too.
        for row in installed.iter() {
            if !list.iter().any(|c| c.id == row.manifest.id) {
                list.push(CatalogEntry {
                    id: row.manifest.id.clone(),
                    name: row.manifest.name.clone(),
                    version: row.manifest.version.clone(),
                    description: "Installed from a folder".to_owned(),
                    author: String::new(),
                    events: row.manifest.events.clone(),
                    permissions: row.manifest.permissions.clone(),
                    bundled: false,
                    url: None,
                });
            }
        }
        ready(Ok(list))
    }

    fn install_catalog(&self, id: String) -> Call<ExtensionRow> {
        let Some(card) = bolttorrent_services::extension_catalog()
            .into_iter()
            .find(|c| c.id == id)
        else {
            return ready(Err(anyhow!("no extension {id} on offer")));
        };
        let manifest = ExtensionManifest {
            id: card.id,
            name: card.name,
            version: card.version,
            api: 1,
            entry: vec!["demo".to_owned()],
            events: card.events,
            commands: Vec::new(),
            permissions: card.permissions,
        };
        let mut list = self.extensions.lock();
        if list.iter().any(|r| r.manifest.id == manifest.id) {
            return ready(Err(anyhow!("{} is already installed", manifest.name)));
        }
        let row = ExtensionRow {
            manifest,
            enabled: false,
            error: None,
        };
        list.push(row.clone());
        ready(Ok(row))
    }
}
