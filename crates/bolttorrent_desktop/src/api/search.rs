//! Search: the plugins of qBittorrent's engine, the Torznab indexers, and the searches under way.

use super::{
    Call, Indexer, PluginSearchPage, PluginSettings, PluginsView, PluginUpdated, SearchPlugin,
    SearchScope, SearchSession,
};

pub trait SearchApi: Send + Sync + 'static {
    /// Asks the sources in `scope` that know `category`, each on its own; returns the search to
    /// poll.
    fn find_start(&self, query: String, category: String, scope: SearchScope) -> Call<u64>;
    fn plugin_search_poll(&self, job: u64, from: usize) -> Call<PluginSearchPage>;
    fn plugin_search_stop(&self, job: u64) -> Call<()>;
    /// The plugin downloads its result itself; returns the saved .torrent's path.
    fn plugin_download(&self, plugin: &str, url: &str) -> Call<String>;
    /// The search tabs and query history kept between restarts.
    fn session(&self) -> Call<SearchSession>;
    fn set_session(&self, s: SearchSession) -> Call<()>;
    fn indexers(&self) -> Call<Vec<Indexer>>;
    fn set_indexers(&self, indexers: Vec<Indexer>) -> Call<()>;
    /// Python, the installed plugins and the search settings (`fresh_python` looks for Python
    /// again).
    fn plugins(&self, fresh_python: bool) -> Call<PluginsView>;
    fn set_plugin_settings(&self, s: PluginSettings) -> Call<()>;
    fn set_plugin_enabled(&self, id: &str, on: bool) -> Call<()>;
    /// A .py file's path or an http(s) link to one.
    fn install_plugin(&self, source: String) -> Call<SearchPlugin>;
    fn uninstall_plugin(&self, id: &str) -> Call<()>;
    /// Installs newer versions from the official index; returns what was updated.
    fn update_plugins(&self) -> Call<Vec<PluginUpdated>>;
}
