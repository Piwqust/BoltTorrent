//! The log of the column: what happened lately in this tab. The lines of one torrent are together, what
//! is said again and again is said once with how many times, and the words come before the name.

use super::*;
use crate::{
    api::EngineEvent,
    i18n::count,
    present::event_text,
    views::{dialogs::{logs::event_sign, logs_events::{Entry, lines}}, hero::since},
};

/// The newest events that are read: the whole log is a press away.
const READ: usize = 300;
/// How many things of one torrent are told.
const TOLD: usize = 3;

/// One thing that happened, once or many times.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    /// The newest of them.
    pub event: EngineEvent,
    pub words: String,
    /// "4 times since 11:43".
    pub again: Option<String>,
}

/// What happened to one torrent (or to the adapter, or to none of them), the newest first.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    /// The torrent, or how many there are.
    pub name: Option<String>,
    /// When the newest of it was.
    pub at: String,
    pub lines: Vec<Line>,
    /// How many more things there are to tell of it.
    pub more: usize,
    adapter: bool,
    hash: Option<String>,
}

/// The events of the tab `mode`, newest first.
pub(super) fn of_tab(m: &AppModel, mode: Kind) -> Vec<&EngineEvent> {
    // Each torrent is looked up once, however long the list is.
    let named: HashSet<&str> = (m.journal.events.iter()).filter_map(|e| e.info_hash.as_deref()).collect();
    let kinds: HashMap<&str, Kind> = (m.snap.iter())
        .flat_map(|s| s.torrents.iter())
        .filter(|t| named.contains(t.info_hash.as_str()))
        .map(|t| (t.info_hash.as_str(), t.kind))
        .collect();
    (m.journal.events.iter())
        // Not the rows the user cleared (`EngineEvent::hidden`).
        .filter(|e| !e.hidden && event_for(e, mode, |h| kinds.get(h).copied()))
        .take(READ)
        .collect()
}

pub(super) fn gather(events: &[&EngineEvent], now: u64) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for entry in lines(events) {
        let e = entry.newest().clone();
        let line = Line { words: event_text(&e), again: again(&entry, now), event: e.clone() };
        let (hash, adapter) = (entry.hash().map(str::to_owned), e.kind.is_adapter());
        let same = |g: &&mut Group| {
            (hash.is_some() && g.hash == hash) || (adapter && g.adapter)
        };
        if let Some(g) = out.iter_mut().find(same) {
            if g.lines.len() < TOLD {
                g.lines.push(line);
            } else {
                g.more += 1;
            }
            continue;
        }
        out.push(Group {
            name: entry.name(),
            at: journal_time(e.at_unix, now),
            lines: vec![line],
            more: 0,
            adapter,
            hash,
        });
    }
    out
}

/// How many times it was said, and since when.
fn again(entry: &Entry, now: u64) -> Option<String> {
    let (n, first) = (entry.events.len(), entry.events.last()?.at_unix);
    if n < 2 {
        return None;
    }
    let times = count(n as u64, ["time", "times"], ["раз", "раза", "раз"]);
    // All in one minute: there is no "since".
    Some(if entry.newest().at_unix.abs_diff(first) < 60 {
        times
    } else {
        Lf!("{times} since {when}", "{times} с\u{a0}{when}", when = since(first, now))
    })
}

impl SideView {
    /// The card: the last `most` torrents something happened to, and the way to all of it.
    pub(super) fn log_card(
        &self,
        most: usize,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let all = &self.facts.log;
        let mut body = div().mx(px(-6.)).col().gap(px(2.));
        if all.is_empty() {
            let text = match self.facts.mode {
                Kind::Air => L(
                    "VPN adapter drops, tracker errors and copies sent will show up here.",
                    "Здесь появятся пропажи адаптера VPN, ошибки трекеров и отданные копии.",
                ),
                Kind::Intake => L(
                    "What was downloaded and shared shows up here.",
                    "Здесь появится, что скачано и что роздано.",
                ),
            };
            body = body.child(note(text, p).mt_0().px(px(6.)));
        }
        for (i, g) in all.iter().take(most).enumerate() {
            body = body.child(self.log_group(i, g, p, cx));
        }
        let open = (!all.is_empty()).then(|| {
            action("side-log-all", L("Show all", "Весь журнал"), p)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.update(cx, |m, cx| m.open_events(cx));
                }))
                .into_any_element()
        });
        card(L("Log", "Журнал"), Some("history"), open, p).child(body)
    }

    /// One torrent's: its lines, each with the sign of what it is, and the name under them. A press
    /// opens the log of the torrent at the newest of them, or the window's where it is nobody's.
    fn log_group(
        &self,
        i: usize,
        g: &Group,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut rows = div().rest().col().gap(px(5.));
        for (k, line) in g.lines.iter().enumerate() {
            let (color, icon) = event_sign(&line.event, p);
            let words = div()
                .rest()
                .text_color(p.text)
                .line_clamp(3)
                .text_ellipsis()
                .child(line.words.clone());
            rows = rows.child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(theme::fs(17.))
                            .flex_shrink_0()
                            .middle()
                            .child(theme::svg_icon(icon, 16., color)),
                    )
                    .child(
                        div()
                            .rest()
                            .col()
                            .child(words)
                            .children(line.again.clone().map(|t| div().text_color(p.text_3).child(t))),
                    )
                    // Once for all of them: when the newest was.
                    .when(k == 0, |d| {
                        d.child(div().flex_shrink_0().text_color(p.text_3).child(g.at.clone()))
                    }),
            );
        }
        let more = (g.more > 0).then(|| {
            let more = g.more;
            div().flex_shrink_0().child(Lf!("and {more} more", "и ещё {more}"))
        });
        let whose = (g.name.is_some() || more.is_some()).then(|| {
            div()
                .pl(px(24.))
                .flex()
                .gap(px(6.))
                .text(11.5, 16.)
                .text_color(p.text_3)
                .child(div().min_w_0().truncate().children(g.name.clone()))
                .children(more)
        });
        let event = g.lines[0].event.clone();
        // As it reads, the newest of it first.
        let mut said = format!("{} {}", g.at, g.name.as_deref().unwrap_or_default()).trim_end().to_owned();
        for line in &g.lines {
            said.push('\n');
            said.push_str(&line.words);
        }
        let hash = g.hash.clone();
        self.pressable(format!("side-log-{i}"), p)
            .py(px(6.))
            .text(12.5, 17.)
            .font_features(theme::tnum())
            .child(rows.children(whose))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.model.update(cx, |m, cx| m.show_event(&event, cx));
            }))
            .right_menu(right::of(&self.model, move |m, cx| {
                // Not the way to a torrent that was removed since.
                let here = hash.clone().filter(|h| m.read(cx).kind_of(h).is_some());
                right::log_line(said.clone(), here, m)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::EventKind, i18n::{Lang, own_lang, set_lang}};

    fn at(day: u32, hour: u32, min: u32) -> u64 {
        use chrono::TimeZone as _;
        chrono::Local.with_ymd_and_hms(2026, 12, day, hour, min, 0).unwrap().timestamp() as u64
    }

    fn event(at_unix: u64, kind: EventKind, name: Option<&str>, text: &str) -> EngineEvent {
        EngineEvent {
            id: at_unix,
            at_unix,
            kind,
            info_hash: name.map(str::to_lowercase),
            name: name.map(str::to_owned),
            text: text.into(),
            scope: None,
            hidden: false,
        }
    }

    /// The log of the owner's recording: three lines every few minutes with the whole name in each.
    #[test]
    fn what_one_torrent_says_again_is_said_once() {
        let _g = own_lang();
        set_lang(Lang::En);
        use EventKind::*;
        let mut list = Vec::new();
        for (h, m) in [(13, 55), (13, 52), (13, 44), (11, 43)] {
            list.push(event(at(24, h, m), TrackerError, Some("Wave"), "bt2.org · tracker timed out after 20 s"));
            list.push(event(at(24, h, m), CheckDone, Some("Wave"), "File check complete"));
        }
        list.insert(2, event(at(24, 13, 53), AdapterBack, None, "back"));
        list.insert(3, event(at(24, 13, 53), AdapterLost, None, "lost"));
        list.push(event(at(23, 9, 0), DownloadDone, Some("Wave"), "Download complete"));
        list.push(event(at(23, 8, 0), DownloadDone, Some("Fab"), "Download complete"));
        list.push(event(at(22, 8, 0), Added, Some("Wave"), "Added"));
        let got = gather(&list.iter().collect::<Vec<_>>(), at(24, 14, 40));
        let names: Vec<_> = got.iter().map(|g| (g.name.as_deref(), g.at.as_str())).collect();
        assert_eq!(names, [(Some("Wave"), "13:55"), (None, "13:53"), (Some("Fab"), "yest.")]);
        let wave = &got[0];
        let told: Vec<_> = wave.lines.iter().map(|l| (l.event.kind, l.again.as_deref())).collect();
        assert_eq!(
            told,
            [
                (TrackerError, Some("4 times since 11:43")),
                (CheckDone, Some("4 times since 11:43")),
                (DownloadDone, None),
            ]
        );
        assert_eq!(wave.more, 1, "its adding is one thing more");
        assert_eq!(got[1].lines.len(), 2, "the adapter's going and coming are one story");
    }

    /// A tracker that failed for several torrents at once is one line about all of them.
    #[test]
    fn a_tracker_that_failed_for_several_is_one_line() {
        let _g = own_lang();
        set_lang(Lang::En);
        let t = at(24, 12, 0);
        let list = [
            event(t + 2, EventKind::TrackerError, Some("A"), "t.org · timeout"),
            event(t + 1, EventKind::TrackerError, Some("B"), "t.org · timeout"),
            event(t, EventKind::CheckDone, Some("A"), "File check complete"),
        ];
        let got = gather(&list.iter().collect::<Vec<_>>(), t + 60);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].name.as_deref(), Some("2 torrents"));
        assert_eq!(got[0].lines[0].again.as_deref(), Some("2 times"));
        assert_eq!(got[1].name.as_deref(), Some("A"));
    }
}
