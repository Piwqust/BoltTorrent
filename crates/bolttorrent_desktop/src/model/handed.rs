//! What is open in the window, for the next BoltTorrent (`crate::handover`), and opening on it.

use std::path::Path;

use super::*;
use crate::handover::{Note, Open};

/// What the window goes on from: what it was started with, and what was open in the one before it.
#[derive(Default)]
pub struct Resume {
    /// What the command line asked to show, until the first snapshot.
    pub(super) start: Option<StartOptions>,
    /// What the BoltTorrent before this one had open (`crate::handover`), until the first snapshot.
    pub handed: Option<Open>,
    /// The torrent selected because it was at the last exit, until another one is.
    pub(super) remembered: Option<String>,
    /// How far each part of the window is scrolled, by the name the note has for it; and how far each is
    /// to go once it is drawn.
    scrolls: HashMap<&'static str, gpui_kit::ScrollHandle>,
    scrolled: BTreeMap<String, [f32; 2]>,
}

impl Resume {
    pub(super) fn with(start: StartOptions) -> Resume {
        Resume { start: Some(start), ..Default::default() }
    }
}

impl AppModel {
    /// What the next one opens on.
    pub(crate) fn open_now(&self) -> Open {
        let words = |(kind, s): (Kind, &Source)| (kind == Kind::Air, s.key().to_owned());
        let first = self.adding.gate.as_ref().and_then(|g| Some((g.kind, g.source.as_ref()?)));
        let adding = first.into_iter().chain(self.adding.inbox.iter().map(|(k, s)| (*k, s)));
        Open {
            stats: self.stats_open,
            search: self.list.search.clone(),
            filters: [self.list.filter.air, self.list.filter.intake, self.list.merged_filter],
            picked: self.list.picked.clone(),
            panel_tab: self.panes.panel_tab,
            drawer: self.panes.drawer.clone(),
            side: self.panes.side_open,
            pane_folded: self.panes.pane_folded,
            settings: self.dialogs.settings_open.then(|| self.dialogs.settings_section.key().to_owned()),
            logs: self.dialogs.logs_open,
            rss: self.dialogs.rss_open,
            adding: adding.map(words).collect(),
            to_server: {
                let main = |a: &&ServerAdd| self.main.server.as_ref().is_some_and(|m| m.id == a.server.id);
                let open = self.dialogs.server_add.iter().chain(&self.main.after).filter(main).flat_map(|a| a.items.iter().map(|s| (a.kind, s)));
                open.chain(self.main.unsent.iter().map(|(k, s)| (*k, s))).map(words).collect()
            },
            main_page: self.main.server.is_some().then_some(self.dialogs.remote_open || self.main.after_lock),
            scrolls: self
                .resume
                .scrolls
                .iter()
                .map(|(part, s)| ((*part).to_owned(), [s.offset().x.as_f32(), s.offset().y.as_f32()]))
                .filter(|(_, at)| at.iter().any(|v| v.abs() > 0.5))
                .collect(),
        }
    }

    /// Writes down for the next start what is open here, and how the window stands.
    pub(crate) fn leave_a_note(&self, window: Option<crate::handover::Stood>) {
        let Some(file) = self.prefs_file.path.as_deref().and_then(Path::parent).map(crate::handover::file) else {
            return;
        };
        let note =
            Note { pid: std::process::id(), at_unix: unix_now(), window, light: self.light_held(), open: self.open_now() };
        if let Err(e) = note.write(&file) {
            tracing::warn!("Could not leave a note for the next start: {e:#}");
        }
    }

    /// The first snapshot is here, and the one before this BoltTorrent left a note: the window opens on it.
    pub(crate) fn reopen(&mut self, open: Open, cx: &mut Context<Self>) {
        let here: HashSet<&str> =
            self.snap.iter().flat_map(|s| &s.torrents).map(|t| t.info_hash.as_str()).collect();
        let picked: Vec<String> = open.picked.into_iter().filter(|h| here.contains(h.as_str())).collect();
        let drawer = open.drawer.filter(|h| here.contains(h.as_str()));
        self.list.picked = picked;
        [self.list.filter.air, self.list.filter.intake, self.list.merged_filter] = open.filters;
        self.list.search = open.search;
        self.panes.panel_tab = open.panel_tab;
        self.panes.side_open = open.side;
        self.panes.pane_folded = open.pane_folded;
        self.resume.scrolled = open.scrolls;
        if open.stats {
            self.open_stats(cx);
        }
        let back: Vec<(Kind, Source)> = open
            .to_server
            .iter()
            .filter_map(|(air, s)| Some((if *air { Kind::Air } else { Kind::Intake }, source_of(s)?)))
            .collect();
        if self.main.server.is_some() {
            self.main.unsent.extend(back);
        }
        if open.main_page == Some(false) {
            self.main.after_lock = false;
            self.dialogs.remote_open = false;
        }
        if self.win.locked {
            return;
        }
        if drawer.is_some() {
            self.panes.drawer = drawer;
        }
        self.dialogs.logs_open = open.logs;
        self.dialogs.rss_open = open.rss;
        if let Some(section) = open.settings.as_deref().and_then(SettingsSection::parse) {
            self.open_settings(true, Some(section), cx);
        }
        for (air, item) in open.adding {
            if let Some(source) = source_of(&item) {
                // They were in this computer's dialog, and come back to it.
                self.ask_here(if air { Kind::Air } else { Kind::Intake }, vec![source], cx);
            }
        }
        self.take_unsent(cx);
    }

    /// Nothing worth looking at is in the window yet.
    pub(crate) fn still_empty(&self) -> bool {
        self.snap.is_none() || self.still_coming()
    }

    /// Something is about to change by itself in a moment: the days are being read, or the sessions are coming,
    /// and for now every torrent says that it is starting. One without an adapter waits for it, and is as it
    /// will be.
    pub(crate) fn still_coming(&self) -> bool {
        !self.charts.days_known() || self.snap.as_deref().is_some_and(|s| {
            let any = |kind| s.torrents.iter().any(|t| t.kind == kind);
            (any(Kind::Air) && matches!(s.link, Link::Starting { .. }))
                || (any(Kind::Intake)
                    && (matches!(s.intake_link, crate::api::IntakeLink::Starting { .. }) || s.startup.is_some()))
        })
    }

    /// Every part goes to where it was scrolled. Once it has been drawn: before that nothing knows how far
    /// it goes.
    pub(crate) fn scroll_back(&mut self, cx: &mut Context<Self>) {
        for (part, [x, y]) in std::mem::take(&mut self.resume.scrolled) {
            if let Some(s) = self.resume.scrolls.get(part.as_str()) {
                let most = s.max_offset();
                let to = |v: f32, most: gpui_kit::Pixels| gpui_kit::px(v.min(0.)).max(-most);
                s.set_offset(gpui_kit::point(to(x, most.x), to(y, most.y)));
            }
        }
        cx.notify();
    }

    /// A view's own scroll, by the name the note knows it by.
    pub(crate) fn note_scroll(&mut self, part: &'static str, scroll: &gpui_kit::ScrollHandle) {
        self.resume.scrolls.insert(part, scroll.clone());
    }
}
