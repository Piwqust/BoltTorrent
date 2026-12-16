//! RSS: feeds (in folders, in the user's order), their items and the auto-download rules, kept
//! in `rss.json` in the data folder. Feeds are fetched over the regular network; a rule match
//! goes to Intake through the engine, once: its id is remembered even after the item leaves the
//! feed. Rules judge articles as qBittorrent 5.3 does (`rss_match`): wildcards or regular
//! expressions, the episode filter, the smart episode filter and "ignore for N days".

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, bail};
use parking_lot::Mutex;
use bolttorrent_core::{AddRequest, ContentLayout, Kind, Source};
use serde::{Deserialize, Serialize};
use tokio::sync::{Notify, watch};

use crate::{
    feed::{self, ParsedFeed},
    files::{self, now_unix},
    rss_match::{self, Expr, SmartFilter},
    state::AppState,
};

pub const DEFAULT_REFRESH_MINS: u32 = 30;
/// Articles kept per feed unless the settings say otherwise (qBittorrent: 50; BoltTorrent kept
/// 300 before the setting existed, and still does by default).
pub const DEFAULT_MAX_ARTICLES: u32 = 300;
/// The most a feed may keep.
pub const MAX_MAX_ARTICLES: u32 = 10_000;
/// Ids of added items remembered after they left their feed.
const MAX_REMEMBERED: usize = 5000;
const FEED_TIMEOUT: Duration = Duration::from_secs(45);
/// A failed add is tried again after 1, 4, 16, 64 minutes, then left alone until restart.
const MAX_TRIES: u32 = 5;
/// A feed that keeps failing waits its interval, then twice that, four times… at most a day.
const MAX_BACKOFF_SECS: u64 = 24 * 3600;
/// Separates the levels of a folder path, as in qBittorrent ("TV\Shows").
pub const FOLDER_SEP: char = '\\';

/// RSS settings of qBittorrent's Options → RSS that are not the refresh interval (that one is
/// `AppSettings::rss_refresh_mins`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct RssOptions {
    /// Feeds are fetched by themselves (a refresh by hand works either way).
    pub fetching: bool,
    /// Articles kept per feed; 0 keeps none.
    pub max_articles: u32,
    /// The rules download by themselves.
    pub auto_download: bool,
    /// The expressions of the smart episode filter.
    pub smart_filters: Vec<String>,
    /// The smart filter takes a REPACK or PROPER of an episode it took already.
    pub download_repacks: bool,
}

impl Default for RssOptions {
    fn default() -> Self {
        Self {
            fetching: true,
            max_articles: DEFAULT_MAX_ARTICLES,
            auto_download: true,
            smart_filters: rss_match::default_smart_filters(),
            download_repacks: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Feed {
    id: String,
    url: String,
    /// The name the user gave; None = the feed's own title.
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    title: Option<String>,
    enabled: bool,
    /// The last time the feed was fetched, successfully or not.
    #[serde(default)]
    last_unix: Option<u64>,
    #[serde(default)]
    error: Option<String>,
    /// The folder it is in ("" = the top; "TV\Shows" nests).
    #[serde(default)]
    folder: String,
    /// Fetches that failed in a row (the wait grows with them).
    #[serde(default)]
    fails: u32,
}

fn yes() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Item {
    id: String,
    feed_id: String,
    title: String,
    link: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    pub_unix: Option<u64>,
    /// When BoltTorrent first saw it; orders items without a date.
    seen_unix: u64,
    /// The article's own page.
    #[serde(default)]
    info_url: Option<String>,
    /// Torrent links written in the article's text.
    #[serde(default)]
    links: Vec<String>,
    /// `link` is only the article's page, not a torrent.
    #[serde(default)]
    page_link: bool,
    /// Items read before there was a read mark count as read.
    #[serde(default = "yes")]
    read: bool,
}

impl Item {
    fn when(&self) -> u64 {
        self.pub_unix.unwrap_or(self.seen_unix)
    }
}

/// The syntax of a rule's boxes: qBittorrent's (`|` OR, spaces AND, in both boxes).
pub const RULE_SYNTAX: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// Feed ids; empty = every feed. An address here is a feed of an imported rule that is not
    /// in the list yet: it becomes its id when that feed is added.
    pub feeds: Vec<String>,
    /// Wildcards (`*`, `?`), all required, `|` between alternatives; or one regular expression
    /// with `use_regex` (or BoltTorrent's older `/regex/`).
    pub must_contain: String,
    /// The same; any alternative that matches excludes the item.
    pub must_not_contain: String,
    pub category: Option<String>,
    /// None = the category's folder, else the download folder.
    pub folder: Option<String>,
    pub paused: bool,
    /// qBittorrent's "Use Regular Expressions".
    pub use_regex: bool,
    /// `1x2;8-15;5;30-;`: season 1, episodes 2, 5, 8 to 15 and from 30 on.
    pub episode_filter: String,
    pub smart_filter: bool,
    /// Episodes the smart filter has taken ("1x2", "2026.12.11", "1x2-REPACK").
    pub previously_matched: Vec<String>,
    /// "Ignore subsequent matches for N days" (0 = off).
    pub ignore_days: u32,
    /// The date of the article the rule took last.
    pub last_match: Option<u64>,
    pub tags: Vec<String>,
    /// None = the default layout of Settings → Downloads.
    pub content_layout: Option<ContentLayout>,
    /// 0: written before qBittorrent's syntax, when each word of "must not contain" excluded on
    /// its own; turned into `a|b|c` when the list is read.
    pub syntax: u32,
    /// Set by the window when it changed the episodes or the last match on purpose (import,
    /// clone, "clear downloaded episodes"); otherwise saving keeps the engine's own, which may
    /// be newer than the window's copy. Never kept on disk.
    #[serde(skip)]
    pub take_state: bool,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Data {
    feeds: Vec<Feed>,
    items: Vec<Item>,
    rules: Vec<Rule>,
    /// Item ids already added, oldest first.
    downloaded: Vec<String>,
    /// Every folder, in the user's order (also the empty ones).
    folders: Vec<String>,
    options: RssOptions,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RssFeed {
    pub id: String,
    pub url: String,
    pub name: String,
    pub enabled: bool,
    pub last_unix: Option<u64>,
    pub error: Option<String>,
    pub items: usize,
    pub folder: String,
    pub unread: usize,
    /// Fetches that failed in a row.
    pub fails: u32,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RssItem {
    pub id: String,
    pub feed_id: String,
    pub title: String,
    pub link: String,
    pub size: Option<u64>,
    pub pub_unix: Option<u64>,
    pub downloaded: bool,
    pub info_url: Option<String>,
    pub content_links: Vec<String>,
    pub page_link: bool,
    pub read: bool,
}

/// A change of the feed list that is not a feed's own settings.
#[derive(Clone, Debug, PartialEq)]
pub enum FeedOp {
    AddFolder(String),
    RenameFolder {
        path: String,
        name: String,
    },
    /// Its feeds and folders move one level up; nothing is deleted.
    RemoveFolder(String),
    /// Into a folder ("" = the top), before another feed (None = at the end).
    MoveFeed {
        id: String,
        folder: String,
        before: Option<String>,
    },
    MoveFolder {
        path: String,
        before: Option<String>,
    },
    /// One item, every item of a feed, of a folder, or all (everything None).
    MarkRead {
        item: Option<String>,
        feed: Option<String>,
        folder: Option<String>,
    },
}

/// What a rule match turns into.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    pub item_id: String,
    pub title: String,
    pub link: String,
    pub rule: String,
    pub rule_id: String,
    pub folder: Option<String>,
    pub category: Option<String>,
    pub paused: bool,
    pub tags: Vec<String>,
    pub layout: Option<ContentLayout>,
    /// Episodes the smart filter remembers once the item is added.
    pub episodes: Vec<String>,
    /// The article's date: the rule's last match once added.
    pub when: u64,
    pub page_link: bool,
}

/// Checks a "must contain" / "must not contain" box (plain words or `/regex/`).
pub fn validate_pattern(text: &str, what: &str) -> anyhow::Result<()> {
    Expr::new(text, false, what).map(|_| ())
}

/// Checks a box as the rule reads it.
pub fn validate_expr(text: &str, use_regex: bool, what: &str) -> anyhow::Result<()> {
    Expr::new(text, use_regex, what).map(|_| ())
}

struct Matcher {
    feeds: Vec<String>,
    contain: Expr,
    not_contain: Expr,
    episodes: String,
}

impl Matcher {
    fn new(rule: &Rule) -> anyhow::Result<Self> {
        if !rss_match::valid_episode_filter(&rule.episode_filter) {
            bail!("The episode filter is not valid: write it like 1x2;8-15;5;30-;");
        }
        Ok(Self {
            feeds: rule.feeds.clone(),
            contain: Expr::new(&rule.must_contain, rule.use_regex, "Must contain")?,
            not_contain: Expr::new(&rule.must_not_contain, rule.use_regex, "Must not contain")?,
            episodes: rule.episode_filter.trim().to_owned(),
        })
    }

    /// The parts of a rule that do not depend on what it took before.
    fn matches(&self, feed_id: &str, title: &str) -> bool {
        if !self.feeds.is_empty() && !self.feeds.iter().any(|f| f == feed_id) {
            return false;
        }
        (self.contain.is_empty() || self.contain.any(title))
            && (self.not_contain.is_empty() || !self.not_contain.any(title))
            && rss_match::matches_episode_filter(&self.episodes, title)
    }
}

/// A rule with what it took so far, for one pass over the items.
struct Judge<'a> {
    rule: &'a Rule,
    m: Matcher,
    last: Option<u64>,
    prev: Vec<String>,
}

impl<'a> Judge<'a> {
    fn new(rule: &'a Rule) -> anyhow::Result<Self> {
        Ok(Self {
            rule,
            m: Matcher::new(rule)?,
            last: rule.last_match,
            prev: rule.previously_matched.clone(),
        })
    }

    /// Takes the item when the rule wants it (and remembers that for the rest of the pass);
    /// returns the episodes to remember.
    fn take(
        &mut self,
        smart: &SmartFilter,
        repacks: bool,
        feed_id: &str,
        title: &str,
        when: u64,
    ) -> Option<Vec<String>> {
        if !rss_match::outside_ignore_window(self.rule.ignore_days, self.last, when)
            || !self.m.matches(feed_id, title)
        {
            return None;
        }
        let eps = if self.rule.smart_filter {
            smart.check(&self.prev, title, repacks)?
        } else {
            Vec::new()
        };
        self.last = Some(when);
        self.prev.extend(eps.iter().cloned());
        Some(eps)
    }
}

fn host(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    authority
        .rsplit_once('@')
        .map_or(authority, |(_, h)| h)
        .to_owned()
}

fn item_id(feed_id: &str, key: &str) -> String {
    format!("{:016x}", files::fnv(&[feed_id, key]))
}

/// The link of an item as the engine takes it.
pub fn source_of(link: &str) -> Option<Source> {
    let l = link.trim();
    let lower = l.to_ascii_lowercase();
    if lower.starts_with("magnet:") {
        Some(Source::Magnet(l.to_owned()))
    } else if lower.starts_with("http://") || lower.starts_with("https://") {
        Some(Source::Url(l.to_owned()))
    } else {
        None
    }
}

/// A folder path without empty levels and spaces around them.
pub fn clean_folder(path: &str) -> String {
    path.split(['\\', '/'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(&FOLDER_SEP.to_string())
}

fn parent_of(path: &str) -> String {
    path.rsplit_once(FOLDER_SEP)
        .map_or(String::new(), |(p, _)| p.to_owned())
}

/// `path` is `folder` or inside it.
fn within(path: &str, folder: &str) -> bool {
    path == folder
        || path
            .strip_prefix(folder)
            .is_some_and(|r| r.starts_with(FOLDER_SEP))
}

/// The wait after the last fetch: the interval, doubled with each failure in a row.
fn wait_secs(every: u64, fails: u32) -> u64 {
    if fails <= 1 {
        return every;
    }
    let factor = 1u64 << (fails - 1).min(10);
    every
        .saturating_mul(factor)
        .min(MAX_BACKOFF_SECS.max(every))
}

/// BoltTorrent's rules before qBittorrent's syntax: each word was a plain piece of text (`*`, `?`,
/// `[`, `]` and `|` meant themselves), all words of "must contain" had to be found and any word
/// of "must not contain" excluded. Now the boxes are wildcards, spaces mean "all of them" and
/// `|` "one of them": the words keep their meaning when their special characters are escaped
/// and the words of "must not contain" become alternatives.
fn migrate_rule(r: &mut Rule) -> bool {
    if r.syntax >= RULE_SYNTAX {
        return false;
    }
    let plain = |t: &str| !r.use_regex && !t.is_empty() && !rss_match::is_slashed(t);
    let words = |t: &str| -> Vec<String> {
        t.split_whitespace()
            .map(rss_match::escape_wildcard)
            .collect()
    };
    let contain = r.must_contain.trim().to_owned();
    if plain(&contain) {
        r.must_contain = words(&contain).join(" ");
    }
    let not = r.must_not_contain.trim().to_owned();
    if plain(&not) {
        r.must_not_contain = words(&not).join("|");
    }
    r.syntax = RULE_SYNTAX;
    true
}

pub struct Rss {
    file: PathBuf,
    data: Mutex<Data>,
    /// Failed adds this session: item id → (tries, last try).
    failures: Mutex<HashMap<String, (u32, u64)>>,
    /// One rules pass at a time, so two refreshes never add the same item twice.
    apply: tokio::sync::Mutex<()>,
    /// Bumped on every change of feeds or items; the window hears `rss-changed`.
    pub changed: watch::Sender<u64>,
    /// Wakes the background loop (a feed was added, the interval changed).
    pub wake: Notify,
}

impl Rss {
    pub fn load(data_dir: &Path) -> Self {
        let file = data_dir.join("rss.json");
        let mut data: Data = files::load(&file);
        let mut migrated = false;
        for r in &mut data.rules {
            migrated |= migrate_rule(r);
        }
        let this = Self {
            file,
            data: Mutex::new(data),
            failures: Mutex::new(HashMap::new()),
            apply: tokio::sync::Mutex::new(()),
            changed: watch::channel(0).0,
            wake: Notify::new(),
        };
        if migrated {
            this.save(&this.data.lock());
        }
        this
    }

    fn save(&self, data: &Data) {
        if let Err(e) = files::save(&self.file, data) {
            tracing::warn!("RSS: could not save {}: {e:#}", self.file.display());
        }
    }

    fn bump(&self) {
        self.changed.send_modify(|v| *v = v.wrapping_add(1));
    }

    pub fn feeds(&self) -> Vec<RssFeed> {
        let d = self.data.lock();
        let mut counts: HashMap<&str, (usize, usize)> = HashMap::new();
        for i in &d.items {
            let c = counts.entry(i.feed_id.as_str()).or_default();
            c.0 += 1;
            if !i.read {
                c.1 += 1;
            }
        }
        d.feeds
            .iter()
            .map(|f| {
                let (items, unread) = counts.get(f.id.as_str()).copied().unwrap_or_default();
                RssFeed {
                    id: f.id.clone(),
                    url: f.url.clone(),
                    name: display_name(f),
                    enabled: f.enabled,
                    last_unix: f.last_unix,
                    error: f.error.clone(),
                    items,
                    folder: f.folder.clone(),
                    unread,
                    fails: f.fails,
                }
            })
            .collect()
    }

    pub fn folders(&self) -> Vec<String> {
        self.data.lock().folders.clone()
    }

    pub fn options(&self) -> RssOptions {
        self.data.lock().options.clone()
    }

    pub fn set_options(&self, mut next: RssOptions) -> anyhow::Result<()> {
        next.max_articles = next.max_articles.min(MAX_MAX_ARTICLES);
        next.smart_filters = next
            .smart_filters
            .iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();
        rss_match::validate_smart_filters(&next.smart_filters)?;
        let mut d = self.data.lock();
        let woke = (next.fetching && !d.options.fetching)
            || (next.auto_download && !d.options.auto_download);
        d.options = next;
        self.save(&d);
        drop(d);
        self.bump();
        if woke {
            self.wake.notify_one();
        }
        Ok(())
    }

    pub fn add_feed(&self, url: &str, name: Option<String>) -> anyhow::Result<String> {
        let url = url.trim();
        let lower = url.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) || url.len() < 10 {
            bail!("Use an http:// or https:// address of the feed");
        }
        let mut d = self.data.lock();
        if d.feeds.iter().any(|f| f.url == url) {
            bail!("This feed is already in the list");
        }
        let id = files::new_id(url);
        d.feeds.push(Feed {
            id: id.clone(),
            url: url.to_owned(),
            name: name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()),
            title: None,
            enabled: true,
            last_unix: None,
            error: None,
            folder: String::new(),
            fails: 0,
        });
        // an imported rule that named this feed by its address now names it by its id
        for r in &mut d.rules {
            for f in &mut r.feeds {
                if f == url {
                    *f = id.clone();
                }
            }
        }
        self.save(&d);
        drop(d);
        self.bump();
        self.wake.notify_one();
        Ok(id)
    }

    pub fn remove_feed(&self, id: &str) -> anyhow::Result<()> {
        let mut d = self.data.lock();
        let before = d.feeds.len();
        d.feeds.retain(|f| f.id != id);
        if d.feeds.len() == before {
            bail!("No such feed");
        }
        d.items.retain(|i| i.feed_id != id);
        for r in &mut d.rules {
            r.feeds.retain(|f| f != id);
        }
        self.save(&d);
        drop(d);
        self.bump();
        Ok(())
    }

    pub fn set_feed(&self, id: &str, name: Option<String>, enabled: bool) -> anyhow::Result<()> {
        let mut d = self.data.lock();
        let Some(f) = d.feeds.iter_mut().find(|f| f.id == id) else {
            bail!("No such feed");
        };
        let name = name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
        // The name it shows already (its own title, or the host before the first fetch) is not
        // a name of the user's: switching a feed on or off passes it back, and keeping it would
        // freeze the title the feed has today.
        f.name = match name {
            Some(n) if f.name.is_none() && n == display_name(f) => None,
            other => other,
        };
        let woke = enabled && !f.enabled;
        f.enabled = enabled;
        self.save(&d);
        drop(d);
        self.bump();
        if woke {
            self.wake.notify_one();
        }
        Ok(())
    }

    /// Folders, the order of feeds and folders, and read marks.
    pub fn feed_op(&self, op: FeedOp) -> anyhow::Result<()> {
        let mut d = self.data.lock();
        match op {
            FeedOp::AddFolder(path) => {
                let path = clean_folder(&path);
                if path.is_empty() {
                    bail!("Name the folder");
                }
                if d.folders.contains(&path) {
                    bail!("There is a folder of this name already");
                }
                // its parents too, so the tree has no gaps
                let mut at = String::new();
                for part in path.split(FOLDER_SEP) {
                    if !at.is_empty() {
                        at.push(FOLDER_SEP);
                    }
                    at.push_str(part);
                    if !d.folders.contains(&at) {
                        d.folders.push(at.clone());
                    }
                }
            }
            FeedOp::RenameFolder { path, name } => {
                let name = name.trim().replace(['\\', '/'], " ");
                if name.trim().is_empty() {
                    bail!("Name the folder");
                }
                if !d.folders.contains(&path) {
                    bail!("No such folder");
                }
                let parent = parent_of(&path);
                let new = if parent.is_empty() {
                    name.trim().to_owned()
                } else {
                    format!("{parent}{FOLDER_SEP}{}", name.trim())
                };
                if new != path && d.folders.contains(&new) {
                    bail!("There is a folder of this name already");
                }
                let swap = |p: &str| -> String {
                    if within(p, &path) {
                        format!("{new}{}", &p[path.len()..])
                    } else {
                        p.to_owned()
                    }
                };
                d.folders = d.folders.iter().map(|p| swap(p)).collect();
                for f in &mut d.feeds {
                    f.folder = swap(&f.folder);
                }
            }
            FeedOp::RemoveFolder(path) => {
                if !d.folders.contains(&path) {
                    bail!("No such folder");
                }
                let parent = parent_of(&path);
                let up = |p: &str| -> String {
                    let rest = p[path.len()..].trim_start_matches(FOLDER_SEP);
                    match (parent.is_empty(), rest.is_empty()) {
                        (true, _) => rest.to_owned(),
                        (false, true) => parent.clone(),
                        (false, false) => format!("{parent}{FOLDER_SEP}{rest}"),
                    }
                };
                let mut folders: Vec<String> = Vec::new();
                for p in &d.folders {
                    if *p == path {
                        continue;
                    }
                    let n = if within(p, &path) { up(p) } else { p.clone() };
                    if !n.is_empty() && !folders.contains(&n) {
                        folders.push(n);
                    }
                }
                d.folders = folders;
                for f in &mut d.feeds {
                    if within(&f.folder, &path) {
                        f.folder = up(&f.folder);
                    }
                }
            }
            FeedOp::MoveFeed { id, folder, before } => {
                let folder = clean_folder(&folder);
                if !folder.is_empty() && !d.folders.contains(&folder) {
                    bail!("No such folder");
                }
                let Some(at) = d.feeds.iter().position(|f| f.id == id) else {
                    bail!("No such feed");
                };
                let mut f = d.feeds.remove(at);
                f.folder = folder;
                let to = before
                    .and_then(|b| d.feeds.iter().position(|x| x.id == b))
                    .unwrap_or(d.feeds.len());
                d.feeds.insert(to, f);
            }
            FeedOp::MoveFolder { path, before } => {
                let Some(at) = d.folders.iter().position(|p| *p == path) else {
                    bail!("No such folder");
                };
                let p = d.folders.remove(at);
                let to = before
                    .and_then(|b| d.folders.iter().position(|x| *x == b))
                    .unwrap_or(d.folders.len());
                d.folders.insert(to, p);
            }
            FeedOp::MarkRead { item, feed, folder } => {
                let in_folder: Option<HashSet<String>> = folder.map(|folder| {
                    d.feeds
                        .iter()
                        .filter(|f| within(&f.folder, &folder))
                        .map(|f| f.id.clone())
                        .collect()
                });
                for i in &mut d.items {
                    let hit = match (&item, &feed, &in_folder) {
                        (Some(id), _, _) => i.id == *id,
                        (None, Some(f), _) => i.feed_id == *f,
                        (None, None, Some(set)) => set.contains(&i.feed_id),
                        (None, None, None) => true,
                    };
                    if hit {
                        i.read = true;
                    }
                }
            }
        }
        self.save(&d);
        drop(d);
        self.bump();
        Ok(())
    }

    /// Items of one feed or of all, newest first.
    pub fn items(&self, feed_id: Option<&str>) -> Vec<RssItem> {
        let d = self.data.lock();
        let done: HashSet<&str> = d.downloaded.iter().map(String::as_str).collect();
        let mut list: Vec<&Item> = d
            .items
            .iter()
            .filter(|i| feed_id.is_none_or(|f| i.feed_id == f))
            .collect();
        list.sort_by_key(|i| std::cmp::Reverse(i.when()));
        list.into_iter()
            .map(|i| RssItem {
                id: i.id.clone(),
                feed_id: i.feed_id.clone(),
                title: i.title.clone(),
                link: i.link.clone(),
                size: i.size,
                pub_unix: i.pub_unix,
                downloaded: done.contains(i.id.as_str()),
                info_url: i.info_url.clone(),
                content_links: i.links.clone(),
                page_link: i.page_link,
                read: i.read,
            })
            .collect()
    }

    pub fn rules(&self) -> Vec<Rule> {
        self.data.lock().rules.clone()
    }

    /// Checks every rule (a bad expression or episode filter is refused), gives new ones an
    /// id and keeps them. A rule that exists keeps the episodes and the last match the engine
    /// has, unless the window set them on purpose (`take_state`).
    pub fn set_rules(&self, rules: Vec<Rule>) -> anyhow::Result<Vec<Rule>> {
        let mut clean = Vec::with_capacity(rules.len());
        let mut d = self.data.lock();
        for (n, mut r) in rules.into_iter().enumerate() {
            r.name = r.name.trim().to_owned();
            if r.name.is_empty() {
                r.name = format!("Rule {}", n + 1);
            }
            Matcher::new(&r).with_context(|| format!("Rule \"{}\"", r.name))?;
            if r.id.trim().is_empty() {
                r.id = files::new_id(&r.name);
            }
            if !r.take_state
                && let Some(old) = d.rules.iter().find(|o| o.id == r.id)
            {
                r.previously_matched = old.previously_matched.clone();
                r.last_match = old.last_match;
            }
            r.take_state = false;
            r.syntax = RULE_SYNTAX;
            r.episode_filter = r.episode_filter.trim().to_owned();
            r.category = r
                .category
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty());
            r.folder = r
                .folder
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty());
            r.tags = r
                .tags
                .iter()
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty())
                .collect();
            clean.push(r);
        }
        d.rules = clean.clone();
        self.save(&d);
        Ok(clean)
    }

    /// The items a rule takes now, newest first, whether added already or not: what it
    /// matches, with its episode memory and its "ignore for N days" played over the items in
    /// date order.
    pub fn test_rule(&self, rule: &Rule) -> anyhow::Result<Vec<String>> {
        let d = self.data.lock();
        let items: Vec<PreviewItem> = d
            .items
            .iter()
            .map(|i| PreviewItem {
                id: &i.id,
                feed_id: &i.feed_id,
                title: &i.title,
                when: i.when(),
            })
            .collect();
        rule_preview(rule, &d.options, &items)
    }

    fn enabled_ids(&self) -> Vec<String> {
        let d = self.data.lock();
        d.feeds
            .iter()
            .filter(|f| f.enabled)
            .map(|f| f.id.clone())
            .collect()
    }

    /// Enabled feeds whose turn has come; a failing feed waits longer each time.
    pub fn due(&self, mins: u32, now: u64) -> Vec<String> {
        let every = u64::from(mins.max(1)) * 60;
        let d = self.data.lock();
        d.feeds
            .iter()
            .filter(|f| {
                f.enabled
                    && f.last_unix
                        .is_none_or(|t| now >= t.saturating_add(wait_secs(every, f.fails)))
            })
            .map(|f| f.id.clone())
            .collect()
    }

    /// Takes in a fetched feed; returns how many items are new.
    pub fn merge(&self, id: &str, parsed: ParsedFeed, now: u64) -> usize {
        let mut d = self.data.lock();
        let max = d.options.max_articles as usize;
        let Some(feed) = d.feeds.iter_mut().find(|f| f.id == id) else {
            return 0;
        };
        feed.last_unix = Some(now);
        feed.error = None;
        feed.fails = 0;
        if parsed.title.is_some() {
            feed.title = parsed.title;
        }
        let mut known: HashMap<String, usize> = d
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.feed_id == id)
            .map(|(n, i)| (i.id.clone(), n))
            .collect();
        let mut fresh = 0;
        for p in parsed.items {
            let key = if p.guid.is_empty() { &p.link } else { &p.guid };
            let iid = item_id(id, key);
            if let Some(&n) = known.get(&iid) {
                let i = &mut d.items[n];
                i.title = p.title;
                i.link = p.link;
                i.size = p.size.or(i.size);
                i.pub_unix = p.pub_unix.or(i.pub_unix);
                i.info_url = p.info_url.or(i.info_url.take());
                i.links = p.content_links;
                i.page_link = p.page_link;
                continue;
            }
            known.insert(iid.clone(), d.items.len());
            d.items.push(Item {
                id: iid,
                feed_id: id.to_owned(),
                title: p.title,
                link: p.link,
                size: p.size,
                pub_unix: p.pub_unix,
                seen_unix: now,
                info_url: p.info_url,
                links: p.content_links,
                page_link: p.page_link,
                read: false,
            });
            fresh += 1;
        }
        // keep the newest items of this feed
        let mut mine: Vec<(u64, String)> = d
            .items
            .iter()
            .filter(|i| i.feed_id == id)
            .map(|i| (i.when(), i.id.clone()))
            .collect();
        if mine.len() > max {
            mine.sort_by_key(|(w, _)| std::cmp::Reverse(*w));
            let old: HashSet<String> = mine.split_off(max).into_iter().map(|(_, i)| i).collect();
            d.items.retain(|i| !old.contains(&i.id));
        }
        self.save(&d);
        drop(d);
        self.bump();
        fresh
    }

    fn set_error(&self, id: &str, error: String, now: u64) {
        let mut d = self.data.lock();
        if let Some(f) = d.feeds.iter_mut().find(|f| f.id == id) {
            f.last_unix = Some(now);
            f.error = Some(error);
            f.fails = f.fails.saturating_add(1);
            self.save(&d);
        }
        drop(d);
        self.bump();
    }

    /// Fetches one feed and takes in its items; the error is also kept on the feed.
    pub async fn refresh_feed(&self, http: &reqwest::Client, id: &str) -> anyhow::Result<usize> {
        let (url, name) = {
            let d = self.data.lock();
            let f = d
                .feeds
                .iter()
                .find(|f| f.id == id)
                .context("No such feed")?;
            (f.url.clone(), display_name(f))
        };
        match feed::fetch(http, &url, &[], FEED_TIMEOUT).await {
            Ok(parsed) => {
                let fresh = self.merge(id, parsed, now_unix());
                if fresh > 0 {
                    tracing::info!("RSS: {name}: {fresh} new");
                } else {
                    tracing::debug!("RSS: {name}: nothing new");
                }
                Ok(fresh)
            }
            Err(e) => {
                let text = format!("{e:#}");
                tracing::warn!("RSS: {name}: {text}");
                self.set_error(id, text.clone(), now_unix());
                bail!(text)
            }
        }
    }

    /// The items the enabled rules want and that were not added yet, oldest first, each once.
    /// The first rule (in the list's order) that takes an item gets it.
    pub fn plan(&self, now: u64) -> Vec<Planned> {
        let d = self.data.lock();
        if !d.options.auto_download {
            return Vec::new();
        }
        let Ok(smart) = SmartFilter::new(&d.options.smart_filters) else {
            return Vec::new();
        };
        let repacks = d.options.download_repacks;
        let mut judges: Vec<Judge> = d
            .rules
            .iter()
            .filter(|r| r.enabled)
            .filter_map(|r| Judge::new(r).ok())
            .collect();
        if judges.is_empty() {
            return Vec::new();
        }
        let on: HashSet<&str> = d
            .feeds
            .iter()
            .filter(|f| f.enabled)
            .map(|f| f.id.as_str())
            .collect();
        let done: HashSet<&str> = d.downloaded.iter().map(String::as_str).collect();
        let failures = self.failures.lock();
        let mut items: Vec<&Item> = d
            .items
            .iter()
            .filter(|i| on.contains(i.feed_id.as_str()) && !done.contains(i.id.as_str()))
            .filter(|i| {
                failures.get(&i.id).is_none_or(|&(tries, last)| {
                    tries < MAX_TRIES && now >= last + 60 * 4u64.pow(tries - 1)
                })
            })
            .collect();
        items.sort_by_key(|i| i.when());
        let mut out = Vec::new();
        for i in items {
            for j in &mut judges {
                let Some(episodes) = j.take(&smart, repacks, &i.feed_id, &i.title, i.when()) else {
                    continue;
                };
                let r = j.rule;
                out.push(Planned {
                    item_id: i.id.clone(),
                    title: i.title.clone(),
                    link: i.link.clone(),
                    rule: r.name.clone(),
                    rule_id: r.id.clone(),
                    folder: r.folder.clone(),
                    category: r.category.clone(),
                    paused: r.paused,
                    tags: r.tags.clone(),
                    layout: r.content_layout,
                    episodes,
                    when: i.when(),
                    page_link: i.page_link,
                });
                break;
            }
        }
        out
    }

    pub fn mark_downloaded(&self, item_id: &str) {
        self.failures.lock().remove(item_id);
        let mut d = self.data.lock();
        if !d.downloaded.iter().any(|i| i == item_id) {
            d.downloaded.push(item_id.to_owned());
            let extra = d.downloaded.len().saturating_sub(MAX_REMEMBERED);
            d.downloaded.drain(..extra);
        }
        if let Some(i) = d.items.iter_mut().find(|i| i.id == item_id) {
            i.read = true;
        }
        self.save(&d);
        drop(d);
        self.bump();
    }

    /// A rule took an item: its last match and the episodes it remembers.
    pub fn accept(&self, rule_id: &str, when: u64, episodes: &[String]) {
        let mut d = self.data.lock();
        let Some(r) = d.rules.iter_mut().find(|r| r.id == rule_id) else {
            return;
        };
        r.last_match = Some(r.last_match.map_or(when, |l| l.max(when)));
        for e in episodes {
            if !r.previously_matched.contains(e) {
                r.previously_matched.push(e.clone());
            }
        }
        self.save(&d);
    }

    pub fn mark_failed(&self, item_id: &str, now: u64) {
        let mut f = self.failures.lock();
        let e = f.entry(item_id.to_owned()).or_insert((0, now));
        *e = (e.0 + 1, now);
    }

    fn give_up(&self, item_id: &str) {
        self.failures
            .lock()
            .insert(item_id.to_owned(), (MAX_TRIES, now_unix()));
    }

    /// The feeds' ids and addresses, for rules in qBittorrent's format.
    pub fn feed_urls(&self) -> Vec<(String, String)> {
        self.data
            .lock()
            .feeds
            .iter()
            .map(|f| (f.id.clone(), f.url.clone()))
            .collect()
    }
}

/// An article as the rule preview needs it.
pub struct PreviewItem<'a> {
    pub id: &'a str,
    pub feed_id: &'a str,
    pub title: &'a str,
    /// Its date, or when it was first seen.
    pub when: u64,
}

/// The ids of the articles a rule takes, newest first: what it matches, with its episode
/// memory and "ignore for N days" played over the articles in date order (the window's demo
/// uses it too).
pub fn rule_preview(
    rule: &Rule,
    options: &RssOptions,
    items: &[PreviewItem],
) -> anyhow::Result<Vec<String>> {
    let smart = SmartFilter::new(&options.smart_filters)?;
    let mut judge = Judge::new(rule)?;
    let mut sorted: Vec<&PreviewItem> = items.iter().collect();
    sorted.sort_by_key(|i| i.when);
    let mut hits: Vec<String> = sorted
        .into_iter()
        .filter(|i| {
            judge
                .take(&smart, options.download_repacks, i.feed_id, i.title, i.when)
                .is_some()
        })
        .map(|i| i.id.to_owned())
        .collect();
    hits.reverse();
    Ok(hits)
}

fn display_name(f: &Feed) -> String {
    f.name
        .clone()
        .or_else(|| f.title.clone())
        .unwrap_or_else(|| host(&f.url))
}

/// Adds what the rules want to Intake. Waits while Intake is not up: the engine needs it.
pub async fn apply_rules(state: &Arc<AppState>) {
    let rss = &state.rss;
    let _turn = rss.apply.lock().await;
    let snap = state.engine.snapshot();
    if !snap.intake_link.is_up() {
        return;
    }
    let planned = rss.plan(now_unix());
    if planned.is_empty() {
        return;
    }
    let default_dir = state.settings.lock().download_dir.clone();
    let ratio = snap.settings.default_ratio_limit;
    for p in planned {
        let Some(source) = source_of(&p.link) else {
            tracing::warn!("RSS: \"{}\" has no magnet or http link; skipped", p.title);
            rss.give_up(&p.item_id);
            continue;
        };
        // the rule's folder, else its category's folder, else the download folder
        let category_dir = p.category.as_ref().and_then(|c| {
            snap.settings
                .categories
                .iter()
                .find(|x| &x.name == c)
                .and_then(|x| x.folder.as_ref().map(|f| f.to_string_lossy().into_owned()))
        });
        let folder = p
            .folder
            .clone()
            .or(category_dir)
            .unwrap_or_else(|| default_dir.clone());
        let res = state
            .engine
            .add_request(AddRequest {
                source,
                kind: Kind::Intake,
                folder: PathBuf::from(folder),
                only_files: None,
                start_paused: p.paused,
                ratio_limit: ratio,
                opts: bolttorrent_core::adding::AddOptions {
                    layout: p.layout,
                    ..Default::default()
                },
            })
            .await;
        match res {
            Ok(hash) => {
                tracing::info!("RSS: rule \"{}\" added \"{}\"", p.rule, p.title);
                rss.mark_downloaded(&p.item_id);
                rss.accept(&p.rule_id, p.when, &p.episodes);
                if (p.category.is_some() || !p.tags.is_empty())
                    && let Err(e) = state
                        .engine
                        .set_torrent_meta(&hash, None, p.category.clone(), p.tags.clone())
                        .await
                {
                    tracing::warn!(
                        "RSS: could not set the category and tags of \"{}\": {e:#}",
                        p.title
                    );
                }
            }
            Err(e) if format!("{e:#}").contains("already in the list") => {
                tracing::info!("RSS: \"{}\" is already in the list", p.title);
                rss.mark_downloaded(&p.item_id);
                rss.accept(&p.rule_id, p.when, &p.episodes);
            }
            Err(e) if p.page_link => {
                tracing::warn!(
                    "RSS: rule \"{}\" matched \"{}\", but its link is a web page, not a torrent; \
                     open it from the RSS window: {e:#}",
                    p.rule,
                    p.title
                );
                rss.give_up(&p.item_id);
            }
            Err(e) => {
                tracing::warn!(
                    "RSS: rule \"{}\" could not add \"{}\": {e:#}",
                    p.rule,
                    p.title
                );
                rss.mark_failed(&p.item_id, now_unix());
            }
        }
    }
}

async fn refresh_all(state: &Arc<AppState>, ids: Vec<String>) -> Vec<anyhow::Result<usize>> {
    refresh_each(&state.rss, ids, |id| {
        let st = state.clone();
        async move { st.rss.refresh_feed(&st.http, &id).await }
    })
    .await
}

/// Runs `refresh` for every feed at once, results in the order of `ids`. A refresh that panics
/// still leaves an error and the time on its feed, so the feed waits its turn instead of being
/// fetched (and panicking) again on every pass.
async fn refresh_each<F, Fut>(rss: &Rss, ids: Vec<String>, refresh: F) -> Vec<anyhow::Result<usize>>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<usize>> + Send + 'static,
{
    let mut set = tokio::task::JoinSet::new();
    let mut tasks = HashMap::new();
    for (n, id) in ids.into_iter().enumerate() {
        let task = refresh(id.clone());
        let handle = set.spawn(async move { (n, task.await) });
        tasks.insert(handle.id(), (n, id));
    }
    let mut out: Vec<(usize, anyhow::Result<usize>)> = Vec::new();
    while let Some(r) = set.join_next_with_id().await {
        match r {
            Ok((_, r)) => out.push(r),
            Err(e) => {
                let Some((n, id)) = tasks.get(&e.id()) else {
                    continue;
                };
                let text = if e.is_panic() {
                    "Internal error while reading the feed"
                } else {
                    "The refresh was cancelled"
                };
                tracing::error!("RSS: feed {id}: {text} ({e})");
                rss.set_error(id, text.to_owned(), now_unix());
                out.push((*n, Err(anyhow::anyhow!(text))));
            }
        }
    }
    out.sort_by_key(|(n, _)| *n);
    out.into_iter().map(|(_, r)| r).collect()
}

/// Fetches the feeds whose turn has come, then applies the rules; forever.
pub async fn run(state: Arc<AppState>) {
    // the engine and the window start first
    tokio::time::sleep(Duration::from_secs(5)).await;
    loop {
        let mins = state.settings.lock().rss_refresh_mins;
        if state.rss.options().fetching {
            let due = state.rss.due(mins, now_unix());
            if !due.is_empty() {
                refresh_all(&state, due).await;
            }
        }
        apply_rules(&state).await;
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(30)) => {}
            _ = state.rss.wake.notified() => {}
        }
    }
}

impl crate::Services {
    pub fn rss_feeds(&self) -> Vec<RssFeed> {
        self.state.rss.feeds()
    }

    pub fn rss_add_feed(&self, url: &str, name: Option<String>) -> anyhow::Result<String> {
        self.state.rss.add_feed(url, name)
    }

    pub fn rss_remove_feed(&self, id: &str) -> anyhow::Result<()> {
        self.state.rss.remove_feed(id)
    }

    pub fn rss_set_feed(
        &self,
        id: &str,
        name: Option<String>,
        enabled: bool,
    ) -> anyhow::Result<()> {
        self.state.rss.set_feed(id, name, enabled)
    }

    /// Fetches one feed now (its error comes back) or every enabled feed, then applies the rules.
    pub async fn rss_refresh(&self, id: Option<String>) -> anyhow::Result<()> {
        let st = &self.state;
        let one = id.is_some();
        let ids = id.map_or_else(|| st.rss.enabled_ids(), |id| vec![id]);
        let results = refresh_all(st, ids).await;
        let st2 = st.clone();
        st.rt.spawn(async move { apply_rules(&st2).await });
        match results.into_iter().next() {
            Some(Err(e)) if one => Err(e),
            _ => Ok(()),
        }
    }

    pub fn rss_items(&self, feed_id: Option<&str>) -> Vec<RssItem> {
        self.state.rss.items(feed_id)
    }

    pub fn rss_rules(&self) -> Vec<Rule> {
        self.state.rss.rules()
    }

    /// Keeps the rules and applies them to the items there are now.
    pub fn rss_set_rules(&self, rules: Vec<Rule>) -> anyhow::Result<Vec<Rule>> {
        let st = &self.state;
        let saved = st.rss.set_rules(rules)?;
        let st2 = st.clone();
        st.rt.spawn(async move { apply_rules(&st2).await });
        Ok(saved)
    }

    pub fn rss_test_rule(&self, rule: &Rule) -> anyhow::Result<Vec<String>> {
        self.state.rss.test_rule(rule)
    }

    pub fn rss_folders(&self) -> Vec<String> {
        self.state.rss.folders()
    }

    pub fn rss_feed_op(&self, op: FeedOp) -> anyhow::Result<()> {
        self.state.rss.feed_op(op)
    }

    pub fn rss_options(&self) -> RssOptions {
        self.state.rss.options()
    }

    /// Keeps the options; switching the rules on applies them at once.
    pub fn rss_set_options(&self, options: RssOptions) -> anyhow::Result<()> {
        let st = &self.state;
        st.rss.set_options(options)?;
        let st2 = st.clone();
        st.rt.spawn(async move { apply_rules(&st2).await });
        Ok(())
    }

    /// The rules in qBittorrent's JSON format (Export rules…).
    pub fn rss_rules_to_qb(&self, rules: &[Rule]) -> anyhow::Result<String> {
        crate::rss_qb::export(rules, &self.state.rss.feed_urls())
    }

    /// Rules read from qBittorrent's JSON format (Import rules…); not kept until saved.
    pub fn rss_rules_from_qb(&self, json: &str) -> anyhow::Result<Vec<Rule>> {
        crate::rss_qb::import(json, &self.state.rss.feed_urls())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feed::ParsedItem;

    fn item(title: &str, link: &str, guid: &str, date: Option<u64>) -> ParsedItem {
        ParsedItem {
            title: title.to_owned(),
            guid: guid.to_owned(),
            link: link.to_owned(),
            pub_unix: date,
            ..Default::default()
        }
    }

    fn rule(contain: &str, not: &str) -> Rule {
        Rule {
            name: "r".to_owned(),
            enabled: true,
            must_contain: contain.to_owned(),
            must_not_contain: not.to_owned(),
            syntax: RULE_SYNTAX,
            ..Default::default()
        }
    }

    #[test]
    fn filters() {
        let m = Matcher::new(&rule("show s01", "720p|cam")).unwrap();
        assert!(m.matches("f", "The.Show.S01E02.1080p"));
        assert!(!m.matches("f", "The.Show.S01E02.720p"));
        assert!(!m.matches("f", "The.Show.S02E01.1080p"));
        let m = Matcher::new(&rule(r"/show\.s01e0[1-3]/", "/x265/")).unwrap();
        assert!(m.matches("f", "The.SHOW.S01E03.x264"));
        assert!(!m.matches("f", "The.Show.S01E03.x265"));
        assert!(!m.matches("f", "The.Show.S01E04.x264"));
        let mut scoped = rule("", "");
        scoped.feeds = vec!["a".to_owned()];
        let m = Matcher::new(&scoped).unwrap();
        assert!(m.matches("a", "anything") && !m.matches("b", "anything"));
        assert!(Matcher::new(&rule("/(/", "")).is_err());
        let m = Matcher::new(&rule("фильм", "")).unwrap();
        assert!(m.matches("f", "Новый ФИЛЬМ 2026"));
        let mut ep = rule("show", "");
        ep.episode_filter = "1x2;".into();
        let m = Matcher::new(&ep).unwrap();
        assert!(m.matches("f", "Show S01E02") && !m.matches("f", "Show S01E03"));
        ep.episode_filter = "1x2".into();
        assert!(Matcher::new(&ep).is_err(), "an episode filter ends with ;");
    }

    #[test]
    fn old_rules_get_qbittorrent_syntax() {
        let mut old = Rule {
            must_contain: "show s01".into(),
            must_not_contain: "720p cam".into(),
            ..Default::default()
        };
        assert!(migrate_rule(&mut old));
        assert_eq!(
            old.must_contain, "show s01",
            "must contain keeps its meaning"
        );
        assert_eq!(old.must_not_contain, "720p|cam");
        assert!(!migrate_rule(&mut old), "once");
        let mut re = Rule {
            must_not_contain: "/x265|hevc/".into(),
            ..Default::default()
        };
        migrate_rule(&mut re);
        assert_eq!(re.must_not_contain, "/x265|hevc/");

        // brackets, stars, question marks and bars were plain text: they still are
        let mut subs = Rule {
            must_contain: "[SubsPlease] Show 1080p".into(),
            must_not_contain: "[HorribleSubs] *cam* a|b".into(),
            ..Default::default()
        };
        assert!(migrate_rule(&mut subs));
        let m = Matcher::new(&subs).unwrap();
        assert!(m.matches("f", "[SubsPlease] Show - 01 (1080p) [ABCD].mkv"));
        // "[SubsPlease]" was never "one of S, u, b..."
        assert!(!m.matches("f", "S Show 1080p"));
        assert!(!m.matches("f", "SubsPlease Show 1080p"));
        assert!(!m.matches("f", "[SubsPlease] Show 1080p [HorribleSubs]"));
        assert!(m.matches("f", "[SubsPlease] Show 1080p HorribleSubs"));
        assert!(!m.matches("f", "[SubsPlease] Show 1080p *cam*"));
        assert!(m.matches("f", "[SubsPlease] Show 1080p webcam"));
        assert!(!m.matches("f", "[SubsPlease] Show 1080p a|b"));
        assert!(m.matches("f", "[SubsPlease] Show 1080p a b"));
        let mut q = Rule {
            must_contain: "what? ]x[".into(),
            ..Default::default()
        };
        migrate_rule(&mut q);
        let m = Matcher::new(&q).unwrap();
        assert!(m.matches("f", "So what? ]x[ yes"));
        assert!(!m.matches("f", "So whats ]x["));

        // a file written before keeps its meaning after it is read
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("rss.json"),
            r#"{"feeds":[],"items":[],"rules":[{"id":"a","name":"A","enabled":true,"feeds":[],
            "must_contain":"show","must_not_contain":"720p cam","category":null,"folder":null,
            "paused":false}],"downloaded":[]}"#,
        )
        .unwrap();
        let rss = Rss::load(dir.path());
        assert_eq!(rss.rules()[0].must_not_contain, "720p|cam");
        assert_eq!(rss.options(), RssOptions::default());
        let saved = std::fs::read_to_string(dir.path().join("rss.json")).unwrap();
        assert!(saved.contains("\"syntax\": 1"), "{saved}");
    }

    #[test]
    fn feeds_items_rules_and_memory() {
        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let a = rss.add_feed("https://example.org/rss", None).unwrap();
        assert!(rss.add_feed("https://example.org/rss", None).is_err());
        assert!(rss.add_feed("ftp://x", None).is_err());
        assert_eq!(rss.due(30, 1000), vec![a.clone()]);

        let fresh = rss.merge(
            &a,
            ParsedFeed {
                title: Some("Example".to_owned()),
                items: vec![
                    item("Show S01E01", "magnet:?xt=urn:btih:01", "g1", Some(100)),
                    item("Show S01E02", "https://e/2.torrent", "g2", Some(200)),
                    item("Other", "magnet:?xt=urn:btih:03", "", None),
                ],
            },
            1000,
        );
        assert_eq!(fresh, 3);
        assert!(rss.due(30, 1000).is_empty());
        assert_eq!(rss.due(30, 1000 + 1800), vec![a.clone()]);
        let feeds = rss.feeds();
        assert_eq!((feeds[0].name.as_str(), feeds[0].items), ("Example", 3));
        assert_eq!(feeds[0].unread, 3);
        // newest first; an item without a date counts from when it was seen
        let items = rss.items(Some(&a));
        assert_eq!(items[0].title, "Other");
        assert_eq!(items[1].title, "Show S01E02");

        // the window's own ids are kept; a rule left out of the list is gone
        let mut theirs = rule("nothing matches this", "");
        theirs.id = "r-1765112345678".to_owned();
        let saved = rss.set_rules(vec![theirs, rule("x", "")]).unwrap();
        assert_eq!(saved[0].id, "r-1765112345678");
        assert!(!saved[1].id.is_empty());
        let saved = rss.set_rules(vec![rule("show", "")]).unwrap();
        assert!(!saved[0].id.is_empty());
        assert_eq!(rss.rules().len(), 1);
        assert!(rss.set_rules(vec![rule("/[/", "")]).is_err());
        assert_eq!(rss.test_rule(&rule("show", "")).unwrap().len(), 2);

        // oldest first, each item once
        let plan = rss.plan(1000);
        assert_eq!(
            plan.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(),
            ["Show S01E01", "Show S01E02"]
        );
        rss.mark_downloaded(&plan[0].item_id);
        rss.mark_failed(&plan[1].item_id, 1000);
        assert!(rss.plan(1010).is_empty(), "a failed add waits");
        assert_eq!(rss.plan(1000 + 61).len(), 1, "and is tried again");
        assert_eq!(rss.feeds()[0].unread, 2, "an added item is read");

        // the same items again are not new; the memory survives a restart
        let again = rss.merge(
            &a,
            ParsedFeed {
                title: None,
                items: vec![item(
                    "Show S01E01",
                    "magnet:?xt=urn:btih:01",
                    "g1",
                    Some(100),
                )],
            },
            2000,
        );
        assert_eq!(again, 0);
        drop(rss);
        let rss = Rss::load(dir.path());
        let items = rss.items(None);
        assert!(
            items
                .iter()
                .any(|i| i.title == "Show S01E01" && i.downloaded)
        );
        assert!(
            items
                .iter()
                .any(|i| i.title == "Show S01E02" && !i.downloaded)
        );

        // read marks: one, then the feed
        let other = items
            .iter()
            .find(|i| i.title == "Other")
            .unwrap()
            .id
            .clone();
        rss.feed_op(FeedOp::MarkRead {
            item: Some(other),
            feed: None,
            folder: None,
        })
        .unwrap();
        assert_eq!(rss.feeds()[0].unread, 1);
        rss.feed_op(FeedOp::MarkRead {
            item: None,
            feed: Some(a.clone()),
            folder: None,
        })
        .unwrap();
        assert_eq!(rss.feeds()[0].unread, 0);

        // Switched off with the name it shows: the name stays its own title, not a fixed one.
        let shown = rss.feeds()[0].name.clone();
        rss.set_feed(&a, Some(shown.clone()), false).unwrap();
        assert!(
            rss.data.lock().feeds[0].name.is_none(),
            "{shown} is not the user's name"
        );
        assert!(!rss.feeds()[0].enabled);
        rss.set_feed(&a, Some(shown.clone()), true).unwrap();
        assert!(rss.data.lock().feeds[0].name.is_none());

        rss.set_feed(&a, Some("Mine".to_owned()), false).unwrap();
        assert_eq!(rss.feeds()[0].name, "Mine");
        // A name of the user's stays when the feed is switched on again with it.
        rss.set_feed(&a, Some("Mine".to_owned()), true).unwrap();
        rss.set_feed(&a, Some("Mine".to_owned()), false).unwrap();
        assert_eq!(rss.data.lock().feeds[0].name.as_deref(), Some("Mine"));
        assert!(
            rss.plan(5000).is_empty(),
            "a switched-off feed is left alone"
        );
        rss.remove_feed(&a).unwrap();
        assert!(rss.items(None).is_empty());
    }

    #[test]
    fn smart_filter_ignore_days_and_rule_memory() {
        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let a = rss.add_feed("https://example.org/tv", None).unwrap();
        let b = rss.add_feed("https://example.org/tv2", None).unwrap();
        let day = 86_400;
        rss.merge(
            &a,
            ParsedFeed {
                title: None,
                items: vec![
                    item("Show.S01E01.720p", "magnet:?xt=1", "1", Some(10 * day)),
                    item(
                        "Show.S01E01.1080p",
                        "magnet:?xt=2",
                        "2",
                        Some(10 * day + 60),
                    ),
                    item("Show.S01E02.720p", "magnet:?xt=3", "3", Some(11 * day)),
                    item(
                        "Show.S01E01.REPACK.720p",
                        "magnet:?xt=4",
                        "4",
                        Some(12 * day),
                    ),
                ],
            },
            20 * day,
        );
        rss.merge(
            &b,
            ParsedFeed {
                title: None,
                items: vec![item(
                    "Show.S01E02.1080p",
                    "magnet:?xt=5",
                    "5",
                    Some(11 * day + 5),
                )],
            },
            20 * day,
        );
        let mut smart = rule("show", "");
        smart.smart_filter = true;
        let saved = rss.set_rules(vec![smart.clone()]).unwrap();
        let rid = saved[0].id.clone();
        let plan = rss.plan(20 * day);
        let titles: Vec<&str> = plan.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "Show.S01E01.720p",
                "Show.S01E02.720p",
                "Show.S01E01.REPACK.720p"
            ],
            "one copy of each episode across feeds, and the repack"
        );
        assert_eq!(plan[0].episodes, ["1x1"]);
        for p in &plan {
            rss.mark_downloaded(&p.item_id);
            rss.accept(&p.rule_id, p.when, &p.episodes);
        }
        let r = rss.rules().into_iter().find(|r| r.id == rid).unwrap();
        assert_eq!(r.previously_matched, ["1x1", "1x2", "1x1-REPACK"]);
        assert_eq!(r.last_match, Some(12 * day));

        // saving the window's older copy keeps the engine's memory; take_state replaces it
        let mut stale = saved[0].clone();
        stale.previously_matched.clear();
        rss.set_rules(vec![stale.clone()]).unwrap();
        assert_eq!(rss.rules()[0].previously_matched.len(), 3);
        stale.take_state = true;
        rss.set_rules(vec![stale]).unwrap();
        assert!(rss.rules()[0].previously_matched.is_empty(), "cleared");
        assert!(!rss.rules()[0].take_state);

        // "ignore subsequent matches for 2 days": the second item within two days is skipped
        let mut ignore = rule("show", "");
        ignore.ignore_days = 2;
        let preview = rss.test_rule(&ignore).unwrap();
        let items = rss.items(None);
        let title = |id: &String| items.iter().find(|i| &i.id == id).unwrap().title.clone();
        let got: Vec<String> = preview.iter().map(title).collect();
        assert_eq!(got, ["Show.S01E01.REPACK.720p", "Show.S01E01.720p"]);

        // switched off: no plan at all
        let mut o = rss.options();
        o.auto_download = false;
        rss.set_options(o).unwrap();
        rss.set_rules(vec![rule("show", "")]).unwrap();
        assert!(rss.plan(20 * day).is_empty());
        let mut bad = rss.options();
        bad.smart_filters = vec!["(".into()];
        assert!(rss.set_options(bad).is_err());
    }

    #[test]
    fn only_the_newest_items_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let a = rss.add_feed("https://example.org/big", None).unwrap();
        let n = DEFAULT_MAX_ARTICLES as u64 + 10;
        let items = (0..n)
            .map(|n| item(&format!("n{n}"), &format!("magnet:?xt={n}"), "", Some(n)))
            .collect();
        rss.merge(&a, ParsedFeed { title: None, items }, 1);
        let kept = rss.items(Some(&a));
        assert_eq!(kept.len(), DEFAULT_MAX_ARTICLES as usize);
        assert_eq!(kept.last().unwrap().title, "n10");
        // fewer by the settings
        let mut o = rss.options();
        o.max_articles = 5;
        rss.set_options(o).unwrap();
        rss.merge(&a, ParsedFeed::default(), 2);
        assert_eq!(rss.items(Some(&a)).len(), 5);
    }

    #[test]
    fn folders_order_and_moves_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let a = rss
            .add_feed("https://example.org/a", Some("A".into()))
            .unwrap();
        let b = rss
            .add_feed("https://example.org/b", Some("B".into()))
            .unwrap();
        let c = rss
            .add_feed("https://example.org/c", Some("C".into()))
            .unwrap();
        rss.feed_op(FeedOp::AddFolder("TV/Shows".into())).unwrap();
        assert_eq!(rss.folders(), ["TV", "TV\\Shows"]);
        assert!(rss.feed_op(FeedOp::AddFolder("TV".into())).is_err());
        rss.feed_op(FeedOp::AddFolder("Films".into())).unwrap();
        rss.feed_op(FeedOp::MoveFeed {
            id: c.clone(),
            folder: "TV\\Shows".into(),
            before: None,
        })
        .unwrap();
        rss.feed_op(FeedOp::MoveFeed {
            id: b.clone(),
            folder: String::new(),
            before: Some(a.clone()),
        })
        .unwrap();
        rss.feed_op(FeedOp::MoveFolder {
            path: "Films".into(),
            before: Some("TV".into()),
        })
        .unwrap();
        assert!(
            rss.feed_op(FeedOp::MoveFeed {
                id: a.clone(),
                folder: "Nope".into(),
                before: None
            })
            .is_err()
        );
        rss.feed_op(FeedOp::RenameFolder {
            path: "TV".into(),
            name: "Series".into(),
        })
        .unwrap();
        drop(rss);

        // all of it survives a restart
        let rss = Rss::load(dir.path());
        assert_eq!(rss.folders(), ["Films", "Series", "Series\\Shows"]);
        let order: Vec<(String, String)> = rss
            .feeds()
            .into_iter()
            .map(|f| (f.name, f.folder))
            .collect();
        assert_eq!(
            order,
            [
                ("B".to_owned(), String::new()),
                ("A".to_owned(), String::new()),
                ("C".to_owned(), "Series\\Shows".to_owned())
            ]
        );
        // a removed folder gives its feeds and folders to its parent
        rss.feed_op(FeedOp::RemoveFolder("Series".into())).unwrap();
        assert_eq!(rss.folders(), ["Films", "Shows"]);
        assert_eq!(rss.feeds()[2].folder, "Shows");
        rss.feed_op(FeedOp::RemoveFolder("Shows".into())).unwrap();
        assert_eq!(rss.feeds()[2].folder, "");
        // the read marks of a folder
        rss.feed_op(FeedOp::MarkRead {
            item: None,
            feed: None,
            folder: Some("Films".into()),
        })
        .unwrap();
    }

    #[test]
    fn a_failing_feed_backs_off() {
        assert_eq!(wait_secs(1800, 0), 1800);
        assert_eq!(wait_secs(1800, 1), 1800);
        assert_eq!(wait_secs(1800, 2), 3600);
        assert_eq!(wait_secs(1800, 3), 7200);
        assert_eq!(wait_secs(1800, 30), MAX_BACKOFF_SECS);
        assert_eq!(
            wait_secs(7 * 86_400, 5),
            7 * 86_400,
            "never shorter than the interval"
        );

        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let a = rss.add_feed("https://example.org/x", None).unwrap();
        rss.set_error(&a, "down".into(), 1000);
        rss.set_error(&a, "down".into(), 1000);
        rss.set_error(&a, "down".into(), 1000);
        assert_eq!(rss.feeds()[0].fails, 3);
        assert!(rss.due(30, 1000 + 1800).is_empty(), "waits 4 × 30 min");
        assert!(rss.due(30, 1000 + 4 * 1800).contains(&a));
        rss.merge(&a, ParsedFeed::default(), 9000);
        assert_eq!(rss.feeds()[0].fails, 0, "a fetch that works resets it");
    }

    #[test]
    fn an_imported_feed_address_becomes_its_id() {
        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let mut r = rule("x", "");
        r.feeds = vec!["https://later.example/rss".into()];
        rss.set_rules(vec![r]).unwrap();
        let id = rss.add_feed("https://later.example/rss", None).unwrap();
        assert_eq!(rss.rules()[0].feeds, [id]);
    }

    #[tokio::test]
    async fn refresh_reads_a_feed_over_http_and_keeps_its_error() {
        use crate::testserver::{Reply, serve};
        let srv = serve(|path| match path {
            "/feed" => Reply::ok(
                "<rss><channel><title>Local</title>\
                 <item><title>A</title><link>magnet:?xt=urn:btih:01</link></item>\
                 <item><title>B</title><enclosure url=\"http://127.0.0.1/b.torrent\" length=\"5\"/></item>\
                 </channel></rss>",
            ),
            "/login" => Reply::ok("<html><body>sign in</body></html>"),
            _ => Reply::status(404),
        })
        .await;
        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let changed = rss.changed.subscribe();
        let ok = rss.add_feed(&format!("{srv}/feed"), None).unwrap();
        let gone = rss
            .add_feed(&format!("{srv}/gone"), Some("Gone".into()))
            .unwrap();
        let login = rss.add_feed(&format!("{srv}/login"), None).unwrap();
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(rss.refresh_feed(&http, &ok).await.unwrap(), 2);
        assert_eq!(rss.refresh_feed(&http, &ok).await.unwrap(), 0);
        assert!(rss.refresh_feed(&http, &gone).await.is_err());
        assert!(rss.refresh_feed(&http, &login).await.is_err());
        assert!(changed.has_changed().unwrap());
        let feeds = rss.feeds();
        let by = |id: &str| feeds.iter().find(|f| f.id == id).unwrap().clone();
        assert_eq!(
            (by(&ok).name.as_str(), by(&ok).items, by(&ok).error),
            ("Local", 2, None)
        );
        assert!(by(&ok).last_unix.is_some());
        assert!(by(&gone).error.unwrap().contains("404"));
        assert_eq!(by(&gone).name, "Gone");
        assert_eq!(by(&gone).fails, 1);
        assert!(by(&login).error.unwrap().contains("web page"));
        let items = rss.items(Some(&ok));
        assert!(
            items
                .iter()
                .any(|i| i.link == "http://127.0.0.1/b.torrent" && i.size == Some(5))
        );
    }

    #[tokio::test]
    async fn a_refresh_that_panics_still_marks_its_feed() {
        let dir = tempfile::tempdir().unwrap();
        let rss = Rss::load(dir.path());
        let bad = rss.add_feed("https://example.org/bad", None).unwrap();
        let good = rss.add_feed("https://example.org/good", None).unwrap();
        let bad2 = bad.clone();
        let results = refresh_each(&rss, vec![bad.clone(), good.clone()], move |id| {
            let panics = id == bad2;
            async move {
                if panics {
                    panic!("broken feed");
                }
                Ok(3)
            }
        })
        .await;
        assert!(results[0].is_err());
        assert_eq!(*results[1].as_ref().unwrap(), 3);
        let feeds = rss.feeds();
        let marked = feeds.iter().find(|f| f.id == bad).unwrap();
        assert!(marked.error.as_deref().unwrap().contains("Internal error"));
        assert!(marked.last_unix.is_some());
        assert!(
            !rss.due(30, now_unix()).contains(&bad),
            "it waits its turn instead of being fetched again at once"
        );
    }

    #[test]
    fn links_become_sources() {
        assert!(matches!(
            source_of(" magnet:?xt=1"),
            Some(Source::Magnet(_))
        ));
        assert!(matches!(
            source_of("HTTPS://e/x.torrent"),
            Some(Source::Url(_))
        ));
        assert!(source_of("C:\\x.torrent").is_none());
        assert_eq!(
            host("https://user:pw@tracker.org:8080/rss?passkey=1"),
            "tracker.org:8080"
        );
    }
}
