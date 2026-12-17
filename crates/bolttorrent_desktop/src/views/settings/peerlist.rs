//! The peer list's settings under Connections (qBittorrent's "Resolve peer countries" and
//! "Resolve peer host names").

use gpui_kit::{Context, Window, prelude::FluentBuilder as _};

use super::{SettingsView, defaults, help::Term, ui};
use crate::{api::AppSettings, i18n::L, theme::Palette};

type Flag = fn(&mut AppSettings) -> &mut bool;

impl SettingsView {
    /// The rows of «Список пиров»: what the peer tables show of each peer.
    pub(super) fn peer_list(
        &mut self,
        app: &AppSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<ui::Row> {
        type Words = &'static str;
        let rows: [(&'static str, bool, bool, &'static str, &'static str, Flag, Words); 2] = [
            (
                "set-peer-countries",
                app.resolve_peer_countries,
                defaults::PEER_COUNTRIES,
                L("Resolve peer countries", "Показывать страны пиров"),
                L(
                    "A Country column in the peer tables. The country database (DB-IP, CC BY 4.0) is downloaded monthly over the regular network, never through Air's adapter.",
                    "Колонка «Страна» в\u{a0}таблице пиров. База стран (DB-IP, CC BY 4.0) скачивается раз в\u{a0}месяц по обычной сети, не через адаптер Эфира",
                ),
                |a| &mut a.resolve_peer_countries,
                "geoip geo country countries flag страна страны флаг",
            ),
            (
                "set-peer-hosts",
                app.resolve_peer_hosts,
                defaults::PEER_HOSTS,
                L("Resolve peer host names", "Показывать имена хостов пиров"),
                L(
                    "Only for Intake's peers, and not while Intake uses a proxy: the name is asked from the system's DNS, which would go around Air's adapter and around the proxy.",
                    "Только для пиров Приёмной и\u{a0}только пока у\u{a0}неё нет прокси: имя спрашивается у\u{a0}системного DNS, а\u{a0}такой запрос прошёл бы мимо адаптера Эфира и\u{a0}мимо прокси",
                ),
                |a| &mut a.resolve_peer_hosts,
                "dns host hostname resolve хост имя",
            ),
        ];
        rows.into_iter()
            .map(|(id, on, default, title, hint, flag, words)| {
                ui::switch_row(id, on, title, p, window, cx)
                    .hint(hint)
                    .keywords(words)
                    .when(id == "set-peer-countries", |r| r.help(Term::GeoIp))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_app(cx, |a| {
                            let f = flag(a);
                            *f = !*f;
                        })
                    }))
                    .changed(
                        on != default,
                        cx.listener(move |this, _, _, cx| this.edit_app(cx, |a| *flag(a) = default)),
                    )
            })
            .collect()
    }
}
