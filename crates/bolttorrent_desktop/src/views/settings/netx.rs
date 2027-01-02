//! Intake's network extras from qBittorrent 5.3 in Settings: trackers added to new downloads,
//! the embedded tracker, announcing to trackers and the router's NAT-PMP status (Network), and
//! anonymous mode, the system proxy and bans by range (Privacy). The values come from `NetworkApi::net_extras`
//! when the section opens and go back with `set_net_extras`; each save says `saved`, so the
//! toast offers «Отменить».

use std::rc::Rc;

use bolttorrent_core::netx::{bans_in_one_line, parse_bans, sorted_bans};
use gpui_kit::component::input::{InputEvent, Paste, Textarea, TextareaState};
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};

use super::{SettingsView, ask::Ask, defaults, form::{Form, Look, Record, number}, help::Term, ui};
use crate::theme::Words as _;
use crate::{
    api::{BanRule, Call, NetExtras, NetExtrasView, NetworkApi},
    i18n::{L, Lf, plural},
    theme::{self, Palette},
    views::list::viewport::Lines,
};

/// The one-line boxes of the extras.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum NetBox {
    Url,
    TrackerPort,
    AnnounceIp,
    AnnouncePort,
    MaxHttp,
    StopTimeout,
    Ban,
}

/// What the page keeps between frames.
#[derive(Default)]
pub(super) struct NetPage {
    pub(super) form: Form<NetBox>,
    list: Option<Entity<TextareaState>>,
    list_synced: Option<String>,
    list_error: Option<String>,
    /// «Показать все» of the banned peers was pressed.
    pub(super) all_bans: bool,
    bans: Rc<Bans>,
    /// The places of their rows: only those in sight are drawn.
    pub(super) ban_lines: Lines,
    /// What the search under way looks for: of a long list only the addresses that hold it are given to it.
    pub(super) asked: Vec<Ask>,
    /// The IP blocklist is being loaded again.
    pub(super) list_loads: bool,
    _list_sub: Option<Subscription>,
}

/// The banned peers as they stand on the page, kept until the list changes.
#[derive(Default)]
pub(super) struct Bans {
    /// As the engine has them.
    pub(super) list: Vec<String>,
    /// In the order of the addresses.
    pub(super) sorted: Vec<SharedString>,
}

impl NetPage {
    pub(super) fn bans(&mut self, list: &[String]) -> Rc<Bans> {
        if self.bans.list != list {
            let sorted = sorted_bans(list).into_iter().map(|t| t.to_owned().into()).collect();
            self.bans = Rc::new(Bans { list: list.to_vec(), sorted });
        }
        self.bans.clone()
    }

    /// The section opens again: the boxes show the saved values again, without errors.
    pub(super) fn forget(&mut self) {
        self.form.forget();
        self.list_synced = None;
        self.list_error = None;
        self.all_bans = false;
    }
}

impl Record for NetBox {
    type Settings = NetExtras;
    type View = NetExtrasView;
    const ID: &'static str = "set-net-";

    fn form(v: &SettingsView) -> &Form<Self> {
        &v.net.form
    }
    fn form_mut(v: &mut SettingsView) -> &mut Form<Self> {
        &mut v.net.form
    }
    fn settings(view: &mut NetExtrasView) -> &mut NetExtras {
        &mut view.settings
    }
    fn installed() -> NetExtras {
        defaults::engine().net.clone()
    }
    fn read(n: &dyn NetworkApi) -> Call<NetExtrasView> {
        n.net_extras()
    }
    fn write(n: &dyn NetworkApi, s: NetExtras, _: Option<String>) -> Call<()> {
        n.set_net_extras(s)
    }
    fn not_saved() -> &'static str {
        L("Couldn't save the network settings", "Не удалось сохранить настройки сети")
    }

    fn value(self, s: &NetExtras) -> String {
        match self {
            NetBox::Url => s.add_trackers_url.clone(),
            NetBox::TrackerPort => s.tracker_port.to_string(),
            NetBox::AnnounceIp => s.announce_ip.clone(),
            NetBox::AnnouncePort => s.announce_port.to_string(),
            NetBox::MaxHttp => s.max_http_announces.to_string(),
            NetBox::StopTimeout => s.stop_tracker_timeout_secs.to_string(),
            NetBox::Ban => String::new(),
        }
    }

    fn apply(self, t: &str, s: &mut NetExtras) -> Result<(), String> {
        let t = t.trim();
        match self {
            NetBox::Url => {
                if !t.is_empty() && !bolttorrent_core::netx::is_http_link(t) {
                    return Err(L(
                        "An http:// or https:// link to a list of trackers",
                        "Нужна ссылка http:// или https:// на список трекеров",
                    )
                    .to_owned());
                }
                s.add_trackers_url = t.to_owned();
            }
            NetBox::TrackerPort => s.tracker_port = number(t, 1, 65535)?,
            NetBox::AnnounceIp => {
                if !t.is_empty() && t.parse::<std::net::IpAddr>().is_err() {
                    return Err(L(
                        "An IP address like 203.0.113.7, or empty",
                        "Нужен IP-адрес вроде 203.0.113.7 или пусто",
                    )
                    .to_owned());
                }
                s.announce_ip = t.to_owned();
            }
            NetBox::AnnouncePort => s.announce_port = number(t, 0, 65535)?,
            NetBox::MaxHttp => s.max_http_announces = number(t, 1, 1000)?,
            NetBox::StopTimeout => s.stop_tracker_timeout_secs = number(t, 0, 60)?,
            NetBox::Ban => {}
        }
        Ok(())
    }

    fn right(self, t: &str) -> bool {
        match self {
            NetBox::Ban => parse_bans(t).is_ok_and(|l| !l.is_empty()),
            _ => self.apply(t, &mut NetExtras::default()).is_ok(),
        }
    }
    fn write_only(self) -> bool {
        self == NetBox::Ban
    }
    /// Enter in the ban box is its «Ban».
    fn entered(self, v: &mut SettingsView, window: &mut Window, cx: &mut Context<SettingsView>) -> bool {
        if self == NetBox::Ban {
            v.ban_typed(window, cx);
        }
        self == NetBox::Ban
    }
    fn taken(
        self,
        _: &mut SettingsView,
        _: &str,
        _: &NetExtras,
        _: &mut Window,
        _: &mut Context<SettingsView>,
    ) -> bool {
        self == NetBox::Ban
    }
}

/// The lines of the tracker list that are not tracker addresses, by number.
fn bad_lines(text: &str) -> Vec<usize> {
    bolttorrent_core::netx::bad_tracker_lines(text)
}

fn ago_text(unix: u64) -> String {
    let now = crate::clock::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mins = now.saturating_sub(unix) / 60;
    if mins < 1 {
        L("just now", "только что").to_owned()
    } else if mins < 60 {
        Lf!("{mins} min ago", "{mins} мин назад")
    } else {
        let h = mins / 60;
        Lf!("{h} h ago", "{h} ч назад")
    }
}

impl SettingsView {
    pub(super) fn load_net_extras(&mut self, cx: &mut Context<Self>) {
        self.load::<NetBox>(cx);
    }

    /// Saves the extras with one change.
    pub(super) fn save_net(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut NetExtras)) {
        self.save::<NetBox>(cx, None, edit);
    }

    fn net_list(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        if self.net.list.is_none() {
            let state = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(4)
                    .placeholder("udp://tracker.example.org:1337/announce")
            });
            self.net._list_sub = Some(cx.subscribe_in(
                &state,
                window,
                |this, _, ev: &InputEvent, _, cx| match ev {
                    InputEvent::Blur => {
                        ui::box_left(Some(L("Trackers to add", "Какие трекеры добавлять").into()), || this.commit_net_list(cx));
                    }
                    InputEvent::Change => {
                        if this.net.list_error.is_some() {
                            let t = this.net_list_text(cx);
                            if bad_lines(&t).is_empty() {
                                this.net.list_error = None;
                            }
                        }
                        cx.notify();
                    }
                    _ => {}
                },
            ));
            self.net.list = Some(state);
        }
        let Some(state) = self.net.list.clone() else {
            unreachable!("the list was just made")
        };
        let focused = state.read(cx).focus_handle(cx).contains_focused(window, cx);
        if !focused && self.net.list_synced.as_deref() != Some(value) {
            state.update(cx, |s, cx| s.set_value(value.to_owned(), window, cx));
            self.net.list_synced = Some(value.to_owned());
            self.net.list_error = None;
        }
        state
    }

    fn net_list_text(&self, cx: &Context<Self>) -> String {
        self.net
            .list
            .as_ref()
            .map(|s| s.read(cx).value().to_string())
            .unwrap_or_default()
    }

    fn commit_net_list(&mut self, cx: &mut Context<Self>) {
        let t = self.net_list_text(cx);
        let bad = bad_lines(&t);
        if let Some(&first) = bad.first() {
            self.net.list_error = Some(Lf!(
                "Line {first} is not a tracker address: use http://, https:// or udp://",
                "В строке {first} не адрес трекера: нужен http://, https:// или udp://",
            ));
            cx.notify();
            return;
        }
        self.net.list_error = None;
        let text = t.trim_end().to_owned();
        self.save_net(cx, move |s| s.add_trackers = text);
    }

    /// Network: trackers added to new downloads, the embedded tracker, announcing to trackers
    /// (each a group of the regular network).
    pub(super) fn net_groups(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<ui::Group> {
        let air = self.air_on(cx);
        let title = L("Trackers for new downloads", "Трекеры для новых загрузок");
        let Some(view) = self.net.form.view.clone() else {
            let row = if self.net.form.failed {
                self.retry_row(
                    "set-net-retry",
                    L(
                        "Couldn't read the tracker settings",
                        "Не удалось прочитать настройки трекеров",
                    ),
                    p,
                    cx,
                    |this, cx| this.load_net_extras(cx),
                )
            } else {
                Self::loading_row("set-net-loading")
            };
            return vec![ui::Group::new(title).intake(air).row(row)];
        };
        let (s, st) = (&view.settings, &view.status);
        let d = defaults::engine().net.clone();

        // ---- trackers for new downloads -----------------------------------------------------
        let list_t = self.form_switch::<NetBox>(
            "set-net-addtr",
            |s| &mut s.add_trackers_enabled,
            s,
            L(
                "Add these trackers to new downloads",
                "Добавлять эти трекеры к\u{a0}новым загрузкам",
            ),
            L(
                "Private torrents keep only their own trackers.",
                "Закрытые раздачи остаются только со своими трекерами",
            ),
            p,
            window,
            cx,
        )
        .help(Term::Tracker);
        let list_on = s.add_trackers_enabled;
        let list_state = self.net_list(&s.add_trackers, window, cx);
        let list_focused = list_state
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx);
        let list_row = ui::Row::new("set-net-list", L("Trackers to add", "Какие трекеры добавлять"))
            .hint(L(
                "One address a line. An empty line starts a backup group, asked when the one before doesn't answer. wss:// addresses are skipped. Saved when you leave the box.",
                "По адресу в\u{a0}строке. Пустая строка отделяет запасную группу: к\u{a0}ней обращаются, если не ответила предыдущая. Адреса wss:// пропускаются. Сохраняется, когда уходите из поля.",
            ))
            .error(self.net.list_error.clone())
            .keywords("tier webtorrent udp announce уровень")
            .wide()
            .sub(list_on)
            .control(
                ui::text_area(list_focused, self.net.list_error.is_some(), p).child(
                    Textarea::new(&list_state)
                        .appearance(false)
                        .bordered(false)
                        .disabled(!list_on)
                        .font_family(theme::font_mono())
                        .text(12., 18.)
                        .h(px(4. * f32::from(theme::fs(18.)) + 8.)),
                ),
            )
            .changed(
                s.add_trackers != d.add_trackers,
                cx.listener(|this, _, _, cx| this.save_net(cx, |s| s.add_trackers.clear())),
            );
        let url_t = self.form_switch::<NetBox>(
            "set-net-urltr",
            |s| &mut s.add_trackers_url_enabled,
            s,
            L(
                "Add trackers from a list on the web",
                "Добавлять трекеры из списка по ссылке",
            ),
            L(
                "The list is downloaded again every 6 hours.",
                "Список скачивается заново раз в\u{a0}6 часов",
            ),
            p,
            window,
            cx,
        );
        let url_on = s.add_trackers_url_enabled;
        let mut url_warn = None;
        let url_hint = if !url_on || s.add_trackers_url.is_empty() {
            L(
                "A link to a text file with one tracker a line.",
                "Ссылка на текстовый файл с трекером в каждой строке.",
            )
            .to_owned()
        } else if let Some(e) = &st.url_error {
            url_warn = Some(Lf!(
                "Couldn't load it: {e}. BoltTorrent will try again by itself.",
                "Не удалось загрузить: {e}. BoltTorrent попробует ещё раз сам.",
            ));
            L(
                "A link to a text file with one tracker a line.",
                "Ссылка на текстовый файл с трекером в каждой строке.",
            )
            .to_owned()
        } else if let Some(at) = st.url_fetched_unix {
            let n = st.url_trackers as u64;
            let word = plural(
                n,
                ["tracker", "trackers"],
                ["трекер", "трекера", "трекеров"],
            );
            Lf!("Loaded {n} {word}, {when}.", "Загружено: {n} {word}, {when}.", when = ago_text(at))
        } else {
            L(
                "Loads once the network is up.",
                "Загрузится, когда появится сеть.",
            )
            .to_owned()
        };
        let url_row = self
            .form_field(
                NetBox::Url,
                L("List address", "Адрес списка"),
                url_hint,
                // Said as a text, so that the check of cut words knows its "…" for its own (a Mac has
                // another one that begins the same).
                L("https://…/trackers.txt", "https://…/trackers.txt"),
                Look::Text(300.),
                Some(url_on),
                s,
                p,
                window,
                cx,
            )
            .warn(url_warn);
        let trackers = ui::Group::new(title)
            .intake(air)
            .icon("satellite-dish")
            .about(L(
                "Your own list of trackers, added to every new download",
                "Свой список трекеров, который добавляется к каждой новой загрузке",
            ))
            .row(list_t)
            .row(list_row)
            .row(url_t)
            .row(url_row);

        // ---- embedded tracker -----------------------------------------------------------------
        let tracker_t = self.form_switch::<NetBox>(
            "set-net-tracker",
            |s| &mut s.tracker_enabled,
            s,
            L("A tracker on this computer", "Свой трекер на этом компьютере"),
            &ui::and_air(
                air,
                L(
                    "A tracker on this computer for your own torrents: put http://your-address:port/announce in them.",
                    "Трекер на этом компьютере для ваших раздач: укажите в\u{a0}них http://ваш-адрес:порт/announce",
                ),
                L(
                    "It never answers on the VPN's adapter.",
                    "На адаптере VPN он не отвечает",
                ),
            ),
            p,
            window,
            cx,
        )
        .help(Term::EmbeddedTracker);
        let tracker_on = s.tracker_enabled;
        let mut tracker_warn = None;
        let tracker_hint = match (&st.tracker_error, st.tracker_listening) {
            (Some(e), _) if tracker_on => {
                tracker_warn = Some(Lf!("Not listening: {e}.", "Не слушает: {e}"));
                L("The port it listens on.", "Порт, который он слушает").to_owned()
            }
            (_, Some(port)) => {
                let (t, n) = (st.tracker_torrents as u64, st.tracker_peers as u64);
                let tw = plural(t, ["torrent", "torrents"], ["раздача", "раздачи", "раздач"]);
                let pw = plural(n, ["peer", "peers"], ["пир", "пира", "пиров"]);
                Lf!(
                    "Listening on port {port}: {t} {tw}, {n} {pw}.",
                    "Слушает порт {port}: {t} {tw}, {n} {pw}",
                )
            }
            _ => L(
                "Not listening while the tracker is off.",
                "Пока трекер выключен, порт не слушается",
            )
            .to_owned(),
        };
        let port_row = self
            .form_field(
                NetBox::TrackerPort,
                L("Tracker port", "Порт трекера"),
                tracker_hint,
                "9000",
                Look::Num(""),
                Some(tracker_on),
                s,
                p,
                window,
                cx,
            )
            .warn(tracker_warn);
        let forward_t = self
            .form_switch::<NetBox>(
                "set-net-trfwd",
                |s| &mut s.tracker_port_forwarding,
                s,
                L(
                    "Forward the tracker's port on the router",
                    "Пробрасывать порт трекера на роутере",
                ),
                L(
                    "Through UPnP / NAT-PMP, while it is on.",
                    "Через UPnP / NAT-PMP, пока он включён",
                ),
                p,
                window,
                cx,
            )
            .sub(tracker_on);
        let tracker = ui::Group::new(L("Embedded tracker", "Встроенный трекер"))
            .intake(air)
            .icon("house")
            .about(L(
                "A tracker inside BoltTorrent, for your own torrents at home or among friends",
                "Трекер внутри BoltTorrent: для своих раздач дома или среди друзей",
            ))
            .rows([tracker_t, port_row, forward_t]);

        // ---- announcing to trackers -------------------------------------------------------------
        let tier_t = self.form_switch::<NetBox>(
            "set-net-alltier",
            |s| &mut s.announce_all_in_tier,
            s,
            L(
                "Ask every tracker of a group at once",
                "Обращаться ко всем трекерам группы сразу",
            ),
            L(
                "Off: only the first that answers, the next when it goes quiet.",
                "Выключено: только к первому ответившему, а когда тот замолчит, к следующему",
            ),
            p,
            window,
            cx,
        )
        .help(Term::Tiers);
        let tiers_t = self.form_switch::<NetBox>(
            "set-net-alltiers",
            |s| &mut s.announce_all_tiers,
            s,
            L("Ask every group at once", "Обращаться ко всем группам сразу"),
            L(
                "Off: only the first group with a working tracker.",
                "Выключено: только к\u{a0}первой группе, где есть рабочий трекер",
            ),
            p,
            window,
            cx,
        )
        .help(Term::Tiers);
        let ip_row = self.form_field(
            NetBox::AnnounceIp,
            L("IP address trackers see", "IP-адрес, который видят трекеры"),
            L(
                "Empty: trackers see the address you connect from. Not sent in anonymous mode.",
                "Пусто: трекер видит адрес, с которого вы подключились. В анонимном режиме не отправляется",
            )
            .to_owned(),
            L("automatic", "автоматически"),
            Look::Text(180.),
            None,
            s,
            p,
            window,
            cx,
        )
        .help(Term::AnnounceAddr);
        let aport_row = self.form_field(
            NetBox::AnnouncePort,
            L("Port trackers see", "Порт, который видят трекеры"),
            L(
                "0: the port BoltTorrent listens on. Set another when the router forwards a different outside port.",
                "0: порт, который слушает BoltTorrent. Другой нужен, если внешний порт на роутере другой",
            )
            .to_owned(),
            "0",
            Look::Num(""),
            None,
            s,
            p,
            window,
            cx,
        );
        let http_row = self.form_field(
            NetBox::MaxHttp,
            L("Tracker requests at once", "Запросов к\u{a0}трекерам одновременно"),
            L(
                "From 1 to 1000; the others wait their turn.",
                "От 1 до 1000, остальные ждут своей очереди",
            )
            .to_owned(),
            "50",
            Look::Num(""),
            None,
            s,
            p,
            window,
            cx,
        );
        let stop_row = self.form_field(
            NetBox::StopTimeout,
            L("Wait for trackers on stop", "Ждать трекеры при остановке"),
            L(
                "How long a stopped download may take to tell its trackers it left, up to 60 s. 0: it doesn't tell them.",
                "Сколько ждать, пока остановленная раздача сообщит об этом трекерам, до 60\u{a0}с. 0: не сообщать",
            )
            .to_owned(),
            "5",
            Look::Num(L("s", "с")),
            None,
            s,
            p,
            window,
            cx,
        );
        let change_t = self.form_switch::<NetBox>(
            "set-net-reann",
            |s| &mut s.reannounce_on_address_change,
            s,
            L(
                "Tell trackers a new IP or port",
                "Сообщать трекерам новый IP или порт",
            ),
            L(
                "Every running download tells its trackers the new address at once.",
                "Каждая запущенная загрузка сразу сообщит трекерам новый адрес",
            ),
            p,
            window,
            cx,
        )
        .help(Term::Announce);
        let tls_t = self.form_switch::<NetBox>(
            "set-net-tls",
            |s| &mut s.validate_https_trackers,
            s,
            L(
                "Check HTTPS tracker certificates",
                "Проверять сертификаты HTTPS-трекеров",
            ),
            L(
                "Off accepts a tracker with a self-signed or expired certificate.",
                "Если выключить, подойдёт трекер с\u{a0}самоподписанным или просроченным сертификатом",
            ),
            p,
            window,
            cx,
        );
        let announce = ui::Group::new(L("Talking to trackers", "Связь с\u{a0}трекерами"))
            .intake(air)
            .icon("radio")
            .about(L(
                "How often and to whom downloads report themselves. Usually left alone",
                "Как часто и кому загрузки сообщают о себе. Обычно не трогают",
            ))
            .rows([tier_t, tiers_t, ip_row, aport_row, http_row, stop_row, change_t, tls_t]);

        vec![trackers, tracker, announce]
    }

    /// Privacy: anonymous mode (or why it can't be shown).
    pub(super) fn anon_row(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let Some(view) = self.net.form.view.clone() else {
            if self.net.form.failed {
                return self.retry_row(
                    "set-net-anon-retry",
                    L(
                        "Couldn't read anonymous mode",
                        "Не удалось прочитать анонимный режим",
                    ),
                    p,
                    cx,
                    |this, cx| this.load_net_extras(cx),
                );
            }
            return Self::loading_row("set-net-anon-loading");
        };
        self.form_switch::<NetBox>(
            "set-net-anon",
            |s| &mut s.anonymous,
            &view.settings,
            L("Anonymous mode", "Анонимный режим"),
            L(
                "Trackers and peers aren't told the client's name, BoltTorrent doesn't look for peers at home and doesn't report its IP. Some private trackers refuse unknown clients. Connections start anew.",
                "Трекеры и пиры не узнают название клиента, BoltTorrent не ищет пиров в\u{a0}домашней сети и не сообщает трекерам свой IP. Некоторые закрытые трекеры не пускают неизвестные клиенты. Соединения начнутся заново.",
            ),
            p,
            window,
            cx,
        )
        .keywords("anonymous peer id client анонимность")
        .help(Term::Anonymous)
    }

    /// Network, under the adapter the downloads are bound to: who is asked for the addresses of
    /// trackers (issue #83).
    pub(super) fn system_dns_row(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let Some(view) = self.net.form.view.clone() else {
            if self.net.form.failed {
                return self.retry_row(
                    "set-net-sysdns-retry",
                    L(
                        "Couldn't read who is asked for tracker addresses",
                        "Не удалось прочитать, у\u{a0}кого узнавать адреса трекеров",
                    ),
                    p,
                    cx,
                    |this, cx| this.load_net_extras(cx),
                );
            }
            return Self::loading_row("set-net-sysdns-loading");
        };
        self.form_switch::<NetBox>(
            "set-net-sysdns",
            |s| &mut s.system_dns,
            &view.settings,
            L("Ask the system for tracker addresses", "Узнавать адреса трекеров у\u{a0}системы"),
            L(
                "For when a proxy program (TUN) lets no DNS out through this adapter and trackers don't answer. Trackers and peers are still connected to through the adapter only.",
                "Если программа-прокси (TUN) не выпускает DNS через этот адаптер и трекеры не отвечают. Соединения с\u{a0}трекерами и\u{a0}пирами всё равно идут только через адаптер.",
            ),
            p,
            window,
            cx,
        )
        .keywords("dns resolver system tun strict route mihomo clash sing-box днс резолвер имена")
    }

    /// Under the SOCKS5 proxy of the downloads, on Privacy or on the page of the VPN: whether feeds and
    /// indexers go through it as well (issue #175). Without such a proxy there is nothing to choose.
    pub(super) fn feeds_proxy_row(&mut self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<ui::Row> {
        // While the settings are read, or when they cannot be, the row of the system proxy says so.
        let settings = self.net.form.view.as_ref()?.settings.clone();
        let row = self.form_switch::<NetBox>(
            "set-net-feeds",
            |s| &mut s.feeds_by_proxy,
            &settings,
            L("RSS and indexers through the proxy", "RSS и\u{a0}индексаторы через прокси"),
            L(
                "Feeds, indexers and the search of archive.org go through it too, and never around it.",
                "Ленты, индексаторы и\u{a0}поиск по archive.org тоже идут через него и\u{a0}никогда в\u{a0}обход.",
            ),
            p,
            window,
            cx,
        );
        let words = "rss feeds torznab jackett prowlarr search socks proxy ленты индексатор поиск прокси";
        Some(row.keywords(words).help(Term::FeedsProxy))
    }

    /// Privacy, under the SOCKS5 proxy: the proxy the environment gives every program
    /// (HTTP_PROXY, HTTPS_PROXY), which BoltTorrent leaves alone unless this is on.
    pub(super) fn system_proxy_row(
        &mut self,
        air: bool,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let Some(view) = self.net.form.view.clone() else {
            if self.net.form.failed {
                return self.retry_row(
                    "set-net-sysproxy-retry",
                    L(
                        "Couldn't read the system proxy setting",
                        "Не удалось прочитать настройку системного прокси",
                    ),
                    p,
                    cx,
                    |this, cx| this.load_net_extras(cx),
                );
            }
            return Self::loading_row("set-net-sysproxy-loading");
        };
        // The first sentence is what the row shows (the «?» card says the rest), so it is the
        // one that says Air is left out.
        let first = if air {
            L(
                "Trackers, .torrent links, RSS, search and updates go through the proxy that the HTTP_PROXY and HTTPS_PROXY variables set for all programs; seeding through the VPN never does.",
                "Трекеры, ссылки на .torrent, RSS, поиск и обновления идут через прокси, который переменные HTTP_PROXY и HTTPS_PROXY задают всем программам. Раздача через VPN туда не идёт никогда.",
            )
        } else {
            L(
                "Trackers, .torrent links, RSS, search and updates go through the proxy that the HTTP_PROXY and HTTPS_PROXY variables set for all programs.",
                "Трекеры, ссылки на .torrent, RSS, поиск и обновления идут через прокси, который переменные HTTP_PROXY и HTTPS_PROXY задают всем программам.",
            )
        };
        let rest = L(
            "Off: straight out, like the peers. With a SOCKS5 proxy above, trackers and links go through that one.",
            "Выключено: напрямую, как и пиры. Если выше задан прокси SOCKS5, трекеры и ссылки идут через него.",
        );
        let hint = format!("{first} {rest}");
        self.form_switch::<NetBox>(
            "set-net-sysproxy",
            |s| &mut s.system_proxy,
            &view.settings,
            L(
                "Use the system proxy (HTTP_PROXY, HTTPS_PROXY)",
                "Использовать системный прокси (HTTP_PROXY, HTTPS_PROXY)",
            ),
            &hint,
            p,
            window,
            cx,
        )
        .keywords("proxy system environment http_proxy https_proxy прокси системный переменные")
        .help(Term::SystemProxy)
    }

    /// Privacy, under the banned peers: a box to ban an address, a CIDR block or a range.
    pub(super) fn ban_row(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let state = self.form_box(
            NetBox::Ban,
            String::new(),
            L(
                "1.2.3.4, 10.0.0.0/8 or 1.2.3.4-1.2.3.200",
                "1.2.3.4, 10.0.0.0/8 или 1.2.3.4-1.2.3.200",
            ),
            window,
            cx,
        );
        let focus = state.read(cx).focus_handle(cx);
        let focused = focus.is_focused(window);
        let error = self.net.form.errors.get(&NetBox::Ban).cloned();
        let title = L(
            "Ban an address or a range",
            "Заблокировать адрес или диапазон",
        );
        let ban = ui::button("set-net-ban", Some("ban"), L("Ban", "Заблокировать"), p).on_click(
            cx.listener(move |this, _, window, cx| {
                ui::touch(title.into());
                this.ban_typed(window, cx)
            }),
        );
        let text_box = ui::text_box(&state, focus.clone(), focused, error.is_some(), None, p);
        ui::Row::new("set-net-ban-row", title)
            .hint(L(
                "An address, a subnet like 10.0.0.0/8 or a range from–to; or several, even a pasted list. Each refused peer goes to the log.",
                "Адрес, подсеть вроде 10.0.0.0/8 или диапазон «от–до»; можно сразу несколько, хоть целым списком. Каждый отклонённый пир попадает в\u{a0}журнал",
            ))
            .error(error.clone())
            .keywords("ban block cidr range ip блокировка диапазон")
            .help(Term::Cidr)
            .focus_on_label(focus)
            .wide()
            .control(
                div()
                    .w_full()
                    .row(6.)
                    // A saved file keeps its lines apart.
                    .capture_action(cx.listener(move |_, _: &Paste, window, cx| {
                        let pasted = cx.read_from_clipboard().and_then(|c| c.text());
                        if let Some(line) = pasted.and_then(|t| bans_in_one_line(&t)) {
                            cx.stop_propagation();
                            state.update(cx, |s, cx| s.replace(line, window, cx));
                        }
                    }))
                    .child(text_box)
                    .child(ban),
            )
    }

    /// «Заблокировать»: the typed rules, one or a pasted list, go to the engine; the box empties when all of them read.
    /// «Отменить» unbans it.
    fn ban_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let t = self.net.form.text(NetBox::Ban, cx);
        let several = t.trim().contains(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '|'));
        let rules = match parse_bans(&t) {
            Ok(rules) if !rules.is_empty() => rules,
            Err(bad) if several => {
                let said = Lf!(
                    "Nothing is banned yet: “{bad}” is not an address, a subnet or a range",
                    "Пока ничего не заблокировано: «{bad}» — не адрес, не подсеть и не диапазон",
                );
                self.net.form.errors.insert(NetBox::Ban, said);
                cx.notify();
                return;
            }
            _ => {
                self.net.form.errors.insert(
                    NetBox::Ban,
                    L(
                        "Enter an IP address, a CIDR block like 10.0.0.0/8 or a range like 1.2.3.4-1.2.3.200",
                        "Нужен IP-адрес, блок CIDR вроде 10.0.0.0/8 или диапазон вроде 1.2.3.4-1.2.3.200",
                    )
                    .to_owned(),
                );
                cx.notify();
                return;
            }
        };
        self.net.form.errors.remove(&NetBox::Ban);
        // «Отменить» lets in again only those that were not banned before.
        let known = self.engine(cx).map(|s| s.banned).unwrap_or_default();
        let known: std::collections::HashSet<_> = known.iter().filter_map(|t| BanRule::parse(t).ok()).collect();
        let new: Vec<String> = rules.into_iter().filter(|r| !known.contains(r)).map(BanRule::to_text).collect();
        if new.is_empty() {
            self.toast_info(L("Already banned", "Уже заблокировано"), cx);
        } else {
            self.ban(new, cx);
        }
        if let Some(state) = self.net.form.boxes.get(&NetBox::Ban) {
            state.update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    /// Bans addresses and ranges; «Отменить» unbans them.
    pub(super) fn ban(&mut self, of: Vec<String>, cx: &mut Context<Self>) {
        let what = match of.as_slice() {
            [text] => Lf!("Couldn't ban {text}", "Не удалось заблокировать {text}"),
            _ => L("Couldn't ban the addresses", "Не удалось заблокировать адреса").to_owned(),
        };
        self.set_bans(what, of, true, cx);
    }

    /// Unbans addresses and ranges; «Отменить» bans them again.
    pub(super) fn unban(&mut self, of: Vec<String>, cx: &mut Context<Self>) {
        let what = match of.as_slice() {
            [text] => Lf!("Couldn't unban {text}", "Не удалось разблокировать {text}"),
            _ => L("Couldn't unban the addresses", "Не удалось разблокировать адреса").to_owned(),
        };
        self.set_bans(what, of, false, cx);
    }

    /// One call for all of them; «Отменить» is the same call the other way round.
    fn set_bans(&mut self, what: String, of: Vec<String>, ban: bool, cx: &mut Context<Self>) {
        let (add, remove) = if ban { (of.clone(), Vec::new()) } else { (Vec::new(), of.clone()) };
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().swarm().set_bans(add, remove);
            m.act(what, call, cx)
        });
        let back = move |this: &mut Self, cx: &mut Context<Self>| if ban { this.unban(of, cx) } else { this.ban(of, cx) };
        self.saved_when(async move { task.await.is_some() }, back, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_installed_passes_the_checks() {
        use NetBox::*;
        use crate::views::settings::form::installed_passes;
        installed_passes(&[
            Url, TrackerPort, AnnounceIp, AnnouncePort, MaxHttp, StopTimeout, Ban,
        ]);
    }

    #[test]
    fn boxes_check_what_is_typed() {
        let mut s = NetExtras::default();
        NetBox::TrackerPort.apply(" 9001 ", &mut s).unwrap();
        assert_eq!(s.tracker_port, 9001);
        assert!(NetBox::TrackerPort.apply("0", &mut s).is_err());
        assert!(NetBox::MaxHttp.apply("1001", &mut s).is_err());
        NetBox::StopTimeout.apply("0", &mut s).unwrap();
        assert_eq!(s.stop_tracker_timeout_secs, 0);
        assert!(NetBox::AnnounceIp.apply("1.2.3", &mut s).is_err());
        NetBox::AnnounceIp.apply("", &mut s).unwrap();
        assert!(NetBox::Url.apply("ftp://x/list", &mut s).is_err());
        NetBox::Url.apply("https://x/list.txt", &mut s).unwrap();
        assert_eq!(bad_lines("udp://a:1/x\n\n# c\nnope\nhttp://b/"), vec![4]);
    }

    #[test]
    fn reset_puts_the_default_of_one_box_back() {
        let d = NetExtras::default();
        let mut s = NetExtras {
            tracker_port: 9100,
            max_http_announces: 7,
            ..NetExtras::default()
        };
        NetBox::TrackerPort.copy(&mut s, &d);
        assert_eq!(s.tracker_port, d.tracker_port);
        assert_eq!(s.max_http_announces, 7, "the other boxes keep their values");
    }
}
