//! I2P for Intake in Settings → Network (qBittorrent 5.3: Connection → I2P and the Advanced
//! I2P options): the switch, the SAM bridge, mixed mode, I2P PEX, the tunnels, and what the
//! SAM session is doing with our `.b32.i2p` address. The values come from `Backend::i2p` when
//! the section opens and go back with `set_i2p`; each save says `saved`, so the toast offers
//! «Отменить».

use std::collections::HashMap;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, AsyncApp, ClipboardItem, Context, Entity, Focusable as _, SharedString,
    StatefulInteractiveElement as _, Subscription, WeakEntity, Window,
};

use super::{SettingsView, Turns, carry, defaults, newest, tr, ui, help::Term};
use crate::{
    api::{I2pSettings, I2pView},
    i18n::L,
    theme::Palette,
};

/// The boxes of the I2P block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum I2pBox {
    Host,
    Port,
    InQty,
    OutQty,
    InLen,
    OutLen,
    InVar,
    OutVar,
}

/// What the block keeps between frames.
#[derive(Default)]
pub(super) struct I2pPage {
    view: Option<I2pView>,
    gen_: u64,
    boxes: HashMap<I2pBox, Entity<InputState>>,
    synced: HashMap<I2pBox, String>,
    errors: HashMap<I2pBox, String>,
    /// The title of each box's row: the toast names the box that was left.
    titles: HashMap<I2pBox, SharedString>,
    subs: Vec<Subscription>,
    pub(super) turns: Turns<I2pSettings>,
    /// The settings couldn't be read (the block would stay empty for good).
    failed: bool,
}

impl I2pPage {
    /// The section opens again: the boxes show the saved values again, without errors.
    pub(super) fn forget(&mut self) {
        self.synced.clear();
        self.errors.clear();
    }

    /// The settings and state as last read, if they were.
    pub(super) fn view(&self) -> Option<&I2pView> {
        self.view.as_ref()
    }

    /// The engine answered, one way or the other: the groups have the rows they will have.
    pub(super) fn settled(&self) -> bool {
        self.view.is_some() || self.failed
    }
}

fn box_value(b: I2pBox, s: &I2pSettings) -> String {
    match b {
        I2pBox::Host => s.sam_host.clone(),
        I2pBox::Port => s.sam_port.to_string(),
        I2pBox::InQty => s.inbound_quantity.to_string(),
        I2pBox::OutQty => s.outbound_quantity.to_string(),
        I2pBox::InLen => s.inbound_length.to_string(),
        I2pBox::OutLen => s.outbound_length.to_string(),
        I2pBox::InVar => s.inbound_length_variance.to_string(),
        I2pBox::OutVar => s.outbound_length_variance.to_string(),
    }
}

/// Puts `from`'s value of box `b` into `to` («Вернуть как было»).
fn copy_box(b: I2pBox, to: &mut I2pSettings, from: &I2pSettings) {
    match b {
        I2pBox::Host => to.sam_host = from.sam_host.clone(),
        I2pBox::Port => to.sam_port = from.sam_port,
        I2pBox::InQty => to.inbound_quantity = from.inbound_quantity,
        I2pBox::OutQty => to.outbound_quantity = from.outbound_quantity,
        I2pBox::InLen => to.inbound_length = from.inbound_length,
        I2pBox::OutLen => to.outbound_length = from.outbound_length,
        I2pBox::InVar => to.inbound_length_variance = from.inbound_length_variance,
        I2pBox::OutVar => to.outbound_length_variance = from.outbound_length_variance,
    }
}

/// A whole number from `lo` to `hi`, or the error in the reader's words.
fn number(t: &str, lo: i32, hi: i32) -> Result<i32, String> {
    match t.trim().replace('−', "-").parse::<i32>() {
        Ok(n) if (lo..=hi).contains(&n) => Ok(n),
        _ => Err(tr(
            format!("A whole number from {lo} to {hi}"),
            format!("Нужно целое число от {lo} до {hi}"),
            format!("Um número inteiro de {lo} a {hi}"),
        )),
    }
}

/// Checks a box's text and writes it into `s`.
fn apply_box(b: I2pBox, t: &str, s: &mut I2pSettings) -> Result<(), String> {
    use bolttorrent_core::i2p::{LENGTH, QUANTITY, VARIANCE};
    let t = t.trim();
    let q = || number(t, QUANTITY.0.into(), QUANTITY.1.into()).map(|n| n as u8);
    let l = || number(t, LENGTH.0.into(), LENGTH.1.into()).map(|n| n as u8);
    let v = || number(t, VARIANCE.0.into(), VARIANCE.1.into()).map(|n| n as i8);
    match b {
        I2pBox::Host => {
            if t.is_empty() || t.contains(char::is_whitespace) || t.contains(['/', '?', '#']) {
                return Err(L(
                    "An address or a computer name, like 127.0.0.1",
                    "Нужен адрес или имя компьютера, например 127.0.0.1",
                )
                .to_owned());
            }
            s.sam_host = t.to_owned();
        }
        I2pBox::Port => s.sam_port = number(t, 1, 65535)? as u16,
        I2pBox::InQty => s.inbound_quantity = q()?,
        I2pBox::OutQty => s.outbound_quantity = q()?,
        I2pBox::InLen => s.inbound_length = l()?,
        I2pBox::OutLen => s.outbound_length = l()?,
        I2pBox::InVar => s.inbound_length_variance = v()?,
        I2pBox::OutVar => s.outbound_length_variance = v()?,
    }
    Ok(())
}

/// An on/off field of the I2P settings.
type I2pFlag = fn(&mut I2pSettings) -> &mut bool;

impl SettingsView {
    /// Reads the I2P settings and state (when Network opens, and after a change).
    pub(super) fn load_i2p(&mut self, cx: &mut Context<Self>) {
        self.i2p.gen_ += 1;
        let gen_ = self.i2p.gen_;
        let call = self.model.read(cx).backend().i2p();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let got = call.await;
            let _ = this.update(cx, |this, cx| {
                if this.i2p.gen_ == gen_ {
                    match got {
                        Ok(v) => {
                            this.i2p.view = Some(v);
                            this.i2p.failed = false;
                        }
                        Err(_) => this.i2p.failed = this.i2p.view.is_none(),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Saves the I2P settings with one change; «Отменить» puts the fields that changed back.
    pub(super) fn save_i2p(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut I2pSettings)) {
        let Some(view) = &self.i2p.view else { return };
        let old = view.settings.clone();
        let mut next = old.clone();
        edit(&mut next);
        if next == old {
            return;
        }
        if let Some(v) = self.i2p.view.as_mut() {
            v.settings = next.clone();
        }
        // One save at a time (each may restart the session), and a reading on its way would
        // show the old value. While Network is open its state is read again every few seconds
        // (`poll_status`): the SAM session comes up a while after the restart.
        self.i2p.gen_ += 1;
        if let Some(job) = self.i2p.turns.ask(next.clone(), newest) {
            self.send_i2p(job, cx);
        }
        self.i2p_saved(old, next);
        cx.notify();
    }

    /// The I2P settings were saved over `old`: «Отменить» puts back what changed (apart from
    /// `save_i2p`, which is generic).
    fn i2p_saved(&mut self, old: I2pSettings, new: I2pSettings) {
        let a = self.announce_later(Box::new(move |this: &mut Self, cx: &mut Context<Self>| {
            this.save_i2p(cx, move |s| *s = carry(s, &new, &old))
        }));
        self.i2p.turns.announce(a);
    }

    fn send_i2p(&mut self, next: I2pSettings, cx: &mut Context<Self>) {
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().set_i2p(next);
            m.act(
                L(
                    "Couldn't save the I2P settings",
                    "Не удалось сохранить настройки I2P",
                ),
                call,
                cx,
            )
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let ok = task.await.is_some();
            let _ = this.update(cx, |this, cx| {
                let (next, said) = this.i2p.turns.done(ok);
                this.say(said, cx);
                match next {
                    Some(next) => this.send_i2p(next, cx),
                    None => this.load_i2p(cx),
                }
            });
        })
        .detach();
    }

    fn i2p_box(
        &mut self,
        b: I2pBox,
        value: String,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if !self.i2p.boxes.contains_key(&b) {
            let placeholder = placeholder.to_owned();
            let state = cx.new(|cx| InputState::new(window, cx));
            state.update(cx, |s, cx| s.set_placeholder(placeholder, window, cx));
            self.i2p.subs.push(cx.subscribe_in(
                &state,
                window,
                move |this, _, ev: &InputEvent, _, cx| match ev {
                    InputEvent::Blur | InputEvent::PressEnter { .. } => {
                        // The toast names this box's row; the row pressed to leave it keeps
                        // its name for its own change.
                        let pressed = ui::take_touched();
                        if let Some(t) = this.i2p.titles.get(&b).cloned() {
                            ui::touch(t);
                        }
                        this.commit_i2p(b, cx);
                        ui::untouch();
                        if let Some(t) = pressed {
                            ui::touch(t);
                        }
                    }
                    InputEvent::Change => {
                        if this.i2p.errors.contains_key(&b) {
                            let t = this.i2p_text(b, cx);
                            if apply_box(b, &t, &mut I2pSettings::default()).is_ok() {
                                this.i2p.errors.remove(&b);
                            }
                        }
                        cx.notify();
                    }
                    InputEvent::Focus => {}
                },
            ));
            self.i2p.boxes.insert(b, state);
        }
        let state = self.i2p.boxes[&b].clone();
        let focused = state.read(cx).focus_handle(cx).is_focused(window);
        if !focused && self.i2p.synced.get(&b) != Some(&value) {
            state.update(cx, |s, cx| s.set_value(value.clone(), window, cx));
            self.i2p.synced.insert(b, value);
            self.i2p.errors.remove(&b);
        }
        state
    }

    fn i2p_text(&self, b: I2pBox, cx: &Context<Self>) -> String {
        self.i2p
            .boxes
            .get(&b)
            .map(|s| s.read(cx).value().to_string())
            .unwrap_or_default()
    }

    fn commit_i2p(&mut self, b: I2pBox, cx: &mut Context<Self>) {
        let Some(view) = &self.i2p.view else { return };
        let t = self.i2p_text(b, cx);
        let mut next = view.settings.clone();
        match apply_box(b, &t, &mut next) {
            Err(e) => {
                self.i2p.errors.insert(b, e);
                cx.notify();
            }
            Ok(()) => {
                self.i2p.errors.remove(&b);
                self.save_i2p(cx, move |s| *s = next);
            }
        }
    }

    /// A switch of the I2P settings, with its changed mark against the real default.
    #[allow(clippy::too_many_arguments)]
    fn i2p_switch(
        &mut self,
        id: &'static str,
        flag: I2pFlag,
        s: &I2pSettings,
        title: &str,
        hint: &str,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let on = *flag(&mut s.clone());
        let default = *flag(&mut defaults::engine().i2p.clone());
        ui::switch_row(id, on, title.to_owned(), p, window, cx)
            .hint(hint.to_owned())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.save_i2p(cx, |s| {
                    let f = flag(s);
                    *f = !*f;
                })
            }))
            .changed(
                on != default,
                cx.listener(move |this, _, _, cx| this.save_i2p(cx, move |s| *flag(s) = default)),
            )
    }

    /// A box of the I2P settings as a row (`text`: a line of text, else a number), with its
    /// changed mark against the real default; `parent`: dimmed and inert under a switch that is
    /// off.
    #[allow(clippy::too_many_arguments)]
    fn i2p_field(
        &mut self,
        b: I2pBox,
        title: &str,
        hint: &str,
        placeholder: &str,
        text: bool,
        parent: Option<bool>,
        s: &I2pSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let state = self.i2p_box(b, box_value(b, s), placeholder, window, cx);
        let focus = state.read(cx).focus_handle(cx);
        let focused = focus.is_focused(window);
        let error = self.i2p.errors.get(&b).cloned();
        let title: SharedString = title.to_owned().into();
        self.i2p.titles.insert(b, title.clone());
        let inert = parent == Some(false);
        let control = if text {
            ui::text_box_inert(
                &state,
                focus.clone(),
                focused,
                error.is_some(),
                Some(180.),
                inert,
                p,
            )
        } else {
            ui::num_box(
                &state,
                focus.clone(),
                focused,
                error.is_some(),
                "",
                inert,
                p,
            )
        };
        let d = defaults::engine().i2p.clone();
        let changed = box_value(b, s) != box_value(b, &d);
        let row = ui::Row::new(SharedString::from(format!("set-i2p-{b:?}")), title)
            .hint(hint.to_owned())
            .error(error)
            .focus_on_label(focus)
            .control(control)
            .changed(
                changed,
                cx.listener(move |this, _, _, cx| {
                    let d = d.clone();
                    this.save_i2p(cx, move |s| copy_box(b, s, &d))
                }),
            );
        match parent {
            Some(on) => row.sub(on),
            None => row,
        }
    }

    /// Network: I2P and its tunnels (two groups of the regular network).
    pub(super) fn i2p_groups(
        &mut self,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<ui::Group> {
        let air = self.air_on(cx);
        let Some(view) = self.i2p.view.clone() else {
            let row = if self.i2p.failed {
                self.retry_row(
                    "set-i2p-retry",
                    L(
                        "Couldn't read the I2P settings",
                        "Не удалось прочитать настройки I2P",
                    ),
                    p,
                    cx,
                    |this, cx| this.load_i2p(cx),
                )
            } else {
                Self::loading_row("set-i2p-loading")
            };
            return vec![ui::Group::new("I2P").intake(air).row(row)];
        };
        let (s, st) = (&view.settings, &view.state);
        let on = s.enabled;

        let enable = self
            .i2p_switch(
                "set-i2p-on",
                |s| &mut s.enabled,
                s,
                L("Peers on I2P (experimental)", "Пиры в\u{a0}сети I2P (экспериментально)"),
                L(
                    "Downloads also look for peers on the anonymous I2P network. Needs an I2P router: i2pd, or Java I2P with SAM on.",
                    "Загрузки ищут пиров ещё и в\u{a0}анонимной сети I2P. Нужен маршрутизатор I2P: i2pd или Java I2P с\u{a0}включённым SAM.",
                ),
                p,
                window,
                cx,
            )
            .keywords("i2p sam anonymous network анонимная сеть")
            .help(Term::I2p);

        let mut status = ui::Row::new("set-i2p-state", L("I2P router", "Маршрутизатор I2P"))
            .keywords("b32 address sam адрес")
            .sub(on);
        let keep = L(
            "Your I2P address stays the same: its key is kept in the data folder.",
            "Ваш адрес I2P не меняется: его ключ хранится в\u{a0}папке данных",
        );
        status = if !on {
            status.hint(format!("{} {keep}", L("Off.", "Выключено.")))
        } else if st.connected {
            let addr = st.b32.clone().unwrap_or_default();
            let ver = st.version.clone().unwrap_or_else(|| "3".to_owned());
            status.hint(tr(
                format!("Connected (SAM {ver}). Your address: {addr}. It stays the same: its key is kept in the data folder."),
                format!("Подключено (SAM {ver}). Ваш адрес: {addr}. Он не меняется: ключ хранится в папке данных."),
                format!("Conectado (SAM {ver}). Seu endereço: {addr}. Ele permanece o mesmo: a chave fica salva na pasta de dados."),
            ))
        } else if let Some(e) = &st.error {
            status.hint(keep).warn(Some(tr(
                format!("Not connected: {e}. Check that the I2P router runs and SAM is on."),
                format!("Нет связи: {e}. Проверьте, что маршрутизатор I2P запущен и SAM включён."),
                format!("Não conectado: {e}. Verifique se o roteador I2P está em execução e o SAM está ativado."),
            )))
        } else {
            status.hint(format!(
                "{} {keep}",
                L(
                    "Connecting to the router…",
                    "Подключаемся к маршрутизатору…"
                )
            ))
        };
        if on
            && st.connected
            && let Some(addr) = st.b32.clone()
        {
            status = status.control(
                ui::button(
                    "set-i2p-copy",
                    Some("copy"),
                    L("Copy address", "Копировать адрес"),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(addr.clone()));
                    let said = tr(
                        format!("Copied {addr}"),
                        format!("Скопировано: {addr}"),
                        format!("Copiado: {addr}"),
                    );
                    this.model.update(cx, |m, cx| {
                        m.toast(said, crate::model::ToastTone::Info, None, None, cx)
                    });
                })),
            );
        }

        let host = self
            .i2p_field(
                I2pBox::Host,
                L("Router address (SAM)", "Адрес маршрутизатора (SAM)"),
                L(
                    "The computer with the I2P router; usually this one, 127.0.0.1.",
                    "Компьютер с\u{a0}маршрутизатором I2P; обычно этот же, 127.0.0.1",
                ),
                "127.0.0.1",
                true,
                Some(on),
                s,
                p,
                window,
                cx,
            )
            .help(Term::Sam);
        let port = self.i2p_field(
            I2pBox::Port,
            L("Router port (SAM)", "Порт маршрутизатора (SAM)"),
            L("7656 in i2pd and Java I2P.", "В\u{a0}i2pd и Java I2P\u{a0}— 7656"),
            "7656",
            false,
            Some(on),
            s,
            p,
            window,
            cx,
        );
        let mixed = self
            .i2p_switch(
                "set-i2p-mixed",
                |s| &mut s.mixed_mode,
                s,
                L("I2P and ordinary peers together", "I2P и обычные пиры вместе"),
                L(
                    "I2P and ordinary peers for every download. Off: a download whose trackers are all .i2p uses only I2P, the others never use it.",
                    "I2P и обычные пиры для всех загрузок. Если выключить, загрузка только с\u{a0}трекерами .i2p идёт лишь через I2P, остальные его не используют",
                ),
                p,
                window,
                cx,
            )
            .help(Term::I2pMixed)
            .sub(on);
        let pex = self
            .i2p_switch(
                "set-i2p-pex",
                |s| &mut s.pex,
                s,
                L("I2P peer exchange", "Обмен пирами в\u{a0}I2P"),
                L(
                    "Learn of I2P peers from the I2P peers you are connected to.",
                    "Узнавать о\u{a0}пирах I2P от подключённых пиров I2P",
                ),
                p,
                window,
                cx,
            )
            .sub(on)
            .keywords("pex")
            .help(Term::Pex);
        let main = ui::Group::new("I2P")
            .intake(air)
            .icon("ghost")
            .about(L(
                "A hidden network for more privacy. Needs an I2P router of its own",
                "Скрытая сеть для большей приватности. Нужен отдельный маршрутизатор I2P",
            ))
            .row(enable)
            .rows([status, host, port, mixed, pex]);

        let quantity_hint = L(
            "From 1 to 16. More tunnels are steadier and take more traffic.",
            "От 1 до 16. Больше туннелей\u{a0}— стабильнее, но больше трафика",
        );
        let length_hint = L(
            "Hops, from 0 to 7. Longer is more anonymous and slower.",
            "Узлов, от 0 до 7. Длиннее\u{a0}— анонимнее, но медленнее",
        );
        let variance_hint = L(
            "From −7 to 7: up to that many hops are added to the length at random (taken away when negative).",
            "От −7 до 7: к\u{a0}длине случайно добавляется до стольких узлов (при минусе\u{a0}— убирается)",
        );
        let rows = [
            (
                I2pBox::InQty,
                L("Inbound tunnels", "Входящих туннелей"),
                quantity_hint,
                "3",
            ),
            (
                I2pBox::OutQty,
                L("Outbound tunnels", "Исходящих туннелей"),
                quantity_hint,
                "3",
            ),
            (
                I2pBox::InLen,
                L("Inbound tunnel length", "Длина входящих туннелей"),
                length_hint,
                "3",
            ),
            (
                I2pBox::OutLen,
                L("Outbound tunnel length", "Длина исходящих туннелей"),
                length_hint,
                "3",
            ),
            (
                I2pBox::InVar,
                L("Inbound length variance", "Разброс длины входящих"),
                variance_hint,
                "0",
            ),
            (
                I2pBox::OutVar,
                L("Outbound length variance", "Разброс длины исходящих"),
                variance_hint,
                "0",
            ),
        ];
        let mut tunnels = ui::Group::new(L("I2P tunnels", "Туннели I2P"))
            .intake(air)
            .icon("git-branch")
            .about(L(
                "Privacy against speed inside I2P. Usually left alone",
                "Приватность против скорости внутри I2P. Обычно не трогают",
            ));
        for (b, title, hint, placeholder) in rows {
            let row = self.i2p_field(b, title, hint, placeholder, false, None, s, p, window, cx);
            tunnels = tunnels.rows([row.keywords("i2p tunnel hops туннель узлы").help(Term::Tunnels)]);
        }

        vec![main, tunnels]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_check_what_is_typed() {
        let mut s = I2pSettings::default();
        apply_box(I2pBox::Port, " 7657 ", &mut s).unwrap();
        assert_eq!(s.sam_port, 7657);
        assert!(apply_box(I2pBox::Port, "0", &mut s).is_err());
        assert!(apply_box(I2pBox::Host, "", &mut s).is_err());
        assert!(apply_box(I2pBox::Host, "http://x/", &mut s).is_err());
        apply_box(I2pBox::Host, "router.lan", &mut s).unwrap();
        assert!(apply_box(I2pBox::InQty, "0", &mut s).is_err());
        apply_box(I2pBox::OutQty, "16", &mut s).unwrap();
        assert!(apply_box(I2pBox::InLen, "8", &mut s).is_err());
        apply_box(I2pBox::OutLen, "0", &mut s).unwrap();
        apply_box(I2pBox::InVar, "−3", &mut s).unwrap();
        assert_eq!(s.inbound_length_variance, -3);
        assert!(apply_box(I2pBox::OutVar, "8", &mut s).is_err());
        s.validate().unwrap();
        let d = I2pSettings::default();
        copy_box(I2pBox::InVar, &mut s, &d);
        assert_eq!(s.inbound_length_variance, d.inbound_length_variance);
        assert_eq!(s.outbound_quantity, 16, "the other boxes keep their values");
    }
}
