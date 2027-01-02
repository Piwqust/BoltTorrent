//! The columns of the peers in Classic's pane: which show, in what order, and what a narrow pane does with those it
//! has no room for (issue #199). Their widths are with the other tables' of the pane (`ClassicLayout::pane_widths`).

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PeerColumn {
    Country,
    Addr,
    Provider,
    Client,
    Flags,
    Progress,
    Down,
    Up,
    Got,
    Sent,
    Relevance,
    Contribution,
    Files,
    Link,
}

impl PeerColumn {
    pub const ALL: [PeerColumn; 14] = [
        PeerColumn::Country,
        PeerColumn::Addr,
        PeerColumn::Provider,
        PeerColumn::Client,
        PeerColumn::Flags,
        PeerColumn::Progress,
        PeerColumn::Down,
        PeerColumn::Up,
        PeerColumn::Got,
        PeerColumn::Sent,
        PeerColumn::Relevance,
        PeerColumn::Contribution,
        PeerColumn::Files,
        PeerColumn::Link,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Country => L("Country", "Страна"),
            Self::Addr => L("Address", "Адрес"),
            Self::Provider => L("Provider", "Провайдер"),
            Self::Client => L("Client", "Клиент"),
            Self::Flags => L("Flags", "Флаги"),
            Self::Progress => L("Progress", "Прогресс"),
            Self::Down => L("Down", "Приём"),
            Self::Up => L("Up", "Отдача"),
            Self::Got => L("Got", "Скачано"),
            Self::Sent => L("Sent", "Отдано"),
            Self::Relevance => L("Relevance", "Нужность"),
            Self::Contribution => L("Contribution", "Наш вклад"),
            Self::Files => L("Files", "Файлы"),
            Self::Link => L("Link", "Связь"),
        }
    }

    /// Its name among the widths of the pane.
    pub fn width_key(self) -> &'static str {
        match self {
            Self::Country => "peers-country",
            Self::Addr => "peers-address",
            Self::Provider => "peers-provider",
            Self::Client => "peers-client",
            Self::Flags => "peers-flags",
            Self::Progress => "peers-progress",
            Self::Down => "peers-down",
            Self::Up => "peers-up",
            Self::Got => "peers-got",
            Self::Sent => "peers-sent",
            Self::Relevance => "peers-relevance",
            Self::Contribution => "peers-contribution",
            Self::Files => "peers-files",
            Self::Link => "peers-link",
        }
    }

    /// As wide as it is by itself, at 100 % text. The client has what is left.
    pub fn usual_width(self) -> f32 {
        match self {
            Self::Country => 52.,
            Self::Addr => 168.,
            Self::Client => 0.,
            Self::Flags => 104.,
            Self::Progress => 120.,
            Self::Down | Self::Up | Self::Got | Self::Sent => 78.,
            Self::Relevance => 74.,
            Self::Contribution => 84.,
            Self::Provider | Self::Files => 150.,
            Self::Link => 64.,
        }
    }

    /// The least it is dragged to: a figure is never cut, it would read as another one.
    pub fn least_width(self) -> f32 {
        match self {
            Self::Progress => 76.,
            _ if self.right() => 68.,
            _ => ClassicLayout::PANE_COL_MIN,
        }
    }

    /// Figures stand at the right.
    pub fn right(self) -> bool {
        matches!(
            self,
            Self::Down | Self::Up | Self::Got | Self::Sent | Self::Relevance | Self::Contribution
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct PeerTable {
    /// Every column once, in the user's order.
    pub columns: Vec<PeerColumn>,
    pub hidden: Vec<PeerColumn>,
    /// Columns without room stay and the table scrolls sideways, as `ClassicLayout::wide`.
    pub wide: bool,
}

impl Default for PeerTable {
    fn default() -> Self {
        Self { columns: PeerColumn::ALL.to_vec(), hidden: Vec::new(), wide: false }
    }
}

impl From<Value> for PeerTable {
    fn from(v: Value) -> Self {
        let m = object(v);
        let mut t = Self::default();
        pick_list(&m, "columns", &mut t.columns);
        pick_list(&m, "hidden", &mut t.hidden);
        pick(&m, "wide", &mut t.wide);
        complete(&mut t.columns, &PeerColumn::ALL);
        dedup(&mut t.hidden);
        t.hidden.retain(|c| *c != PeerColumn::Addr);
        t
    }
}

impl PeerTable {
    /// The columns the user keeps, in order.
    pub fn shown(&self) -> Vec<PeerColumn> {
        self.columns.iter().copied().filter(|c| !self.hidden.contains(c)).collect()
    }

    /// What the user puts in place does not go again for want of room: the table scrolls from then on, until it is
    /// told otherwise.
    pub fn move_column(&mut self, c: PeerColumn, target: PeerColumn, after: bool) {
        let was = self.columns.clone();
        move_in(&mut self.columns, c, Some(target), after);
        self.wide |= was != self.columns;
    }

    /// The address stays: a peer is known by it.
    pub fn toggle_column(&mut self, c: PeerColumn) {
        if c != PeerColumn::Addr {
            toggle(&mut self.hidden, c);
            self.wide |= !self.hidden.contains(&c);
        }
    }
}
