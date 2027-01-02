//! The peers of both looks' tables: by what they go, and the lines of them in sight.

use std::{
    cmp::Ordering,
    net::{IpAddr, SocketAddr},
};

use gpui_kit::{
    AnyElement, App, Context, Div, Focusable as _, InteractiveElement as _, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use crate::{
    api::PeerDetail,
    format::duration,
    i18n::{L, Lf},
    layout::PeerColumn,
    theme::Palette,
    views::list::viewport::{Lines, line_key},
};

use super::{DetailsView, peers_picked::Peers, pick_list::PickList as _, ui};

/// Fewer than these are read faster than a word is typed.
const FIND_FROM: usize = 10;

/// The letters a peer's flags are written with (`peer_extra::flags_legend`).
const FLAGS: &str = "DdUuK?IEHXLP";

/// What is looked for among the peers (issue #175): every word has to be in the address, the host's
/// name, the client or the provider, or be the country. A letter alone is a flag, as the table writes them.
#[derive(Default)]
pub struct Ask(Vec<String>);

impl Ask {
    pub fn of(text: &str) -> Self {
        let word = |w: &str| if FLAGS.contains(w) { w.to_owned() } else { w.to_lowercase() };
        Self(text.split_whitespace().map(word).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn finds(&self, x: &PeerDetail) -> bool {
        let has = |text: Option<&str>, word: &str| text.is_some_and(|t| t.to_lowercase().contains(word));
        self.0.iter().all(|word| {
            if word.chars().count() == 1 && FLAGS.contains(word.as_str()) {
                return x.flags.split(' ').any(|flag| flag == word);
            }
            has(Some(&x.addr), word)
                || has(x.host.as_deref(), word)
                || has(x.client.as_deref(), word)
                || has(x.provider.as_deref(), word)
                || x.country.as_ref().is_some_and(|c| c.eq_ignore_ascii_case(word))
        })
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeerSort {
    Addr,
    Client,
    Progress,
    Down,
    Up,
    Got,
    Sent,
    Country,
    Provider,
    Flags,
    Relevance,
    Contribution,
    Files,
}

impl PeerSort {
    /// What the table goes by after a press on the heading of `c`.
    pub(super) fn of(c: PeerColumn) -> Option<Self> {
        Some(match c {
            PeerColumn::Addr => Self::Addr,
            PeerColumn::Client => Self::Client,
            PeerColumn::Progress => Self::Progress,
            PeerColumn::Down => Self::Down,
            PeerColumn::Up => Self::Up,
            PeerColumn::Got => Self::Got,
            PeerColumn::Sent => Self::Sent,
            PeerColumn::Country => Self::Country,
            PeerColumn::Provider => Self::Provider,
            PeerColumn::Flags => Self::Flags,
            PeerColumn::Relevance => Self::Relevance,
            PeerColumn::Contribution => Self::Contribution,
            PeerColumn::Files => Self::Files,
            PeerColumn::Link => return None,
        })
    }
}

/// An address as the table goes by it (issue #169): IPv4 by number, then IPv6, then what is no IP address
/// (I2P) by its letters.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Ip(IpAddr, u16),
    Name(String),
}

impl Place {
    fn of(addr: &str) -> Self {
        match addr.parse::<SocketAddr>() {
            Ok(a) => Self::Ip(a.ip().to_canonical(), a.port()),
            Err(_) => Self::Name(addr.to_lowercase()),
        }
    }
}

/// The peers in the table's order: the chosen column, biggest first for numbers; `back` turns
/// it round. A value the peer has not told is last either way.
pub fn sorted<'a>(
    rows: impl IntoIterator<Item = &'a PeerDetail>,
    key: PeerSort,
    back: bool,
    all: bool,
) -> Vec<&'a PeerDetail> {
    fn order<T>(
        a: &Option<T>,
        b: &Option<T>,
        back: bool,
        cmp: impl Fn(&T, &T) -> Ordering,
    ) -> Ordering {
        match (a, b) {
            (Some(a), Some(b)) if back => cmp(b, a),
            (Some(a), Some(b)) => cmp(a, b),
            (a, b) => b.is_some().cmp(&a.is_some()),
        }
    }
    let shown = rows.into_iter().filter(|p| all || p.state == "live");
    let text = |p: &PeerDetail| -> Option<String> {
        match key {
            PeerSort::Client => Some(p.client.as_deref().unwrap_or("").to_lowercase()),
            PeerSort::Country => p.country.clone(),
            PeerSort::Provider => p.provider.as_ref().map(|x| x.to_lowercase()),
            PeerSort::Flags => Some(p.flags.clone()),
            _ => Some(p.files.join(", ").to_lowercase()),
        }
    };
    let num = |p: &PeerDetail| -> Option<f64> {
        match key {
            PeerSort::Progress => p.progress.map(f64::from),
            PeerSort::Down => Some(p.down_bps as f64),
            PeerSort::Up => Some(p.up_bps as f64),
            PeerSort::Got => Some(p.downloaded_bytes as f64),
            PeerSort::Sent => Some(p.uploaded_bytes as f64),
            PeerSort::Relevance => p.relevance.map(f64::from),
            _ => Some(f64::from(p.contribution)),
        }
    };
    match key {
        PeerSort::Addr => {
            // Read once each: hundreds of them are sorted every second.
            let mut v: Vec<_> = shown.map(|p| (Some(Place::of(&p.addr)), p)).collect();
            v.sort_by(|a, b| order(&a.0, &b.0, back, Place::cmp));
            v.into_iter().map(|x| x.1).collect()
        }
        PeerSort::Client
        | PeerSort::Country
        | PeerSort::Provider
        | PeerSort::Flags
        | PeerSort::Files => {
            let mut v: Vec<_> = shown.map(|p| (text(p), p)).collect();
            v.sort_by(|a, b| order(&a.0, &b.0, back, String::cmp));
            v.into_iter().map(|x| x.1).collect()
        }
        _ => {
            let mut v: Vec<_> = shown.map(|p| (num(p), p)).collect();
            v.sort_by(|a, b| order(&a.0, &b.0, back, |a, b| b.total_cmp(a)));
            v.into_iter().map(|x| x.1).collect()
        }
    }
}

/// Of a peer that dropped off and is called back (issue #51): when. `short`: where there is little
/// room, for the number is what must stay.
pub(super) fn call_words(x: &PeerDetail, short: bool) -> Option<String> {
    let wait = duration(x.reconnect_in?.into());
    Some(if short {
        Lf!("again in {wait}", "снова через {wait}")
    } else {
        Lf!("Reconnecting in {wait}", "Подключится снова через {wait}")
    })
}

impl DetailsView {
    /// A click on a column's heading: the table goes by it, a second one turns it round.
    pub(super) fn sort_peers(&mut self, key: PeerSort, on: bool, cx: &mut Context<Self>) {
        self.peer_back = on && !self.peer_back;
        self.peer_sort = key;
        cx.notify();
    }

    /// What the Peers tab looks for now.
    pub(super) fn peers_ask(&self, cx: &App) -> Ask {
        self.inputs.as_ref().map(|i| Ask::of(&i.peers_q.read(cx).value())).unwrap_or_default()
    }

    /// The box to find a peer with; None where there are few and nothing is typed. Draw it before the
    /// peers are read: another torrent's begins empty.
    pub(super) fn peers_find(&mut self, window: &mut Window, p: &Palette, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        self.ensure_inputs(window, cx);
        let q = self.inputs.as_ref()?.peers_q.clone();
        if std::mem::take(&mut self.clear_peers_q) {
            q.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        let focused = q.focus_handle(cx).is_focused(window);
        let known = self.peers.as_ref().map_or(0, Vec::len);
        let shows = focused || known >= FIND_FROM || !q.read(cx).value().is_empty();
        shows.then(|| {
            ui::input(&q, focused, p)
                .id("peers-find")
                .debug_selector(|| "peers-find".into())
                .tooltip(ui::tip(L(
                    "By address, client, country or provider. A letter alone is a flag: D finds those we download from",
                    "По адресу, клиенту, стране или провайдеру. Одна буква значит флаг: D найдёт тех, у кого мы качаем",
                )))
                // Esc is about what is typed here, not about the picked lines; then the list has the keys.
                .on_action(cx.listener(move |this, _: &crate::app::CloseTop, window, cx| {
                    if q.read(cx).value().is_empty() {
                        window.focus(&this.peers_focus, cx);
                    } else {
                        q.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }
                    cx.notify();
                }))
        })
    }

    /// A picked peer that is out of sight now is let go of: what is done next is done to those one sees.
    pub(super) fn let_go_of_hidden_peers(&mut self, cx: &mut Context<Self>) {
        if !self.extra.peers.lines.is_empty() {
            let order = Peers::order(self, cx);
            self.extra.peers.keep(&order);
        }
    }

    /// Nobody in the list is what was asked for; of those left out of it, how many are.
    pub(super) fn nobody_found(&self, ask: &Ask, p: &Palette, cx: &App) -> Div {
        let q = self.inputs.as_ref().map(|i| i.peers_q.read(cx).value().trim().to_owned()).unwrap_or_default();
        let more = self.peers.iter().flatten().filter(|x| ask.finds(x)).count();
        let text = if more == 0 {
            Lf!("No peer matches “{q}”.", "Пиров по запросу «{q}» нет.")
        } else {
            Lf!(
                "Nobody connected matches “{q}”. Among all known peers: {more}.",
                "На связи по запросу «{q}» никого нет. Среди всех известных: {more}.",
            )
        };
        ui::note(text, p).mt_0().debug_selector(|| "peers-nobody".into())
    }

    /// The rows of a peer table that are in sight, with the room of the others.
    pub(super) fn peer_list(
        &self,
        shown: &[&PeerDetail],
        guess: f32,
        window: &Window,
        cx: &mut Context<Self>,
        row: impl Fn(usize, PeerDetail, &mut Context<Self>) -> AnyElement,
    ) -> Div {
        let key = |i: usize| line_key(&shown[i].addr);
        self.lines_in_sight(&self.peer_lines, shown.len(), guess, key, window, cx, |i, cx| {
            row(i, shown[i].clone(), cx)
        })
    }

    /// Of `n` lines of a list those that are in sight, with the room of the others.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lines_in_sight(
        &self,
        lines: &Lines,
        n: usize,
        guess: f32,
        key: impl Fn(usize) -> u64,
        window: &Window,
        cx: &mut Context<Self>,
        row: impl Fn(usize, &mut Context<Self>) -> AnyElement,
    ) -> Div {
        let part = lines.part(&self.scroll, n, guess, &key, None, window);
        let drawn = part.range.clone().map(|i| (key(i), row(i, cx))).collect();
        lines.list(part, drawn, &self.scroll, cx.entity_id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(addr: &str, state: &str, up: u64) -> PeerDetail {
        PeerDetail {
            addr: addr.into(),
            conn_kind: Some("tcp".into()),
            state: state.into(),
            up_bps: up,
            ..Default::default()
        }
    }

    #[test]
    fn addresses_go_by_their_numbers() {
        let i2p = "abcd.b32.i2p";
        let order = [
            "10.0.0.2:6881", "10.0.0.10:80", "10.0.0.10:6881", "10.0.0.20:1", "100.1.1.1:1",
            "[2001:db8::9]:1", "[2001:db8::10]:1", i2p,
        ];
        let mut rows: Vec<PeerDetail> = order.iter().map(|a| peer(a, "live", 0)).collect();
        rows.sort_by(|a, b| a.addr.cmp(&b.addr));
        let by = |back| -> Vec<&str> {
            sorted(&rows, PeerSort::Addr, back, true).iter().map(|p| p.addr.as_str()).collect()
        };
        assert_eq!(by(false), order);
        let mut turned = order;
        turned.reverse();
        assert_eq!(by(true), turned);
        // An IPv4 address told as an IPv6 one stands among its own.
        assert_eq!(Place::of("[::ffff:10.0.0.2]:6881"), Place::of("10.0.0.2:6881"));
    }

    #[test]
    fn the_new_columns_sort_too() {
        let mut a = peer("1.1.1.1:1", "live", 0);
        a.relevance = Some(0.2);
        a.country = Some("SE".into());
        let mut b = peer("2.2.2.2:2", "live", 0);
        b.relevance = Some(0.9);
        b.country = Some("DE".into());
        a.provider = Some("telia".into());
        b.provider = Some("Hetzner".into());
        let c = peer("3.3.3.3:3", "live", 0);
        let rows = vec![a, b, c];
        let by =
            |k| -> Vec<&str> { sorted(&rows, k, false, true).iter().map(|p| p.addr.as_str()).collect() };
        assert_eq!(
            by(PeerSort::Relevance),
            ["2.2.2.2:2", "1.1.1.1:1", "3.3.3.3:3"]
        );
        // A peer without a country goes last.
        assert_eq!(
            by(PeerSort::Country),
            ["2.2.2.2:2", "1.1.1.1:1", "3.3.3.3:3"]
        );
        // Turned round, what is not known stays last.
        let back =
            |k| -> Vec<&str> { sorted(&rows, k, true, true).iter().map(|p| p.addr.as_str()).collect() };
        for key in [PeerSort::Relevance, PeerSort::Country, PeerSort::Provider] {
            assert_eq!(back(key), ["1.1.1.1:1", "2.2.2.2:2", "3.3.3.3:3"]);
        }
        assert_eq!(back(PeerSort::Addr)[0], "3.3.3.3:3");
    }

    #[test]
    fn a_peer_is_found_by_what_the_table_says_of_it() {
        let mut a = peer("93.184.216.34:51413", "live", 0);
        a.client = Some("qBittorrent 5.1.2".into());
        a.country = Some("DE".into());
        a.provider = Some("Hetzner Online GmbH".into());
        a.flags = "D U E".into();
        let mut b = peer("[2001:db8::9]:6881", "live", 0);
        b.client = Some("Deluge 2.1.1".into());
        b.host = Some("host-7.example.net".into());
        b.country = Some("SE".into());
        b.flags = "d K".into();
        let rows = [a, b];
        let found = |q: &str| -> Vec<usize> {
            let ask = Ask::of(q);
            (0..2).filter(|i| ask.finds(&rows[*i])).collect()
        };
        for (q, of) in [
            ("", vec![0, 1]),
            ("  ", vec![0, 1]),
            ("184.216", vec![0]),
            ("51413", vec![0]),
            ("2001:DB8", vec![1]),
            ("EXAMPLE", vec![1]),
            ("QBitTorrent", vec![0]),
            ("hetzner", vec![0]),
            ("se", vec![1]),
            // The country, and the beginning of a client's name.
            ("de", vec![0, 1]),
            ("D", vec![0]),
            ("d", vec![1]),
            ("K", vec![1]),
            ("X", vec![]),
            ("de qbit E", vec![0]),
            ("de qbit K", vec![]),
        ] {
            assert_eq!(found(q), of, "{q:?}");
        }
        assert!(Ask::of(" ").is_empty() && !Ask::of("x").is_empty());
    }

    #[test]
    fn a_peer_that_is_called_back_says_when() {
        let mut p = peer("1.1.1.1:1", "dead", 0);
        assert_eq!(call_words(&p, false), None);
        for (secs, en, ru) in [
            (40, "Reconnecting in 40\u{a0}s", "Подключится снова через 40\u{a0}с"),
            (300, "Reconnecting in 5\u{a0}min", "Подключится снова через 5\u{a0}мин"),
        ] {
            p.reconnect_in = Some(secs);
            let said = call_words(&p, false).unwrap();
            assert!(said == en || said == ru, "{said}");
            let number = said.rsplit(' ').next().unwrap();
            assert!(call_words(&p, true).unwrap().ends_with(number));
        }
    }

    #[test]
    fn the_fastest_come_first_and_dead_ones_hide() {
        let rows = vec![
            peer("1.1.1.1:1", "live", 10),
            peer("2.2.2.2:2", "live", 30),
            peer("3.3.3.3:3", "dead", 99),
        ];
        let v = sorted(&rows, PeerSort::Up, false, false);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].addr, "2.2.2.2:2");
        assert_eq!(sorted(&rows, PeerSort::Up, false, true)[0].addr, "3.3.3.3:3");
        assert_eq!(sorted(&rows, PeerSort::Addr, false, true)[0].addr, "1.1.1.1:1");
    }
}
