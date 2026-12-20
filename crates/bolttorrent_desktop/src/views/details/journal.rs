//! The Journal tab: the torrent's story by day, newest first. Its copy milestones and the day it
//! was added come from the torrent itself (they stay when the engine's journal rolls over);
//! spells of uploading, tracker errors, checks, errors and, in Air, the adapter's drops come
//! from the journal.
//!
//! A mark picked over the chart (round 13, «Знаки») opens the tab at its event: that entry is
//! lit and scrolled into sight once; it stays lit until another torrent shows.

use std::{cell::Cell, rc::Rc};

use chrono::{Datelike as _, NaiveDate};
use gpui_kit::{
    AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{EngineEvent, EventKind, Kind, Torrent},
    format::{clock, day, local},
    i18n::L,
    miles::Rank,
    prefs::{JournalMark, JournalRow},
    present::{copies_given, event_text},
    theme::{self, Palette},
    views::dialogs::ClearJournal,
};

use super::{DetailsView, ui, unix_now};

/// How an entry's icon is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A copy milestone: the tab's colour.
    Mile,
    /// Something went wrong for a while (a tracker, the adapter).
    Warn,
    /// An error.
    Bad,
    Plain,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub at: u64,
    pub icon: &'static str,
    pub text: String,
    pub mark: Mark,
    /// The kind of event it tells about.
    pub kind: EventKind,
    source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Event(usize),
    Mark(JournalRow),
}

fn mark(t: &Torrent, row: JournalRow) -> JournalMark {
    JournalMark {
        hash: t.info_hash.clone(),
        added: t.added_unix,
        row,
    }
}

impl Entry {
    fn selection(&self, t: &Torrent, ids: &[u64]) -> ClearJournal {
        let mut selection = ClearJournal::default();
        match self.source {
            Source::Event(index) => {
                if let Some(&id) = ids.get(index) {
                    selection.ids.push(id);
                }
            }
            Source::Mark(row) => selection.marks.push(mark(t, row)),
        }
        selection
    }
}

/// The event picked over the chart (`AppModel::journal_focus`, taken once): whose journal shows
/// it, and whether its entry still has to be scrolled into sight.
#[derive(Default)]
pub struct Lit {
    at: Option<(String, EngineEvent)>,
    scroll: Rc<Cell<bool>>,
}

/// How far from an event an entry may be and still be its own (a copy milestone is kept by the
/// torrent and may be a moment off the engine's event).
const NEAR: u64 = 120;

/// The entry of `list` that tells about the event `e`: the nearest in time of its kind, if one is
/// near enough.
fn entry_of(list: &[Entry], e: &EngineEvent) -> Option<usize> {
    // The first copy is a milestone like the others.
    let kind = |k| match k {
        EventKind::FirstCopy => EventKind::Copies,
        k => k,
    };
    list.iter()
        .enumerate()
        .filter(|(_, x)| kind(x.kind) == kind(e.kind) && x.at.abs_diff(e.at_unix) <= NEAR)
        .min_by_key(|(_, x)| x.at.abs_diff(e.at_unix))
        .map(|(i, _)| i)
}

/// The entries of `t`'s journal, newest first: its milestones and adding from the torrent, and
/// the engine's events about it (and, in Air, the adapter's) since it was added.
pub fn entries(t: &Torrent, events: &[EngineEvent]) -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for m in &t.copy_marks {
        if let Some(at) = m.at_unix {
            out.push(Entry {
                at,
                // The mark of the rank it opened; a flag for one on the way.
                icon: Rank::opened_by(m.copies).map_or("flag", Rank::icon),
                text: copies_given(m.copies),
                mark: Mark::Mile,
                kind: EventKind::Copies,
                source: Source::Mark(JournalRow::Copies(m.copies)),
            });
        }
    }
    out.push(Entry {
        at: t.added_unix,
        icon: "circle-plus",
        text: match t.kind {
            Kind::Air => L("Added to Air (VPN seeding)", "Добавлена в Эфир (раздачу через VPN)"),
            Kind::Intake => L("Added", "Добавлена"),
        }
        .to_owned(),
        mark: Mark::Plain,
        kind: EventKind::Added,
        source: Source::Mark(JournalRow::Added),
    });
    let mut done_seen = false;
    for (index, e) in events.iter().enumerate() {
        // Only this life of the torrent: one removed and added again starts a new journal.
        let ours =
            e.info_hash.as_deref() == Some(t.info_hash.as_str()) && e.at_unix >= t.added_unix;
        let adapter = e.info_hash.is_none()
            && e.kind.is_adapter()
            && t.kind == Kind::Air
            && e.scope.is_none_or(|s| s == Kind::Air)
            && e.at_unix >= t.added_unix;
        if !(ours || adapter) {
            continue;
        }
        let (icon, mark) = match e.kind {
            // From the torrent itself, above.
            EventKind::Copies | EventKind::FirstCopy | EventKind::Added | EventKind::Removed => {
                continue;
            }
            EventKind::Upload => ("upload", Mark::Plain),
            EventKind::AdapterLost => ("unplug", Mark::Warn),
            EventKind::AdapterBack => ("plug", Mark::Plain),
            EventKind::TrackerError => ("server-off", Mark::Warn),
            EventKind::CheckDone => ("badge-check", Mark::Plain),
            EventKind::DownloadDone => {
                done_seen = true;
                ("package-check", Mark::Plain)
            }
            EventKind::RatioReached => ("medal", Mark::Mile),
            EventKind::TorrentError => ("circle-alert", Mark::Bad),
            EventKind::PortFallback | EventKind::SessionError => continue,
        };
        let text = match e.kind {
            EventKind::AdapterLost => L(
                "The VPN adapter went away: Air stopped",
                "Адаптер VPN пропал: Эфир встал",
            )
            .to_owned(),
            EventKind::AdapterBack => L("The adapter is back", "Адаптер вернулся").to_owned(),
            _ => event_text(e),
        };
        out.push(Entry {
            at: e.at_unix,
            icon,
            text,
            mark,
            kind: e.kind,
            source: if adapter {
                // The adapter can reconnect and drop again in the same second. Count
                // older duplicates so a new arrival never takes the cleared row's place.
                let older = events[index + 1..]
                    .iter()
                    .filter(|other| {
                        other.info_hash.is_none()
                            && other.kind == e.kind
                            && other.at_unix == e.at_unix
                            && other.scope.is_none_or(|scope| scope == Kind::Air)
                    })
                    .count();
                Source::Mark(if e.kind == EventKind::AdapterLost {
                    JournalRow::AdapterLost(e.at_unix, older)
                } else {
                    JournalRow::AdapterBack(e.at_unix, older)
                })
            } else {
                Source::Event(index)
            },
        });
    }
    if !done_seen && let Some(at) = t.finished_unix.filter(|_| t.kind == Kind::Intake) {
        out.push(Entry {
            at,
            icon: "package-check",
            text: L("Downloaded", "Скачана").to_owned(),
            mark: Mark::Plain,
            kind: EventKind::DownloadDone,
            source: Source::Mark(JournalRow::Downloaded(at)),
        });
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.at));
    out
}

/// "Today", "Yesterday", or the day ("Tue, 3 Dec", with the year when it is not this one).
fn day_title(d: NaiveDate, today: NaiveDate) -> String {
    let title = match (today - d).num_days() {
        0 => return L("Today", "Сегодня").to_owned(),
        1 => return L("Yesterday", "Вчера").to_owned(),
        _ if d.year() == today.year() => day(d),
        _ => format!("{} {}", day(d), d.year()),
    };
    // A heading starts with a capital like "Today" above it: «Ср, 9 дек», not «ср, 9 дек».
    let mut c = title.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The 26 px circle of an entry's icon.
fn icon_dot(icon: &'static str, mark: Mark, p: &Palette) -> AnyElement {
    // A rank that was reached is solid, as it is everywhere.
    let solid = Rank::ALL.iter().any(|r| r.icon() == icon);
    let (bg, fg): (Hsla, Hsla) = match mark {
        Mark::Mile => (p.k, p.k_ink),
        Mark::Warn => (p.amber.opacity(0.14), p.amber),
        Mark::Bad => (p.red.opacity(0.12), p.red),
        Mark::Plain => (p.raise_2, p.text_2),
    };
    div()
        .flex_shrink_0()
        .size(px(28.))
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(theme::svg_icon_as(icon, 16., fg, solid))
        .into_any_element()
}

impl DetailsView {
    pub(super) fn render_journal(
        &mut self,
        t: &Torrent,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let model = self.model.read(cx);
        let mut list = entries(t, &model.events);
        list.retain(|e| match e.source {
            Source::Event(_) => true,
            Source::Mark(row) => !model.prefs.cleared_marks.contains(&mark(t, row)),
        });
        let mut all = ClearJournal::default();
        for entry in &list {
            let selection = entry.selection(t, &model.event_ids);
            all.ids.extend(selection.ids);
            all.marks.extend(selection.marks);
        }
        // An event picked over the chart for this torrent: taken once, then lit and scrolled to.
        let picked = self
            .model
            .read(cx)
            .journal_focus
            .clone()
            .filter(|(h, _)| *h == t.info_hash);
        if let Some(f) = picked {
            self.model.update(cx, |m, _| m.journal_focus = None);
            self.journal.at = Some(f);
            self.journal.scroll.set(true);
        }
        if self
            .journal
            .at
            .as_ref()
            .is_some_and(|(h, _)| *h != t.info_hash)
        {
            self.journal.at = None;
        }
        let lit = self
            .journal
            .at
            .as_ref()
            .and_then(|(_, e)| entry_of(&list, e));
        let me = cx.entity().downgrade();
        let today = local(unix_now()).date_naive();
        let mut body = div().flex().flex_col().px(px(16.)).pt(px(12.)).pb(px(16.));
        if !list.is_empty() {
            body = body.child(div().flex().justify_end().child(all.all(
                self.model.clone(),
                "journal-clear-all",
                L("Clear all", "Очистить всё"),
                L(
                    "Clear this torrent’s journal?",
                    "Очистить журнал этой раздачи?",
                ),
                p,
            )));
        }
        let ids = &self.model.read(cx).event_ids;
        let mut i = 0;
        while i < list.len() {
            let d = local(list[i].at).date_naive();
            let mut j = i;
            while j < list.len() && local(list[j].at).date_naive() == d {
                j += 1;
            }
            body = body.child(
                div()
                    .mt(px(if i == 0 { 0. } else { 14. }))
                    .mb(px(4.))
                    .text_size(theme::fs(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.text_3)
                    .child(day_title(d, today)),
            );
            for (k, e) in list[i..j].iter().enumerate() {
                let last = i + k + 1 == j;
                let here = lit == Some(i + k);
                body = body.child(
                    div()
                        .relative()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .py(px(5.))
                        // The picked entry: a quiet plate under the whole line, reaching into
                        // the padding so its words keep their place.
                        .when(here, |d| {
                            d.debug_selector(|| "journal-lit".to_owned())
                                .mx(px(-8.))
                                .px(px(8.))
                                .rounded(theme::r(8.))
                                .bg(p.raise_2)
                                .child(self.scroll_here(me.clone()))
                        })
                        .child(
                            div()
                                .w(px(40.))
                                .flex_shrink_0()
                                .pt(px(5.))
                                .flex()
                                .justify_end()
                                .text_size(theme::fs(11.5))
                                .text_color(p.text_3)
                                .font_features(theme::tnum())
                                .child(clock(e.at, false)),
                        )
                        .child(icon_dot(e.icon, e.mark, p))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .pt(px(4.))
                                .text_size(theme::fs(12.5))
                                .line_height(theme::fs(17.5))
                                .text_color(p.text)
                                .child(e.text.clone()),
                        )
                        .child(e.selection(t, ids).one(
                            self.model.clone(),
                            format!("journal-clear-{}", i + k),
                            p,
                        ))
                        // The thread from this icon down to the next one of the day.
                        .when(!last, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .left(px(if here { 68. } else { 60. }))
                                    .top(px(31.))
                                    .bottom(px(-5.))
                                    .w(px(1.))
                                    .bg(p.line_2),
                            )
                        }),
                );
            }
            i = j;
        }
        let quiet = list.is_empty() || (list.len() == 1 && list[0].kind == EventKind::Added);
        if quiet {
            // Under the one line of its adding "nothing has happened yet" would contradict it.
            body = body.child(ui::note(
                if list.is_empty() {
                    L(
                        "The journal is empty. New events will appear here.",
                        "Журнал пуст. Здесь появятся новые события.",
                    )
                } else {
                    L(
                        "Milestones, spells of uploading and problems will show up here as they happen.",
                        "Дальше здесь появятся вехи, сеансы отдачи и неполадки.",
                    )
                },
                p,
            ));
        }
        body.into_any_element()
    }

    /// Laid over the picked entry: the first time it is laid out, the tab's scroll moves so the
    /// entry stands a little below the top of what shows (it stays where it is when it is in
    /// sight already), and the next frame draws it there.
    fn scroll_here(&self, weak: gpui_kit::WeakEntity<Self>) -> impl IntoElement {
        let scroll = self.scroll.clone();
        let pending = self.journal.scroll.clone();
        canvas(
            move |row, window, _| {
                if !pending.replace(false) {
                    return;
                }
                let view = scroll.bounds();
                let (top, bottom) = (view.top().as_f32(), view.bottom().as_f32());
                if bottom - top <= 0. {
                    return;
                }
                let (r_top, r_bottom) = (row.top().as_f32(), row.bottom().as_f32());
                if r_top >= top + 8. && r_bottom <= bottom - 8. {
                    return;
                }
                let off = scroll.offset();
                let max = scroll.max_offset().y.as_f32();
                let y = (off.y.as_f32() - (r_top - (top + 40.))).clamp(-max, 0.);
                scroll.set_offset(point(off.x, px(y)));
                window.on_next_frame(move |_, cx| {
                    let _ = weak.update(cx, |_, cx| cx.notify());
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{CopyMark, StateName};

    fn ev(at: u64, kind: EventKind, hash: Option<&str>, text: &str) -> EngineEvent {
        EngineEvent {
            at_unix: at,
            kind,
            info_hash: hash.map(str::to_owned),
            name: None,
            text: text.to_owned(),
            scope: None,
        }
    }

    #[test]
    fn the_journal_tells_the_torrents_story_newest_first() {
        let _g = crate::i18n::TEST_LOCK.lock();
        crate::i18n::set_lang(crate::i18n::Lang::En);
        let mut t = crate::views::list::sort::tests::torrent("aa", Kind::Air, StateName::Seeding);
        t.added_unix = 1_000;
        t.copy_marks = vec![
            CopyMark {
                copies: 1,
                at_unix: Some(2_000),
            },
            CopyMark {
                copies: 2,
                at_unix: None,
            },
            CopyMark {
                copies: 5,
                at_unix: Some(5_000),
            },
        ];
        let events = vec![
            ev(
                6_000,
                EventKind::Upload,
                Some("aa"),
                "bytes=1048576;secs=600;peers=2",
            ),
            ev(5_000, EventKind::Copies, Some("aa"), "5"),
            ev(4_000, EventKind::AdapterLost, None, "gone"),
            ev(3_000, EventKind::TrackerError, Some("bb"), "other torrent"),
            ev(
                900,
                EventKind::Upload,
                Some("aa"),
                "bytes=1048576;secs=60;peers=1",
            ),
            ev(500, EventKind::AdapterBack, None, "before it was added"),
        ];
        let got: Vec<(u64, &str)> = entries(&t, &events)
            .iter()
            .map(|e| (e.at, e.icon))
            .collect();
        assert_eq!(
            got,
            vec![
                (6_000, "upload"),
                (5_000, "flag"),
                (4_000, "unplug"),
                (2_000, "shoot"),
                (1_000, "circle-plus"),
            ]
        );
    }

    #[test]
    fn shared_adapter_rows_are_individual_and_scoped_to_the_torrent() {
        let _g = crate::i18n::TEST_LOCK.lock();
        let mut t = crate::views::list::sort::tests::torrent("aa", Kind::Air, StateName::Seeding);
        t.added_unix = 10;
        t.copy_marks.clear();
        let event = ev(20, EventKind::AdapterLost, None, "lost");
        let rows = entries(&t, &[event.clone(), event]);
        let first = rows[0].selection(&t, &[4, 2]);
        let second = rows[1].selection(&t, &[4, 2]);
        assert!(first.ids.is_empty() && second.ids.is_empty());
        assert_ne!(first.marks, second.marks);
        t.info_hash = "bb".into();
        assert_ne!(rows[0].selection(&t, &[4, 2]).marks, first.marks);
    }

    /// A mark over the chart finds the entry of its own kind, not the nearest of any kind; one
    /// the journal does not have lights nothing.
    #[test]
    fn a_mark_finds_the_entry_of_its_own_kind() {
        let _g = crate::i18n::TEST_LOCK.lock();
        let mut t = crate::views::list::sort::tests::torrent("aa", Kind::Air, StateName::Seeding);
        t.added_unix = 1_000;
        // The torrent's milestone is a moment off the engine's event.
        t.copy_marks = vec![CopyMark {
            copies: 1,
            at_unix: Some(2_003),
        }];
        let events = vec![
            ev(3_000, EventKind::CheckDone, Some("aa"), ""),
            ev(3_000, EventKind::TrackerError, Some("aa"), "t timed out"),
            ev(2_000, EventKind::FirstCopy, Some("aa"), ""),
            ev(2_000, EventKind::AdapterBack, None, ""),
        ];
        let list = entries(&t, &events);
        let hit = |e: &EngineEvent| entry_of(&list, e).map(|i| (list[i].at, list[i].icon));
        assert_eq!(hit(&events[0]), Some((3_000, "badge-check")));
        assert_eq!(hit(&events[1]), Some((3_000, "server-off")));
        assert_eq!(hit(&events[2]), Some((2_003, "shoot")));
        assert_eq!(hit(&events[3]), Some((2_000, "plug")));
        assert_eq!(hit(&ev(3_000, EventKind::TorrentError, Some("aa"), "")), None);
        assert_eq!(hit(&ev(9_000, EventKind::CheckDone, Some("aa"), "")), None);
    }
}
