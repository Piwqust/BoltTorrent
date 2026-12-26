//! Where a torrent's details are: Tablo's column or drawer, Classic's pane, a window of their own.

use super::*;

/// The places a torrent's details stand in, and what they were asked to show there.
#[derive(Default)]
pub struct DetailsPanes {
    /// The torrent whose details drawer is open.
    pub drawer: Option<String>,
    /// The tab the drawer opens at next (the row menu asks for Options).
    pub drawer_tab: Option<DetailsTab>,
    /// The tab of Tablo's details panel (the right column with a torrent selected); it stays
    /// as the selection moves.
    pub panel_tab: DetailsTab,
    /// The side column in the table view, opened on demand.
    pub side_open: bool,
    /// Classic's bottom pane: its open tab and whether it is folded to its tab strip.
    pub pane_tab: PaneTab,
    pub pane_folded: bool,
    /// Goes up when the details are asked for while they already show: the panel lights up for a
    /// moment, so that the command does not look like nothing.
    pub called: usize,
    /// The torrent whose name F2 wants changed: the details focus its box when they draw it.
    pub rename_wanted: Option<String>,
    /// An event picked over the Air or Intake chart (`show_event`): this torrent's journal lights
    /// and scrolls to it (taken by it once).
    pub journal_focus: Option<(String, EngineEvent)>,
    /// Files picked in the Files tab of a torrent, for the palette (issue #42).
    pub files_picked: Option<(String, Vec<crate::views::check_files::Named>)>,
}

impl AppModel {
    /// Classic's bottom pane: shows a tab and unfolds. The tab is remembered in the layout.
    pub fn set_pane_tab(&mut self, tab: PaneTab, cx: &mut Context<Self>) {
        self.panes.pane_tab = tab;
        self.panes.pane_folded = false;
        self.edit_layout(|l| l.classic.pane_tab = tab, cx);
        cx.notify();
    }

    pub fn fold_pane(&mut self, folded: bool, cx: &mut Context<Self>) {
        self.panes.pane_folded = folded;
        cx.notify();
    }

    /// Tablo keeps a right column for the details: the inspector is not hidden (in the rows
    /// view), or the table view's column can open. Without it the details are the drawer.
    pub fn tablo_panel_column(&self) -> bool {
        match self.list.view {
            ViewMode::Rows => {
                self.prefs.layout.tablo.inspector != crate::layout::InspectorDock::Hidden
            }
            ViewMode::Table => true,
        }
    }

    /// Tablo's right column shows the selected torrent's details now (not in a window of their
    /// own, the column on screen).
    pub fn tablo_panel(&self) -> bool {
        self.look() == Look::Tablo
            && !self.prefs.layout.windows.details.open
            && match self.list.view {
                ViewMode::Rows => self.tablo_panel_column(),
                ViewMode::Table => self.panes.side_open,
            }
    }

    /// Tablo's column beside the list is on screen: the details, or what it tells with nothing
    /// selected. In the table view it opens on demand, wherever it is docked.
    pub fn column_shown(&self) -> bool {
        match self.list.view {
            // Before the first torrent it has nothing to tell: the first screen has the window to
            // itself.
            ViewMode::Rows => self.tablo_panel_column() && !self.nothing_yet(),
            ViewMode::Table => self.panes.side_open,
        }
    }

    /// How wide the list and the tiles over it are in a window `window_w` wide.
    pub fn list_width(&self, window_w: f32) -> f32 {
        let l = &self.prefs.layout.tablo;
        let column = l.inspector_width(window_w, crate::layout::LIST_MIN) + 12.;
        window_w - 2. * 12. - if self.column_shown() { column } else { 0. }
    }

    /// No torrent is in the list and nothing ever happened.
    pub fn nothing_yet(&self) -> bool {
        self.snap.as_deref().is_some_and(|s| s.torrents.is_empty())
            && self.journal.events.iter().all(|e| e.hidden)
    }

    /// Tablo's right column shows the details of this torrent already.
    pub fn details_shown(&self, hash: &str) -> bool {
        self.tablo_panel()
            && self
                .selected_torrent()
                .is_some_and(|t| t.info_hash == hash)
    }

    pub fn open_details(
        &mut self,
        hash: Option<String>,
        tab: Option<DetailsTab>,
        cx: &mut Context<Self>,
    ) {
        if let Some(h) = &hash {
            if tab.is_none() && self.details_shown(h) {
                self.panes.called += 1;
            }
            self.set_selected(Some(h.clone()));
            self.list.reveal_row = Some(h.clone());
        }
        let detached = self.prefs.layout.windows.details.open;
        if self.look() == Look::Tablo && !detached && self.tablo_panel_column() {
            // Tablo: the details are the right column whenever a torrent is selected, so
            // "open the details" picks the row, shows the column and turns to the tab.
            if hash.is_some() {
                if self.list.view == ViewMode::Table {
                    self.panes.side_open = true;
                }
                if let Some(t) = tab {
                    self.panes.panel_tab = t;
                }
            }
            self.panes.drawer = None;
            self.panes.drawer_tab = None;
            cx.notify();
            return;
        }
        if self.look() == Look::Classic || detached {
            // Classic has no drawer: its bottom pane always shows the selected torrent, so
            // "open the details" picks the row, unfolds the pane and turns to the tab. The
            // details in a window of their own do the same, in either look.
            if hash.is_some() {
                if let Some(t) = tab {
                    self.panes.pane_tab = PaneTab::of(t);
                    self.edit_layout(|l| l.classic.pane_tab = PaneTab::of(t), cx);
                }
                self.panes.pane_folded = false;
                if detached {
                    cx.emit(RaisePanel(Panel::Details));
                }
            }
            self.panes.drawer = None;
            self.panes.drawer_tab = None;
            cx.notify();
            return;
        }
        self.panes.drawer = hash;
        self.panes.drawer_tab = tab;
        cx.notify();
    }

    /// The torrent's Options (its category, tags and limits), where its details are. A pane
    /// that Classic's layout hid comes back for them.
    pub fn open_options(&mut self, hash: String, cx: &mut Context<Self>) {
        let detached = self.prefs.layout.windows.details.open;
        if self.look() == Look::Classic
            && !detached
            && self.prefs.layout.classic.pane == crate::layout::PaneDock::Hidden
        {
            self.edit_layout(|l| l.classic.pane = crate::layout::PaneDock::Bottom, cx);
        }
        // They stand there already: the panel answers as it does to «Подробнее».
        if self.panes.panel_tab == DetailsTab::Options
            && self.details_shown(&hash)
            && self.panes.rename_wanted.is_none()
        {
            self.panes.called += 1;
        }
        self.open_details(Some(hash), Some(DetailsTab::Options), cx);
    }

    /// F2: the torrent's Options with the cursor in the box of its name, all of it selected
    /// (`DetailsView` takes `rename_wanted` when it draws the tab).
    pub fn rename_torrent(&mut self, hash: String, cx: &mut Context<Self>) {
        self.panes.rename_wanted = Some(hash.clone());
        self.open_options(hash, cx);
    }

    /// The torrent whose «Журнал» tells about `e`: the event's own while it is in the list; for
    /// the adapter's drops and returns, the selected one of Air that was there at the time.
    pub fn journal_of(&self, e: &EngineEvent) -> Option<&Torrent> {
        match e.info_hash.as_deref() {
            Some(h) => self.torrent(h),
            None if e.kind.is_adapter() => self
                .selected_torrent()
                .filter(|t| t.kind == Kind::Air && t.added_unix <= e.at_unix),
            None => None,
        }
    }

    /// Where a mark over the chart leads (round 13, «Знаки»): to the details on «Журнал», lit
    /// and scrolled to the event (`journal_of`); an event no torrent's journal has (the port, a
    /// session, a torrent removed since, the adapter with nothing selected) opens the window's
    /// event journal at it.
    pub fn show_event(&mut self, e: &EngineEvent, cx: &mut Context<Self>) {
        match self.journal_of(e).map(|t| t.info_hash.clone()) {
            Some(h) => {
                self.panes.journal_focus = Some((h.clone(), e.clone()));
                self.open_details(Some(h), Some(DetailsTab::Journal), cx);
            }
            None => {
                self.opens.events_focus = Some(e.clone());
                self.open_events(cx);
            }
        }
    }
}
