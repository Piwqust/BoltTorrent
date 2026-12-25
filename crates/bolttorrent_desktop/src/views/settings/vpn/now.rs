//! What is so now with the VPN, in words: one sentence that answers whether the usual address is hidden, and under it
//! what peers see. Known, never supposed: that others don't see the usual address is said when both addresses were
//! asked and differ. With two ways, one for the downloads and one for Air, each has a line of its own, and the worse
//! of the two gives the sentence.

use crate::{
    api::{EngineSettings, Hides, Link, Snapshot, VpnView, VpnWay, WayState},
    i18n::{L, Lf},
    present::engine_text,
};

/// How a VPN is, from the best to the worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum How {
    /// None is used.
    Straight,
    Works,
    Connects,
    /// It is gone, and the torrents wait.
    Lost,
    /// It is on and hides nothing: the only one that others can see.
    Open,
}

impl How {
    pub fn of(w: &VpnWay) -> Self {
        match (&w.state, w.hides) {
            (WayState::On, Hides::No | Hides::Past) => Self::Open,
            (WayState::On, _) => Self::Works,
            (WayState::Lost(_) | WayState::Gone | WayState::Off, _) => Self::Lost,
            _ => Self::Connects,
        }
    }
}

/// Whom a way carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Who {
    /// Everything the window speaks of.
    All,
    Downloads,
    /// What is seeded in Air.
    Seeds,
}

/// A line under the sentence. `of`: whom it is about, where there are two.
pub(super) struct Line {
    pub of: Option<&'static str>,
    pub text: String,
}

/// What the torrents go through now.
pub(super) struct Now {
    pub icon: &'static str,
    pub how: How,
    /// Which sentence it is, for the tests.
    pub key: &'static str,
    pub title: String,
    pub lines: Vec<Line>,
    /// Air's torrents have no way at all.
    pub held: Option<String>,
    /// The ways in use and whom each carries: one or two.
    pub ways: Vec<(Who, VpnWay)>,
}

/// What others see behind a way, or why nobody sees anything.
fn says(w: &VpnWay) -> String {
    let name = &w.name;
    match (&w.state, w.hides, &w.seen) {
        (WayState::On, Hides::Past, _) => Lf!(
            "{name} lets torrents past the VPN. Find the rule about torrents (BitTorrent) in its routing and turn it off",
            "{name} пускает торренты мимо VPN. Найдите в\u{a0}его маршрутизации правило про торренты (BitTorrent) и\u{a0}выключите его",
        ),
        (WayState::On, Hides::No, seen) => Lf!(
            "Peers see {ip}, the same address as without the VPN. Check which server is chosen in it",
            "Пиры видят {ip}, тот же адрес, что и\u{a0}без VPN. Проверьте, какой сервер в\u{a0}нём выбран",
            ip = seen.map(|ip| ip.to_string()).unwrap_or_default(),
        ),
        (WayState::On, Hides::Yes, Some(ip)) => {
            Lf!("Peers see {ip}, not your usual address", "Пиры видят {ip}, а\u{a0}не ваш обычный адрес")
        }
        (WayState::On, _, Some(ip)) => Lf!("Peers see {ip}", "Пиры видят {ip}"),
        (WayState::On, _, None) if w.asked => {
            L("Nobody could tell which address peers see", "Какой адрес видят пиры, узнать не удалось").to_owned()
        }
        (WayState::On, _, None) => L("Asking which address peers see…", "Узнаём, какой адрес видят пиры…").to_owned(),
        (WayState::Gone, ..) => L(
            "It is not in the list any more. Choose another below. Nothing has gone around the VPN",
            "Его больше нет в\u{a0}списке. Выберите другой ниже. В\u{a0}обход VPN ничего не ушло",
        )
        .to_owned(),
        (WayState::Lost(_) | WayState::Off, ..) => {
            let why = match &w.state {
                WayState::Lost(why) if !why.is_empty() => {
                    format!("{name}{}{}", crate::i18n::colon(), crate::present::after_colon(&engine_text(why)))
                }
                _ => Lf!("{name} is off", "{name} выключен"),
            };
            let kept = L("Nothing has gone around the VPN", "В\u{a0}обход VPN ничего не ушло");
            format!("{why}{} {kept}", crate::i18n::stop().trim_end())
        }
        (WayState::Connecting | WayState::Ready, ..) => {
            L("The torrents wait until it answers", "Торренты ждут, пока он ответит").to_owned()
        }
    }
}

/// The sentence for what `w` carries.
fn title(w: &VpnWay, who: Who) -> String {
    let name = &w.name;
    match (How::of(w), who) {
        (How::Works, Who::Seeds) if w.hides == Hides::Yes => {
            L("Your address is hidden for your seeds", "В\u{a0}раздачах ваш адрес скрыт").to_owned()
        }
        (How::Works, _) if w.hides == Hides::Yes => L("Your address is hidden", "Ваш адрес скрыт").to_owned(),
        (How::Works | How::Straight, Who::Seeds) => Lf!("Your seeds go through {name}", "Ваши раздачи идут через {name}"),
        (How::Works | How::Straight, _) => Lf!("Torrents go through {name}", "Торренты идут через {name}"),
        (How::Open, _) if w.hides == Hides::Past => {
            L("Peers see your usual address", "Пиры видят ваш обычный адрес").to_owned()
        }
        (How::Open, _) => Lf!("{name} doesn't hide your address", "{name} не скрывает ваш адрес"),
        (How::Connects, _) => Lf!("Connecting to {name}…", "Подключаемся к\u{a0}{name}…"),
        (How::Lost, who) => match (w.state == WayState::Gone, who) {
            (true, Who::All) => L("The VPN was removed, the torrents wait", "VPN удалён, торренты ждут"),
            (true, Who::Downloads) => L("The VPN was removed, your downloads wait", "VPN удалён, ваши загрузки ждут"),
            (true, Who::Seeds) => L("The VPN was removed, your seeds wait", "VPN удалён, ваши раздачи ждут"),
            (false, Who::All) => L("The VPN is gone, the torrents wait", "VPN пропал, торренты ждут"),
            (false, Who::Downloads) => L("The VPN is gone, your downloads wait", "VPN пропал, ваши загрузки ждут"),
            (false, Who::Seeds) => L("The VPN is gone, your seeds wait", "VPN пропал, ваши раздачи ждут"),
        }
        .to_owned(),
    }
}

fn key(w: &VpnWay, who: Who) -> &'static str {
    match (How::of(w), w.hides) {
        (How::Works, _) if who == Who::Seeds => "seeds",
        (How::Works, Hides::Yes) => "hidden",
        (How::Works | How::Straight, _) if w.seen.is_some() => "seen",
        (How::Works | How::Straight, _) if w.asked => "unsaid",
        (How::Works | How::Straight, _) => "asking",
        (How::Open, Hides::Past) => "past",
        (How::Open, _) => "same",
        (How::Lost, _) if w.state == WayState::Gone => "gone",
        (How::Lost, _) => "lost",
        (How::Connects, _) => "connects",
    }
}

/// Where the downloads go while only Air has a VPN.
fn downloads_straight(view: &VpnView, s: &EngineSettings) -> String {
    if s.intake_proxy.is_some() {
        return L("Through the proxy of the Privacy page", "Через прокси со страницы «Приватность»").to_owned();
    }
    if let Some(name) = &view.system {
        return Lf!("Through {name}, as everything on this computer", "Через {name}, как и\u{a0}всё на этом компьютере");
    }
    match (&view.direct, &view.plain) {
        (Some(ip), Some(name)) => Lf!("Over {name}: peers see {ip}", "Через {name}: пиры видят {ip}"),
        (None, Some(name)) => Lf!("Over {name}, past the VPN", "Через {name}, мимо VPN"),
        (Some(ip), None) => Lf!("As usual: peers see {ip}", "Как обычно: пиры видят {ip}"),
        (None, None) => L("As usual, past the VPN", "Как обычно, мимо VPN").to_owned(),
    }
}

/// No VPN is chosen: that is no trouble, and still it is said.
fn straight(view: &VpnView, s: &EngineSettings) -> (String, String) {
    if s.intake_proxy.is_some() {
        return (
            L("Torrents go through a proxy", "Торренты идут через прокси").to_owned(),
            L("It is set on the Privacy page", "Он задан на странице «Приватность»").to_owned(),
        );
    }
    if let Some(name) = &view.system {
        return (
            Lf!("Torrents go through {name}", "Торренты идут через {name}"),
            L(
                "As everything on this computer does. When it goes off, they go straight. Choose it below, and they will wait instead",
                "Как и\u{a0}всё на этом компьютере. Если он выключится, они пойдут напрямую. Выберите его ниже, и\u{a0}тогда они будут ждать",
            )
            .to_owned(),
        );
    }
    let text = match (&view.direct, &view.plain) {
        (Some(ip), Some(name)) => {
            Lf!("Torrents go past any VPN, over {name}. Peers see {ip}", "Торренты идут мимо VPN, через {name}. Пиры видят {ip}")
        }
        (None, Some(name)) => Lf!("Torrents go past any VPN, over {name}", "Торренты идут мимо VPN, через {name}"),
        (Some(ip), None) => Lf!("Torrents go straight, and peers see {ip}", "Торренты идут напрямую, и\u{a0}пиры видят {ip}"),
        (None, None) => {
            L("Torrents go straight, and peers see where from", "Торренты идут напрямую, и\u{a0}пиры видят, откуда").to_owned()
        }
    };
    (L("Your address is not hidden", "Ваш адрес не скрыт").to_owned(), text)
}

impl Now {
    /// `air`: the window speaks of Air; `waiting`: how many torrents are in it.
    pub fn of(view: &VpnView, s: &EngineSettings, snap: &Snapshot, air: bool, waiting: usize) -> Self {
        let downloads = view.ways.iter().find(|w| w.downloads).cloned();
        let mut seeds = view.ways.iter().find(|w| air && w.air).cloned();
        // Another VPN has the name of Air's: it waits for an answer, however well that one works.
        if let (Some(w), Some(_), Link::Waiting { reason, .. }) = (&mut seeds, &snap.air_question, &snap.link) {
            w.state = WayState::Lost(reason.clone());
        }
        let held = (air && seeds.is_none() && waiting > 0 && !snap.link.is_up())
            .then(|| Lf!("Your seeds in Air wait for a VPN: {waiting}", "Ваши раздачи в\u{a0}Эфире ждут VPN: {waiting}"));
        let alike = |a: &VpnWay, b: &VpnWay| a.id == b.id && a.state == b.state;
        let ways = match (downloads, seeds) {
            (Some(d), Some(a)) if !alike(&d, &a) => vec![(Who::Downloads, d), (Who::Seeds, a)],
            // Air waits for a VPN of its own, and that is told apart.
            (Some(d), None) if held.is_some() => vec![(Who::Downloads, d)],
            (Some(d), _) => vec![(Who::All, d)],
            (None, Some(a)) => vec![(Who::Seeds, a)],
            (None, None) => {
                let (title, text) = straight(view, s);
                let lines = vec![Line { of: None, text }];
                return Self { icon: "globe", how: How::Straight, key: "straight", title, lines, held, ways: Vec::new() };
            }
        };
        let (who, worst) = ways.iter().rev().max_by_key(|(_, w)| How::of(w)).expect("one is in use");
        let how = How::of(worst);
        let title = match &ways[..] {
            [(_, a), (_, b)] if how == How::Works => {
                if a.hides == Hides::Yes && b.hides == Hides::Yes {
                    L("Your address is hidden", "Ваш адрес скрыт").to_owned()
                } else {
                    Lf!("Torrents go through {a} and {b}", "Торренты идут через {a} и\u{a0}{b}", a = a.name, b = b.name)
                }
            }
            _ => title(worst, *who),
        };
        let label = |who| match who {
            Who::Downloads => L("Downloads", "Загрузки"),
            _ => L("Your seeds", "Ваши раздачи"),
        };
        let lines = match &ways[..] {
            [(Who::Seeds, a)] => vec![
                Line { of: Some(label(Who::Seeds)), text: says(a) },
                Line { of: Some(label(Who::Downloads)), text: downloads_straight(view, s) },
            ],
            [(_, w)] => vec![Line { of: None, text: says(w) }],
            both => both.iter().map(|(who, w)| Line { of: Some(label(*who)), text: says(w) }).collect(),
        };
        let icon = match how {
            How::Straight => "globe",
            How::Works => "shield-check",
            How::Connects => "shield-half",
            How::Lost => "shield-x",
            How::Open => "triangle-alert",
        };
        Self { icon, how, key: key(worst, *who), title, lines, held, ways }
    }

    /// The way the page is about: the downloads', or Air's alone.
    pub fn way(&self) -> Option<&VpnWay> {
        self.ways.first().map(|(_, w)| w)
    }
}
