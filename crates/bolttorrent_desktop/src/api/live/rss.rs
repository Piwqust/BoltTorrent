//! `RssApi` over the services.

use super::*;

impl RssApi for LiveCalls {
    fn feeds(&self) -> Call<Vec<RssFeed>> {
        self.call(async move |s| Ok(s.rss_feeds().into_iter().map(Into::into).collect()))
    }

    fn add_feed(&self, url: String, name: Option<String>) -> Call<String> {
        self.call(async move |s| s.rss_add_feed(&url, name))
    }

    fn look(&self, url: String) -> Call<Vec<RssItem>> {
        self.call(async move |s| Ok(s.rss_look(&url).await?.into_iter().map(Into::into).collect()))
    }

    fn remove_feed(&self, id: &str) -> Call<()> {
        let id = id.to_owned();
        self.call(async move |s| s.rss_remove_feed(&id))
    }

    fn set_feed(&self, id: &str, name: String, enabled: bool) -> Call<()> {
        let id = id.to_owned();
        self.call(async move |s| s.rss_set_feed(&id, Some(name), enabled))
    }

    fn set_feed_url(&self, id: &str, url: String) -> Call<()> {
        let id = id.to_owned();
        self.call(async move |s| s.rss_set_feed_url(&id, &url))
    }

    fn folders(&self) -> Call<Vec<String>> {
        self.call(async move |s| Ok(s.rss_folders()))
    }

    fn feed_op(&self, op: FeedOp) -> Call<()> {
        self.call(async move |s| s.rss_feed_op(op))
    }

    fn refresh(&self, id: Option<String>) -> Call<()> {
        self.call(async move |s| s.rss_refresh(id).await)
    }

    fn items(&self, feed_id: Option<String>) -> Call<Vec<RssItem>> {
        self.call(async move |s| {
            Ok(s.rss_items(feed_id.as_deref())
                .into_iter()
                .map(Into::into)
                .collect())
        })
    }

    fn rules(&self) -> Call<Vec<RssRule>> {
        self.call(async move |s| Ok(s.rss_rules()))
    }

    fn set_rules(&self, rules: Vec<RssRule>) -> Call<()> {
        self.call(async move |s| s.rss_set_rules(rules).map(|_| ()))
    }

    fn test_rule(&self, rule: RssRule) -> Call<Vec<String>> {
        self.call(async move |s| s.rss_test_rule(&rule))
    }

    fn rules_to_qb(&self, rules: Vec<RssRule>) -> Call<String> {
        self.call(async move |s| s.rss_rules_to_qb(&rules))
    }

    fn rules_from_qb(&self, json: String) -> Call<Vec<RssRule>> {
        self.call(async move |s| s.rss_rules_from_qb(&json))
    }

    fn rule_names(&self) -> Arc<RuleNames> {
        self.services.rule_names()
    }

    fn options(&self) -> Call<RssOptions> {
        self.call(async move |s| Ok(s.rss_options()))
    }

    fn set_options(&self, options: RssOptions) -> Call<()> {
        self.call(async move |s| s.rss_set_options(options))
    }
}
