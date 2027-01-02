//! Where the add dialog stands (`Adding::gate`): over the main window, or in a small window of
//! its own (`views::add_window`) when a link is opened while BoltTorrent is in the tray (issue #58)
//! or the main window is not the one the user works in (issues #103 and #108).
//! It is settled as the dialog opens, and kept: a window does not jump from under the pointer when
//! the main one comes up beside it.

use gpui_kit::{App, Context, EventEmitter};

use crate::{
    model::{AppModel, source_of},
    views::mini,
};

/// The add dialog has a window of its own, and something came for it: it comes to the front.
pub struct RaiseGate;

#[cfg(test)]
thread_local! {
    /// What the notifications of a test said.
    pub static TOLD: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

impl EventEmitter<RaiseGate> for AppModel {}

impl AppModel {
    /// The main window is in the tray and need not come up for an add dialog.
    pub fn main_away(&self, cx: &App) -> bool {
        mini::main_in_tray(cx) && self.main_may_stay()
    }

    /// The add dialog can do without the main window. It cannot when that is locked (the password
    /// comes first), while it waits to be told how to look, and when there is a main server: what is opened goes
    /// to that one's dialog, which stands in the main window.
    fn main_may_stay(&self) -> bool {
        !self.win.locked && !self.dialogs.picking_look && self.prefs.look.is_some() && self.main.server.is_none()
    }

    /// Something comes to the add dialog: `fresh`, it opens for it. One left open in a window that
    /// went into the tray comes out of there.
    pub(crate) fn place_gate(&mut self, fresh: bool, cx: &mut Context<Self>) {
        let away = self.main_away(cx) || fresh && self.adding.outside;
        if fresh || away {
            self.adding.apart = away;
        }
        if self.adding.apart {
            cx.emit(RaiseGate);
        }
    }

    /// BoltTorrent was opened with these files and links. Unless the user is in the main window, it
    /// stays as it is, in the tray, minimised or behind others: the dialog has a window of its own,
    /// and what is added without asking is told in a notification. A dialog that is open in the main
    /// window already takes them, and comes up with it.
    pub fn opened_with(&mut self, items: &[String], cx: &mut Context<Self>) {
        let known = items.iter().any(|s| source_of(s).is_some());
        if let Some(server) = self.main.server.clone().filter(|_| known && !self.win.locked) {
            // Also while this computer's own dialog is open, which would take them: they come after it.
            let sources = items.iter().filter_map(|s| source_of(s)).collect();
            self.add_to_server(server, self.mode, sources, None, cx);
            return cx.defer(mini::show_main);
        }
        let stays = known && self.main_may_stay() && !mini::main_in_front(cx);
        let quiet = known && self.asks_nothing();
        self.adding.outside = stays;
        self.take_incoming(items, cx);
        self.adding.outside = false;
        let apart = known && !quiet && self.adding.gate.is_some() && self.adding.apart;
        if stays && quiet {
            // Nobody is to use the leave this link came with later.
            #[cfg(target_os = "linux")]
            mini::take_leave(cx);
        } else if !apart {
            cx.defer(mini::show_main);
        }
    }

    /// Says it in a notification of the system while there is no window to read it in. `outside`:
    /// it is about something that did not come through the main window, so that one has to be in
    /// front for the user to see it there.
    pub fn tell_unseen(&self, text: &str, outside: bool, cx: &App) {
        if !self.shown || outside && !mini::main_in_front(cx) {
            self.tell(text);
        }
    }

    /// Says it in a notification of the system.
    pub fn tell(&self, text: &str) {
        #[cfg(test)]
        TOLD.with_borrow_mut(|told| told.push(text.to_owned()));
        self.backend().alerts().tell(text.to_owned());
    }
}
