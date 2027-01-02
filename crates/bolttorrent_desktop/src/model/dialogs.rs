//! What is open over the window, one method each, and in what order Esc closes it.

use super::*;

/// What is open over the lists. The add dialog is `AppModel::adding`, a question and the lock are in
/// `AppModel::win`.
#[derive(Default)]
pub struct Dialogs {
    pub settings_open: bool,
    pub settings_section: SettingsSection,
    pub palette_open: bool,
    /// The card with the shortcuts that work now (`views::keys_card`).
    pub keys_open: bool,
    pub removing: Option<Vec<String>>,
    /// That question opens with «Удалить и файлы» ticked (Shift+Del in Classic).
    pub remove_ticked: bool,
    pub logs_open: bool,
    pub rss_open: bool,
    pub search_open: bool,
    /// «Remote qBittorrent» (`views::remote`, issue #16).
    pub remote_open: bool,
    /// Nothing is begun on that page: no question, no form half filled.
    pub remote_rests: bool,
    /// «Add to the server» (issue #224).
    pub server_add: Option<ServerAdd>,
    pub create_open: bool,
    /// The search plugins dialog (qBittorrent's "Search plugins…").
    pub plugins_open: bool,
    /// Who did not answer the search it was opened from, and why: marked in it (issue #185).
    pub plugins_silent: Vec<(String, String)>,
    pub add_peers_for: Option<String>,
    /// qBittorrent's Statistics: the session's numbers (`dialogs::session_stats`).
    pub session_stats_open: bool,
    /// «Освободить место» (`dialogs::space`), and the disk it was asked about.
    pub space_open: bool,
    pub space_disk: Option<String>,
    /// «Поделиться итогами месяца» (`views::stats::month_dialog`), for the month of this first day.
    pub month_picture: Option<chrono::NaiveDate>,
    /// «Здоровье Эфира» (`dialogs::health`).
    pub health_open: bool,
    /// "Category, tags, limits" of these torrents.
    pub editing: Option<Vec<String>>,
    /// It opens for the limits: they are unfolded.
    pub edit_limits: bool,
    /// A speed that is typed once, or the speeds of the menus (issue #60).
    pub speeds: Option<SpeedAsk>,
    /// «Заменить адрес трекера» for these torrents (issue #28).
    pub replacing_trackers: Option<Vec<String>>,
    /// "Update the torrent" (issue #196).
    pub updating: Option<UpdateAsk>,
    /// "Use a new link" for a file from a link, asked like an update.
    pub new_link: Option<UpdateAsk>,
    /// "Files not in the torrent" (discussion #222).
    pub extras: Option<crate::views::dialogs::extras::ExtrasAsk>,
    /// "Rename files" of a torrent (issue #170).
    pub rename_files: Option<RenameFiles>,
    /// The settings go into a file, or come from one (issue #37).
    pub settings_file: Option<SettingsFile>,
    /// Which opening of it this is: the same file chosen again is read again.
    pub settings_file_turn: u64,
    /// The gallery of achievements is open; `achievements_focus` is the badge it opens at.
    pub achievements_open: bool,
    pub achievements_focus: Option<Award>,
    /// The window of the news (`views::update::news`), and which news it shows.
    pub news: Option<NewsOf>,
    /// The full-window choice between the two looks is on screen.
    pub picking_look: bool,
}

/// "Update the torrent" (or "Use a new link") of `hash`: with the new one known already, or to be chosen there.
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateAsk {
    pub hash: String,
    pub source: Option<crate::api::Source>,
}

impl Dialogs {
    /// One of them is open. The card with the shortcuts and the page of a remote server are asked
    /// about apart from the rest.
    fn any(&self) -> bool {
        self.palette_open
            || self.server_add.is_some()
            || self.picking_look
            || self.settings_open
            || self.removing.is_some()
            || self.logs_open
            || self.rss_open
            || self.search_open
            || self.create_open
            || self.add_peers_for.is_some()
            || self.replacing_trackers.is_some()
            || self.updating.is_some()
            || self.new_link.is_some()
            || self.extras.is_some()
            || self.rename_files.is_some()
            || self.settings_file.is_some()
            || self.session_stats_open
            || self.space_open
            || self.month_picture.is_some()
            || self.news.is_some()
            || self.health_open
            || self.editing.is_some()
            || self.speeds.is_some()
            || self.achievements_open
            || self.plugins_open
    }

    /// All of them close, but for the choice of the look: it has to be made.
    fn close_all(&mut self) {
        self.palette_open = false;
        self.keys_open = false;
        self.settings_open = false;
        self.removing = None;
        self.logs_open = false;
        self.rss_open = false;
        self.search_open = false;
        self.remote_open = false;
        self.server_add = None;
        self.create_open = false;
        self.add_peers_for = None;
        self.replacing_trackers = None;
        self.updating = None;
        self.new_link = None;
        self.extras = None;
        self.rename_files = None;
        self.settings_file = None;
        self.session_stats_open = false;
        self.space_open = false;
        self.month_picture = None;
        self.news = None;
        self.health_open = false;
        self.editing = None;
        self.speeds = None;
        self.achievements_open = false;
        self.plugins_open = false;
    }

    /// Closes the one on top, in the order they are drawn, top first. False: none is open.
    fn close_top(&mut self) -> bool {
        std::mem::take(&mut self.palette_open)
            || self.server_add.take().is_some()
            || std::mem::take(&mut self.space_open)
            || self.month_picture.take().is_some()
            || self.news.take().is_some()
            || self.removing.take().is_some()
            || self.add_peers_for.take().is_some()
            || self.replacing_trackers.take().is_some()
            || self.updating.take().is_some()
            || self.new_link.take().is_some()
            || self.extras.take().is_some()
            // It asks first when something typed there would be lost.
            || self.rename_files.as_mut().map(|r| r.closing = true).is_some()
            || std::mem::take(&mut self.session_stats_open)
            || self.speeds.take().is_some()
            || self.editing.take().is_some()
            || std::mem::take(&mut self.plugins_open)
            || std::mem::take(&mut self.search_open)
            || std::mem::take(&mut self.remote_open)
            || std::mem::take(&mut self.rss_open)
            || std::mem::take(&mut self.logs_open)
            || std::mem::take(&mut self.create_open)
            || self.settings_file.take().is_some()
            || std::mem::take(&mut self.settings_open)
            || std::mem::take(&mut self.achievements_open)
            || std::mem::take(&mut self.health_open)
    }
}

/// The list «Что починить» (`views::fixes`), over whatever tab is.
pub struct FixesList {
    pub open: bool,
    /// The hidden troubles are unfolded at the foot of that list.
    pub hidden: bool,
    /// Where its badge was drawn last (the title bar in Tablo, the status bar in Classic): the
    /// list hangs from it.
    pub at: Rc<std::cell::Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    /// The press beside the list that closed it: the same press on the badge must not open it
    /// again.
    pub shut_at: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// When the window started (unix): what the journal tells of earlier runs is not of now.
    pub run_unix: u64,
}

impl Default for FixesList {
    fn default() -> FixesList {
        FixesList { open: false, hidden: false, at: Rc::default(), shut_at: None, run_unix: unix_now() }
    }
}

impl AppModel {
    pub fn open_settings(
        &mut self,
        open: bool,
        section: Option<SettingsSection>,
        cx: &mut Context<Self>,
    ) {
        self.dialogs.settings_open = open;
        if let Some(s) = section {
            self.dialogs.settings_section = s;
        }
        cx.notify();
    }

    pub fn ask_remove(&mut self, hashes: Option<Vec<String>>, cx: &mut Context<Self>) {
        let hashes = hashes.map(|h| self.without_coming(h, cx)).filter(|h| !h.is_empty());
        // "Confirm when removing" off (qBittorrent): removed from the list at once, the files
        // stay.
        if let Some(list) = &hashes
            && self
                .app
                .as_ref()
                .is_some_and(|a| !a.behaviour.confirm_remove)
        {
            crate::views::list::actions::remove_now(self, list.clone(), cx);
            return;
        }
        self.dialogs.removing = hashes;
        self.dialogs.remove_ticked = false;
        cx.notify();
    }

    /// `ask_remove` with the box for the files ticked: Shift+Del. It always asks: "Confirm when
    /// removing" off is about torrents that can be brought back.
    pub fn ask_delete(&mut self, hashes: Vec<String>, cx: &mut Context<Self>) {
        self.dialogs.removing = Some(self.without_coming(hashes, cx)).filter(|h| !h.is_empty());
        self.dialogs.remove_ticked = true;
        cx.notify();
    }

    pub fn open_logs(&mut self, open: bool, cx: &mut Context<Self>) {
        self.dialogs.logs_open = open;
        cx.notify();
    }

    pub fn open_rss(&mut self, open: bool, cx: &mut Context<Self>) {
        self.dialogs.rss_open = open;
        cx.notify();
    }

    /// Opens Search with `query` in its box and looks for it at once, when there is a source to ask;
    /// without one the words wait in the box.
    pub fn search_for(&mut self, query: String, cx: &mut Context<Self>) {
        let query = query.trim();
        self.opens.search_words = (!query.is_empty()).then(|| query.to_owned());
        self.open_search(true, cx);
    }

    pub fn open_search(&mut self, open: bool, cx: &mut Context<Self>) {
        self.dialogs.search_open = open;
        cx.notify();
    }

    /// The screen of a qBittorrent on another computer (`views::remote`).
    pub fn open_remote(&mut self, open: bool, cx: &mut Context<Self>) {
        self.dialogs.remote_open = open;
        if !open {
            // What waited there for a sign-in is asked about again: out of sight it would be forgotten.
            self.take_unsent(cx);
        }
        cx.notify();
    }

    /// The search plugins dialog, over the search window or on its own.
    pub fn open_plugins(&mut self, open: bool, cx: &mut Context<Self>) {
        // Closed, it keeps its marks while it goes.
        if open {
            self.dialogs.plugins_silent.clear();
        }
        self.dialogs.plugins_open = open;
        cx.notify();
    }

    /// The same from a search that some did not answer: their names as the search has them, and why.
    pub fn open_plugins_after(&mut self, silent: Vec<(String, String)>, cx: &mut Context<Self>) {
        self.open_plugins(true, cx);
        self.dialogs.plugins_silent = silent;
    }

    pub fn open_create(&mut self, open: bool, cx: &mut Context<Self>) {
        self.dialogs.create_open = open;
        cx.notify();
    }

    /// The create dialog with this file or folder already chosen, to be seeded at once.
    pub fn open_create_from(&mut self, path: String, cx: &mut Context<Self>) {
        self.opens.create_path = Some(path);
        self.open_create(true, cx);
    }

    /// Opens or closes the list «Что починить»; with nothing to mend it does not open.
    pub fn open_fixes(&mut self, open: bool, cx: &mut Context<Self>) {
        let open = open && !crate::views::fixes::of(self).is_empty();
        if self.fixes.open != open {
            self.fixes.open = open;
            self.fixes.hidden = false;
            cx.notify();
        }
    }

    pub fn ask_add_peers(&mut self, hash: Option<String>, cx: &mut Context<Self>) {
        self.dialogs.add_peers_for = hash;
        cx.notify();
    }

    /// Opens or closes the session's Statistics.
    pub fn open_session_stats(&mut self, open: bool, cx: &mut Context<Self>) {
        self.dialogs.session_stats_open = open;
        cx.notify();
    }

    /// Opens the picture of a month's summary, or closes it (None).
    pub fn open_month_picture(&mut self, month: Option<chrono::NaiveDate>, cx: &mut Context<Self>) {
        self.dialogs.month_picture = month;
        cx.notify();
    }

    /// Opens «Освободить место»: `disk` ("D:", as `fixes::disk_of` names one) when somebody is
    /// short of room there; None: the disk new downloads go to. It lies over the dialog it was
    /// asked from.
    pub fn open_space(&mut self, disk: Option<String>, cx: &mut Context<Self>) {
        self.dialogs.space_open = true;
        self.dialogs.space_disk = disk;
        cx.notify();
    }

    pub fn close_space(&mut self, cx: &mut Context<Self>) {
        self.dialogs.space_open = false;
        cx.notify();
    }

    /// Opens or closes «Здоровье Эфира»; with Air off, or before any adapter was chosen, it
    /// leads to the setting instead, where everything starts.
    pub fn open_health(&mut self, open: bool, cx: &mut Context<Self>) {
        if open && (self.needs_adapter() || !self.air_on()) {
            return self.pick_adapter(cx);
        }
        self.dialogs.health_open = open;
        cx.notify();
    }

    /// The network's state in Tablo's title: Air's opens its health, Intake's its settings.
    pub fn open_net_state(&mut self, cx: &mut Context<Self>) {
        match self.mode {
            Kind::Air => self.open_health(true, cx),
            Kind::Intake => self.open_connection(cx),
        }
    }

    /// «Добавить ссылки»: the add dialog with these links in it, or, with none in the text, the
    /// page that asks for them. Links are downloaded, whatever tab is open: what Air seeds lies on
    /// this disk. None: the dialog goes.
    pub fn open_links(&mut self, text: Option<String>, cx: &mut Context<Self>) {
        let Some(text) = text else {
            return self.open_gate(None, cx);
        };
        let (links, _) = crate::views::dialogs::links::parse_links(&text);
        if links.is_empty() {
            let gate = Gate { kind: Kind::Intake, source: None };
            return self.open_gate(Some(gate), cx);
        }
        self.ask_about(Kind::Intake, links, cx);
    }

    /// Opens "Category, tags, limits" for these torrents, or closes it (None).
    pub fn ask_edit(&mut self, hashes: Option<Vec<String>>, cx: &mut Context<Self>) {
        self.dialogs.editing = hashes.filter(|h| !h.is_empty());
        self.dialogs.edit_limits = false;
        cx.notify();
    }

    /// The same dialog, opened for the limits of these torrents.
    pub fn ask_limits(&mut self, hashes: Vec<String>, cx: &mut Context<Self>) {
        self.ask_edit(Some(hashes), cx);
        self.dialogs.edit_limits = true;
    }

    /// «Other…» of a menu with speeds: one for everything, or for these torrents.
    pub fn ask_speed(&mut self, up: bool, torrents: Vec<String>, cx: &mut Context<Self>) {
        self.dialogs.speeds = Some(SpeedAsk::Once { up, torrents });
        cx.notify();
    }

    /// «Edit speeds…», the caret in `list`.
    pub fn edit_speeds(&mut self, list: SpeedList, cx: &mut Context<Self>) {
        self.dialogs.speeds = Some(SpeedAsk::Lists(list));
        cx.notify();
    }

    pub fn close_speeds(&mut self, cx: &mut Context<Self>) {
        if self.dialogs.speeds.take().is_some() {
            cx.notify();
        }
    }

    /// Opens «Заменить адрес трекера» for these torrents, or closes it with `None`.
    pub fn ask_replace_trackers(&mut self, hashes: Option<Vec<String>>, cx: &mut Context<Self>) {
        self.dialogs.replacing_trackers = hashes.filter(|h| !h.is_empty());
        cx.notify();
    }

    /// Opens "Update the torrent" for this one, or closes it with `None`.
    pub fn ask_update(&mut self, ask: Option<UpdateAsk>, cx: &mut Context<Self>) {
        self.dialogs.updating = ask;
        cx.notify();
    }

    /// Opens "Use a new link" for this file, or closes it with `None`.
    pub fn ask_new_link(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.dialogs.new_link = id.map(|hash| UpdateAsk { hash, source: None });
        cx.notify();
    }

    /// Opens "Export settings" or the import of a file over what is open, or closes it (None).
    pub fn open_settings_file(&mut self, what: Option<SettingsFile>, cx: &mut Context<Self>) {
        self.dialogs.settings_file_turn += u64::from(what.is_some());
        self.dialogs.settings_file = what;
        cx.notify();
    }

    /// The log window on its Events page.
    pub fn open_events(&mut self, cx: &mut Context<Self>) {
        self.opens.logs_events = true;
        self.dialogs.logs_open = true;
        cx.notify();
    }

    pub fn open_palette(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.dialogs.palette_open != open {
            self.dialogs.palette_open = open;
            cx.notify();
        }
    }

    /// A command was run from the palette: it is the first of the last ones, `keep` of them, there
    /// and in window.json. A failure to write is of no importance.
    pub fn palette_ran(&mut self, key: String, keep: usize, cx: &mut Context<Self>) {
        let recent = &mut self.prefs.palette_recent;
        if recent.first() == Some(&key) {
            return;
        }
        recent.retain(|k| *k != key);
        recent.insert(0, key);
        recent.truncate(keep);
        if !self.is_demo()
            && let Some(path) = self.prefs_file.path.clone()
        {
            let keys = self.prefs.palette_recent.clone();
            cx.background_executor()
                .spawn(async move {
                    if let Err(e) = crate::prefs::save_palette_recent(&path, &keys) {
                        tracing::warn!("The palette's last commands were not saved: {e:#}");
                    }
                })
                .detach();
        }
    }

    /// F1, «?»: the shortcuts that work now. Not over the lock or the first choice of the look.
    pub fn open_keys(&mut self, open: bool, cx: &mut Context<Self>) {
        let open = open && !self.win.locked && !self.dialogs.picking_look;
        if self.dialogs.keys_open != open {
            self.dialogs.keys_open = open;
            cx.notify();
        }
    }

    pub fn toggle_palette(&mut self, cx: &mut Context<Self>) {
        self.dialogs.palette_open = !self.dialogs.palette_open;
        cx.notify();
    }

    /// Whether a dialog is open: the global shortcuts wait while one is.
    pub fn modal_open(&self) -> bool {
        self.dialogs.remote_open || self.dialog_open()
    }

    /// Something is open that only the window it is in has: what was typed into a dialog, the page
    /// of a remote server. Under the lock every dialog is closed.
    pub fn holds_the_window(&self) -> bool {
        self.dialogs.remote_open && !self.main_rests() || self.dialogs.keys_open || self.dialog_without_lock()
    }

    /// `modal_open` for a restart: the main server's page opens again by itself.
    pub fn open_over_main(&self) -> bool {
        self.dialogs.remote_open && !self.main_rests() || self.dialog_open()
    }

    /// The page of a remote server has the window, with no dialog over it.
    pub fn remote_on_top(&self) -> bool {
        self.dialogs.remote_open && !self.dialog_open()
    }

    /// «Где искать» has the window, with nothing that opens over it: it takes plugins dropped there.
    pub fn plugins_on_top(&self) -> bool {
        self.dialogs.plugins_open
            && !self.adding.here()
            && !self.dialogs.palette_open
            && !self.dialogs.keys_open
            && self.win.confirm.is_none()
            && !self.win.locked
    }

    fn dialog_open(&self) -> bool {
        self.dialogs.keys_open || self.dialog_under_keys()
    }

    /// A dialog, or the page of a remote server, has the keys under the card that tells of them.
    pub fn modal_open_under_keys(&self) -> bool {
        self.dialogs.remote_open || self.dialog_under_keys()
    }

    fn dialog_under_keys(&self) -> bool {
        self.win.locked || self.dialog_without_lock()
    }

    fn dialog_without_lock(&self) -> bool {
        self.dialogs.any() || self.adding.here() || self.win.confirm.is_some()
    }

    /// Every dialog closes at once (the lock comes over the window).
    pub fn close_all_dialogs(&mut self, cx: &mut Context<Self>) {
        self.fixes.open = false;
        self.disk.open = false;
        self.adding.gate = None;
        self.dialogs.close_all();
        self.win.confirm = None;
        cx.notify();
    }

    /// Closes the dialog on top, if one is open (in the order they are drawn, top first).
    /// Ported dialogs that handle Esc themselves never get here.
    pub fn close_top_dialog(&mut self, cx: &mut Context<Self>) -> bool {
        // A question lies over every dialog: it goes first, unanswered. The add dialog lies over
        // the ones it can open from, and «Освободить место» over it.
        if self.adding.here() && !self.gate_covered() {
            self.open_gate(None, cx);
            return true;
        }
        if self.win.confirm.take().is_some() || self.dialogs.close_top() {
            self.take_unsent(cx);
            cx.notify();
            return true;
        }
        if self.adding.here() {
            self.open_gate(None, cx);
            return true;
        }
        false
    }

    /// Esc: closes the dialog on top; outside dialogs the lists «Что починить» and «Что делает диск», the drawer, else
    /// the brush, else the newest toast.
    pub fn escape(&mut self, cx: &mut Context<Self>) {
        if self.close_top_dialog(cx) {
            return;
        }
        if self.fixes.open {
            self.open_fixes(false, cx);
            return;
        }
        if self.disk.open {
            self.open_disk(false, cx);
            return;
        }
        if self.panes.drawer.is_some() {
            self.open_details(None, None, cx);
        } else if self.tablo_panel() && self.list.selected.get(self.mode).is_some() {
            // The details panel stands for the selection: Esc lets the column show the tab.
            self.select(None, cx);
        } else if self.charts.brush.is_some() {
            self.set_brush(None, cx);
        } else {
            self.dismiss_newest(cx);
        }
    }

    /// Ctrl+F: asks the list to focus its search box.
    pub fn focus_search(&mut self, cx: &mut Context<Self>) {
        self.close_stats(cx);
        cx.emit(UiEvent::FocusSearch);
    }

    /// Settings at `section`, brought to its row `row` (an id), which lights up for a moment.
    pub fn open_settings_at(
        &mut self,
        section: SettingsSection,
        row: &str,
        cx: &mut Context<Self>,
    ) {
        self.opens.settings = Some(format!("jump:{row}"));
        self.open_settings(true, Some(section), cx);
    }

    /// A WireGuard file dropped on the window: Settings opens at the VPNs and takes it.
    pub fn take_vpn_file(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        self.opens.vpn_file = Some(file);
        self.open_settings(true, Some(SettingsSection::Vpn), cx);
    }

    /// Settings → Network, from the connection in the title and the status bar; Air without its
    /// adapter goes straight to the adapter's row.
    pub fn open_connection(&mut self, cx: &mut Context<Self>) {
        let waiting = self.mode == Kind::Air
            && self
                .snap
                .as_deref()
                .is_some_and(|s| matches!(s.link, Link::Waiting { .. }));
        if waiting {
            self.pick_adapter(cx);
            return;
        }
        // Downloads that go through a VPN are the VPN page's matter.
        let through = self.mode == Kind::Intake && self.snap.as_deref().is_some_and(|s| s.through.is_some());
        let page = if through { SettingsSection::Vpn } else { SettingsSection::Network };
        self.open_settings(true, Some(page), cx);
    }
}
