//! What the window can be asked to show at start (`--mode`, `--open`, `--pick`, …), and what `--film` opens
//! in the middle of a run.

use super::*;

/// What the window can be asked to show at start: the demo address options of the React window
/// (`#mode=intake&open=details&pick=arch&tab=5`) as command-line flags.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StartOptions {
    pub mode: Option<Kind>,
    /// details | gate | settings | logs | rss | search | create | player | addpeers | remove |
    /// stats | look | achievements
    pub open: Option<String>,
    /// A part of a torrent's name; else the first one that is not in error.
    pub pick: Option<String>,
    /// The details tab, 1-based.
    pub tab: Option<usize>,
    pub view: Option<ViewMode>,
    pub section: Option<SettingsSection>,
    /// "a-b": minutes ago, from and to.
    pub brush: Option<(u64, u64)>,
    /// `chart=30m|3h|12h|24h|7d|30d`: the span of the speed chart (and of Classic's speed tab).
    pub chart: Option<ChartSpan>,
    /// The search window's query.
    pub q: Option<String>,
    /// `src=none`: the add dialog opens on its first step.
    pub src_none: bool,
    /// `src=<file.torrent>`: the add dialog opens on this file (the demo reads a real one).
    pub src: Option<String>,
    /// `folder-name=<text>`: the add dialog's «Имя папки» has this typed in (for pictures).
    pub folder_name: Option<String>,
    /// `--folder`: the folder the add dialog starts with, for pictures.
    pub folder: Option<String>,
    /// `--rename`: names given in the add dialog's tree (`gate::names`), for pictures.
    pub rename: Option<String>,
    /// Pick this many rows.
    pub bulk: usize,
    /// Toasts to show at start, for pictures: countdown | error | info | achievement | all.
    pub toast: Option<String>,
    /// `rss=rules`: the RSS window opens on its rules; `rss=test` also tests the first rule.
    pub rss: Option<String>,
    /// `indexers=none`: the demo engine forgets its indexers (search's empty state).
    pub indexers_none: bool,
    /// `stats-period=1d|7d|30d|12m|all`: the period Statistics opens on.
    pub stats_period: Option<String>,
    /// `stats-flow=all|sent|received`: what Statistics tells of.
    pub stats_flow: Option<crate::prefs::Flow>,
    /// `stats-hover=<column>[,<weekday>,<hour>]`: Statistics as if pointed at (for pictures).
    pub stats_hover: Option<String>,
    /// `settings-show=changed|tall|bans|help:<row id>|jump:<row id>`: Settings opens on «Изменено
    /// вами», as high as the window, on all the banned peers, with a row's «?» card out, or brought to a row
    /// by «Часто нужно» (for pictures).
    pub settings_show: Option<String>,
}

/// What a page or a dialog begins with when it next shows, left for it by the command line or by
/// whoever led there. Each is taken by the one it is for, once.
#[derive(Default)]
pub struct OpensWith {
    /// `--rss rules|test`: the RSS window.
    pub rss: Option<String>,
    /// A search result whose next episodes are wanted: the RSS window.
    pub rss_like: Option<LikeFrom>,
    /// `--stats-hover`: where Statistics is pointed at.
    pub stats_hover: Option<String>,
    /// `--folder-name`: what the add dialog's «Имя папки» says once its torrent is known.
    pub gate_folder_name: Option<String>,
    /// `--folder`: the folder the add dialog starts with.
    pub gate_folder: Option<String>,
    /// `--rename`: the names given in the add dialog's tree once its files are known.
    pub gate_names: Option<String>,
    /// `--settings-show`, or the row it was led to (`AppModel::open_settings_at`): Settings.
    pub settings: Option<String>,
    /// The file of a VPN that was dropped on the window: Settings takes it.
    pub vpn_file: Option<PathBuf>,
    /// Words Search opens with and looks for at once (`AppModel::search_for`).
    pub search_words: Option<String>,
    /// The file or folder the create dialog opens with (dropped on «Раздать свои файлы»).
    pub create_path: Option<String>,
    /// The log window opens on the engine's event journal.
    pub logs_events: bool,
    /// An event picked over the Air or Intake chart (`AppModel::show_event`): that journal lights and
    /// scrolls to it. One with a torrent of its own goes to the torrent's (`DetailsPanes`).
    pub events_focus: Option<EngineEvent>,
}

impl AppModel {
    /// What `--mode/--open/--pick/...` asked for, once the first snapshot is here.
    pub fn apply_start(&mut self, o: StartOptions, cx: &mut Context<Self>) {
        if let Some(m) = o.mode {
            self.mode = m;
            self.settle_mode();
        }
        let list = self.torrents_of(self.mode);
        let pick = match &o.pick {
            Some(p) => {
                let p = p.to_lowercase();
                let called = |name: &str| name.to_lowercase().contains(&p);
                list.iter().find(|t| called(&t.name) || called(&t.original_name))
            }
            None => list.iter().find(|t| t.state != StateName::Error),
        }
        .or(list.first())
        .map(|t| t.info_hash.clone());
        let bulk: Vec<String> = list
            .iter()
            .filter(|t| t.state != StateName::Error)
            .take(o.bulk)
            .map(|t| t.info_hash.clone())
            .collect();
        if let Some(h) = &pick {
            self.set_selected(Some(h.clone()));
        }
        let tab = o
            .tab
            .and_then(|n| DetailsTab::ALL.get(n.saturating_sub(1)).copied());
        if o.stats_period.is_some() {
            self.prefs.stats.period = o.stats_period.clone();
        }
        if let Some(flow) = o.stats_flow {
            self.prefs.stats.flow = flow;
        }
        self.opens.stats_hover = o.stats_hover.clone();
        self.opens.settings = o.settings_show.clone();
        // «gate-window» and the like: the add dialog in a window of its own, as from the tray.
        let own = o.open.as_deref().and_then(|name| name.strip_suffix("-window"));
        let own = own.filter(|name| matches!(*name, "gate" | "several" | "links"));
        match own.or(o.open.as_deref()) {
            Some("stats") => self.open_stats(cx),
            Some("details") if pick.is_some() => self.open_details(pick.clone(), tab, cx),
            Some("gate") => {
                self.opens.gate_folder_name = o.folder_name.clone();
                self.opens.gate_folder = o.folder.clone();
                self.opens.gate_names = o.rename.clone();
                self.adding.gate = Some(Gate {
                    kind: self.mode,
                    source: (!o.src_none).then(|| {
                        let file = "C:\\Users\\you\\Downloads\\Fedora-Workstation-Live-43.torrent";
                        let src = o.src.clone().unwrap_or_else(|| file.into());
                        // "video:https://…", for pictures: that page looked at for its video already.
                        if let Some(url) = src.strip_prefix("video:").filter(|_| self.is_demo()) {
                            let link = bolttorrent_core::VideoLink { url: url.to_owned(), title: String::new(), pick: None };
                            return Source::Video(link);
                        }
                        source_of(&src).unwrap_or(Source::File(src))
                    }),
                })
            }
            Some("adding") if self.is_demo() => self.show_adding(cx),
            Some("settings") => self.open_settings(true, o.section, cx),
            Some("updates") => {
                self.show_updates(crate::views::settings::updates::UPDATE_ROW, cx)
            }
            Some("news") => self.open_news(cx),
            Some("whatsnew") => self.open_whats_new(cx),
            Some("logs") => self.dialogs.logs_open = true,
            Some("rss") => {
                self.dialogs.rss_open = true;
                // The demo opens on its feeds, whatever page was open before.
                self.opens.rss = o.rss.clone().or_else(|| self.is_demo().then(|| "items".to_owned()));
            }
            // The words are looked for in the demo only: a real search goes out on a press.
            Some("search") => self.search_for(o.q.clone().filter(|_| self.is_demo()).unwrap_or_default(), cx),
            Some("create") => self.dialogs.create_open = true,
            Some("share") => {
                self.prefs.create_for_tracker = Some(false);
                let own = if cfg!(target_os = "linux") {
                    L("/data/Summer-2026", "/data/Лето-2026")
                } else {
                    L("D:\\Photos\\Summer-2026", "D:\\Фото\\Лето-2026")
                };
                self.open_create_from(o.folder.clone().unwrap_or_else(|| own.to_owned()), cx);
            }
            Some("remote") => self.dialogs.remote_open = true,
            // The demo's first server as the main one: its page, its dialog, and that one with nobody answering.
            Some(what @ ("remote-main" | "remote-add" | "remote-plain" | "remote-away")) if self.is_demo() => {
                let far = self.backend.remote();
                let attic = far.servers().0.iter().any(|s| s.name == "Attic");
                if what == "remote-away" && !attic {
                    drop(far.save(crate::api::RemoteEdit {
                        name: "Attic".into(),
                        url: "https://offline.example".into(),
                        username: "admin".into(),
                        secret: Some("demo".into()),
                        remember: true,
                        ..Default::default()
                    }));
                }
                let servers = far.servers().0;
                let one = if what == "remote-away" { servers.last() } else { servers.first() };
                self.set_main_server(one.map(|s| s.id.clone()), cx);
                self.dialogs.remote_open = true;
                if what != "remote-main" {
                    let magnet = "magnet:?xt=urn:btih:2c6b6858d61da9543d4231a71db4b1c9264b0685&dn=Sintel";
                    let second = if what == "remote-plain" {
                        "https://releases.example.org/ubuntu-26.04-desktop-amd64.iso"
                    } else {
                        "C:\\Users\\you\\Downloads\\Fedora-Workstation-Live-43.torrent"
                    };
                    self.opened_with(&[magnet.to_owned(), second.to_owned()], cx);
                }
            }
            Some("plugins") => self.dialogs.plugins_open = true,
            Some("fixes") => self.open_fixes(true, cx),
            Some("disk") => self.open_disk(true, cx),
            Some("addpeers") => self.dialogs.add_peers_for = pick.clone(),
            Some("renamefiles") => {
                let files = |t: &&Torrent| crate::views::dialogs::rename_files::can(t);
                let season = self.torrents_of(Kind::Intake).into_iter().find(files).map(|t| t.info_hash.clone());
                if let Some(hash) = pick.clone().or(season) {
                    self.ask_rename_files(hash, Vec::new(), cx);
                }
            }
            Some("replacetrackers") => self.dialogs.replacing_trackers = pick.clone().map(|h| vec![h]),
            Some("update") => {
                self.dialogs.updating = pick.clone().map(|hash| UpdateAsk { hash, source: o.src.as_deref().and_then(source_of) });
            }
            Some("newlink") => {
                self.dialogs.new_link = pick.clone().map(|hash| UpdateAsk { hash, source: o.src.as_deref().and_then(source_of) });
            }
            Some("extras") => {
                if let Some(hash) = pick.clone() {
                    crate::views::dialogs::extras::open(self, hash, None, cx);
                }
            }
            Some("exportsettings") => self.dialogs.settings_file = Some(SettingsFile::Export),
            Some("importsettings") => {
                let file = o.src.clone().unwrap_or_else(|| {
                    "C:\\Users\\you\\Documents\\BoltTorrent-settings-2026-12-18.json".into()
                });
                self.dialogs.settings_file = Some(SettingsFile::Import(file.into()));
            }
            Some("sessionstats") => self.dialogs.session_stats_open = true,
            Some("space") => self.dialogs.space_open = true,
            // The last month that is over.
            Some("month") => {
                let today = crate::clock::local().date_naive();
                self.dialogs.month_picture = chrono::Datelike::with_day(&today, 1)
                    .map(|first| first - chrono::Months::new(1));
            }
            Some("health") => self.dialogs.health_open = true,
            Some("remove") if !bulk.is_empty() => self.dialogs.removing = Some(bulk.clone()),
            Some("remove") => self.dialogs.removing = pick.clone().map(|h| vec![h]),
            Some("links") => self.open_links(
                Some(
                    "magnet:?xt=urn:btih:5a8062c076fa85e8056451c0d9aa04349ae27909&dn=Big+Buck+Bunny\n\
                     magnet:?xt=urn:btih:2c6b6858d61da9543d4231a71db4b1c9264b0685&dn=Sintel\n\
                     https://releases.example.org/arch-2026.12.01.torrent"
                        .to_owned(),
                ),
                cx,
            ),
            // Several of every kind: files, a link nobody answers, one that is in the list.
            Some("several") => {
                let file = |name: &str| Source::File(format!("C:\\Users\\you\\Downloads\\{name}.torrent"));
                let link = |dn: &str| Source::Magnet(format!("magnet:?xt=urn:btih:{:040x}&dn={dn}", dn.len()));
                let all = vec![
                    file("Fedora-Workstation-Live-43"),
                    file("Tears of Steel 2160p"),
                    link("Kaminandes.+Complete+collection"),
                    file("Arch Linux 2026.12.01"),
                    link("nobody"),
                    link("Cosmos+Laundromat"),
                ];
                self.ask_about(self.mode, all, cx);
            }
            Some(what @ ("edit" | "limits")) => {
                self.dialogs.edit_limits = what == "limits";
                self.dialogs.editing = if bulk.is_empty() {
                    pick.clone().map(|h| vec![h])
                } else {
                    Some(bulk.clone())
                }
            }
            Some("speeds") => self.dialogs.speeds = Some(SpeedAsk::Lists(SpeedList::Down)),
            Some("speed") => {
                let torrents = pick.clone().into_iter().collect();
                self.dialogs.speeds = Some(SpeedAsk::Once { up: false, torrents });
            }
            Some("events") => {
                self.dialogs.logs_open = true;
                self.opens.logs_events = true;
            }
            Some("keys") => self.dialogs.keys_open = true,
            Some("palette") => self.dialogs.palette_open = true,
            Some("lock") => self.win.locked = true,
            Some("lock-quit") => {
                self.win.locked = true;
                self.win.held = vec![crate::views::session_ctl::Held::Quit];
            }
            Some("confirm") => {
                let n = crate::views::session_ctl::active_now(self);
                self.win.confirm = Some(crate::views::session_ctl::exit_question(
                    n,
                    std::rc::Rc::new(|_, _| {}),
                ));
            }
            Some("logpeers") => {
                self.dialogs.logs_open = true;
                self.win.logs_peers = true;
            }
            Some("look") => self.dialogs.picking_look = true,
            Some("usefolder") => {
                if let Some(h) = pick.clone() {
                    let name = self.torrent(&h).map(|t| t.name.clone()).unwrap_or_default();
                    let dir = format!("D:\\Video\\{name}");
                    crate::views::dialogs::use_folder::ask_about(cx.entity(), h, dir, cx);
                }
            }
            Some("achievements") => self.dialogs.achievements_open = true,
            // "player": the in-window player is gone; Play opens the owner's player.
            _ => {}
        }
        if own.is_some() {
            self.adding.apart = true;
        }
        if let Some(v) = o.view {
            self.list.view = v;
        }
        if !bulk.is_empty() {
            self.list.picked = bulk;
        }
        if o.chart.is_some() {
            self.prefs.charts.tile = o.chart.unwrap_or_default();
            self.prefs.charts.pane = o.chart;
            // A span asked for is of the chart of all of them.
            self.prefs.charts.pane_all = true;
            self.load_trends(cx);
        }
        if let (Some((a, b)), Some(h)) = (o.brush, &self.charts.history) {
            let end = h.end_unix;
            let brush = Brush {
                from: end.saturating_sub(a * 60),
                to: end.saturating_sub(b * 60),
            };
            self.set_brush(Some(brush), cx);
        }
        if let Some(t) = o.toast.as_deref() {
            self.demo_toasts(t, cx);
        }
        if o.indexers_none && self.is_demo() {
            // Nothing is set up, as for a new person. The demo engine answers at once: the search
            // window reads the empty lists.
            for id in crate::api::demo::PLUGINS {
                drop(self.backend.search().uninstall_plugin(id));
            }
            drop(self.backend.search().set_session(Default::default()));
            let call = self.backend.search().set_indexers(Vec::new());
            self.act(
                L(
                    "Couldn't change where to search",
                    "Не удалось изменить места поиска",
                ),
                call,
                cx,
            )
            .detach();
        }
        cx.notify();
    }

    /// `--film`'s «open <what>»: what `--open` would show, in the middle of a run.
    pub fn film_open(&mut self, what: &str, cx: &mut Context<Self>) {
        let o = StartOptions {
            open: Some(what.to_owned()),
            mode: Some(self.mode),
            ..StartOptions::default()
        };
        self.apply_start(o, cx);
    }

    /// `--film`'s «toast <kind>».
    pub fn film_toast(&mut self, which: &str, cx: &mut Context<Self>) {
        self.demo_toasts(which, cx);
    }

    /// `--toast`: the toasts the demo engine never sends by itself, to photograph them.
    fn demo_toasts(&mut self, which: &str, cx: &mut Context<Self>) {
        let all = which == "all";
        if all || which == "info" {
            let words = crate::model_toasts::added_words;
            self.toast_joined("added", "Arch Linux 2026.12.01", ToastTone::Ok, Some(600), None, words, cx);
        }
        if all || which == "error" {
            // What the engine answers when the torrent was removed meanwhile.
            let e = anyhow::anyhow!("Torrent not found in the list");
            self.failed(L("Couldn't pause", "Не удалось поставить на паузу"), &e, cx);
        }
        if all || which == "countdown" {
            self.countdown(AfterDone::Sleep, 60, cx);
        }
        // Not in "all": the toasts' own picture keeps its note, error and countdown.
        if which == "achievement" {
            self.demo_achievement_toasts(cx);
        }
        if let "award" | "cup" | "trophy" = which {
            self.demo_cup(which, cx);
        }
        if which == "parts" {
            let folder = self.snap.as_deref().and_then(|s| s.settings.incomplete_folder.clone());
            let folder = folder.unwrap_or_default().into();
            self.parts_note(&crate::api::PartsGone { folder, torrents: 48, pieces: 210 }, cx);
        }
        if which == "renamed" {
            self.files_renamed("", vec![Default::default(); 5000], cx);
        }
        if which == "rank" {
            let list: Vec<Grown> = (self.snap.iter().flat_map(|s| &s.torrents))
                .filter_map(|t| {
                    Some(Grown {
                        hash: t.info_hash.clone(),
                        name: t.name.clone(),
                        rank: Rank::of(crate::present::copies(t))?,
                    })
                })
                .take(3)
                .collect();
            self.grown_note(list, cx);
        }
    }
}
