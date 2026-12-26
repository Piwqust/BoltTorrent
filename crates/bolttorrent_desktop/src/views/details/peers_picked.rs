//! Peers picked in either look's list (issue #92): a click picks one, Ctrl and Shift several, as in the list of
//! torrents; Ctrl+A all, the arrows go on, Ctrl+C copies their addresses, and the menu speaks of all of them.

use gpui_kit::{
    AnyElement, ClickEvent, ClipboardItem, Context, Div, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, MouseButton, MouseDownEvent, Stateful,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::{
    api::{Call, PeerDetail},
    i18n::{L, Lf, count},
    model::ToastTone,
    theme::Palette,
    views::{
        classic::{RemoveSelected, SelectAll},
        list::viewport::line_key,
    },
};

use super::{
    DetailsView,
    check_files::picked_line,
    peers::sorted,
};

/// An I2P peer has no IP address to ban.
pub(super) fn bannable(addr: &str) -> bool {
    !addr.ends_with(".b32.i2p")
}

impl DetailsView {
    /// The addresses of the peers in the order they are drawn in.
    fn peers_in_order(&self) -> Vec<String> {
        let (key, back) = self.extra.panel_peers_by.map_or((self.peer_sort, self.peer_back), |key| (key, false));
        let rows = self.peers.as_deref().unwrap_or_default();
        sorted(rows, key, back, self.peers_all).into_iter().map(|x| x.addr.clone()).collect()
    }

    /// The picked ones that are still in the list, in its order.
    pub(super) fn peers_picked(&self) -> Vec<String> {
        let mut of = self.peers_in_order();
        of.retain(|a| self.extra.peers.has(a));
        of
    }

    /// Lets go of the picked peers (Esc); false when there were none.
    pub(super) fn drop_picked_peers(&mut self, cx: &mut Context<Self>) -> bool {
        let had = self.extra.peers.drop_all();
        if had {
            cx.notify();
        }
        had
    }

    /// A peer's line: its ground and mark when it is picked, the click that picks it, and its menu.
    pub(super) fn peer_picks(
        &self,
        row: Stateful<Div>,
        x: &PeerDetail,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let on = self.extra.peers.has(&x.addr);
        let (addr, of_menu, hover) = (x.addr.clone(), x.clone(), p.raise);
        let row = if on { row } else { row.hover(move |s| s.bg(hover)) };
        picked_line(row, on, p)
            .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                let keys = e.modifiers();
                window.focus(&this.peers_focus, cx);
                let order = if keys.shift { this.peers_in_order() } else { Vec::new() };
                if !this.extra.peers.click(&addr, keys.secondary(cx), keys.shift, &order) {
                    this.extra.peers.only(addr.clone());
                }
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, _, cx| {
                    // Of one that is not picked, the menu is about that one.
                    if !this.extra.peers.has(&of_menu.addr) {
                        this.extra.peers.only(of_menu.addr.clone());
                    }
                    this.open_peer_menu(e.position, &of_menu, cx);
                }),
            )
    }

    /// The list of peers with its keys.
    pub(super) fn peers_keys(&self, list: Div, cx: &mut Context<Self>) -> AnyElement {
        list.track_focus(&self.peers_focus)
            .on_key_down(cx.listener(Self::peers_key))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.pick_all_peers(cx)))
            // Delete is about the torrent, whose list has not got the keys now.
            .on_action(|_: &RemoveSelected, _, _| {})
            .on_action(cx.listener(|this, _: &crate::app::CloseTop, _, cx| {
                if !this.close_peer_menu(cx) && !this.drop_picked_peers(cx) {
                    cx.propagate();
                }
            }))
            .into_any_element()
    }

    fn pick_all_peers(&mut self, cx: &mut Context<Self>) {
        let all = self.peers_in_order();
        self.extra.peers.all(all);
        cx.notify();
    }

    fn peers_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        // A button of a line has the keys then.
        if !self.peers_focus.is_focused(window) {
            return;
        }
        let k = &e.keystroke;
        let m = &k.modifiers;
        let none = self.extra.peers.lines.is_empty();
        match k.key.as_str() {
            "c" if m.secondary(cx) && !none => {
                let of = self.peers_picked();
                self.copy_peers(&of, cx);
            }
            "a" if m.secondary(cx) => self.pick_all_peers(cx),
            "up" | "down" if !(m.control || m.alt || m.platform) => {
                let order = self.peers_in_order();
                let Some(at) = self.extra.peers.step(k.key == "down", m.shift, &order) else { return };
                self.peer_lines.reveal(&self.scroll, at, 30., |i| line_key(&order[i]));
                cx.notify();
            }
            "f10" if m.shift && !none => {
                let (order, rows) = (self.peers_in_order(), self.peers.as_deref().unwrap_or_default());
                let Some(at) = order.iter().position(|a| self.extra.peers.has(a)) else { return };
                let Some(x) = rows.iter().find(|x| x.addr == order[at]).cloned() else { return };
                let under = self.peer_lines.under(&self.scroll, at, 30., |i| line_key(&order[i]));
                self.open_peer_menu(under, &x, cx);
            }
            "escape" if self.drop_picked_peers(cx) => {}
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The addresses, one on a line.
    pub(super) fn copy_peers(&mut self, of: &[String], cx: &mut Context<Self>) {
        let said = match of {
            [] => return,
            [addr] => Lf!("Copied {addr}", "Скопировано: {addr}"),
            _ => Lf!(
                "Copied {addresses}",
                "Скопировано: {addresses}",
                addresses = count(of.len() as u64, ["address", "addresses"], ["адрес", "адреса", "адресов"]),
            ),
        };
        cx.write_to_clipboard(ClipboardItem::new_string(of.join("\n")));
        self.model.update(cx, |m, cx| m.say(said, ToastTone::Info, cx));
        self.close_peer_menu(cx);
    }

    /// Bans one peer or several, and says where they are let in again.
    pub(super) fn ban_peers(&mut self, mut of: Vec<String>, cx: &mut Context<Self>) {
        of.retain(|a| bannable(a));
        let (what, ok) = match of.as_slice() {
            [] => return,
            [a] => (
                L("Couldn't ban the peer", "Не удалось заблокировать пира"),
                Lf!(
                    "Banned {a}. Unban it in Settings → Privacy.",
                    "{a} заблокирован. Снять блокировку — в настройках, «Приватность».",
                ),
            ),
            _ => (
                L("Couldn't ban the peers", "Не удалось заблокировать пиров"),
                Lf!(
                    "Banned {peers}. Unban them in Settings → Privacy.",
                    "Заблокировано: {peers}. Снять блокировку — в настройках, «Приватность».",
                    peers = count(of.len() as u64, ["peer", "peers"], ["пир", "пира", "пиров"]),
                ),
            ),
        };
        self.fire_then_toast(
            what,
            move |s| -> Call<()> {
                let calls: Vec<_> = of.iter().map(|a| s.ban_peer(a)).collect();
                Box::pin(async move {
                    for call in calls {
                        call.await?;
                    }
                    Ok(())
                })
            },
            ok,
            cx,
        );
    }
}
