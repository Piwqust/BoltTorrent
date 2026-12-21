//! Search (components/Search.tsx, grown into qBittorrent's search engine): a query goes to the
//! owner's Torznab indexers (Jackett, Prowlarr) and to the enabled search plugins at once; each
//! search opens a tab of its own whose results come in as each engine answers. Tabs and the
//! query history come back after a restart (Settings → Search); a middle click closes a tab.
//! What is picked downloads to Intake: magnets and links directly, a plugin's own links through
//! the plugin. `AppModel::search_query` (`--q`) is the demo's query, run once when the window
//! opens.

use crate::theme::KeyStop as _;
use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
    time::Duration,
};

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, AsyncApp, Context, Div, Entity, Focusable as _, FontWeight,
    InteractiveElement as _, InteractiveText, IntoElement, MouseButton, ParentElement as _, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText,
    Subscription, TextRun, UnderlineStyle, WeakEntity, Window, div, prelude::FluentBuilder as _,
    px,
};
use bolttorrent_services::plugins::meta;

use crate::{
    api::{
        Indexer, IndexerError, Kind, PluginsView, PythonState, SavedFilter, SavedTab, SearchResult,
        SearchSession, Source,
    },
    format::{bytes, when},
    i18n::{L, count},
    model::{AppModel, Gate, SettingsSection, ToastTone},
    theme::{self, Palette, glyph},
    views::{
        dialogs::{
            Btn, DIALOG_EDGE, dialog_top, DialogFocus, Frame, Menus, Shown, Size, btn, dialog,
            glyph_el, input_frame, scroll_thumb, select, spinner, tinted, tip, wait,
        },
        rss::{
            cell, empty_state, full_date, fx_title, ibtn, is_web, l2, no_source, open_web,
            source_of, text_scale, th, thead,
            tint_btn, trow, unix_now,
        },
        list::viewport::{Lines, line_key},
        search_filter as sf,
    },
};

/// Where Python comes from: the owner installs it, BoltTorrent only points the way.
pub const PYTHON_DOWNLOAD: &str = "https://www.python.org/downloads/windows/";
/// How often a running search is asked for what it found.
const POLL: Duration = Duration::from_millis(350);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortKey {
    Seeders,
    Size,
    Date,
}

impl SortKey {
    fn of(self, r: &SearchResult) -> i128 {
        match self {
            SortKey::Seeders => r.seeders.map_or(-1, i128::from),
            SortKey::Size => r.size.map_or(-1, i128::from),
            SortKey::Date => r.pub_unix.map_or(-1, i128::from),
        }
    }
}

/// Biggest, most seeded or newest first (`desc`), else the other way round; unknown values
/// last either way; ties keep the engines' order. `rows`: places in `results`.
fn sort(results: &[SearchResult], rows: &mut [usize], key: SortKey, desc: bool) {
    if desc {
        rows.sort_by_key(|i| std::cmp::Reverse(key.of(&results[*i])));
    } else {
        rows.sort_by_key(|i| {
            let k = key.of(&results[*i]);
            (k < 0, k)
        });
    }
}

/// The filter row's boxes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum FBox {
    Text,
    SeedsMin,
    SeedsMax,
    SizeMin,
    SizeMax,
}

const FBOXES: [FBox; 5] = [
    FBox::Text,
    FBox::SeedsMin,
    FBox::SeedsMax,
    FBox::SizeMin,
    FBox::SizeMax,
];

/// One search: its query, what came back and what is still running.
struct Tab {
    id: u64,
    query: String,
    category: String,
    results: Vec<SearchResult>,
    torznab_errors: Vec<IndexerError>,
    plugin_errors: Vec<IndexerError>,
    /// The Torznab answer awaited (its number).
    torznab: Option<u64>,
    /// The plugins' search is being started.
    plugins_starting: bool,
    /// The plugins' search under way and where its next poll starts.
    job: Option<u64>,
    next: usize,
    filter: SavedFilter,
    min_unit: usize,
    max_unit: usize,
    /// Came back from the last run; its results may not have been kept.
    restored: bool,
    /// No engine that is on knows the category, so none was asked.
    unasked: bool,
    /// The engines couldn't be asked (a toast said why).
    failed: bool,
}

impl Tab {
    fn new(id: u64, query: String, category: String) -> Self {
        Tab {
            id,
            query,
            category,
            results: Vec::new(),
            torznab_errors: Vec::new(),
            plugin_errors: Vec::new(),
            torznab: None,
            plugins_starting: false,
            job: None,
            next: 0,
            filter: SavedFilter::default(),
            min_unit: 1,
            max_unit: 1,
            restored: false,
            unasked: false,
            failed: false,
        }
    }

    fn busy(&self) -> bool {
        self.torznab.is_some() || self.plugins_starting || self.job.is_some()
    }

    fn errors(&self) -> Vec<(IndexerError, bool)> {
        self.torznab_errors
            .iter()
            .map(|e| (e.clone(), false))
            .chain(self.plugin_errors.iter().map(|e| (e.clone(), true)))
            .collect()
    }
}

pub struct SearchView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    presence: Shown<()>,
    query: Option<Entity<InputState>>,
    boxes: HashMap<FBox, Entity<InputState>>,
    /// Filter boxes whose text isn't a number.
    bad: HashSet<FBox>,
    _subs: Vec<Subscription>,
    shown: bool,
    /// Bumped when the window closes: a late list of indexers is dropped.
    era: u64,
    indexers: Option<Vec<Indexer>>,
    failed: bool,
    plugins: Option<PluginsView>,
    tabs: Vec<Tab>,
    current: usize,
    next_tab: u64,
    history: Vec<String>,
    session_loaded: bool,
    /// The category new searches use (an index of `meta::CATEGORIES`).
    category: usize,
    sort: SortKey,
    /// Biggest first; a second click on the column's header turns it round.
    sort_desc: bool,
    /// Counts Torznab searches: a late answer for a closed or stopped tab is dropped.
    seq: u64,
    polling: bool,
    menus: Menus,
    history_open: bool,
    /// The tab whose filters the boxes show.
    synced_tab: Option<u64>,
    /// The link a plugin is fetching.
    fetching: Option<String>,
    /// The plugins dialog was open: when it closes, the list is read again.
    plugins_was_open: bool,
    demo_ran: bool,
    focus_query: bool,
    /// The demo's query, typed into the box on the next frame.
    pending_text: Option<String>,
    scroll: ScrollHandle,
    lines: Lines,
    /// The tab strip: a new or picked tab is scrolled into sight (`reveal_tab`).
    tabs_scroll: ScrollHandle,
    reveal_tab: bool,
}

fn is_magnet(link: &str) -> bool {
    link.trim().to_ascii_lowercase().starts_with("magnet:")
}

impl SearchView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            presence: Shown::default(),
            query: None,
            boxes: HashMap::new(),
            bad: HashSet::new(),
            _subs: Vec::new(),
            shown: false,
            era: 0,
            indexers: None,
            failed: false,
            plugins: None,
            tabs: Vec::new(),
            current: 0,
            next_tab: 0,
            history: Vec::new(),
            session_loaded: false,
            category: 0,
            sort: SortKey::Seeders,
            sort_desc: true,
            seq: 0,
            polling: false,
            menus: Menus::default(),
            history_open: false,
            synced_tab: None,
            fetching: None,
            plugins_was_open: false,
            demo_ran: false,
            focus_query: false,
            pending_text: None,
            scroll: ScrollHandle::new(),
            lines: Lines::default(),
            tabs_scroll: ScrollHandle::new(),
            reveal_tab: false,
        }
    }

    fn ensure_query(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(q) = &self.query {
            return q.clone();
        }
        let q = cx.new(|cx| {
            InputState::new(window, cx).placeholder(L(
                "Name of a release, such as ubuntu 24.04",
                "Название раздачи, например ubuntu 24.04",
            ))
        });
        self._subs
            .push(cx.subscribe(&q, |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.run(None, cx),
                _ => {}
            }));
        self.query = Some(q.clone());
        q
    }

    /// The filter boxes, made once.
    fn ensure_boxes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.boxes.is_empty() {
            return;
        }
        for b in FBOXES {
            let ph = match b {
                FBox::Text => L("Filter results", "Фильтр результатов"),
                FBox::SeedsMin | FBox::SizeMin => L("from", "от"),
                FBox::SeedsMax | FBox::SizeMax => L("to", "до"),
            };
            let s = cx.new(|cx| InputState::new(window, cx).placeholder(ph));
            self._subs
                .push(cx.subscribe(&s, move |this, _, ev: &InputEvent, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.filter_changed(b, cx);
                    }
                }));
            self.boxes.insert(b, s);
        }
    }

    fn box_text(&self, b: FBox, cx: &Context<Self>) -> String {
        self.boxes
            .get(&b)
            .map(|s| s.read(cx).value().to_string())
            .unwrap_or_default()
    }

    /// A box changed: its value goes into the open tab's filter when it reads.
    fn filter_changed(&mut self, b: FBox, cx: &mut Context<Self>) {
        let t = self.box_text(b, cx);
        let Some(tab) = self.tabs.get_mut(self.current) else {
            return;
        };
        let ok = match b {
            FBox::Text => {
                tab.filter.text = t;
                true
            }
            FBox::SeedsMin => sf::parse_count(&t)
                .map(|v| tab.filter.min_seeds = v)
                .is_ok(),
            FBox::SeedsMax => sf::parse_count(&t)
                .map(|v| tab.filter.max_seeds = v)
                .is_ok(),
            FBox::SizeMin => sf::parse_size(&t, tab.min_unit)
                .map(|v| tab.filter.min_size = v)
                .is_ok(),
            FBox::SizeMax => sf::parse_size(&t, tab.max_unit)
                .map(|v| tab.filter.max_size = v)
                .is_ok(),
        };
        if ok {
            self.bad.remove(&b);
        } else {
            self.bad.insert(b);
        }
        cx.notify();
    }

    /// The boxes show the open tab's filters (after a switch of tabs).
    fn sync_boxes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.current) else {
            return;
        };
        if self.synced_tab == Some(tab.id) {
            return;
        }
        self.synced_tab = Some(tab.id);
        let f = tab.filter.clone();
        let (lo, hi) = (tab.min_unit, tab.max_unit);
        let n = |v: Option<u32>| v.map(|v| v.to_string()).unwrap_or_default();
        let values = [
            (FBox::Text, f.text.clone()),
            (FBox::SeedsMin, n(f.min_seeds)),
            (FBox::SeedsMax, n(f.max_seeds)),
            (FBox::SizeMin, sf::size_text(f.min_size, lo)),
            (FBox::SizeMax, sf::size_text(f.max_size, hi)),
        ];
        for (b, v) in values {
            if let Some(s) = self.boxes.get(&b) {
                s.update(cx, |s, cx| s.set_value(v, window, cx));
            }
        }
        self.bad.clear();
    }

    fn text(&self, cx: &Context<Self>) -> String {
        self.query
            .as_ref()
            .map(|q| q.read(cx).value().to_string())
            .unwrap_or_default()
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.menus.close() || std::mem::take(&mut self.history_open) {
            cx.notify();
            return;
        }
        self.save_session(cx);
        self.model.update(cx, |m, cx| m.open_search(false, cx));
    }

    fn open_search_settings(&mut self, cx: &mut Context<Self>) {
        self.save_session(cx);
        self.model.update(cx, |m, cx| {
            m.open_search(false, cx);
            m.open_settings(true, Some(SettingsSection::Search), cx);
        });
    }

    fn open_plugins(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.open_plugins(true, cx));
    }

    fn enabled_indexers(&self) -> Vec<String> {
        self.indexers
            .iter()
            .flatten()
            .filter(|x| x.enabled)
            .map(|x| x.name.clone())
            .collect()
    }

    /// Enabled plugins that load (their own names).
    fn enabled_plugins(&self) -> Vec<String> {
        self.plugins
            .iter()
            .flat_map(|v| &v.plugins)
            .filter(|p| p.enabled && p.error.is_none())
            .map(|p| p.display_name().to_owned())
            .collect()
    }

    fn python_ok(&self) -> bool {
        self.plugins
            .as_ref()
            .is_some_and(|v| v.python.state == PythonState::Ok)
    }

    /// Some engine would answer: an indexer that is on, or a plugin that is on with Python to
    /// run it. Without one a search would open a tab that only says «nothing found».
    fn can_search(&self) -> bool {
        !self.enabled_indexers().is_empty()
            || (!self.enabled_plugins().is_empty() && self.python_ok())
    }

    /// Whether a plugin that is on would be asked: it knows the category, or doesn't load (the
    /// search then names it).
    fn plugins_know(&self, cat: &str) -> bool {
        self.python_ok()
            && self
                .plugins
                .iter()
                .flat_map(|v| &v.plugins)
                .filter(|p| p.enabled)
                .any(|p| p.error.is_some() || cat == "all" || p.categories.iter().any(|c| c == cat))
    }

    fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    // ---- searching -------------------------------------------------------------------------

    /// Searches for `text` (the demo's query; else what is typed) in a new tab.
    fn run(&mut self, text: Option<String>, cx: &mut Context<Self>) {
        let query = text.unwrap_or_else(|| self.text(cx)).trim().to_owned();
        if query.is_empty() || !self.can_search() {
            return;
        }
        self.history_open = false;
        let len = self
            .plugins
            .as_ref()
            .map_or(50, |v| v.settings.history_len as usize);
        sf::remember(&mut self.history, &query, len);
        self.next_tab += 1;
        let cat = meta::CATEGORIES[self.category.min(meta::CATEGORIES.len() - 1)].to_owned();
        self.tabs.push(Tab::new(self.next_tab, query, cat));
        self.current = self.tabs.len() - 1;
        self.reveal_tab = true;
        self.start(self.next_tab, cx);
    }

    /// The tab `id` asks every engine again (a tab brought back without its results).
    fn again(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(i) = self.tab_index(id) {
            let t = &mut self.tabs[i];
            t.results.clear();
            t.torznab_errors.clear();
            t.plugin_errors.clear();
            t.restored = false;
            self.start(id, cx);
        }
    }

    /// Starts the Torznab indexers and the plugins for the tab `id`.
    fn start(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(i) = self.tab_index(id) else { return };
        let (query, cat) = (self.tabs[i].query.clone(), self.tabs[i].category.clone());
        let backend = self.model.read(cx).backend();
        // Torznab has no pictures: asked without a category, an indexer gives everything.
        let indexers = !self.enabled_indexers().is_empty()
            && (cat == "all" || meta::torznab_category(&cat).is_some());
        let plugins = self.plugins_know(&cat);
        self.tabs[i].unasked = !indexers && !plugins;
        self.tabs[i].failed = false;
        if indexers {
            self.seq += 1;
            let seq = self.seq;
            self.tabs[i].torznab = Some(seq);
            let call = backend.search(
                query.clone(),
                meta::torznab_category(&cat).map(str::to_owned),
            );
            let task = self.model.update(cx, |m, cx| {
                m.act(L("Couldn't search", "Не удалось выполнить поиск"), call, cx)
            });
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let r = task.await;
                let _ = this.update(cx, |this, cx| {
                    let Some(t) = this.tabs.iter_mut().find(|t| t.torznab == Some(seq)) else {
                        return;
                    };
                    t.torznab = None;
                    if let Some(r) = r {
                        t.results.extend(r.results);
                        t.torznab_errors = r.errors;
                    } else {
                        t.failed = true;
                    }
                    this.finished(cx);
                });
            })
            .detach();
        }
        if plugins {
            self.tabs[i].plugins_starting = true;
            let call = backend.plugin_search_start(query, cat);
            let task = self.model.update(cx, |m, cx| {
                m.act(
                    L(
                        "Couldn't start the search plugins",
                        "Не удалось запустить поисковые плагины",
                    ),
                    call,
                    cx,
                )
            });
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let job = task.await;
                let _ = this.update(cx, |this, cx| {
                    let Some(i) = this.tab_index(id) else {
                        // Closed meanwhile: the search stops at once.
                        if let Some(job) = job {
                            let call = this.model.read(cx).backend().plugin_search_stop(job);
                            cx.background_spawn(call).detach();
                        }
                        return;
                    };
                    let t = &mut this.tabs[i];
                    if !t.plugins_starting {
                        // Stopped before it started.
                        if let Some(job) = job {
                            let call = this.model.read(cx).backend().plugin_search_stop(job);
                            cx.background_spawn(call).detach();
                        }
                        return;
                    }
                    t.plugins_starting = false;
                    t.failed |= job.is_none();
                    t.job = job;
                    t.next = 0;
                    if job.is_some() {
                        this.ensure_polling(cx);
                    }
                    this.finished(cx);
                });
            })
            .detach();
        }
        cx.notify();
    }

    /// A part of a search ended: when nothing runs any more, the tabs are kept.
    fn finished(&mut self, cx: &mut Context<Self>) {
        if !self.tabs.iter().any(Tab::busy) {
            self.save_session(cx);
        }
        cx.notify();
    }

    /// Asks the running plugin searches for news until none runs.
    fn ensure_polling(&mut self, cx: &mut Context<Self>) {
        if self.polling {
            return;
        }
        self.polling = true;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(POLL).await;
                let calls = this
                    .update(cx, |this, cx| {
                        let b = this.model.read(cx).backend();
                        let calls: Vec<_> = this
                            .tabs
                            .iter()
                            .filter_map(|t| {
                                t.job.map(|j| (t.id, j, b.plugin_search_poll(j, t.next)))
                            })
                            .collect();
                        if calls.is_empty() {
                            this.polling = false;
                        }
                        calls
                    })
                    .unwrap_or_default();
                if calls.is_empty() {
                    break;
                }
                for (id, job, call) in calls {
                    let page = call.await;
                    let _ = this.update(cx, |this, cx| {
                        let Some(i) = this.tab_index(id) else { return };
                        let t = &mut this.tabs[i];
                        if t.job != Some(job) {
                            return;
                        }
                        match page {
                            Ok(p) => {
                                t.results.extend(p.hits);
                                t.next = p.next;
                                t.plugin_errors = p.errors;
                                if p.running == 0 {
                                    t.job = None;
                                }
                            }
                            Err(e) => {
                                t.job = None;
                                t.plugin_errors.push(IndexerError {
                                    indexer: L("Search plugins", "Поисковые плагины").into(),
                                    error: format!("{e:#}"),
                                });
                            }
                        }
                        this.finished(cx);
                    });
                }
            }
        })
        .detach();
    }

    /// Stops the open tab's search; what came stays.
    fn stop(&mut self, cx: &mut Context<Self>) {
        let Some(t) = self.tabs.get_mut(self.current) else {
            return;
        };
        t.torznab = None;
        t.plugins_starting = false;
        if let Some(job) = t.job.take() {
            let b = self.model.read(cx).backend();
            // What it found up to now still comes in.
            let (id, next) = (t.id, t.next);
            let stop = b.plugin_search_stop(job);
            let poll = b.plugin_search_poll(job, next);
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let _ = stop.await;
                let page = poll.await;
                let _ = this.update(cx, |this, cx| {
                    if let (Some(i), Ok(p)) = (this.tab_index(id), page) {
                        this.tabs[i].results.extend(p.hits);
                        this.tabs[i].plugin_errors = p.errors;
                    }
                    this.finished(cx);
                });
            })
            .detach();
        }
        self.finished(cx);
    }

    fn close_tab(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.tabs.len() {
            return;
        }
        let t = self.tabs.remove(i);
        if let Some(job) = t.job {
            let call = self.model.read(cx).backend().plugin_search_stop(job);
            cx.background_spawn(call).detach();
        }
        if self.current >= self.tabs.len() {
            self.current = self.tabs.len().saturating_sub(1);
        } else if i < self.current {
            self.current -= 1;
        }
        self.synced_tab = None;
        self.reveal_tab = true;
        self.save_session(cx);
        cx.notify();
    }

    fn pick_tab(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.tabs.len() && i != self.current {
            self.current = i;
            self.synced_tab = None;
            self.reveal_tab = true;
            cx.notify();
        }
    }

    // ---- what is kept --------------------------------------------------------------------

    fn save_session(&mut self, cx: &mut Context<Self>) {
        if !self.session_loaded {
            return;
        }
        let s = SearchSession {
            tabs: self
                .tabs
                .iter()
                .map(|t| SavedTab {
                    query: t.query.clone(),
                    category: t.category.clone(),
                    results: t.results.clone(),
                    filter: t.filter.clone(),
                })
                .collect(),
            current: self.current,
            history: self.history.clone(),
        };
        let call = self.model.read(cx).backend().set_search_session(s);
        self.model
            .update(cx, |m, cx| {
                m.act(
                    L(
                        "Couldn't keep the search tabs",
                        "Не удалось сохранить вкладки поиска",
                    ),
                    call,
                    cx,
                )
            })
            .detach();
    }

    fn restore(&mut self, s: SearchSession) {
        self.history = s.history;
        for t in s.tabs {
            self.next_tab += 1;
            let mut tab = Tab::new(self.next_tab, t.query, t.category);
            tab.min_unit = sf::unit_for(t.filter.min_size);
            tab.max_unit = sf::unit_for(t.filter.max_size);
            tab.results = t.results;
            tab.filter = t.filter;
            tab.restored = true;
            self.tabs.push(tab);
        }
        self.current = s.current.min(self.tabs.len().saturating_sub(1));
        self.synced_tab = None;
        self.reveal_tab = true;
    }

    // ---- downloading ---------------------------------------------------------------------

    /// To Intake: through the add dialog, or at once when it is switched off.
    fn add(&mut self, source: Source, cx: &mut Context<Self>) {
        self.save_session(cx);
        self.model.update(cx, |m, cx| {
            let direct = m
                .snap
                .as_deref()
                .is_some_and(|s| !s.settings.adding.show_dialog);
            if direct {
                crate::views::dialogs::quick::add_now(m, vec![source], cx);
            } else {
                m.open_search(false, cx);
                m.open_gate(
                    Some(Gate {
                        kind: Kind::Intake,
                        source: Some(source),
                    }),
                    cx,
                );
            }
        });
    }

    fn download(&mut self, r: SearchResult, cx: &mut Context<Self>) {
        let own = r.plugin.as_deref().filter(|pid| {
            !is_magnet(&r.link)
                && self
                    .plugins
                    .iter()
                    .flat_map(|v| &v.plugins)
                    .any(|p| p.id == *pid && p.downloads)
        });
        let Some(pid) = own.map(str::to_owned) else {
            match source_of(&r.link) {
                Some(source) => self.add(source, cx),
                None => self.model.update(cx, |m, cx| {
                    m.toast(no_source(), ToastTone::Error, None, None, cx);
                }),
            }
            return;
        };
        // The plugin fetches its own result (5.3), then it is added like a file.
        self.fetching = Some(r.link.clone());
        let call = self.model.read(cx).backend().plugin_download(&pid, &r.link);
        let task = self.model.update(cx, |m, cx| {
            m.act(
                L(
                    "The plugin couldn't download the torrent",
                    "Плагин не смог скачать торрент",
                ),
                call,
                cx,
            )
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let path = task.await;
            let _ = this.update(cx, |this, cx| {
                this.fetching = None;
                if let Some(got) = path {
                    // some plugins find a magnet instead of saving a file
                    let source = match is_magnet(&got) {
                        true => Source::Magnet(got.trim().to_owned()),
                        false => Source::File(got),
                    };
                    this.add(source, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    // ---- loading ---------------------------------------------------------------------------

    fn load(&mut self, cx: &mut Context<Self>) {
        let era = self.era;
        let b = self.model.read(cx).backend();
        let (ix_call, pl_call) = (b.indexers(), b.search_plugins(false));
        let session_call = (!self.session_loaded).then(|| b.search_session());
        let task = self.model.update(cx, |m, cx| {
            m.act(
                L(
                    "Couldn't read the indexers",
                    "Не удалось прочитать индексаторы",
                ),
                ix_call,
                cx,
            )
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let plugins = pl_call.await.ok();
            let session = match session_call {
                Some(c) => Some(c.await.unwrap_or_default()),
                None => None,
            };
            let r = task.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(s) = session
                    && !this.session_loaded
                {
                    this.session_loaded = true;
                    this.restore(s);
                }
                this.plugins = plugins.or(this.plugins.take());
                if this.era != era {
                    return;
                }
                let Some(list) = r else {
                    this.failed = true;
                    cx.notify();
                    return;
                };
                this.indexers = Some(list);
                let any_on =
                    !this.enabled_indexers().is_empty() || !this.enabled_plugins().is_empty();
                this.focus_query = any_on;
                // The demo starts with a query (`--q ubuntu`): type it and search, once.
                let (demo, q) = {
                    let m = this.model.read(cx);
                    (m.is_demo(), m.search_query.trim().to_owned())
                };
                if demo && !this.demo_ran && any_on && !q.is_empty() {
                    this.demo_ran = true;
                    this.pending_text = Some(q.clone());
                    this.run(Some(q), cx);
                }
                this.demo_ran = true;
                cx.notify();
            });
        })
        .detach();
    }

    /// The plugins again (after their dialog closed).
    fn load_plugins(&mut self, cx: &mut Context<Self>) {
        let call = self.model.read(cx).backend().search_plugins(false);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Ok(v) = call.await {
                let _ = this.update(cx, |this, cx| {
                    this.plugins = Some(v);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

impl Render for SearchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, plugins_open) = {
            let m = self.model.read(cx);
            (m.search_open, m.plugins_open)
        };
        if self.plugins_was_open && !plugins_open {
            self.load_plugins(cx);
        }
        self.plugins_was_open = plugins_open;
        let opened = self.focus.sync(open, window, cx);
        let query = self.ensure_query(window, cx);
        self.ensure_boxes(window, cx);
        if !open && self.shown {
            self.shown = false;
            self.era += 1;
            self.menus.close();
            self.history_open = false;
        }
        // The results stay as they were while the dialog leaves.
        let Some(at) = self.presence.tick_open(open, window, cx) else {
            return div().into_any_element();
        };
        if open && (opened || !self.shown) {
            self.shown = true;
            self.failed = false;
            self.load(cx);
        }
        if let Some(t) = self.pending_text.take() {
            query.update(cx, |s, cx| s.set_value(t, window, cx));
        }
        if open && std::mem::take(&mut self.focus_query) {
            let h = query.clone();
            window.defer(cx, move |window, cx| {
                h.update(cx, |s, cx| s.focus(window, cx))
            });
        }
        self.sync_boxes(window, cx);
        if std::mem::take(&mut self.reveal_tab) {
            self.tabs_scroll.scroll_to_item(self.current);
        }

        let p = tinted(&theme::colors(cx), Kind::Intake);
        // The window's height less the dialog's header, footer and its room around it.
        let body_h = (window.viewport_size().height.as_f32() - 202. - dialog_top() - DIALOG_EDGE)
            .clamp(340., 620.);
        let indexers = self.enabled_indexers();
        let plugins = self.enabled_plugins();
        let tab = self.tabs.get(self.current);
        // The open tab's results that are shown, by their places in it.
        let rows: Vec<usize> = tab
            .map(|t| {
                let mut v: Vec<usize> = (0..t.results.len())
                    .filter(|i| sf::passes(&t.results[*i], &t.filter, &t.query))
                    .collect();
                sort(&t.results, &mut v, self.sort, self.sort_desc);
                v
            })
            .unwrap_or_default();
        let total = tab.map_or(0, |t| t.results.len());
        let footer_tab = tab.map(|t| (t.query.clone(), t.busy()));

        let body: AnyElement = match (&self.indexers, &self.plugins) {
            (None, _) if self.failed => empty_state(
                glyph::WARNING,
                L(
                    "Couldn't read the indexers",
                    "Не удалось прочитать индексаторы",
                ),
                L(
                    "BoltTorrent's engine didn't answer. Try again in a moment.",
                    "Движок BoltTorrent не ответил. Повторите через минуту.",
                ),
                Some(
                    btn(
                        "sx-retry",
                        Btn::Primary,
                        Size::Md,
                        Some(glyph::REFRESH),
                        L("Try again", "Повторить"),
                        false,
                        &p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.failed = false;
                        this.load(cx);
                        cx.notify();
                    }))
                    .into_any_element(),
                ),
                &p,
            )
            .into_any_element(),
            (None, _) => wait(
                "sx-wait",
                L("Reading the indexers\u{2026}", "Читаем индексаторы\u{2026}"),
                &p,
            )
            .into_any_element(),
            (Some(list), pl)
                if indexers.is_empty() && plugins.is_empty() && self.tabs.is_empty() =>
            {
                let nothing = list.is_empty() && pl.as_ref().is_none_or(|v| v.plugins.is_empty());
                empty_state(
                    glyph::FIND,
                    if nothing {
                        L("Nothing to search with yet", "Искать пока не через что")
                    } else {
                        L(
                            "All indexers and plugins are off",
                            "Все индексаторы и плагины выключены",
                        )
                    },
                    if nothing {
                        L(
                            "Search works through qBittorrent's search plugins or an indexer such as Jackett or Prowlarr. Install plugins or add an indexer, then search here and download what you pick.",
                            "Поиск работает через плагины поиска qBittorrent или индексаторы Jackett и Prowlarr. Поставьте плагины или добавьте индексатор, потом ищите здесь и скачивайте, что выберете.",
                        )
                    } else {
                        L(
                            "Turn one on in Settings \u{2192} Search or in Search plugins to search here.",
                            "Включите хотя бы один в настройках, раздел «Поиск», или в поисковых плагинах.",
                        )
                    },
                    Some(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                btn(
                                    "sx-settings",
                                    Btn::Primary,
                                    Size::Md,
                                    Some(glyph::SETTINGS),
                                    if nothing {
                                        L("Add an indexer…", "Добавить индексатор…")
                                    } else {
                                        L("Open search settings", "Открыть настройки поиска")
                                    },
                                    false,
                                    &p,
                                )
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.open_search_settings(cx)),
                                ),
                            )
                            .child(
                                btn(
                                    "sx-plugins-empty",
                                    Btn::Ghost,
                                    Size::Md,
                                    Some(glyph::PUZZLE),
                                    if nothing {
                                        L("Install plugins…", "Поставить плагины…")
                                    } else {
                                        L("Search plugins\u{2026}", "Поисковые плагины\u{2026}")
                                    },
                                    false,
                                    &p,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx))),
                            )
                            .into_any_element(),
                    ),
                    &p,
                )
                .into_any_element()
            }
            (Some(_), _) => self.render_main(&query, &indexers, &plugins, &rows, window, &p, cx),
        };

        let mut footer = vec![
            div()
                .flex_1()
                // Gives way to the buttons (960 px, larger text): it wraps instead of running
                // off the card's left edge.
                .min_w_0()
                .text_size(theme::fs(13.))
                .text_color(p.text_2)
                .when_some(footer_tab, |d, (q, busy)| {
                    let shown = rows.len() as u64;
                    let n = count(
                        total as u64,
                        ["result", "results"],
                        ["результат", "результата", "результатов"],
                    );
                    let text = if busy {
                        l2(
                            format!("Searching\u{2026} {n} so far"),
                            format!("Ищем\u{2026} Пока {n}"),
                            format!("Buscando\u{2026} {n} até agora"),
                        )
                    } else if shown as usize != total {
                        l2(
                            format!("Showing {shown} of {n} for \u{201c}{q}\u{201d}"),
                            format!("Показано {shown} из {n} по запросу «{q}»"),
                            format!("Mostrando {shown} de {n} para \u{201c}{q}\u{201d}"),
                        )
                    } else if total > 0 {
                        l2(
                            format!("{n} for \u{201c}{q}\u{201d}"),
                            format!("{n} по запросу «{q}»"),
                            format!("{n} para \u{201c}{q}\u{201d}"),
                        )
                    } else {
                        String::new()
                    };
                    d.child(text)
                })
                .into_any_element(),
        ];
        footer.push(
            btn(
                "sx-plugins",
                Btn::Quiet,
                Size::Md,
                Some(glyph::PUZZLE),
                L("Search plugins\u{2026}", "Поисковые плагины\u{2026}"),
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx)))
            .into_any_element(),
        );
        if self.indexers.as_ref().is_some_and(|l| !l.is_empty()) {
            footer.push(
                btn(
                    "sx-edit",
                    Btn::Quiet,
                    Size::Md,
                    Some(glyph::SETTINGS),
                    L("Edit indexers", "Изменить индексаторы"),
                    false,
                    &p,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_search_settings(cx)))
                .into_any_element(),
            );
        }
        footer.push(
            btn(
                "sx-close",
                Btn::Ghost,
                Size::Md,
                None,
                L("Close", "Закрыть"),
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element(),
        );

        dialog(
            Frame {
                id: "search",
                width: 1100.,
                title: L("Search", "Поиск").into(),
                sub: Some(
                    L(
                        "Through your search plugins and indexers. What you pick goes to the list.",
                        "Через ваши плагины поиска и индексаторы. Выбранное попадёт в список.",
                    )
                    .into(),
                ),
                body: div()
                    .h(px(body_h))
                    .flex()
                    .flex_col()
                    .child(body)
                    .into_any_element(),
                footer: Some(footer),
                at,
                body_scrolls: false,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| this.close(window, cx)),
        )
    }
}

impl SearchView {
    /// The query bar, the tabs, the open tab's errors and filters, then the hint or the table.
    #[allow(clippy::too_many_arguments)]
    fn render_main(
        &mut self,
        query: &Entity<InputState>,
        indexers: &[String],
        plugins: &[String],
        rows: &[usize],
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut out = div().flex_1().min_h_0().flex().flex_col();
        if let Some(n) = self.python_note(plugins, p, cx) {
            out = out.child(n);
        }
        out = out.child(self.query_bar(query, window, p, cx));
        // Searches from last time are shown, but nothing would answer a new one: say why
        // «Найти» is grey, and how to get something to search with.
        if indexers.is_empty() && plugins.is_empty() {
            out = out.child(self.no_sources_note(p, cx));
        }
        if !self.tabs.is_empty() {
            out = out.child(self.tab_strip(p, cx));
        }
        let Some(tab) = self.tabs.get(self.current) else {
            return out
                .child(self.start_hint(indexers, plugins, p, cx))
                .into_any_element();
        };
        let errors = tab.errors();
        if !errors.is_empty() {
            let mut errs = div().flex_shrink_0().flex().flex_col();
            for (i, (e, plugin)) in errors.iter().enumerate() {
                errs = errs.child(self.error_line(i, &e.indexer, &e.error, *plugin, p));
            }
            out = out.child(errs);
        }
        let (busy, restored, empty, tid, q) = (
            tab.busy(),
            tab.restored,
            tab.results.is_empty(),
            tab.id,
            tab.query.clone(),
        );
        let (unasked, failed) = (tab.unasked, tab.failed && errors.is_empty());
        let cat = meta::CATEGORIES
            .iter()
            .position(|c| *c == tab.category)
            .and_then(|i| sf::category_labels().into_iter().nth(i))
            .unwrap_or_default();
        if !empty {
            out = out.child(self.filter_row(window, p, cx));
        }
        let rest = if empty && busy {
            wait(
                "sx-searching",
                L(
                    "Asking the engines\u{2026}",
                    "Спрашиваем поисковики\u{2026}",
                ),
                p,
            )
            .into_any_element()
        } else if empty && restored {
            empty_state(
                glyph::REFRESH,
                l2(
                    format!("\u{201c}{q}\u{201d} from last time"),
                    format!("«{q}» с прошлого раза"),
                    format!("\u{201c}{q}\u{201d} da última vez"),
                ),
                L(
                    "Its results weren't kept. Search again to see what the engines have now.",
                    "Результаты не сохранялись. Повторите поиск, чтобы увидеть, что есть сейчас.",
                ),
                Some({
                    let can = self.can_search();
                    btn(
                        "sx-again-tab",
                        Btn::Primary,
                        Size::Md,
                        Some(glyph::SEARCH),
                        L("Search again", "Искать снова"),
                        !can,
                        p,
                    )
                    .when(can, |b| {
                        b.on_click(cx.listener(move |this, _, _, cx| this.again(tid, cx)))
                    })
                    .when(!can, |b| {
                        b.tooltip(tip(L(
                            "No indexer or search plugin can search now",
                            "Сейчас искать не через что",
                        )))
                    })
                    .into_any_element()
                }),
                p,
            )
            .into_any_element()
        } else if empty && unasked {
            empty_state(
                glyph::SEARCH,
                l2(
                    format!("Nobody to ask about \u{201c}{cat}\u{201d}"),
                    format!("В категории «{cat}» искать не через что"),
                    format!("Ninguém para consultar sobre \u{201c}{cat}\u{201d}"),
                ),
                L(
                    "None of the indexers and plugins that are on knows this category, so none was asked.",
                    "Ни один включённый индексатор или плагин её не знает, поэтому никого не спрашивали.",
                ),
                Some(
                    btn(
                        "sx-everywhere",
                        Btn::Primary,
                        Size::Md,
                        Some(glyph::SEARCH),
                        L("Search in everything", "Искать во всём"),
                        false,
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(i) = this.tab_index(tid) {
                            this.tabs[i].category = "all".to_owned();
                            this.again(tid, cx);
                        }
                    }))
                    .into_any_element(),
                ),
                p,
            )
            .debug_selector(|| "sx-unasked".into())
            .into_any_element()
        } else if empty && failed {
            empty_state(
                glyph::WARNING,
                L("The search failed", "Поиск не удался"),
                L(
                    "Not every engine could be asked, so this is not \u{201c}nothing found\u{201d} yet. Try again.",
                    "Спросить удалось не всех, так что это ещё не «ничего нет». Повторите поиск.",
                ),
                Some(
                    btn(
                        "sx-retry-tab",
                        Btn::Primary,
                        Size::Md,
                        Some(glyph::REFRESH),
                        L("Search again", "Искать снова"),
                        false,
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| this.again(tid, cx)))
                    .into_any_element(),
                ),
                p,
            )
            .into_any_element()
        } else if empty {
            let q2 = query.clone();
            let again = btn(
                "sx-again",
                Btn::Ghost,
                Size::Md,
                Some(glyph::SEARCH),
                L("Change the query", "Изменить запрос"),
                false,
                p,
            )
            .on_click(cx.listener(move |_, _, window, cx| {
                q2.update(cx, |s, cx| s.focus(window, cx));
            }))
            .into_any_element();
            empty_state(
                glyph::SEARCH,
                l2(
                    format!("Nothing found for \u{201c}{q}\u{201d}"),
                    format!("По запросу «{q}» ничего нет"),
                    format!("Nada encontrado para \u{201c}{q}\u{201d}"),
                ),
                if errors.is_empty() {
                    L("Try fewer or other words.", "Попробуйте меньше слов или другие.")
                } else {
                    L(
                        "Try fewer or other words. Some engines didn't answer: see above.",
                        "Попробуйте меньше слов или другие. Часть поисковиков не ответила — см. выше.",
                    )
                },
                Some(again),
                p,
            )
            .into_any_element()
        } else if rows.is_empty() {
            empty_state(
                glyph::FILTER,
                L(
                    "Every result is filtered out",
                    "Фильтры скрыли все результаты",
                ),
                L(
                    "Loosen the filters above to see them.",
                    "Ослабьте фильтры выше, чтобы их увидеть.",
                ),
                None,
                p,
            )
            .into_any_element()
        } else {
            // The card's width less its padding.
            let body_w =
                (window.viewport_size().width.as_f32() - 2. * DIALOG_EDGE).min(1100.) - 2. * 24.;
            self.render_table(rows, body_w, window, p, cx)
        };
        out.child(rest).into_any_element()
    }

    /// Plugins are on but Python can't run them.
    /// Nothing to search with: the plugins or the indexers, and a button for each.
    fn no_sources_note(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        div()
            .debug_selector(|| "sx-none".into())
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .mb(px(10.))
            .rounded(theme::r(8.))
            .bg(p.raise_2)
            .text_size(theme::fs(12.))
            .line_height(theme::fs(17.))
            .text_color(p.text_2)
            .child(glyph_el(glyph::INFO, 16.))
            .child(div().flex_1().min_w_0().text_color(p.text).child(L(
                "Search works through qBittorrent's search plugins or an indexer such as Jackett or Prowlarr. Neither is on yet.",
                "Поиск работает через плагины поиска qBittorrent или индексаторы Jackett и Prowlarr. Пока не включено ни то, ни другое.",
            )))
            .child(
                btn(
                    "sx-none-plugins",
                    Btn::Ghost,
                    Size::Sm,
                    Some(glyph::PUZZLE),
                    L("Install plugins…", "Поставить плагины…"),
                    false,
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx))),
            )
            .child(
                btn(
                    "sx-none-indexer",
                    Btn::Ghost,
                    Size::Sm,
                    Some(glyph::SETTINGS),
                    L("Add an indexer…", "Добавить индексатор…"),
                    false,
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_search_settings(cx))),
            )
    }

    fn python_note(&self, plugins: &[String], p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let v = self.plugins.as_ref()?;
        if plugins.is_empty() || v.python.state == PythonState::Ok {
            return None;
        }
        let min = &v.python.min;
        let text = match v.python.state {
            PythonState::TooOld => l2(
                format!(
                    "Search plugins need Python {min} or later; this computer has {}. BoltTorrent searches only your indexers until it's updated.",
                    v.python.version.as_deref().unwrap_or_default()
                ),
                format!(
                    "Поисковым плагинам нужен Python {min} или новее, а здесь {}. Пока он не обновлён, BoltTorrent ищет только по индексаторам.",
                    v.python.version.as_deref().unwrap_or_default()
                ),
                format!(
                    "Os plugins de busca precisam do Python {min} ou superior; este computador tem o {}. O BoltTorrent busca apenas nos seus indexadores até que ele seja atualizado.",
                    v.python.version.as_deref().unwrap_or_default()
                ),
            ),
            PythonState::BadPath => l2(
                format!(
                    "The Python path in Settings \u{2192} Search doesn't run Python {min}. BoltTorrent searches only your indexers until it's fixed."
                ),
                format!(
                    "Путь к Python в настройках поиска не запускает Python {min}. Пока путь не исправлен, BoltTorrent ищет только по индексаторам."
                ),
                format!(
                    "O caminho do Python em Configurações \u{2192} Busca não executa o Python {min}. O BoltTorrent busca apenas nos seus indexadores até que isso seja corrigido."
                ),
            ),
            _ => l2(
                format!(
                    "Search plugins need Python {min} or later, and it isn't installed. BoltTorrent doesn't install it: get it from python.org, then search again."
                ),
                format!(
                    "Поисковым плагинам нужен Python {min} или новее, а он не установлен. BoltTorrent его не ставит: скачайте с python.org и повторите поиск."
                ),
                format!(
                    "Os plugins de busca precisam do Python {min} ou superior, e ele não está instalado. O BoltTorrent não o instala: baixe em python.org e busque novamente."
                ),
            ),
        };
        Some(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(8.))
                .mb(px(10.))
                .rounded(theme::r(8.))
                .bg(p.amber.opacity(0.12))
                .text_size(theme::fs(12.))
                .line_height(theme::fs(17.))
                .text_color(p.amber)
                .child(glyph_el(glyph::WARNING, 16.))
                .child(div().flex_1().min_w_0().text_color(p.text).child(text))
                .child(
                    btn(
                        "sx-py-get",
                        Btn::Ghost,
                        Size::Sm,
                        Some(glyph::DOWNLOAD),
                        L("Install Python", "Установить Python"),
                        false,
                        p,
                    )
                    .on_click(|_, _, cx| cx.open_url(PYTHON_DOWNLOAD)),
                )
                .child(
                    btn(
                        "sx-py-plugins",
                        Btn::Quiet,
                        Size::Sm,
                        None,
                        L("Search plugins\u{2026}", "Поисковые плагины\u{2026}"),
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.open_plugins(cx))),
                ),
        )
    }

    /// The box, the category, the history and Search (Stop while the open tab searches).
    fn query_bar(
        &mut self,
        query: &Entity<InputState>,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let focused = query.focus_handle(cx).contains_focused(window, cx);
        let typed = !self.text(cx).trim().is_empty();
        let can = self.can_search();
        let busy = self.tabs.get(self.current).is_some_and(Tab::busy);
        let submit = btn(
            "sx-go",
            Btn::Primary,
            Size::Md,
            Some(glyph::SEARCH),
            L("Search", "Найти"),
            !(typed && can),
            p,
        )
        .h(px(36.))
        .when(typed && can, |b| {
            b.on_click(cx.listener(|this, _, _, cx| this.run(None, cx)))
        })
        // Off with words typed: it says why instead of opening a tab that finds nothing.
        .when(typed && !can, |b| {
            b.tooltip(tip(L(
                "No indexer or search plugin can search now: turn one on, or install Python for the plugins",
                "Сейчас искать не через что: включите индексатор или поисковый плагин, а для плагинов установите Python",
            )))
        });
        let stop = busy.then(|| {
            btn(
                "sx-stop",
                Btn::Ghost,
                Size::Md,
                None,
                L("Stop", "Остановить"),
                false,
                p,
            )
            .h(px(36.))
            .gap(px(6.))
            .child(spinner("sx-busy", 16., p))
            .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
        });
        let cats = sf::category_labels();
        let category = select(
            "sx-cat",
            &cats,
            self.category,
            36.,
            p,
            window,
            cx,
            |this: &mut Self| &mut this.menus,
            Rc::new(|this: &mut Self, i, _, cx| {
                this.category = i;
                cx.notify();
            }),
            self.menus.open == Some("sx-cat"),
        );
        let history = (!self.history.is_empty()).then(|| {
            ibtn(
                "sx-hist",
                glyph::HISTORY,
                36.,
                L("Recent searches", "Недавние запросы"),
                false,
                p,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.history_open = !this.history_open;
                cx.notify();
            }))
        });
        let bar = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .mb(px(10.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(36.))
                    .rounded(theme::r(6.))
                    .bg(p.raise_2)
                    .border_1()
                    .border_color(if focused {
                        p.text_3
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(p.text_3)
                    .child(glyph_el(glyph::SEARCH, 12.))
                    .child(
                        div().flex_1().min_w_0().text_color(p.text).child(
                            Input::new(query)
                                .appearance(false)
                                .bordered(false)
                                .h(px(32.))
                                .px_0()
                                .text_size(theme::fs(14.)),
                        ),
                    ),
            )
            .children(history)
            .child(category)
            .children(stop)
            .child(submit);
        if !self.history_open {
            return bar;
        }
        // The recent queries under the bar: one click searches again.
        let hover = p.raise_2;
        let mut list = div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .mb(px(10.))
            .child(
                div()
                    .text_size(theme::fs(12.))
                    .text_color(p.text_3)
                    .child(L("Recent:", "Недавние:")),
            );
        for (i, h) in self.history.iter().take(20).enumerate() {
            let q = h.clone();
            list = list.child(
                div()
                    .id(("sx-h", i))
                    .px(px(8.))
                    .py(px(3.))
                    .rounded(theme::r(6.))
                    .border_1()
                    .border_color(p.line_2)
                    .text_size(theme::fs(12.))
                    .text_color(p.text_2)
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .child(sf::tab_label(h, 40))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(s) = &this.query {
                            s.update(cx, |s, cx| s.set_value(q.clone(), window, cx));
                        }
                        this.run(Some(q.clone()), cx);
                    })),
            );
        }
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(bar)
            .child(list)
    }

    /// `.fx-tabs`: a tab per search with its count; × or a middle click closes it.
    fn tab_strip(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let middle = self
            .plugins
            .as_ref()
            .is_none_or(|v| v.settings.middle_click_closes);
        let mut strip = div()
            .id("sx-tabs")
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(2.))
            .mb(px(10.))
            .border_b_1()
            .border_color(p.line)
            .track_scroll(&self.tabs_scroll)
            .key_scroll(&self.tabs_scroll)
            .overflow_x_scroll();
        for (i, t) in self.tabs.iter().enumerate() {
            let on = i == self.current;
            let hover = p.text_2;
            let close_hover = p.raise_3;
            let mut tab = div()
                .id(("sx-tab", i))
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .pt(px(6.))
                .pl(px(10.))
                .pr(px(4.))
                .pb(px(8.))
                .mb(px(-1.))
                .border_b_2()
                .border_color(if on {
                    p.k
                } else {
                    gpui_kit::transparent_black()
                })
                .text_size(theme::fs(13.))
                .line_height(theme::fs(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if on { p.text } else { p.text_3 })
                .cursor_pointer()
                .key_stop()
                .when(!on, |d| d.hover(move |s| s.text_color(hover)))
                .tooltip(tip(t.query.clone()))
                .child(sf::tab_label(&t.query, 28))
                .child(if t.busy() {
                    div()
                        .child(crate::motion::spinner_in(
                            SharedString::from(format!("sx-tab-spin-{}", t.id)),
                            12.,
                            p.k,
                            cx.reduce_motion(),
                        ))
                        .into_any_element()
                } else {
                    div()
                        .text_size(theme::fs(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.text_3)
                        .child(t.results.len().to_string())
                        .into_any_element()
                })
                .child(
                    div()
                        .id(("sx-tab-x", i))
                        .size(px(18.))
                        .rounded(theme::r(4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(p.text_3)
                        .hover(move |s| s.bg(close_hover))
                        .child(glyph_el(glyph::CLOSE, 12.))
                        .tooltip(tip(L("Close this search", "Закрыть этот поиск")))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.close_tab(i, cx);
                        })),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.pick_tab(i, cx)));
            if middle {
                tab = tab.on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this, _, _, cx| this.close_tab(i, cx)),
                );
            }
            strip = strip.child(tab);
        }
        div().flex_shrink_0().child(strip)
    }

    /// Before the first search: who will be asked, and the recent queries.
    fn start_hint(
        &self,
        indexers: &[String],
        plugins: &[String],
        p: &Palette,
        _cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut names: Vec<String> = indexers.to_vec();
        let plugins_run = self.python_ok();
        if plugins_run {
            names.extend(plugins.iter().cloned());
        }
        let n_ix = indexers.len() as u64;
        let n_pl = if plugins_run { plugins.len() as u64 } else { 0 };
        let who_en = match (n_ix, n_pl) {
            (0, p) => count(p, ["search plugin", "search plugins"], ["", "", ""]),
            (i, 0) => count(i, ["indexer", "indexers"], ["", "", ""]),
            (i, p) => format!(
                "{} and {}",
                count(i, ["indexer", "indexers"], ["", "", ""]),
                count(p, ["search plugin", "search plugins"], ["", "", ""])
            ),
        };
        let who_ru = match (n_ix, n_pl) {
            (0, p) => count(p, ["", ""], ["плагин", "плагина", "плагинов"]),
            (i, 0) => count(i, ["", ""], ["индексатор", "индексатора", "индексаторов"]),
            (i, p) => format!(
                "{} и {}",
                count(i, ["", ""], ["индексатор", "индексатора", "индексаторов"]),
                count(p, ["", ""], ["плагин", "плагина", "плагинов"])
            ),
        };
        let who_pt = match (n_ix, n_pl) {
            (0, p) => count(p, ["search plugin", "search plugins"], ["", "", ""]),
            (i, 0) => count(i, ["indexer", "indexers"], ["", "", ""]),
            (i, p) => format!(
                "{} e {}",
                count(i, ["indexer", "indexers"], ["", "", ""]),
                count(p, ["search plugin", "search plugins"], ["", "", ""])
            ),
        };
        let names = names.join(", ");
        empty_state(
            glyph::FIND,
            L("What are you looking for?", "Что ищем?"),
            l2(
                format!("Type a name and press Enter. BoltTorrent asks {who_en}: {names}. Each search opens a tab of its own."),
                format!("Введите название и нажмите Enter. BoltTorrent спросит {who_ru}: {names}. Каждый поиск открывается в своей вкладке."),
                format!("Digite um nome e pressione Enter. O BoltTorrent consulta {who_pt}: {names}. Cada busca abre em uma aba própria."),
            ),
            None,
            p,
        )
        .into_any_element()
    }

    /// A small box of the filter row.
    fn small_box(&self, b: FBox, w: f32, window: &Window, p: &Palette, cx: &Context<Self>) -> Div {
        let Some(s) = self.boxes.get(&b) else {
            return div();
        };
        let focused = s.read(cx).focus_handle(cx).is_focused(window);
        input_frame(focused, self.bad.contains(&b), p)
            .w(px(w))
            .h(px(30.))
            .px(px(8.))
            .flex()
            .items_center()
            .child(
                Input::new(s)
                    .appearance(false)
                    .bordered(false)
                    .h(px(26.))
                    .px_0()
                    .text_size(theme::fs(12.)),
            )
    }

    /// Filter, the query in names only or anywhere, seeds and size from–to (qBittorrent).
    fn filter_row(&mut self, window: &mut Window, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(tab) = self.tabs.get(self.current) else {
            return div();
        };
        let (names_only, lo, hi, any) = (
            tab.filter.names_only,
            tab.min_unit,
            tab.max_unit,
            sf::active(&tab.filter),
        );
        let label = |t: &str| {
            div()
                .flex_shrink_0()
                .text_size(theme::fs(12.))
                .text_color(p.text_3)
                .child(t.to_owned())
        };
        let search_in = select(
            "sx-in",
            &[
                L("Everywhere", "Везде").to_owned(),
                L("Names only", "Только в названиях").to_owned(),
            ],
            usize::from(names_only),
            30.,
            p,
            window,
            cx,
            |this: &mut Self| &mut this.menus,
            Rc::new(|this: &mut Self, i, _, cx| {
                if let Some(t) = this.tabs.get_mut(this.current) {
                    t.filter.names_only = i == 1;
                }
                cx.notify();
            }),
            self.menus.open == Some("sx-in"),
        );
        let units = sf::unit_labels();
        let unit = |id: &'static str,
                    chosen: usize,
                    max: bool,
                    this: &mut Self,
                    window: &mut Window,
                    cx: &mut Context<Self>| {
            let open = this.menus.open == Some(id);
            select(
                id,
                &units,
                chosen,
                30.,
                p,
                window,
                cx,
                |this: &mut Self| &mut this.menus,
                Rc::new(move |this: &mut Self, i, _, cx| {
                    if let Some(t) = this.tabs.get_mut(this.current) {
                        if max {
                            t.max_unit = i;
                        } else {
                            t.min_unit = i;
                        }
                    }
                    this.filter_changed(if max { FBox::SizeMax } else { FBox::SizeMin }, cx);
                }),
                open,
            )
        };
        let unit_lo = unit("sx-ulo", lo, false, self, window, cx);
        let unit_hi = unit("sx-uhi", hi, true, self, window, cx);
        let reset = any.then(|| {
            btn(
                "sx-reset",
                Btn::Quiet,
                Size::Sm,
                None,
                L("Reset filters", "Сбросить фильтры"),
                false,
                p,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                if let Some(t) = this.tabs.get_mut(this.current) {
                    t.filter = SavedFilter::default();
                }
                this.synced_tab = None;
                cx.notify();
            }))
        });
        div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .mb(px(10.))
            .child(
                div()
                    .text_color(p.text_3)
                    .child(glyph_el(glyph::FILTER, 12.)),
            )
            .child(self.small_box(FBox::Text, 180., window, p, cx))
            .child(label(L("Search in", "Искать")))
            .child(search_in)
            // Each range wraps as a whole: never «from» on one line and «to» on the next.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .ml(px(6.))
                    .child(label(L("Seeds", "Сиды")))
                    .child(self.small_box(FBox::SeedsMin, 54., window, p, cx))
                    .child(label("\u{2013}"))
                    .child(self.small_box(FBox::SeedsMax, 54., window, p, cx)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .ml(px(6.))
                    .child(label(L("Size", "Размер")))
                    .child(self.small_box(FBox::SizeMin, 58., window, p, cx))
                    .child(unit_lo)
                    .child(label("\u{2013}"))
                    .child(self.small_box(FBox::SizeMax, 58., window, p, cx))
                    .child(unit_hi),
            )
            .children(reset)
    }

    /// `.g-err`: an engine that didn't answer, with the way to its settings.
    fn error_line(&self, i: usize, engine: &str, error: &str, plugin: bool, p: &Palette) -> Div {
        let lead = format!("{engine}: ");
        let mid = if plugin {
            format!(
                "{}. {}",
                error.trim_end_matches('.'),
                L(
                    "The plugin may be out of date: see ",
                    "Возможно, плагин устарел: откройте "
                )
            )
        } else {
            format!(
                "{}. {}",
                error.trim_end_matches('.'),
                L(
                    "Check that it's running, and its address and API key in ",
                    "Проверьте, что он запущен, и его адрес и API-ключ в ",
                )
            )
        };
        let link = if plugin {
            L("Search plugins", "поисковые плагины")
        } else {
            L("Settings \u{2192} Search", "настройках поиска")
        };
        let text = format!("{lead}{mid}{link}.");
        let font = gpui_kit::font(theme::font_text());
        let run = |len: usize, color, weight, underline: bool| TextRun {
            len,
            font: gpui_kit::Font {
                weight,
                ..font.clone()
            },
            color,
            background_color: None,
            underline: underline.then_some(UnderlineStyle {
                thickness: px(1.),
                color: Some(p.k),
                wavy: false,
            }),
            strikethrough: None,
        };
        let start = lead.len() + mid.len();
        let runs = vec![
            run(engine.len(), p.text, FontWeight::SEMIBOLD, false),
            run(lead.len() - engine.len(), p.text, FontWeight::NORMAL, false),
            run(mid.len(), p.text, FontWeight::NORMAL, false),
            run(link.len(), p.k, FontWeight::NORMAL, true),
            run(1, p.text, FontWeight::NORMAL, false),
        ];
        let model = self.model.clone();
        let styled = StyledText::new(text).with_runs(runs);
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(8.))
            .mb(px(8.))
            .rounded(theme::r(8.))
            .bg(p.red.opacity(0.12))
            .text_size(theme::fs(12.))
            .line_height(theme::fs(17.))
            .text_color(p.red)
            .child(glyph_el(glyph::WARNING, 16.))
            .child(div().flex_1().min_w_0().child(
                InteractiveText::new(SharedString::from(format!("sx-err-{i}")), styled).on_click(
                    std::iter::once(start..start + link.len()).collect(),
                    move |_, _, cx| {
                        model.update(cx, |m, cx| {
                            if plugin {
                                m.open_plugins(true, cx);
                            } else {
                                m.open_search(false, cx);
                                m.open_settings(true, Some(SettingsSection::Search), cx);
                            }
                        });
                    },
                ),
            ))
    }

    fn render_table(
        &self,
        rows: &[usize],
        body_w: f32,
        window: &Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The fixed columns as wide as their longest header or value, so the names take the
        // rest and wrap less; a long engine name is cut (its whole name on hover). They grow
        // with the text size, so «Seeders» and «Leechers» don't run into their neighbours.
        let s = text_scale();
        let (w_size, w_seed, w_leech, w_date, w_act) =
            (84. * s, 80. * s, 72. * s, 88. * s, 150. * s);
        const W_ENGINE: f32 = 170.;
        // Too little left for the names (960 px, larger text): the engine goes under the name
        // instead of having a column of its own.
        let narrow = body_w - (w_size + w_seed + w_leech + w_date + w_act + W_ENGINE) < 200.;
        let now = unix_now();
        let desc = self.sort_desc;
        let sort_head = |label: &str, key: SortKey, w: f32, right: bool, cx: &mut Context<Self>| {
            let on = self.sort == key;
            let hover = p.text;
            div()
                .id(SharedString::from(format!("sx-th-{key:?}")))
                .w(px(w))
                .flex_shrink_0()
                .px(px(8.))
                .py(px(7.))
                .flex()
                .items_center()
                .gap(px(4.))
                .when(right, |d| d.justify_end())
                .cursor_pointer()
                .text_color(if on { p.text } else { p.text_3 })
                .hover(move |s| s.text_color(hover))
                .child(label.to_owned())
                .when(on, |d| {
                    d.child(glyph_el(
                        if desc {
                            glyph::CHEVRON_DOWN
                        } else {
                            glyph::CHEVRON_UP
                        },
                        12.,
                    ))
                })
                // A click sorts by the column, biggest first; another turns the order round.
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.sort == key {
                        this.sort_desc = !this.sort_desc;
                    } else {
                        this.sort = key;
                        this.sort_desc = true;
                    }
                    cx.notify();
                }))
        };
        let head = thead(p)
            .child(th(L("Title", "Название"), None, false))
            .child(sort_head(
                L("Size", "Размер"),
                SortKey::Size,
                w_size,
                true,
                cx,
            ))
            .child(sort_head(
                L("Seeders", "Сиды"),
                SortKey::Seeders,
                w_seed,
                true,
                cx,
            ))
            .child(th(L("Leechers", "Личи"), Some(w_leech), true))
            .when(!narrow, |h| {
                h.child(th(L("Engine", "Поисковик"), Some(W_ENGINE), false))
            })
            .child(sort_head(
                L("Date", "Дата"),
                SortKey::Date,
                w_date,
                false,
                cx,
            ))
            .child(div().w(px(w_act)).flex_shrink_0());
        let dash = || "\u{2014}".to_owned();
        // Only the results in sight are drawn.
        let results = self
            .tabs
            .get(self.current)
            .map_or(&[][..], |t| t.results.as_slice());
        let rows: Vec<&SearchResult> = rows.iter().filter_map(|i| results.get(*i)).collect();
        let key = |i: usize| line_key((&rows[i].link, &rows[i].title));
        let part = self
            .lines
            .part(&self.scroll, rows.len(), 44., key, None, window);
        let mut drawn: Vec<(u64, AnyElement)> = Vec::with_capacity(part.range.len());
        for i in part.range.clone() {
            let r = rows[i];
            let date = match r.pub_unix {
                Some(t) => div()
                    .id(("sx-date", i))
                    .whitespace_nowrap()
                    .child(when(t, now))
                    .tooltip(tip(full_date(t)))
                    .into_any_element(),
                None => div().child(dash()).into_any_element(),
            };
            let fetching = self.fetching.as_deref() == Some(r.link.as_str());
            // A plugin's own words: only a web page is opened.
            let page = r.info_url.clone().filter(|u| is_web(u)).map(|url| {
                ibtn(
                    ("sx-page", i),
                    glyph::OPEN,
                    28.,
                    L("Open the description page", "Открыть страницу описания"),
                    false,
                    p,
                )
                .on_click(move |_, _, cx| open_web(&url, cx))
            });
            let hit = r.clone();
            let dl = tint_btn(
                SharedString::from(format!("sx-dl-{i}")),
                Size::Sm,
                Some(glyph::DOWNLOAD),
                if fetching {
                    L("Getting\u{2026}", "Получаем\u{2026}")
                } else {
                    L("Download", "Скачать")
                },
                fetching,
                p,
            )
            .tooltip(tip(l2(
                format!("Download {}", r.title),
                format!("Скачать {}", r.title),
                format!("Baixar {}", r.title),
            )))
            .when(!fetching, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| this.download(hit.clone(), cx)))
            });
            let title = cell(None, false)
                .child(fx_title(r.title.clone(), false, p))
                .when(narrow, |c| {
                    c.child(
                        div()
                            .id(("sx-ix", i))
                            .mt(px(1.))
                            .truncate()
                            .text_size(theme::fs(12.))
                            .line_height(theme::fs(16.))
                            .text_color(p.text_3)
                            .child(r.indexer.clone())
                            .tooltip(tip(r.indexer.clone())),
                    )
                });
            let engine = (!narrow).then(|| {
                cell(Some(W_ENGINE), false).child(
                    div()
                        .id(("sx-ix", i))
                        .truncate()
                        .text_color(p.text_2)
                        .child(r.indexer.clone())
                        .tooltip(tip(r.indexer.clone())),
                )
            });
            let row = trow(("sx-r", i), p)
                    .debug_selector(move || format!("sx-r-{i}"))
                    .child(title)
                    .child(
                        cell(Some(w_size), true)
                            .whitespace_nowrap()
                            .child(r.size.map(bytes).unwrap_or_else(dash)),
                    )
                    .child(cell(Some(w_seed), true).child(match r.seeders {
                        Some(n) => {
                            let (fg, bg) = if n >= 50 {
                                (p.green, p.green.opacity(0.14))
                            } else if n > 0 {
                                (p.text_2, p.raise_2)
                            } else {
                                (p.amber, p.amber.opacity(0.14))
                            };
                            div()
                                .px(px(7.))
                                .py(px(2.))
                                .rounded_full()
                                .bg(bg)
                                .border_1()
                                .border_color(fg.opacity(0.25))
                                .text_size(theme::fs(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(fg)
                                .child(n.to_string())
                                .into_any_element()
                        }
                        None => div().text_color(p.text_3).child(dash()).into_any_element(),
                    }))
                    .child(
                        cell(Some(w_leech), true)
                            .child(r.leechers.map_or_else(dash, |n| n.to_string())),
                    )
                    .children(engine)
                    .child(cell(Some(w_date), false).child(date))
                    .child(
                        cell(Some(w_act), true).child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .children(page)
                                .child(dl),
                        ),
                    );
            drawn.push((key(i), row.into_any_element()));
        }
        let body = div()
            .id("sx-rows")
            .track_scroll(&self.scroll)
            .key_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .child(self.lines.list(part, drawn, &self.scroll, cx.entity_id()));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(head)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(body)
                    .children(scroll_thumb(&self.scroll, p.line_2)),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(title: &str, size: Option<u64>, seeders: Option<u32>, date: Option<u64>) -> SearchResult {
        SearchResult {
            title: title.into(),
            size,
            seeders,
            leechers: None,
            link: format!("magnet:?dn={title}"),
            indexer: "Jackett".into(),
            pub_unix: date,
            info_url: None,
            plugin: None,
        }
    }

    #[test]
    fn sorts_biggest_first_and_unknown_last() {
        let list = vec![
            r("a", Some(5), None, Some(30)),
            r("b", None, Some(9), Some(10)),
            r("c", Some(7), Some(2), None),
        ];
        let titles = |k, desc| {
            let mut v = vec![0, 1, 2];
            sort(&list, &mut v, k, desc);
            v.into_iter().map(|i| list[i].title.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(titles(SortKey::Seeders, true), ["b", "c", "a"]);
        assert_eq!(titles(SortKey::Size, true), ["c", "a", "b"]);
        assert_eq!(titles(SortKey::Date, true), ["a", "b", "c"]);
        // Turned round: smallest first, and what has no value stays last.
        assert_eq!(titles(SortKey::Seeders, false), ["c", "b", "a"]);
        assert_eq!(titles(SortKey::Size, false), ["a", "c", "b"]);
        assert_eq!(titles(SortKey::Date, false), ["b", "a", "c"]);
    }

    #[test]
    fn zero_seeders_sort_above_unknown() {
        let list = vec![r("x", None, None, None), r("y", None, Some(0), None)];
        for desc in [true, false] {
            let mut v = vec![0, 1];
            sort(&list, &mut v, SortKey::Seeders, desc);
            assert_eq!(v, [1, 0]);
        }
    }

    /// The search window in a headless window on the demo engine (`rss::ui`).
    mod ui {
        use gpui_kit::{ClipboardItem, TestAppContext};

        use super::*;
        use crate::views::rss::ui::{Ui, open};

        fn open_search(cx: &mut TestAppContext) -> (Ui, Entity<SearchView>) {
            let ui = open(cx);
            let view = ui.h.read_with(cx, |h, _| h.search.clone());
            let model = ui.model(cx);
            ui.act(cx, |_, cx| {
                model.update(cx, |m, cx| m.open_search(true, cx))
            });
            assert!(
                view.read_with(cx, |v, _| v.indexers.is_some()),
                "the indexers were read"
            );
            (ui, view)
        }

        #[gpui_kit::test]
        fn a_pasted_query_searches_in_a_new_tab(cx: &mut TestAppContext) {
            let (ui, view) = open_search(cx);
            let before = view.read_with(cx, |v, _| v.tabs.len());
            let q = view
                .read_with(cx, |v, _| v.query.clone())
                .expect("the query box");
            ui.focus(cx, &q);
            cx.write_to_clipboard(ClipboardItem::new_string("debian netinst".into()));
            ui.press(cx, "ctrl-v");
            assert_eq!(
                q.read_with(cx, |s, _| s.value().to_string()),
                "debian netinst"
            );
            assert_eq!(
                ui.pasted_links(cx),
                0,
                "the box took Ctrl+V, not the window"
            );
            ui.press(cx, "enter");
            let (tabs, current, history) = view.read_with(cx, |v, _| {
                (
                    v.tabs.iter().map(|t| t.query.clone()).collect::<Vec<_>>(),
                    v.current,
                    v.history.clone(),
                )
            });
            assert_eq!(tabs.len(), before + 1);
            assert_eq!(
                tabs[current], "debian netinst",
                "the new tab is the open one"
            );
            assert_eq!(history.first().map(String::as_str), Some("debian netinst"));
            // The demo's indexers answer after 900 ms.
            ui.wait_engine(cx, 1100);
            let found = view.read_with(cx, |v, _| v.tabs[v.current].results.len());
            assert!(found > 0, "the indexers' results came into the tab");
        }

        /// Audit 7: searches from last time are on screen, but nothing would answer a new one:
        /// the window says why and offers plugins or an indexer.
        #[gpui_kit::test]
        fn with_nothing_to_search_with_the_window_says_why(cx: &mut TestAppContext) {
            let (ui, view) = open_search(cx);
            let mut vcx = gpui_kit::VisualTestContext::from_window(ui.window, cx);
            assert!(
                vcx.debug_bounds("sx-none").is_none(),
                "the demo has indexers and plugins"
            );
            ui.act(cx, |_, cx| {
                view.update(cx, |v, cx| {
                    v.indexers = Some(Vec::new());
                    if let Some(pl) = v.plugins.as_mut() {
                        pl.plugins.clear();
                    }
                    v.tabs.push(Tab::new(9, "q".into(), "all".into()));
                    v.current = v.tabs.len() - 1;
                    cx.notify();
                })
            });
            let mut vcx = gpui_kit::VisualTestContext::from_window(ui.window, cx);
            assert!(vcx.debug_bounds("sx-none").is_some(), "the note says why");
        }

        /// No engine that is on knows the category: the tab says so instead of "Nothing found",
        /// and the Torznab indexers are not asked for everything under that name.
        #[gpui_kit::test]
        fn a_category_nobody_knows_is_said_so(cx: &mut TestAppContext) {
            let (ui, view) = open_search(cx);
            ui.act(cx, |_, cx| {
                view.update(cx, |v, cx| {
                    for p in v.plugins.iter_mut().flat_map(|v| &mut v.plugins) {
                        p.categories = vec!["all".into(), "movies".into()];
                    }
                    v.category = meta::CATEGORIES.iter().position(|c| *c == "pictures").unwrap();
                    v.run(Some("debian".into()), cx);
                })
            });
            let tab = |cx: &mut TestAppContext| {
                view.read_with(cx, |v, _| {
                    let t = &v.tabs[v.current];
                    (t.unasked, t.busy(), t.results.len())
                })
            };
            assert_eq!(tab(cx), (true, false, 0), "nobody was asked");
            let mut vcx = gpui_kit::VisualTestContext::from_window(ui.window, cx);
            assert!(vcx.debug_bounds("sx-unasked").is_some());
            // «Search in everything» asks them all.
            ui.act(cx, |_, cx| {
                view.update(cx, |v, cx| {
                    let id = v.tabs[v.current].id;
                    v.tabs[v.current].category = "all".into();
                    v.again(id, cx);
                })
            });
            assert!(tab(cx).1);
            ui.wait_engine(cx, 1100);
            assert!(tab(cx).2 > 0);
        }

        #[gpui_kit::test]
        fn a_pasted_number_filters_the_open_tab(cx: &mut TestAppContext) {
            let (ui, view) = open_search(cx);
            let q = view
                .read_with(cx, |v, _| v.query.clone())
                .expect("the query box");
            ui.focus(cx, &q);
            ui.typing(cx, "ubuntu");
            ui.press(cx, "enter");
            // The engines answer after a while; the filter row shows once there are results.
            ui.act(cx, |_, cx| {
                view.update(cx, |v, cx| {
                    let t = &mut v.tabs[v.current];
                    t.results
                        .push(r("Ubuntu 24.04", Some(6 << 30), Some(120), None));
                    t.results
                        .push(r("Ubuntu 22.04", Some(4 << 30), Some(12), None));
                    cx.notify();
                })
            });
            let seeds = view.read_with(cx, |v, _| v.boxes[&FBox::SeedsMin].clone());
            ui.focus(cx, &seeds);
            cx.write_to_clipboard(ClipboardItem::new_string("50".into()));
            ui.press(cx, "ctrl-v");
            let min = view.read_with(cx, |v, _| v.tabs[v.current].filter.min_seeds);
            assert_eq!(min, Some(50));
            ui.typing(cx, "x");
            assert!(
                view.read_with(cx, |v, _| v.bad.contains(&FBox::SeedsMin)),
                "a box that isn't a number is marked"
            );
            ui.wait_engine(cx, 1100);
        }
    }

    #[test]
    fn tabs_say_when_they_are_busy() {
        let mut t = Tab::new(1, "q".into(), "all".into());
        assert!(!t.busy());
        t.job = Some(3);
        assert!(t.busy());
        t.job = None;
        t.torznab_errors.push(IndexerError {
            indexer: "J".into(),
            error: "x".into(),
        });
        t.plugin_errors.push(IndexerError {
            indexer: "P".into(),
            error: "y".into(),
        });
        let e = t.errors();
        assert_eq!((e[0].1, e[1].1), (false, true));
        assert!(is_magnet(" MAGNET:?xt=1") && !is_magnet("https://x/t.torrent"));
    }
}
