//! qBittorrent's Options → Advanced & Logs: log detail, the log file and its rotation, peer
//! timeouts, DHT bootstrap nodes, window refresh interval and shutdown wait. Groups of rows
//! (`ui`); the log rows are in `access.rs` (`logs`) and `behaviour.rs` (`log_file`).

use gpui_kit::{
    Context, Div, Focusable as _, ParentElement as _, Styled as _, Window, div,
};

use super::{Key, Num, SettingsView, behaviour, defaults, help::Term, ui};
use crate::{
    api::{AppSettings, EngineSettings},
    i18n::L,
    theme::Palette,
};

/// The keywords of Advanced & Logs, for the settings search.
pub const ADVANCED_KEYWORDS: &str = "advanced log debug trace level file backup rotate delete old timeout connect read write dht bootstrap nodes router refresh interval update shutdown quit exit wait same ip outgoing check checking hash verify at once дополнительно журнал отладка файл копия тайм-аут таймаут соединение чтение запись dht узлы обновление интервал выход ожидание проверка проверять хеш одновременно";

impl SettingsView {
    pub(super) fn advanced(
        &mut self,
        app: &AppSettings,
        s: &EngineSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let de = &defaults::engine().behaviour;
        let dw = &defaults::window().behaviour;
        let secs = L("s", "с");
        let timeout = |v: Option<u64>| v.map(|v| v.min(u64::from(u32::MAX)) as u32);

        let log = ui::Group::new(L("Log", "Журнал"))
            .icon("scroll-text")
            .about(L(
                "What goes into the log and where to read it",
                "Что записывать в журнал и где его открыть",
            ))
            .rows(self.logs(app, p, window, cx));
        let file = ui::Group::new(L("Log file", "Файл журнала"))
            .icon("file-text")
            .about(L(
                "The log as a file on disk, to keep it or to send it with a bug report",
                "Журнал в файле на диске: чтобы сохранить его или приложить к сообщению об ошибке",
            ))
            .rows(self.log_file(app, p, window, cx));

        let air = self.air_on(cx);
        let air_default = L(
            "Seeding through the VPN takes config.toml's value when empty.",
            "Для раздачи через VPN пустое поле значит «как в\u{a0}config.toml».",
        );
        let connect = self.num_row(
            Num::new(
                Key::ConnTimeout,
                L("Wait for a peer to connect", "Ждать соединения с\u{a0}пиром"),
                behaviour::value(Key::ConnTimeout, s, app),
            )
            .hint(ui::and_air(
                air,
                L(
                    "Empty: 10 s.",
                    "Пусто: 10\u{a0}с",
                ),
                air_default,
            ))
            .unit(secs)
            .empty(L("default", "по умолчанию"))
            .default(timeout(de.peer_connect_timeout_secs)),
            p,
            window,
            cx,
        );
        let exchange = self.num_row(
            Num::new(
                Key::RwTimeout,
                L("Drop a silent peer after", "Отключать молчащего пира через"),
                behaviour::value(Key::RwTimeout, s, app),
            )
            .hint(ui::and_air(
                air,
                L(
                    "Empty: a minute if it owes us data, otherwise two and a half.",
                    "Пусто: минута, если он должен нам данные, иначе две с\u{a0}половиной",
                ),
                air_default,
            ))
            .unit(secs)
            .empty(L("default", "по умолчанию"))
            .default(timeout(de.peer_read_write_timeout_secs)),
            p,
            window,
            cx,
        );
        let peers = ui::Group::new(L("Peer timeouts", "Тайм-ауты пиров"))
            .icon("timer-reset")
            .about(L(
                "How long to wait for slow peers. Usually left alone; applies after BoltTorrent restarts",
                "Сколько ждать медленных пиров. Обычно не трогают; действует после перезапуска BoltTorrent",
            ))
            .rows([connect, exchange]);

        let dht = ui::Group::new("DHT")
            .icon("atom")
            .about(L(
                "Where the search for peers without a tracker starts",
                "Откуда начинать поиск пиров без трекера",
            ))
            .row(self.dht_row(s, p, window, cx).help(Term::DhtNodes));

        let refresh = self.num_row(
            Num::new(
                Key::RefreshMs,
                L("Refresh the window every", "Обновлять окно каждые"),
                Some(app.behaviour.refresh_ms),
            )
            .hint(L(
                "Less often takes less of the processor. The speed graph moves every half second anyway.",
                "Реже\u{a0}— меньше нагрузка на процессор. График скорости идёт каждые полсекунды в\u{a0}любом случае",
            ))
            .unit(L("ms", "мс"))
            .empty("500")
            .default(Some(dw.refresh_ms)),
            p,
            window,
            cx,
        );
        let shutdown = self.num_row(
            Num::new(
                Key::ShutdownSecs,
                L("Wait for trackers when quitting", "Ждать трекеры при выходе"),
                app.behaviour.shutdown_timeout_secs,
            )
            .hint(L(
                "Leave blank to wait for all trackers. File moves always finish before exit.",
                "Оставьте поле пустым, чтобы дождаться всех трекеров. Перенос файлов всегда завершается до выхода.",
            ))
            .unit(secs)
            .empty(L("as long as it takes", "сколько нужно"))
            .default(dw.shutdown_timeout_secs),
            p,
            window,
            cx,
        );
        let quitting = ui::Group::new(L("Window and quitting", "Окно и выход"))
            .icon("log-out")
            .about(L(
                "How often the window is redrawn and how long quitting may wait",
                "Как часто обновляется окно и сколько ждать при выходе",
            ))
            .row(refresh)
            .row(shutdown);

        let at_once = self.num_row(
            Num::new(
                Key::MaxChecking,
                L("Check the files of", "Проверять файлы"),
                behaviour::value(Key::MaxChecking, s, app),
            )
            .hint(ui::and_air(
                air,
                L(
                    "The others wait their turn; the ones you add, recheck or start go first. With 1 they are checked one by one, the kindest to hard disks. More at once read the disks harder, and above 4 seeding would stop while they run.",
                    "Остальные ждут своей очереди; те, что вы добавили, перепроверяете или запустили, идут первыми. При 1 торренты проверяются по одному, так бережнее для жёстких дисков. Больше сразу\u{a0}— сильнее нагрузка на диски, а больше 4 остановили бы раздачу на время проверки",
                ),
                L(
                    "Seeding through the VPN counts in the same number: its torrents are checked right after the ones you asked for.",
                    "Раздача через VPN входит в то же число: её торренты проверяются сразу после тех, о которых вы попросили.",
                ),
            ))
            .unit(L("torrents at once", "торрентов сразу"))
            .empty("3")
            .default(Some(de.max_checking)),
            p,
            window,
            cx,
        );
        let checks = ui::Group::new(L("Checking files", "Проверка файлов"))
            .icon("scan-search")
            .about(L(
                "How many torrents read their files at once to check them",
                "Сколько торрентов одновременно читают свои файлы при проверке",
            ))
            .row(at_once);

        // By how often people need them: the log first, the timeouts and DHT last.
        div()
            .flex()
            .flex_col()
            .child(log.build(p))
            .child(file.build(p))
            .child(quitting.build(p))
            .child(checks.build(p))
            .child(peers.build(p))
            .child(dht.build(p))
    }

    /// «Первые узлы DHT»: `host:port`, separated by commas, the whole width; saved when the box
    /// is left (`commit_dht_nodes`).
    fn dht_row(
        &mut self,
        s: &EngineSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let title = L("DHT start nodes", "Начальные узлы DHT");
        let state = self.field(
            Key::DhtNodes,
            Some(s.behaviour.dht_bootstrap.join(", ")),
            "router.bittorrent.com:6881, dht.transmissionbt.com:6881",
            window,
            cx,
        );
        self.titles.insert(Key::DhtNodes, title.into());
        let focus = state.read(cx).focus_handle(cx);
        let focused = focus.is_focused(window);
        let error = self.fields.get(&Key::DhtNodes).and_then(|f| f.error.clone());
        let boxed = ui::text_box(&state, focus.clone(), focused, error.is_some(), None, p);
        ui::Row::new("set-dht-nodes", title)
            .hint(L(
                "host:port addresses, separated by commas: where the DHT starts when it knows no one yet. Empty: the built-in list. Applies after BoltTorrent restarts.",
                "Адреса «хост:порт» через запятую: с\u{a0}них DHT начинает, когда ещё никого не знает. Пусто\u{a0}— встроенный список. Действует после перезапуска BoltTorrent.",
            ))
            .error(error)
            .keywords("bootstrap router")
            .wide()
            .focus_on_label(focus)
            .control(boxed)
            .changed(
                !s.behaviour.dht_bootstrap.is_empty(),
                cx.listener(|this, _, _, cx| {
                    this.edit_engine_behaviour(cx, |b| b.dht_bootstrap.clear())
                }),
            )
    }
}
