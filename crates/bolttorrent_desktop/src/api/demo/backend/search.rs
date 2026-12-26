//! `SearchApi` of the demo.

use super::*;

impl SearchApi for DemoCalls {
    fn find_start(&self, query: String, category: String, scope: SearchScope) -> Call<u64> {
        // Torznab has no pictures: nobody there is asked for them.
        let known = category == "all" || bolttorrent_services::plugins::meta::torznab_category(&category).is_some();
        let more = match &scope {
            SearchScope::Enabled | SearchScope::All if known => self.state.lock().search(&query),
            SearchScope::Indexer(name) if known => {
                self.state.lock().search(&query).into_iter().filter(|s| s.name == *name).collect()
            }
            _ => Vec::new(),
        };
        ready(Ok(self.plugins.lock().start(&query, &category, scope, more)))
    }

    fn plugin_search_poll(&self, job: u64, from: usize) -> Call<PluginSearchPage> {
        ready(self.plugins.lock().poll(job, from))
    }

    fn plugin_search_stop(&self, job: u64) -> Call<()> {
        self.plugins.lock().stop(job);
        ready(Ok(()))
    }

    fn plugin_download(&self, plugin: &str, url: &str) -> Call<String> {
        let r = self.plugins.lock().download(plugin, url);
        Box::pin(async move {
            Delay::new(Duration::from_millis(500)).await;
            r
        })
    }

    fn session(&self) -> Call<SearchSession> {
        ready(Ok(self.plugins.lock().session.clone()))
    }

    fn set_session(&self, s: SearchSession) -> Call<()> {
        self.plugins.lock().session = s;
        ready(Ok(()))
    }

    fn indexers(&self) -> Call<Vec<Indexer>> {
        self.now(|s| Ok(s.idx.clone()))
    }

    fn set_indexers(&self, indexers: Vec<Indexer>) -> Call<()> {
        self.now(|s| {
            s.idx = indexers;
            Ok(())
        })
    }

    fn plugins(&self, _fresh_python: bool) -> Call<PluginsView> {
        ready(Ok(self.plugins.lock().view()))
    }

    fn set_plugin_settings(&self, s: PluginSettings) -> Call<()> {
        self.plugins.lock().settings = s;
        ready(Ok(()))
    }

    fn set_plugin_enabled(&self, id: &str, on: bool) -> Call<()> {
        ready(self.plugins.lock().set_enabled(id, on))
    }

    fn install_plugin(&self, source: String) -> Call<SearchPlugin> {
        let plugins = self.plugins.clone();
        Box::pin(async move {
            Delay::new(Duration::from_millis(600)).await;
            plugins.lock().install(&source)
        })
    }

    fn uninstall_plugin(&self, id: &str) -> Call<()> {
        ready(self.plugins.lock().uninstall(id))
    }

    fn update_plugins(&self) -> Call<Vec<PluginUpdated>> {
        let plugins = self.plugins.clone();
        Box::pin(async move {
            Delay::new(Duration::from_millis(900)).await;
            Ok(plugins.lock().update())
        })
    }
}
