//! `SearchApi` over the services.

use super::*;

impl SearchApi for LiveCalls {
    fn find_start(&self, query: String, category: String, scope: SearchScope) -> Call<u64> {
        self.call(async move |s| s.find_start_in(&query, &category, scope).await)
    }

    fn plugin_search_poll(&self, job: u64, from: usize) -> Call<PluginSearchPage> {
        self.call(async move |s| s.plugin_search_poll(job, from))
    }

    fn plugin_search_stop(&self, job: u64) -> Call<()> {
        self.call(async move |s| {
            s.plugin_search_stop(job);
            Ok(())
        })
    }

    fn plugin_download(&self, plugin: &str, url: &str) -> Call<String> {
        let (plugin, url) = (plugin.to_owned(), url.to_owned());
        self.call(async move |s| s.plugin_download(&plugin, &url).await)
    }

    fn session(&self) -> Call<SearchSession> {
        self.call(async move |s| Ok(s.search_session()))
    }

    fn set_session(&self, session: SearchSession) -> Call<()> {
        self.call(async move |s| s.set_search_session(session))
    }

    fn indexers(&self) -> Call<Vec<Indexer>> {
        self.call(async move |s| Ok(s.indexers()))
    }

    fn set_indexers(&self, indexers: Vec<Indexer>) -> Call<()> {
        self.call(async move |s| s.set_indexers(indexers))
    }

    fn plugins(&self, fresh_python: bool) -> Call<PluginsView> {
        self.call(async move |s| Ok(s.search_plugins(fresh_python).await))
    }

    fn set_plugin_settings(&self, settings: PluginSettings) -> Call<()> {
        self.call(async move |s| s.set_plugin_settings(settings))
    }

    fn set_plugin_enabled(&self, id: &str, on: bool) -> Call<()> {
        let id = id.to_owned();
        self.call(async move |s| s.set_plugin_enabled(&id, on))
    }

    fn install_plugin(&self, source: String) -> Call<SearchPlugin> {
        self.call(async move |s| s.install_plugin(&source).await)
    }

    fn uninstall_plugin(&self, id: &str) -> Call<()> {
        let id = id.to_owned();
        self.call(async move |s| s.uninstall_plugin(&id).await)
    }

    fn update_plugins(&self) -> Call<Vec<PluginUpdated>> {
        self.call(async move |s| s.update_plugins().await)
    }
}
