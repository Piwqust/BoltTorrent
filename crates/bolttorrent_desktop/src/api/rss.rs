//! Feeds, their articles and the rules that download from them.

use std::sync::Arc;

use super::{Call, FeedOp, RssFeed, RssItem, RssOptions, RssRule, RuleNames};

pub trait RssApi: Send + Sync + 'static {
    fn feeds(&self) -> Call<Vec<RssFeed>>;
    /// Returns the new feed's id.
    fn add_feed(&self, url: String, name: Option<String>) -> Call<String>;
    /// What a feed that is not in the list has now. Added after this, it begins with the same items.
    fn look(&self, url: String) -> Call<Vec<RssItem>>;
    fn remove_feed(&self, id: &str) -> Call<()>;
    fn set_feed(&self, id: &str, name: String, enabled: bool) -> Call<()>;
    /// Another address for a feed; it keeps its articles and what was downloaded from it.
    fn set_feed_url(&self, id: &str, url: String) -> Call<()>;
    /// Every folder of the feed list in the user's order, the empty ones too.
    fn folders(&self) -> Call<Vec<String>>;
    /// Folders, moving feeds and folders, read marks.
    fn feed_op(&self, op: FeedOp) -> Call<()>;
    fn refresh(&self, id: Option<String>) -> Call<()>;
    fn items(&self, feed_id: Option<String>) -> Call<Vec<RssItem>>;
    fn rules(&self) -> Call<Vec<RssRule>>;
    fn set_rules(&self, rules: Vec<RssRule>) -> Call<()>;
    /// Item ids the rule would take right now.
    fn test_rule(&self, rule: RssRule) -> Call<Vec<String>>;
    /// The rules as qBittorrent's `download_rules.json`.
    fn rules_to_qb(&self, rules: Vec<RssRule>) -> Call<String>;
    /// Rules read from qBittorrent's JSON (not saved until the rules are).
    fn rules_from_qb(&self, json: String) -> Call<Vec<RssRule>>;
    /// What reads the names in quotation marks of the rules: the engine's own, so that none is made ready twice.
    fn rule_names(&self) -> Arc<RuleNames> {
        Arc::default()
    }
    fn options(&self) -> Call<RssOptions>;
    fn set_options(&self, options: RssOptions) -> Call<()>;
}
