//! «VPN» (issue #75): what the torrents go through, for people who know their VPN by its name. From the top: what is
//! so now, with one switch (`vpn/top.rs`, its words in `vpn/now.rs`); what goes through the VPN; the last seven
//! days (`vpn/week.rs`); every VPN there is, of this computer's programs and those kept here
//! (`bolttorrent_services::vpn`), and how one is added. One press turns one on, and only once it answers.
//!
//! What stands on top is known, never supposed. A VPN is not in «Изменено вами»: «Вернуть всё» would send the
//! torrents straight without a word.
//!
//! The window speaks of Air here only while it is on: without it «все торренты» are the downloads.
//!
//! A search finds rows, and most of the page is none: in a search pass its place is taken by the rows of
//! `vpn_rules`, under the ids the blocks have on the page.

mod now;
mod top;
mod week;

use std::{cell::RefCell, path::PathBuf, rc::Rc};

use futures::channel::oneshot;
use gpui_kit::{
    AnyElement, AsyncApp, Context, Div, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Key, SettingsView, ui};
use crate::theme::Words as _;
use crate::{
    api::{EngineSettings, Hides, Snapshot, VpnScope, VpnView, VpnWay, WayKind, WayState},
    i18n::{L, Lf},
    model::SettingsSection,
    motion::touch::Touch as _,
    present::engine_text,
    theme::{self, KeyStop as _, Palette},
    views::{after::After as _, dialogs::tip, session_ctl::Confirm},
};
use now::{How, Now};
use top::Port;

/// The row of the way that is there first: links lead to it.
const FIRST_WAY: &str = "set-vpn-way-0";
/// The row where a file is added: «Добавить» leads there.
const FILE_ROW: &str = "set-vpn-file";
/// The row where a proxy is typed in.
const PROXY_ROW: &str = "set-vpn-proxy";
/// The row that says what goes through the VPN.
const SCOPE_ROW: &str = "set-vpn-scope-row";

/// A way that is being tried.
struct Try {
    way: String,
    name: String,
    scope: VpnScope,
    /// It is in use already: only what goes through it changes.
    same: bool,
    /// «Отмена» was pressed.
    stopped: bool,
}

#[derive(Default)]
pub(super) struct Page {
    view: Option<VpnView>,
    busy: Option<Try>,
    /// Which one did not work, and why: a way or a row. Empty for a file that was not taken.
    error: Option<(String, String)>,
    /// The way whose pencil was pressed.
    rename: Option<String>,
    looking: bool,
    /// How many times the page was read again since the last look around.
    since_look: u32,
    /// What the next VPN is to carry, chosen while none is on.
    scope: Option<VpnScope>,
    strip: week::Strip,
}

/// What a way is, said after its state.
fn what(w: &VpnWay) -> String {
    match w.kind {
        WayKind::Adapter => Lf!("adapter {place}", "адаптер {place}", place = w.place),
        WayKind::Proxy if w.place.starts_with("127.") => L("a proxy on this computer", "прокси на этом компьютере").to_owned(),
        WayKind::Proxy => Lf!("proxy {place}", "прокси {place}", place = w.place),
        WayKind::WireGuard => L("WireGuard file", "файл WireGuard").to_owned(),
        WayKind::AmneziaWg => L("AmneziaWG file", "файл AmneziaWG").to_owned(),
    }
}

fn of_ours(w: &VpnWay) -> bool {
    matches!(w.kind, WayKind::WireGuard | WayKind::AmneziaWg)
}

/// The word for how a way is, whether it is good or bad news, and what follows it.
fn state_of(w: &VpnWay) -> (&'static str, Option<bool>, String) {
    match &w.state {
        WayState::On if of_ours(w) => (L("Connected inside BoltTorrent", "Подключён внутри BoltTorrent"), Some(true), what(w)),
        WayState::On => (L("On", "Включён"), Some(true), what(w)),
        WayState::Ready => (L("Ready", "Готов"), None, what(w)),
        WayState::Connecting => (L("Connecting…", "Подключается…"), None, what(w)),
        WayState::Off => (
            L("Off", "Выключен"),
            None,
            L("connect in its own program, and it can be used here", "подключитесь в\u{a0}самой программе, и\u{a0}он станет доступен").to_owned(),
        ),
        WayState::Lost(_) if of_ours(w) => (
            L("Doesn't answer", "Не отвечает"),
            Some(false),
            L("BoltTorrent keeps trying by itself", "BoltTorrent пробует снова сам").to_owned(),
        ),
        WayState::Lost(_) | WayState::Gone => (
            L("Doesn't answer", "Не отвечает"),
            Some(false),
            L("turn it on, and the torrents go on by themselves", "включите его, и\u{a0}торренты продолжатся сами").to_owned(),
        ),
    }
}

/// A square with an icon before a line about a VPN.
fn tile(icon: &'static str, size: f32, bg: gpui_kit::Hsla, ink: gpui_kit::Hsla) -> Div {
    div()
        .flex_shrink_0()
        .size(px(size))
        .rounded(theme::r(size / 4.))
        .bg(bg)
        .middle()
        .child(theme::svg_icon(icon, (size * 0.46).round(), ink))
}

impl SettingsView {
    // ---- what the page is made of ------------------------------------------------------------

    pub(super) fn load_vpns(&mut self, cx: &mut Context<Self>) {
        let call = self.model.read(cx).backend().vpn().view();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let got = call.await;
            let _ = this.update(cx, |this, cx| {
                if let Ok(view) = got
                    && this.vpn.view.as_ref() != Some(&view)
                {
                    this.vpn.view = Some(view);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Looks around for VPN programs: a second or a few.
    pub(super) fn look_for_vpns(&mut self, cx: &mut Context<Self>) {
        self.vpn.since_look = 0;
        if std::mem::replace(&mut self.vpn.looking, true) {
            return;
        }
        let call = self.model.read(cx).backend().vpn().look();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let _ = call.await;
            let _ = this.update(cx, |this, cx| {
                this.vpn.looking = false;
                this.load_vpns(cx);
            });
        })
        .detach();
    }

    /// While the page is open: how they are, each time; who is there, now and then.
    pub(super) fn poll_vpns(&mut self, cx: &mut Context<Self>) {
        self.load_vpns(cx);
        // What the router behind an adapter opened.
        if !self.net.form.turns.busy() {
            self.load_net_extras(cx);
        }
        self.vpn.since_look += 1;
        if self.vpn.since_look >= 3 {
            self.look_for_vpns(cx);
        }
    }

    pub(super) fn forget_vpns(&mut self) {
        self.vpn.error = None;
        self.vpn.rename = None;
    }

    // ---- what a press does -------------------------------------------------------------------

    /// What a VPN is to carry when nobody chose: everything the window speaks of.
    fn all_of_it(&self, cx: &Context<Self>) -> VpnScope {
        if self.air_on(cx) { VpnScope::All } else { VpnScope::Downloads }
    }

    /// Lets the torrents through `way`, once it answers.
    fn use_way(&mut self, way: String, scope: VpnScope, cx: &mut Context<Self>) {
        if self.vpn.busy.is_some() {
            return;
        }
        let there = self.vpn.view.iter().flat_map(|v| &v.ways).find(|w| w.id == way);
        let name = there.map(|w| w.name.clone()).unwrap_or_default();
        let same = there.is_some_and(VpnWay::used);
        self.vpn.busy = Some(Try { way: way.clone(), name: name.clone(), scope, same, stopped: false });
        self.vpn.error = None;
        cx.notify();
        let call = self.model.read(cx).backend().vpn().use_vpn(way.clone(), scope);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let done = call.await;
            let _ = this.update(cx, |this, cx| {
                let stopped = this.vpn.busy.take().is_some_and(|t| t.stopped);
                match done {
                    Ok(()) => {
                        this.vpn.scope = None;
                        let air = scope == VpnScope::Seeding && !this.air_on(cx);
                        if air {
                            this.model.update(cx, |m, cx| m.set_air(true, cx));
                        }
                        let said = if same || name.is_empty() {
                            L("Changed what goes through the VPN", "Изменено, что идёт через VPN").to_owned()
                        } else {
                            Lf!("The torrents go through {name}", "Торренты идут через {name}")
                        };
                        this.said(said, air, cx);
                    }
                    Err(_) if stopped => {}
                    Err(e) => {
                        let at = if same { SCOPE_ROW.to_owned() } else { way };
                        this.vpn.error = Some((at, format!("{e:#}")));
                    }
                }
                this.look_for_vpns(cx);
                this.load_vpns(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// The one that the switch turns on: the one used last, if it can be.
    fn vpn_to_turn_on(&self) -> Option<&VpnWay> {
        let view = self.vpn.view.as_ref()?;
        let (last, _) = view.last.as_ref()?;
        view.ways.iter().find(|w| w.id == *last && matches!(w.state, WayState::On | WayState::Ready))
    }

    /// The switch, while none is on. With none to turn on it leads to where one is chosen or added, and says what is
    /// the matter with the one that was used last.
    fn turn_vpn_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(way) = self.vpn_to_turn_on().map(|w| w.id.clone()) {
            return self.use_way(way, self.scope_now(cx), cx);
        }
        let Some(view) = &self.vpn.view else { return };
        let last = view.last.as_ref().map(|(id, _)| id);
        let off = view.ways.iter().position(|w| Some(&w.id) == last);
        let to = match off {
            Some(i) => {
                let why = "This VPN is off: turn it on in its program first";
                self.vpn.error = Some((view.ways[i].id.clone(), why.to_owned()));
                format!("set-vpn-way-{i}")
            }
            None if view.ways.is_empty() && last.is_none() => FILE_ROW.to_owned(),
            None => FIRST_WAY.to_owned(),
        };
        self.lead_to(SettingsSection::Vpn, to, window, cx);
    }

    /// «Отмена» while a way is tried.
    fn stop_trying(&mut self, cx: &mut Context<Self>) {
        if let Some(t) = self.vpn.busy.as_mut() {
            t.stopped = true;
            drop(self.model.read(cx).backend().vpn().give_up());
            cx.notify();
        }
    }

    /// `said` with «Отменить», which goes back exactly one step: to the VPN that was there a moment before, if one
    /// was. `air`: seeding through a VPN was turned on on the way.
    fn said(&mut self, said: String, air: bool, cx: &mut Context<Self>) {
        let undo = move |this: &mut Self, cx: &mut Context<Self>| {
            if air {
                this.model.update(cx, |m, cx| m.set_air(false, cx));
            }
            let call = this.model.read(cx).backend().vpn().undo();
            this.after_vpn(L("Couldn't undo it", "Не удалось отменить"), call, cx, |this, cx| this.look_for_vpns(cx));
        };
        self.show_saved(Some(said.into()), true, Box::new(undo), cx);
    }

    /// «Отключить». Where others would see the usual address at once, it asks first: that is not taken back.
    fn ask_to_leave(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.vpn.view.as_ref().filter(|v| v.exposes) else {
            return self.leave_vpn(cx);
        };
        let name = view.ways.iter().find(|w| w.downloads).map(|w| w.name.clone()).filter(|n| !n.is_empty());
        let other = view.ways.iter().any(|w| !w.used() && matches!(w.state, WayState::On | WayState::Ready));
        let straight = if self.air_on(cx) {
            L("Downloads go straight at once, and peers see your usual address.", "Загрузки сразу пойдут напрямую, и\u{a0}пиры увидят ваш обычный адрес.")
        } else {
            L("The torrents go straight at once, and peers see your usual address.", "Торренты сразу пойдут напрямую, и\u{a0}пиры увидят ваш обычный адрес.")
        };
        let text = if other {
            Lf!(
                "{straight} To change the VPN there is no need to turn this one off: press “Use” beside another.",
                "{straight} Чтобы сменить VPN, отключать этот не нужно: нажмите «Использовать» у\u{a0}другого.",
            )
        } else {
            straight.to_owned()
        };
        let (tx, rx) = oneshot::channel::<()>();
        let tx = RefCell::new(Some(tx));
        self.model.update(cx, |m, cx| {
            m.win.confirm = Some(Confirm {
                title: L("Turn the VPN off?", "Отключить VPN?").to_owned(),
                about: name,
                text,
                ok: L("Turn off", "Отключить").to_owned(),
                danger: true,
                run: Rc::new(move |_, _| {
                    if let Some(tx) = tx.borrow_mut().take() {
                        let _ = tx.send(());
                    }
                }),
                other: None,
            });
            cx.notify();
        });
        cx.after_ok(rx, |this, (), cx| this.leave_vpn(cx));
    }

    fn leave_vpn(&mut self, cx: &mut Context<Self>) {
        self.vpn.error = None;
        let call = self.model.read(cx).backend().vpn().leave();
        self.after_vpn(L("Couldn't turn the VPN off", "Не удалось отключить VPN"), call, cx, |this, cx| {
            this.said(L("The VPN is off", "VPN отключён").to_owned(), false, cx);
            this.look_for_vpns(cx);
        });
    }

    /// The trash. The key goes with it, and comes back with «Отменить».
    fn remove_vpn(&mut self, way: &VpnWay, cx: &mut Context<Self>) {
        let call = self.model.read(cx).backend().vpn().remove(way.id.clone());
        let said = Lf!("{name} removed", "«{name}» удалён", name = way.name);
        self.after_vpn(L("Couldn't remove the VPN", "Не удалось удалить VPN"), call, cx, move |this, cx| this.said(said, false, cx));
    }

    /// A way was added: with no other in use, it is what it was added for.
    fn added(&mut self, got: anyhow::Result<String>, cx: &mut Context<Self>) {
        match got {
            Ok(way) => {
                self.vpn.error = None;
                if self.vpn.view.as_ref().is_none_or(|v| !v.ways.iter().any(VpnWay::used)) {
                    self.use_way(way, self.all_of_it(cx), cx);
                } else {
                    self.toast_info(L("Added to the list", "Добавлен в\u{a0}список"), cx);
                }
            }
            Err(e) => self.vpn.error = Some((String::new(), format!("{e:#}"))),
        }
        self.load_vpns(cx);
        cx.notify();
    }

    fn add_vpn(&mut self, call: crate::api::Call<String>, cx: &mut Context<Self>) {
        self.vpn.error = None;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let got = call.await;
            let _ = this.update(cx, |this, cx| this.added(got, cx));
        })
        .detach();
    }

    pub(super) fn add_vpn_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let call = self.model.read(cx).backend().vpn().add_file(path);
        self.add_vpn(call, cx);
    }

    /// «Использовать» of the line for a proxy, and Enter in its box.
    pub(super) fn add_vpn_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.text_of(Key::VpnProxy, cx).trim().to_owned();
        if typed.is_empty() {
            return;
        }
        if let Some(f) = self.fields.get(&Key::VpnProxy) {
            f.state.update(cx, |s, cx| s.set_value("", window, cx));
        }
        let back = typed.clone();
        let call = self.model.read(cx).backend().vpn().add_proxy(typed);
        let mut win = window.to_async(cx);
        cx.spawn(async move |this: WeakEntity<Self>, _: &mut AsyncApp| {
            let got = call.await;
            let _ = this.update_in(&mut win, |this, window, cx| {
                if got.is_err()
                    && let Some(f) = this.fields.get(&Key::VpnProxy)
                {
                    // What was typed is there to be mended.
                    f.state.update(cx, |s, cx| s.set_value(back, window, cx));
                }
                this.vpn.error = None;
                match got {
                    Err(e) => {
                        this.vpn.error = Some((PROXY_ROW.into(), format!("{e:#}")));
                        cx.notify();
                    }
                    ok => this.added(ok, cx),
                }
            });
        })
        .detach();
    }

    fn start_vpn_rename(&mut self, way: &VpnWay, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.field(Key::VpnName, None, &way.name, window, cx);
        self.vpn.rename = Some(way.id.clone());
        let name = way.name.clone();
        state.update(cx, |s, cx| {
            s.set_value(name, window, cx);
            s.focus(window, cx);
            s.select_all(window, cx);
        });
        cx.notify();
    }

    /// Enter in the pencil's box gives the name; leaving it keeps the old one.
    pub(super) fn vpn_renamed(&mut self, enter: bool, cx: &mut Context<Self>) {
        let Some(way) = self.vpn.rename.take() else { return };
        let name = self.text_of(Key::VpnName, cx).trim().to_owned();
        if enter && !name.is_empty() {
            let call = self.model.read(cx).backend().vpn().rename(way, name);
            self.after_vpn(L("Couldn't rename the VPN", "Не удалось переименовать VPN"), call, cx, |_, _| {});
        }
        cx.notify();
    }

    /// Reads the list again once `call` is over; `then`, if it went well.
    fn after_vpn(
        &mut self,
        what: &str,
        call: crate::api::Call<()>,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        let done = self.model.update(cx, |m, cx| m.act(what, call, cx));
        cx.after(done, |this, ok, cx| {
            if ok.is_some() {
                then(this, cx);
            }
            this.load_vpns(cx);
        });
    }

    // ---- drawing -----------------------------------------------------------------------------

    fn way_row(&mut self, i: usize, w: &VpnWay, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> ui::Row {
        let id = SharedString::from(format!("set-vpn-way-{i}"));
        let icon = match w.kind {
            WayKind::Adapter => "network",
            WayKind::Proxy => "shield-check",
            WayKind::WireGuard | WayKind::AmneziaWg => "file-lock",
        };
        let row = ui::Row::new(id, w.name.clone())
            .lead(tile(icon, 38., p.raise_2, p.text))
            .keywords("vpn впн proton mullvad nordvpn surfshark airvpn wireguard amnezia hiddify v2rayn happ clash warp vless hysteria shadowsocks openvpn");
        if self.vpn.rename.as_deref() == Some(w.id.as_str()) {
            let state = self.field(Key::VpnName, None, &w.name, window, cx);
            let focus = gpui_kit::Focusable::focus_handle(state.read(cx), cx);
            let focused = focus.is_focused(window);
            let name_box = ui::text_box(&state, focus.clone(), focused, false, Some(230.), p)
                // Esc drops the new name here, not the whole of Settings.
                .on_action(cx.listener(|this, _: &crate::app::CloseTop, _, cx| {
                    this.vpn.rename = None;
                    cx.notify();
                }));
            return row.focus_on_label(focus).control(name_box);
        }
        let (word, good, rest) = state_of(w);
        let color = match good {
            Some(true) => p.k_text(),
            Some(false) => ui::warn_color(p),
            None => p.text_2,
        };
        let error = self.vpn.error.as_ref().filter(|(id, _)| *id == w.id).map(|(_, e)| engine_text(e));
        // The room a row leaves over what is under its title is more than a hint has.
        let said = div()
            .mt(px(-5.))
            .flex()
            .flex_wrap()
            .text(12.5, 18.)
            .text_color(p.text_2)
            .child(div().mr(px(4.)).text_color(color).child(word))
            .child(format!("· {rest}"));
        let busy = self.vpn.busy.as_ref().is_some_and(|t| t.way == w.id && !t.same);
        let quiet = |text: &str| div().flex_shrink_0().text(13., 18.).text_color(p.text_3).child(text.to_owned());
        let control = if busy {
            quiet(L("Connecting…", "Подключаем…")).into_any_element()
        } else if w.downloads || w.air && self.air_on(cx) {
            div()
                .flex_shrink_0()
                .text(13., 18.)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.k_text())
                .child(L("In use", "Используется"))
                .into_any_element()
        } else {
            let (way, scope) = (w.id.clone(), self.scope_now(cx));
            let can = w.state != WayState::Off && self.vpn.busy.is_none();
            ui::button_if(SharedString::from(format!("set-vpn-use-{i}")), None, L("Use", "Использовать"), can, p)
                .when(can, |b| b.on_click(cx.listener(move |this, _, _, cx| this.use_way(way.clone(), scope, cx))))
                .into_any_element()
        };
        let acts = (w.kept && !busy).then(|| {
            let of = w.clone();
            let acts = ui::acts().child(
                ui::x_btn(SharedString::from(format!("set-vpn-name-{i}")), "pencil", Lf!("Rename {name}", "Переименовать «{name}»", name = w.name), p)
                    .on_click(cx.listener(move |this, _, window, cx| this.start_vpn_rename(&of, window, cx))),
            );
            let of = w.clone();
            acts.when(!w.used(), |d| {
                d.child(
                    ui::x_btn(SharedString::from(format!("set-vpn-del-{i}")), "trash", Lf!("Remove {name}", "Удалить «{name}»", name = w.name), p).on_click(
                        cx.listener(move |this, _, _, cx| this.remove_vpn(&of, cx)),
                    ),
                )
            })
        });
        let failed = error.is_some();
        row.error(error)
            .when(!failed, |r| r.below(said))
            .control(div().row(10.).children(acts).child(control))
    }

    /// What goes through the VPN in use, and through the next one. While none is on: what was chosen for it, else what
    /// went through the last one.
    fn scope_now(&self, cx: &Context<Self>) -> VpnScope {
        let view = self.vpn.view.as_ref();
        let ways = || view.into_iter().flat_map(|v| &v.ways);
        let air = self.air_on(cx);
        let downloads = ways().find(|w| w.downloads).map(|w| &w.id);
        let seeds = ways().find(|w| air && w.air).map(|w| &w.id);
        match (downloads, seeds) {
            // With Air on and gone another way it is not «все».
            (Some(d), a) if air && a != Some(d) => VpnScope::Downloads,
            (Some(_), _) => self.all_of_it(cx),
            (None, Some(_)) => VpnScope::Seeding,
            (None, None) => self.vpn.scope.unwrap_or_else(|| match view.and_then(|v| v.last.as_ref()) {
                Some((_, scope @ (VpnScope::Seeding | VpnScope::Downloads))) => *scope,
                _ => self.all_of_it(cx),
            }),
        }
    }

    /// What a program does or cannot do that the person has to know of, under the facts.
    fn vpn_notes(now: &Now) -> Vec<ui::Row> {
        let on = now.ways.iter().map(|(_, w)| w).filter(|w| w.state == WayState::On);
        let (mut rules, mut udp) = (None, None);
        for w in on {
            rules = rules.or_else(|| Self::vpn_program(w));
            udp = udp.or_else(|| Self::vpn_udp(w));
        }
        rules.into_iter().chain(udp).collect()
    }

    /// Programs like v2rayN have such a rule, some sets of rules bring it along, and nobody on this side of the
    /// proxy sees it. Once peers tell of it, the sentence on top does.
    fn vpn_program(w: &VpnWay) -> Option<ui::Row> {
        (w.kind == WayKind::Proxy && w.place.starts_with("127.") && w.hides != Hides::Past).then(|| {
            ui::Row::new("set-vpn-program", Lf!("Rules of {name}", "Правила {name}", name = w.name))
                .hint(L(
                    "Some programs have a rule that lets torrents past the VPN, “BitTorrent direct”. Turn it off there. If peers see your usual address, BoltTorrent tells you.",
                    "В\u{a0}некоторых программах есть правило «торрент напрямую», оно пускает торренты мимо VPN. Выключите его там. Если пиры увидят ваш обычный адрес, BoltTorrent предупредит",
                ))
                .keywords("v2rayn routing bittorrent direct rule маршрутизация правило напрямую")
        })
    }

    fn vpn_udp(w: &VpnWay) -> Option<ui::Row> {
        (w.udp == Some(false)).then(|| {
            ui::Row::new("set-vpn-udp", L("Finding peers without a tracker", "Поиск пиров без трекера")).hint(L(
                "This proxy carries no UDP, so DHT and uTP are off and there are fewer peers.",
                "Этот прокси не пропускает UDP, поэтому DHT и\u{a0}uTP не работают и\u{a0}пиров меньше",
            ))
        })
    }

    /// For a search: what the page shows of the VPN in use, as rows.
    fn vpn_rules(&self, w: &VpnWay, s: &EngineSettings, snap: &Snapshot, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        // What was pressed stands there at once; if it does not come to that, it goes back and the row says why.
        let tried = self.vpn.busy.as_ref();
        let scope = tried.filter(|t| t.same).map_or_else(|| self.scope_now(cx), |t| t.scope);
        let way = w.id.clone();
        let all = self.all_of_it(cx);
        let choice = ui::choice(
            "set-vpn-scope",
            &[(all, L("All torrents", "Все торренты")), (VpnScope::Seeding, L("Only my seeds", "Только мои раздачи"))],
            scope,
            p,
            |to| {
                let way = way.clone();
                Box::new(cx.listener(move |this, _, _, cx| {
                    if to != scope {
                        this.use_way(way.clone(), to, cx);
                    }
                }))
            },
        );
        let error = self.vpn.error.as_ref().filter(|(at, _)| at == SCOPE_ROW).map(|(_, e)| engine_text(e));
        let what = ui::Row::new(SCOPE_ROW, L("Through the VPN", "Через VPN идут"))
            .hint(if scope == VpnScope::Seeding {
                L(
                    "Only what you seed in Air, the network for your own torrents. Downloads go as usual.",
                    "Только то, что вы раздаёте в\u{a0}Эфире, сети для своих раздач. Загрузки идут как обычно",
                )
            } else {
                L(
                    "Downloading, seeding, trackers and the search for peers. Updates and the Web UI go as usual.",
                    "Скачивание, раздача, трекеры и\u{a0}поиск пиров. Обновления и\u{a0}веб-интерфейс идут как обычно",
                )
            })
            .error(error)
            // Nothing is chosen here while another VPN is tried.
            .control(choice.when(tried.is_some_and(|t| !t.same), |d| d.opacity(0.5)));
        let word = |text: &str| {
            div().flex_shrink_0().text(13., 18.).font_weight(FontWeight::MEDIUM).text_color(p.k_text()).child(text.to_owned())
        };
        let gone = ui::Row::new("set-vpn-kill", L("If the VPN goes away", "Если VPN пропадёт"))
            .hint(L(
                "The torrents stop, and go on by themselves when it is back. Nothing goes around it.",
                "Торренты остановятся и\u{a0}сами продолжат, когда он вернётся. В\u{a0}обход ничего не уйдёт",
            ))
            .keywords("kill switch leak утечка защита")
            .control(word(L("Always on", "Всегда включено")));
        let port = self.vpn_port(w, scope, s, snap, p, cx);
        ui::Group::new(L("What goes through the VPN", "Что пускать через VPN"))
            .icon("arrow-left-right")
            .rows([what, gone, port])
            .rows(Self::vpn_program(w))
            .rows(Self::vpn_udp(w))
            .build(p)
    }

    /// «Порт для входящих»: whether others get in, as far as that is known, and else what the port is.
    fn vpn_port(&self, w: &VpnWay, scope: VpnScope, s: &EngineSettings, snap: &Snapshot, p: &Palette, cx: &mut Context<Self>) -> ui::Row {
        let port = ui::Row::new("set-vpn-port", L("Port for incoming peers", "Порт для входящих"))
            .keywords("port forward forwarding проброс порта");
        let row = if scope == VpnScope::Seeding { "set-air-port-row" } else { "set-in-port-row" };
        let state = self.port_of(w, scope, s, snap);
        if matches!(state, Port::Proxy) {
            return port.hint(L(
                "Nobody can connect to you through a proxy: that is how proxies are. Downloading works, seeding reaches fewer people.",
                "Через прокси к\u{a0}вам никто не подключится, так они устроены. Скачиванию это не мешает, раздача дойдёт до меньшего числа людей",
            ));
        }
        let good = |text: &'static str| {
            div()
                .flex_shrink_0()
                .row(7.)
                .child(div().size(px(8.)).rounded_full().bg(p.k))
                .child(div().text(13., 18.).text_color(p.text_2).child(text))
        };
        let to_network = |label: &'static str, cx: &mut Context<Self>| {
            ui::button("set-vpn-port-go", None, label, p).on_click(cx.listener(move |this, _, window, cx| {
                this.lead_to(SettingsSection::Network, row, window, cx);
            }))
        };
        match state {
            Port::Works(n) => port
                .hint(Lf!("Others get in: {n} connections since the start", "До вас добираются: {n} подключений с\u{a0}запуска", n = super::fmt_num(n)))
                .control(good(L("Works", "Работает"))),
            Port::Open(open) => port
                .hint(Lf!(
                    "The VPN opened port {open}, and BoltTorrent took it by itself. Nobody has connected yet.",
                    "VPN открыл порт {open}, BoltTorrent взял его сам. Пока никто не подключался",
                ))
                .control(good(L("Open", "Открыт"))),
            Port::Typed(n) => port
                .hint(Lf!(
                    "Port {n} is entered on the Network page. Nobody has connected yet. It works if this is the port your VPN gave you.",
                    "На странице «Сеть» вписан порт {n}. Пока никто не подключался. Он работает, если именно его вам выдал VPN",
                ))
                .control(to_network(L("Change the port", "Изменить порт"), cx)),
            Port::Unknown | Port::Proxy => port
                .hint(L(
                    "This VPN opened no port by itself. If it gave you one in your account, enter it on the Network page.",
                    "Сам этот VPN порт не открыл. Если он выдал вам порт в\u{a0}личном кабинете, впишите его на странице «Сеть»",
                ))
                .control(to_network(L("Enter the port", "Указать порт"), cx)),
        }
    }

    pub(super) fn vpn(
        &mut self,
        s: &EngineSettings,
        snap: &Snapshot,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let view = self.vpn.view.clone().unwrap_or_default();
        let (air, waiting) = (self.air_on(cx), self.model.read(cx).air_torrents());
        let now = Now::of(&view, s, snap, air, waiting);
        let mut page = div().flex().flex_col();
        if ui::searching() {
            if let Some(w) = now.way().filter(|_| now.how != How::Lost) {
                page = page.child(self.vpn_rules(w, s, snap, p, cx));
            }
        } else {
            page = page.child(self.vpn_top(&now, s, snap, p, window, cx));
            // While it is gone nothing can be tried through it. While none is on: what the next one carries, for
            // those who had one before.
            let last = view.last.is_some() && !view.ways.is_empty();
            if if now.ways.is_empty() { last } else { now.how != How::Lost } {
                page = page.child(self.vpn_choices(&now, p, cx));
            }
            page = page.children(self.vpn_week(p, window, cx));
        }

        let add = ui::button("set-vpn-add", Some("plus"), L("Add", "Добавить"), p)
            .on_click(cx.listener(|this, _, window, cx| this.lead_to(SettingsSection::Vpn, FILE_ROW, window, cx)));
        let mut list = ui::Group::new(L("Your VPNs", "Ваши VPN")).icon("radar").side(add);
        if now.ways.is_empty() && !view.ways.is_empty() {
            list = list.about(L("Choose your VPN. There is nothing to set up", "Выберите свой VPN. Настраивать ничего не нужно"));
        }
        let mut rows = Vec::new();
        // One that was removed is told of on top: there is nothing to press in a row of it.
        for (i, w) in view.ways.iter().filter(|w| w.state != WayState::Gone).enumerate() {
            rows.push(self.way_row(i, w, p, window, cx));
        }
        if rows.is_empty() {
            rows.push(if view.looked {
                ui::Row::new(FIRST_WAY, L("No VPN found", "VPN не нашёлся")).hint(L(
                    "Connect in the program of your VPN, and it will appear here by itself.",
                    "Подключитесь в\u{a0}программе вашего VPN, и\u{a0}он появится здесь сам",
                ))
            } else {
                ui::Row::new(FIRST_WAY, L("Looking…", "Ищем…"))
            });
        }
        page = page.child(list.rows(rows).build(p));

        let failed = |id: &str| self.vpn.error.as_ref().filter(|(at, _)| at == id).map(|(_, e)| engine_text(e));
        let (file_error, proxy_error) = (failed(""), failed(PROXY_ROW));
        let file = ui::Row::new(FILE_ROW, L("Add a WireGuard or AmneziaWG file", "Добавить файл WireGuard или AmneziaWG"))
            .lead(tile("file-plus", 38., p.raise_2, p.text))
            .hint(L(
                "Proton, Mullvad, Surfshark and AirVPN give a .conf file in your account. No other program is needed.",
                "Файл .conf скачивают в\u{a0}кабинете Proton, Mullvad, Surfshark, AirVPN. Другая программа не нужна",
            ))
            .error(file_error)
            .keywords("wireguard amnezia amneziawg awg wg conf config конфиг впн")
            .control(ui::button("set-vpn-file-go", None, L("Choose file…", "Выбрать файл…"), p).on_click(cx.listener(
                |this, _, _, cx| {
                    this.pick_path(false, cx, |this, path, cx| this.add_vpn_file(PathBuf::from(path), cx));
                },
            )));
        let state = self.field(Key::VpnProxy, None, "127.0.0.1:1080", window, cx);
        let focus = gpui_kit::Focusable::focus_handle(state.read(cx), cx);
        let typed = !state.read(cx).value().trim().is_empty();
        let proxy_box = ui::text_box(&state, focus.clone(), focus.is_focused(window), proxy_error.is_some(), Some(210.), p);
        let proxy = ui::Row::new(PROXY_ROW, L("Another proxy", "Другой прокси"))
            .lead(tile("plug", 38., p.raise_2, p.text))
            .hint(L(
                "If your program was not found: its SOCKS5 address and port.",
                "Если ваша программа не нашлась: её адрес и\u{a0}порт SOCKS5",
            ))
            .error(proxy_error)
            .keywords("socks socks5 proxy port hiddify v2rayn nekobox throne clash shadowsocks прокси впн")
            .focus_on_label(focus)
            .control(div().row(8.).child(proxy_box).child(
                ui::button_if("set-vpn-proxy-go", None, L("Use", "Использовать"), typed, p).when(typed, |b| {
                    b.on_click(cx.listener(|this, _, window, cx| this.add_vpn_proxy(window, cx)))
                }),
            ));
        page.child(
            ui::Group::new(L("Add a VPN", "Добавить VPN"))
                .icon("plus")
                .rows([file, proxy])
                .build(p),
        )
    }
}
