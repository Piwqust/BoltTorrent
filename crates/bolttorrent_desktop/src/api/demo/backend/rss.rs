//! `RssApi` of the demo.

use super::*;

impl RssApi for DemoCalls {
    fn feeds(&self) -> Call<Vec<RssFeed>> {
        self.now(|s| {
            s.fill_rss();
            Ok(s.feeds.clone())
        })
    }

    fn add_feed(&self, url: String, name: Option<String>) -> Call<String> {
        self.now(|s| {
            let l = url.to_lowercase();
            if !(l.starts_with("http://") || l.starts_with("https://")) {
                bail!("A feed address starts with http:// or https://");
            }
            let id = (1u64..)
                .map(|n| format!("f{n}"))
                .find(|id| !s.feeds.iter().any(|f| f.id == *id))
                .unwrap();
            for f in s.rules.iter_mut().flat_map(|r| &mut r.feeds) {
                if *f == url {
                    f.clone_from(&id);
                }
            }
            let name = name
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| host_of(&url));
            s.feeds.push(RssFeed {
                id: id.clone(),
                url,
                name,
                enabled: true,
                last_unix: Some(s.now),
                error: None,
                items: 0,
                folder: String::new(),
                unread: 0,
                fails: 0,
            });
            if let Some((_, items)) = s.looked.take_if(|(u, _)| s.feeds.last().is_some_and(|f| f.url == *u)) {
                s.fill_rss();
                let own = items.into_iter().map(|x| RssItem { id: format!("{id}-{}", x.id), feed_id: id.clone(), ..x });
                s.rss_list.extend(own);
                s.count_rss();
            }
            s.rss_changed();
            Ok(id)
        })
    }

    fn look(&self, url: String) -> Call<Vec<RssItem>> {
        self.later(900, move |s| {
            if url.contains("unanswered") {
                bail!("the indexer did not answer in time");
            }
            let items = s.search_as_feed(&url);
            s.looked = Some((url, items.clone()));
            Ok(items)
        })
    }

    fn remove_feed(&self, id: &str) -> Call<()> {
        self.now(|s| {
            if let Some(removed) = s.feeds.iter().find(|f| f.id == id) {
                for f in s.rules.iter_mut().flat_map(|r| &mut r.feeds) {
                    if *f == id {
                        f.clone_from(&removed.url);
                    }
                }
            }
            s.feeds.retain(|x| x.id != id);
            s.rss_list.retain(|x| x.feed_id != id);
            s.rss_changed();
            Ok(())
        })
    }

    fn set_feed(&self, id: &str, name: String, enabled: bool) -> Call<()> {
        self.now(|s| {
            if let Some(f) = s.feeds.iter_mut().find(|x| x.id == id) {
                f.name = name;
                f.enabled = enabled;
            }
            s.rss_changed();
            Ok(())
        })
    }

    fn set_feed_url(&self, id: &str, url: String) -> Call<()> {
        self.now(|s| {
            if let Some(f) = s.feeds.iter_mut().find(|x| x.id == id) {
                f.url = url;
                f.error = None;
                f.fails = 0;
            }
            s.rss_changed();
            Ok(())
        })
    }

    fn folders(&self) -> Call<Vec<String>> {
        self.now(|s| Ok(s.rss_folders.clone()))
    }

    fn feed_op(&self, op: FeedOp) -> Call<()> {
        self.now(move |s| {
            s.fill_rss();
            demo_feed_op(s, op)?;
            s.count_rss();
            s.rss_changed();
            Ok(())
        })
    }

    fn refresh(&self, _id: Option<String>) -> Call<()> {
        self.later(700, |s| {
            let now = s.now;
            for f in &mut s.feeds {
                f.last_unix = Some(now);
            }
            s.rss_changed();
            Ok(())
        })
    }

    fn items(&self, feed_id: Option<String>) -> Call<Vec<RssItem>> {
        self.now(|s| {
            s.fill_rss();
            let mut items: Vec<RssItem> = s
                .rss_list
                .iter()
                .filter(|x| feed_id.as_ref().is_none_or(|f| &x.feed_id == f))
                .cloned()
                .collect();
            items.sort_by_key(|x| std::cmp::Reverse(x.pub_unix.unwrap_or(0)));
            Ok(items)
        })
    }

    fn rules(&self) -> Call<Vec<RssRule>> {
        self.now(|s| Ok(s.rules.clone()))
    }

    fn set_rules(&self, rules: Vec<RssRule>) -> Call<()> {
        self.now(|s| {
            s.rules = rules;
            Ok(())
        })
    }

    fn test_rule(&self, rule: RssRule) -> Call<Vec<String>> {
        self.now(|s| s.rss_test_rule(&rule))
    }

    fn rules_to_qb(&self, rules: Vec<RssRule>) -> Call<String> {
        self.now(move |s| {
            let feeds: Vec<(String, String)> = s
                .feeds
                .iter()
                .map(|f| (f.id.clone(), f.url.clone()))
                .collect();
            bolttorrent_services::rules_to_qb(&rules, &feeds)
        })
    }

    fn rules_from_qb(&self, json: String) -> Call<Vec<RssRule>> {
        self.now(move |s| {
            let feeds: Vec<(String, String)> = s
                .feeds
                .iter()
                .map(|f| (f.id.clone(), f.url.clone()))
                .collect();
            bolttorrent_services::rules_from_qb(&json, &feeds, &Default::default())
        })
    }

    fn options(&self) -> Call<RssOptions> {
        self.now(|s| Ok(s.rss_options.clone()))
    }

    fn set_options(&self, options: RssOptions) -> Call<()> {
        self.now(move |s| {
            bolttorrent_services::validate_smart_filters(&options.smart_filters)?;
            s.rss_options = options;
            Ok(())
        })
    }
}
