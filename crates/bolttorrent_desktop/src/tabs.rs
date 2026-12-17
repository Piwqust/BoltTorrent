//! The title bar's tabs as the user arranged them: their order, the names they gave them, the
//! two networks as one list (out of the box) or a tab each, Statistics hidden. Part of the
//! layout (`Layout::tabs`, in `window.json` under `"layout"."tabs"`), so «Вернуть как было»
//! resets it with the rest. While seeding through a VPN is off (`AppModel::air_on`) there is
//! one network, so one list whatever is kept here.
//!
//! The order holds the three tabs that always exist (Air, Intake, Statistics). Merged, Air and
//! Intake show as one tab, `All`, in the place of the first of them; hidden, Statistics keeps
//! its place for when it comes back. Moves work on the tabs as the bar shows them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{api::Kind, i18n::L};

/// A tab of the title bar (and a network item of Classic's sidebar).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabId {
    Air,
    Intake,
    Stats,
    /// Air and Intake in one list, when merged.
    All,
}

impl TabId {
    /// The tabs every arrangement has, in the order out of the box.
    pub const BASE: [TabId; 3] = [TabId::Air, TabId::Intake, TabId::Stats];

    /// The name the tab has until the user gives it another.
    pub fn default_name(self) -> &'static str {
        match self {
            TabId::Air => L("Air", "Эфир"),
            TabId::Intake => L("Downloads", "Загрузки"),
            TabId::Stats => L("Stats", "Статистика"),
            TabId::All => L("Torrents", "Торренты"),
        }
    }

    /// The network a list tab shows; none for Statistics and the merged tab.
    pub fn kind(self) -> Option<Kind> {
        match self {
            TabId::Air => Some(Kind::Air),
            TabId::Intake => Some(Kind::Intake),
            _ => None,
        }
    }

    pub fn of(kind: Kind) -> TabId {
        match kind {
            Kind::Air => TabId::Air,
            Kind::Intake => TabId::Intake,
        }
    }

    /// The icon of the tab (its key in `crate::icons`).
    pub fn icon(self) -> &'static str {
        match self {
            TabId::Air => "radio-tower",
            TabId::Intake => "inbox",
            TabId::Stats => "chart-column",
            TabId::All => "arrow-up-down",
        }
    }
}

/// The longest name a tab takes, in characters.
pub const NAME_MAX: usize = 28;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct Tabs {
    /// Air, Intake and Statistics, each once, in the bar's order.
    pub order: Vec<TabId>,
    /// The names the user gave; a tab missing here has its own.
    pub names: BTreeMap<TabId, String>,
    /// Air and Intake show as one tab with both lists: the way it is until the user splits
    /// them. Kept under a key of its own: up to 2.2.0 `"merged"` was false in every file,
    /// chosen or not, so it says nothing about what the user wants.
    #[serde(rename = "one_list")]
    pub merged: bool,
    /// Statistics has no tab (Ctrl+3, the palette and the menus still open it).
    pub stats_hidden: bool,
}

impl Default for Tabs {
    fn default() -> Self {
        Tabs {
            order: TabId::BASE.to_vec(),
            names: BTreeMap::new(),
            merged: true,
            stats_hidden: false,
        }
    }
}

impl From<Value> for Tabs {
    fn from(v: Value) -> Self {
        let mut t = Tabs::default();
        let Value::Object(m) = v else { return t };
        if let Some(Value::Array(a)) = m.get("order") {
            t.order = a
                .iter()
                .filter_map(|v| TabId::deserialize(v).ok())
                .collect();
        }
        if let Some(Value::Object(n)) = m.get("names") {
            for (k, v) in n {
                if let (Ok(id), Some(name)) =
                    (TabId::deserialize(Value::String(k.clone())), v.as_str())
                {
                    t.names.insert(id, name.to_owned());
                }
            }
        }
        if let Some(b) = m.get("one_list").and_then(Value::as_bool) {
            t.merged = b;
        }
        if let Some(b) = m.get("stats_hidden").and_then(Value::as_bool) {
            t.stats_hidden = b;
        }
        t.normalized()
    }
}

impl Tabs {
    /// Every base tab once, in a known order; names trimmed, the empty and the too long cut.
    pub fn normalized(mut self) -> Self {
        let mut seen = Vec::new();
        self.order.retain(|t| {
            TabId::BASE.contains(t) && !seen.contains(t) && {
                seen.push(*t);
                true
            }
        });
        for t in TabId::BASE {
            if !self.order.contains(&t) {
                self.order.push(t);
            }
        }
        let names = std::mem::take(&mut self.names);
        for (id, name) in names {
            self.set_name(id, &name);
        }
        self
    }

    /// The tab's name: the user's, or its own.
    pub fn name(&self, t: TabId) -> String {
        self.names
            .get(&t)
            .cloned()
            .unwrap_or_else(|| t.default_name().to_owned())
    }

    /// Whether the user renamed the tab.
    pub fn renamed(&self, t: TabId) -> bool {
        self.names.contains_key(&t)
    }

    /// Gives the tab a name; an empty one, or its own, gives it back its own.
    pub fn set_name(&mut self, t: TabId, name: &str) {
        let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
        let name: String = name.chars().take(NAME_MAX).collect();
        if name.is_empty() || name == t.default_name() {
            self.names.remove(&t);
        } else {
            self.names.insert(t, name);
        }
    }

    /// The tabs as the bar shows them, in order.
    pub fn shown(&self) -> Vec<TabId> {
        let mut out = Vec::new();
        for &t in &self.order {
            match t {
                TabId::Air | TabId::Intake if self.merged => {
                    if !out.contains(&TabId::All) {
                        out.push(TabId::All);
                    }
                }
                TabId::Stats if self.stats_hidden => {}
                t => out.push(t),
            }
        }
        out
    }

    /// The tab that shows `t` in the bar: the merged one for Air and Intake when merged; none
    /// for a hidden Statistics.
    pub fn shown_as(&self, t: TabId) -> Option<TabId> {
        let t = match t {
            TabId::Air | TabId::Intake if self.merged => TabId::All,
            TabId::All if !self.merged => return None,
            t => t,
        };
        self.shown().contains(&t).then_some(t)
    }

    /// The order back from the tabs as shown: the merged tab stands for Air and Intake in
    /// their order; a hidden Statistics keeps its place.
    fn set_shown(&mut self, shown: &[TabId]) {
        let kinds: Vec<TabId> = self
            .order
            .iter()
            .copied()
            .filter(|t| matches!(t, TabId::Air | TabId::Intake))
            .collect();
        let stats_at = self.order.iter().position(|t| *t == TabId::Stats);
        let mut order = Vec::new();
        for &t in shown {
            match t {
                TabId::All => order.extend(kinds.iter().copied()),
                t => order.push(t),
            }
        }
        if !order.contains(&TabId::Stats) {
            let at = stats_at.unwrap_or(order.len()).min(order.len());
            order.insert(at, TabId::Stats);
        }
        self.order = order;
        *self = std::mem::take(self).normalized();
    }

    /// Moves a shown tab one place left or right.
    pub fn step(&mut self, t: TabId, left: bool) {
        let mut shown = self.shown();
        let Some(i) = shown.iter().position(|x| *x == t) else {
            return;
        };
        let j = if left {
            i.checked_sub(1)
        } else {
            (i + 1 < shown.len()).then_some(i + 1)
        };
        if let Some(j) = j {
            shown.swap(i, j);
            self.set_shown(&shown);
        }
    }

    /// Moves a shown tab before (`after == false`) or after `target`.
    pub fn move_to(&mut self, t: TabId, target: TabId, after: bool) {
        if t == target {
            return;
        }
        let mut shown = self.shown();
        if !shown.contains(&t) || !shown.contains(&target) {
            return;
        }
        shown.retain(|x| *x != t);
        let i = shown
            .iter()
            .position(|x| *x == target)
            .unwrap_or(shown.len());
        shown.insert(if after { i + 1 } else { i }, t);
        self.set_shown(&shown);
    }

    /// Where a shown tab stands, from 0.
    pub fn index(&self, t: TabId) -> Option<usize> {
        self.shown().iter().position(|x| *x == t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_is_one_list_and_statistics() {
        let t = Tabs::default();
        assert_eq!(t.shown(), vec![TabId::All, TabId::Stats]);
        assert_eq!(t.name(TabId::Air), TabId::Air.default_name());
        assert_eq!(split().shown(), vec![TabId::Air, TabId::Intake, TabId::Stats]);
    }

    /// The two networks in tabs of their own.
    fn split() -> Tabs {
        Tabs {
            merged: false,
            ..Tabs::default()
        }
    }

    #[test]
    fn a_file_from_before_the_one_list_gets_it() {
        let t: Tabs = serde_json::from_str(r#"{"order":["air","intake","stats"],"merged":false}"#)
            .unwrap();
        assert!(t.merged);
        let t: Tabs = serde_json::from_str(r#"{"one_list":false}"#).unwrap();
        assert!(!t.merged);
    }

    #[test]
    fn junk_and_doubles_read_as_a_whole_order() {
        let t: Tabs = serde_json::from_str(
            r#"{"order":["stats","stats","all","nope","intake"],"names":{"air":"  Раздача  ","bad":"x"},"one_list":"yes"}"#,
        )
        .unwrap();
        assert_eq!(t.order, vec![TabId::Stats, TabId::Intake, TabId::Air]);
        assert_eq!(t.name(TabId::Air), "Раздача");
        assert!(t.merged);
    }

    #[test]
    fn reads_what_it_writes() {
        let mut t = Tabs::default();
        t.set_name(TabId::Intake, "Загрузки");
        t.merged = false;
        t.stats_hidden = true;
        t.step(TabId::Air, false);
        let back: Tabs = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(back, t);
    }

    #[test]
    fn a_name_of_its_own_or_none_is_no_name() {
        let mut t = Tabs::default();
        t.set_name(TabId::Air, "  ");
        assert!(!t.renamed(TabId::Air));
        t.set_name(TabId::Air, TabId::Air.default_name());
        assert!(!t.renamed(TabId::Air));
        t.set_name(TabId::Air, &"x".repeat(100));
        assert_eq!(t.name(TabId::Air).chars().count(), NAME_MAX);
    }

    #[test]
    fn merged_tabs_show_as_one_where_the_first_was() {
        let mut t = Tabs {
            order: vec![TabId::Stats, TabId::Intake, TabId::Air],
            ..Tabs::default()
        };
        t.merged = true;
        assert_eq!(t.shown(), vec![TabId::Stats, TabId::All]);
        assert_eq!(t.shown_as(TabId::Air), Some(TabId::All));
        // Moving the merged tab moves both lists, in their order.
        t.step(TabId::All, true);
        assert_eq!(t.order, vec![TabId::Intake, TabId::Air, TabId::Stats]);
        t.merged = false;
        assert_eq!(t.shown(), vec![TabId::Intake, TabId::Air, TabId::Stats]);
        assert_eq!(t.shown_as(TabId::All), None);
    }

    #[test]
    fn a_hidden_statistics_keeps_its_place() {
        let mut t = Tabs {
            stats_hidden: true,
            ..split()
        };
        assert_eq!(t.shown(), vec![TabId::Air, TabId::Intake]);
        assert_eq!(t.shown_as(TabId::Stats), None);
        t.step(TabId::Intake, true);
        assert_eq!(t.order, vec![TabId::Intake, TabId::Air, TabId::Stats]);
        t.stats_hidden = false;
        assert_eq!(t.index(TabId::Stats), Some(2));
    }

    #[test]
    fn tabs_move_before_or_after_another() {
        let mut t = split();
        t.move_to(TabId::Stats, TabId::Air, false);
        assert_eq!(t.shown(), vec![TabId::Stats, TabId::Air, TabId::Intake]);
        t.move_to(TabId::Stats, TabId::Intake, true);
        assert_eq!(t.shown(), vec![TabId::Air, TabId::Intake, TabId::Stats]);
        t.step(TabId::Air, true);
        assert_eq!(t.shown(), vec![TabId::Air, TabId::Intake, TabId::Stats]);
        t.step(TabId::Stats, false);
        assert_eq!(t.shown(), vec![TabId::Air, TabId::Intake, TabId::Stats]);
    }
}
