//! The top of the page: the mark, the sentence and the switch, the facts under a line, and the two choices of what goes
//! through the VPN. The accent is for the good state alone; what is wrong is amber while nothing gets out and red
//! once others see the usual address.

use gpui_kit::Hsla;

use super::{
    now::{How, Now, Who},
    *,
};
use crate::motion;

/// A line of facts under the sentence: each has its source, and one that is not known is not there.
struct Fact {
    /// Its row's id in a search.
    id: &'static str,
    title: String,
    text: String,
    /// The row of the Network page where something can be done about it.
    go: Option<&'static str>,
}

/// Whether peers get in, as far as that is known.
pub(super) enum Port {
    /// So many did since the start.
    Works(u64),
    /// The VPN opened it when it was asked.
    Open(u16),
    /// Typed in on the Network page.
    Typed(u16),
    Unknown,
    /// Nobody gets in through a proxy.
    Proxy,
}

impl SettingsView {
    pub(super) fn port_of(&self, w: &VpnWay, scope: VpnScope, s: &EngineSettings, snap: &Snapshot) -> Port {
        if w.kind == WayKind::Proxy {
            return Port::Proxy;
        }
        // Each network has a port of its own.
        let (came, typed) = match scope {
            VpnScope::Seeding => (snap.air_reach.incoming, s.air_port_fixed.or(s.air_port)),
            VpnScope::Downloads => (snap.intake_reach.incoming, s.intake_port_fixed.or(s.intake_port)),
            VpnScope::All => {
                (snap.intake_reach.incoming + snap.air_reach.incoming, s.intake_port_fixed.or(s.intake_port))
            }
        };
        if came > 0 {
            return Port::Works(came);
        }
        // A program's own adapter: the port was asked of the router behind it, as at home.
        let mapped = (w.kind == WayKind::Adapter && w.downloads)
            .then_some(self.net.form.view.as_ref())
            .flatten()
            .and_then(|v| crate::views::settings::reach::mapped(&v.status.natpmp_mapped).first().map(|(_, outer)| *outer));
        match (w.port.or(mapped), typed) {
            (Some(open), _) => Port::Open(open),
            (None, Some(n)) => Port::Typed(n),
            (None, None) => Port::Unknown,
        }
    }

    fn port_fact(port: &Port, scope: VpnScope) -> Fact {
        let row = if scope == VpnScope::Seeding { "set-air-port-row" } else { "set-in-port-row" };
        let nobody = L("nobody has connected yet", "пока никто не подключался").to_owned();
        let (title, text, go) = match port {
            Port::Works(n) => {
                let n = super::super::fmt_num(*n);
                let text = Lf!("connections since the start: {n}", "подключений с\u{a0}запуска: {n}");
                (L("Peers can get in", "До вас добираются").to_owned(), text, None)
            }
            Port::Open(n) => (Lf!("Port {n} is open", "Порт {n} открыт"), nobody, None),
            Port::Typed(n) => (Lf!("Port {n} is entered", "Вписан порт {n}"), nobody, Some(row)),
            Port::Unknown => (
                L("The VPN opened no port", "VPN не открыл порт").to_owned(),
                L("if it gave you one, enter it", "если он выдал вам порт, впишите его").to_owned(),
                Some(row),
            ),
            Port::Proxy => (
                L("Nobody can connect to you", "К\u{a0}вам никто не подключится").to_owned(),
                L("that is how proxies are", "так устроены прокси").to_owned(),
                None,
            ),
        };
        Fact { id: "set-vpn-port", title, text, go }
    }

    /// Which VPN and how it answers; whether peers get in; what happens when it goes away.
    fn vpn_facts(&self, now: &Now, s: &EngineSettings, snap: &Snapshot) -> Vec<Fact> {
        let mut facts = Vec::new();
        let apart = now.ways.len() > 1;
        for (who, w) in now.ways.iter().filter(|(_, w)| w.state != WayState::Gone) {
            let how = match (&w.state, w.round_trip_ms) {
                (WayState::On, Some(ms)) => Lf!("answers in {ms} ms", "отвечает за {ms} мс"),
                (WayState::Connecting, _) => L("connecting…", "подключается…").to_owned(),
                (WayState::Lost(_) | WayState::Off, _) => L("doesn't answer", "не отвечает").to_owned(),
                _ => what(w),
            };
            let text = match who {
                Who::Seeds if apart => Lf!("for your seeds · {how}", "для ваших раздач · {how}"),
                Who::Downloads if apart => Lf!("for downloads · {how}", "для загрузок · {how}"),
                _ => how,
            };
            facts.push(Fact { id: "set-vpn-in-use", title: w.name.clone(), text, go: None });
        }
        let Some((who, w)) = now.ways.first() else { return facts };
        if w.state == WayState::On {
            let scope = match who {
                Who::Seeds => VpnScope::Seeding,
                _ if apart || w.air => VpnScope::All,
                _ => VpnScope::Downloads,
            };
            facts.push(Self::port_fact(&self.port_of(w, scope, s, snap), scope));
        }
        if w.state != WayState::Gone {
            let lost = now.how == How::Lost;
            let title = match who {
                _ if apart => L("If one goes away, its torrents wait", "Пропадёт один, его торренты подождут"),
                _ if lost => L("They go on by themselves", "Они продолжат сами"),
                Who::Seeds => L("Without it your seeds wait", "Без него ваши раздачи ждут"),
                _ => L("Without it the torrents wait", "Без него торренты ждут"),
            };
            let text = match lost && !apart {
                true => L("as soon as the VPN is back", "как только VPN вернётся"),
                false => L("and go on when it is back", "и\u{a0}продолжат, когда он вернётся"),
            };
            facts.push(Fact { id: "set-vpn-kill", title: title.to_owned(), text: text.to_owned(), go: None });
        }
        facts
    }

    fn fact(fact: Fact, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Fact { id, title, text, go } = fact;
        // The lines between them are their own left and upper edges: those of the first ones lie under the
        // card's edge, however many stand in a line.
        let cell = div()
            .debug_selector(move || id.into())
            .relative()
            .flex_1()
            .flex_basis(px(200. * ui::text_scale()))
            .min_w_0()
            .border_l_1()
            .border_t_1()
            .border_color(p.line)
            .px(px(ui::ROW_X))
            .py(px(13.))
            .flex()
            .gap(px(10.))
            .children(ui::jump_anchor(id, p))
            .child(
                div()
                    .rest()
                    .col()
                    .child(div().text(14., 19.).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(title))
                    .child(div().mt(px(1.)).text(12.5, 17.).text_color(p.text_2).child(text)),
            );
        let Some(row) = go else { return cell.into_any_element() };
        cell.items_center()
            .child(ui::chevron(p))
            .id("set-vpn-port-go")
            .cursor_pointer()
            .key_stop()
            .touch(p.raise_2, p.text, px(0.))
            .on_click(cx.listener(move |this, _, window, cx| this.lead_to(SettingsSection::Network, row, window, cx)))
            .into_any_element()
    }

    /// The switch, and what stands where there is nothing to switch.
    fn vpn_switch(&self, now: &Now, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let view = self.vpn.view.as_ref();
        let tried = self.vpn.busy.as_ref().filter(|t| !t.same);
        let used = !now.ways.is_empty();
        // While something is on its way the knob stands in the middle: it is not on, and it is not off.
        let half = view.is_none() || tried.is_some() || now.how == How::Connects;
        let to = if half { 0.5 } else if used { 1. } else { 0. };
        let t = motion::tween_with(window, cx, "set-vpn-switch-t", to, motion::TOGGLE, motion::ease_in_out);
        let (track, knob) = if half { (p.raise_3, p.text) } else { tone(now.how, p) };
        let can = view.is_some() && self.vpn.busy.is_none();
        let row = div().flex_shrink_0().row(12.);
        if let Some(of) = tried {
            let stop = ui::button_if("set-vpn-stop", None, L("Cancel", "Отмена"), !of.stopped, p)
                .when(!of.stopped, |b| b.on_click(cx.listener(|this, _, _, cx| this.stop_trying(cx))));
            return row.child(stop).child(ui::large_switch(t, (track, knob), false, p));
        }
        if used && view.is_some_and(|v| !v.can_leave) {
            // Air has an adapter that was given to it by hand, and goes nowhere without one. The word is about that,
            // and beside «VPN пропал» it would be read otherwise.
            return row.when(matches!(now.how, How::Works | How::Connects), |row| row.child(
                div()
                    .named("set-vpn-always")
                    .tooltip(tip(L(
                        "What you seed in Air goes through a VPN or nowhere. For another VPN press “Use” beside it",
                        "Раздачи в\u{a0}Эфире идут через VPN или никуда. Чтобы сменить VPN, нажмите «Использовать» у\u{a0}другого",
                    )))
                    .text(13., 18.)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.k_text())
                    .child(L("Always on", "Всегда включено")),
            ));
        }
        let last = self.vpn_to_turn_on().map(|way| way.name.clone());
        let says = match (used, last) {
            (true, _) => L("Turn off", "Отключить").to_owned(),
            (false, Some(name)) => Lf!("Turn {name} on", "Включить {name}"),
            (false, None) => L("Choose a VPN", "Выбрать VPN").to_owned(),
        };
        let switch = ui::large_switch(t, (track, knob), can, p);
        row.child(
            div()
                .id("set-vpn-switch")
                .debug_selector(move || if !can { "set-vpn-busy" } else if used { "set-vpn-off" } else { "set-vpn-on" }.into())
                .rounded_full()
                .child(switch)
                .when(can, |d| {
                    d.cursor_pointer().key_stop().tooltip(tip(says)).on_click(cx.listener(move |this, _, window, cx| {
                        if used { this.ask_to_leave(cx) } else { this.turn_vpn_on(window, cx) }
                    }))
                }),
        )
    }

    /// The state. Before the page has read it the same block stands there, so nothing under it moves.
    pub(super) fn vpn_top(
        &self,
        now: &Now,
        s: &EngineSettings,
        snap: &Snapshot,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ready = self.vpn.view.is_some();
        let tried = self.vpn.busy.as_ref().filter(|t| !t.same);
        let plain = |text: &str| vec![div().child(text.to_owned())];
        let labels = [("Downloads", "Загрузки"), ("Your seeds", "Ваши раздачи")];
        let label_w = px(100. * ui::text_scale() * crate::i18n::longer(&labels));
        let (icon, title, lines) = match tried {
            Some(t) => (
                "shield-half",
                match t.name.as_str() {
                    "" => L("Connecting…", "Подключаем…").to_owned(),
                    name => Lf!("Connecting to {name}…", "Подключаемся к\u{a0}{name}…"),
                },
                plain(L("Until it answers, everything stays as it was", "Пока он не ответит, всё остаётся как было")),
            ),
            None if ready => {
                let line = |l: &now::Line| match l.of {
                    None => div().child(l.text.clone()),
                    Some(of) => div()
                        .flex()
                        .gap(px(12.))
                        .child(div().flex_shrink_0().min_w(label_w).text_color(p.text_3).child(of))
                        .child(div().rest().child(l.text.clone())),
                };
                (now.icon, now.title.clone(), now.lines.iter().map(line).collect())
            }
            None => ("shield-half", L("Checking how the torrents go…", "Смотрим, как идут торренты…").to_owned(), plain("\u{a0}")),
        };
        let how = if tried.is_some() || !ready { How::Straight } else { now.how };
        let bad = matches!(how, How::Lost | How::Open);
        let (bg, ink) = match how {
            How::Straight | How::Connects => (p.raise_2, p.text_2),
            how => tone(how, p),
        };
        let key = format!("set-vpn-how-{}", if tried.is_some() { "tried" } else { now.key });
        // What the switch would turn on is said before it is pressed.
        let last = self.vpn_to_turn_on().filter(|_| tried.is_none() && now.ways.is_empty());
        let last = last.map(|way| {
            Lf!("The switch turns on {name}, the one you used last", "Переключатель включит {name}, последний, что был", name = way.name)
        });
        let held = now.held.clone().filter(|_| tried.is_none());
        let switch = self.vpn_switch(now, p, window, cx);
        // They stay while another VPN is tried: the one they tell of goes on until that answers, and the list in which
        // it was chosen does not move under the pointer.
        let facts = self.vpn_facts(now, s, snap);
        let notes = Self::vpn_notes(now);
        let alone = facts.is_empty() && notes.is_empty();
        let head = div()
            .row(18.)
            .px(px(ui::ROW_X))
            .py(px(20.))
            // Room for a line under the sentence and a quiet one: what follows stays where it is when one of them goes.
            .min_h(theme::fs(69.) + px(40.))
            .rounded_t(theme::r_in(12., 1.))
            .when(alone, |d| d.rounded_b(theme::r_in(12., 1.)))
            .when(bad, |d| d.bg(bg.opacity(0.13)))
            .child(
                div()
                    .flex_shrink_0()
                    .size(px(60.))
                    .rounded(theme::r(17.))
                    .bg(bg)
                    .middle()
                    .child(theme::svg_icon_as(icon, 32., ink, how != How::Straight)),
            )
            .child(
                div()
                    .rest()
                    .col()
                    .child(
                        div()
                            .debug_selector(|| "set-vpn-now".into())
                            .font_family(theme::font_display())
                            .text(19., 25.)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.text)
                            .child(title),
                    )
                    .child(
                        div()
                            .debug_selector(move || key)
                            .mt(px(3.))
                            .col()
                            .gap(px(2.))
                            .text(13.5, 19.)
                            .text_color(p.text_2)
                            .children(lines)
                            .children(held.map(|t| div().text_color(ui::warn_color(p)).child(t)))
                            .children(last.map(|t| div().text(12.5, 18.).text_color(p.text_3).child(t))),
                    ),
            )
            .child(switch);
        let facts = (!facts.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .ml(px(-1.))
                .children(facts.into_iter().map(|f| Self::fact(f, p, cx)))
        });
        let (n, line) = (notes.len(), p.line);
        let notes = notes.into_iter().enumerate();
        let notes = notes.map(|(i, r)| div().border_t_1().border_color(line).child(r.ends(false, i + 1 == n).draw(p)));
        let card = ui::card(vec![div().col().child(head).children(facts).children(notes).into_any_element()], p);
        // Without a heading: the sentence is one.
        ui::part(L("Now", "Сейчас"), false, div().pt(px(24.)).child(card), p).into_any_element()
    }

    /// What goes through the VPN, as two large choices.
    pub(super) fn vpn_choices(&self, now: &Now, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        // What was pressed stands there at once; if it does not come to that, it goes back and the line says why.
        let tried = self.vpn.busy.as_ref();
        let picked = tried.filter(|t| t.same).map_or_else(|| self.scope_now(cx), |t| t.scope);
        let way = now.way().map(|w| w.id.clone());
        let can = tried.is_none();
        let choices = [
            (
                self.all_of_it(cx),
                L("All torrents", "Все торренты"),
                L("Downloads, seeds, trackers, the search for peers", "Загрузки, раздачи, трекеры, поиск пиров"),
            ),
            (
                VpnScope::Seeding,
                L("Only my seeds", "Только мои раздачи"),
                // Who has Air on knows what it is.
                if self.air_on(cx) {
                    L("What you seed in Air. Downloads go as usual", "То, что вы раздаёте в\u{a0}Эфире. Загрузки как обычно")
                } else {
                    L(
                        "What you seed in Air, the network for your own torrents. Downloads go as usual",
                        "То, что вы раздаёте в\u{a0}Эфире, сети для своих раздач. Загрузки идут как обычно",
                    )
                },
            ),
        ];
        let cards = choices.into_iter().enumerate().map(|(i, (scope, title, text))| {
            let on = scope == picked;
            let bg = if on { theme::picked_bg(p) } else { p.raise };
            let mark = div().flex_shrink_0().size(px(20.)).rounded_full().middle();
            let mark = match on {
                true => mark.bg(p.k).child(theme::svg_icon("check", 13., p.k_ink)),
                false => mark.border(px(1.5)).border_color(p.text_3),
            };
            let way = way.clone();
            div()
                .named(SharedString::from(format!("set-vpn-scope-{i}")))
                .relative()
                .flex_1()
                .flex_basis(px(250. * ui::text_scale()))
                .min_w_0()
                .px(px(18.))
                .py(px(15.))
                .row(14.)
                .rounded(theme::r(12.))
                .bg(bg)
                .border_1()
                .border_color(if on { bg } else { p.line })
                .when(!can && !on, |d| d.opacity(0.5))
                .when(can && !on, |d| {
                    d.cursor_pointer().key_stop().touch(p.raise_2, p.text, theme::r(12.)).on_click(cx.listener(
                        move |this, _, _, cx| match &way {
                            Some(way) => this.use_way(way.clone(), scope, cx),
                            // None is on: it is what the next one carries.
                            None => {
                                this.vpn.scope = Some(scope);
                                cx.notify();
                            }
                        },
                    ))
                })
                .child(mark)
                .child(
                    div()
                        .rest()
                        .col()
                        .child(div().text(14., 19.).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(title))
                        .child(div().mt(px(2.)).text(12.5, 17.).text_color(p.text_2).child(ui::said(text))),
                )
        });
        let error = self.vpn.error.as_ref().filter(|(at, _)| at == SCOPE_ROW).map(|(_, e)| {
            let id = format!("{SCOPE_ROW}-error");
            div().debug_selector(move || id).mt(px(8.)).mx(px(2.)).text(12.5, 18.).text_color(p.red).child(engine_text(e))
        });
        let title = L("What goes through the VPN", "Что пускать через VPN");
        let body = div()
            .relative()
            .children(ui::jump_anchor(SCOPE_ROW, p))
            .child(div().flex().flex_wrap().gap(px(12.)).children(cards))
            .children(error);
        ui::part(title, false, ui::group_frame(Some("arrow-left-right"), title, None, None, body, p), p).into_any_element()
    }
}

/// The colour of a state, and what is seen on it.
fn tone(how: How, p: &Palette) -> (Hsla, Hsla) {
    match how {
        How::Open => (p.red, if p.dark { p.bg } else { gpui_kit::white() }),
        How::Lost => (amber_ground(p), if p.dark { p.bg } else { p.text }),
        _ => (p.k, p.k_ink),
    }
}

/// Amber for a large piece. A light theme's own is dark, for words are written in it: a tile of it is brown.
pub(super) fn amber_ground(p: &Palette) -> Hsla {
    if p.dark { p.amber } else { Hsla { l: p.amber.l.max(0.5), ..p.amber } }
}
