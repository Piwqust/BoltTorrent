//! What the add dialog is about: the torrent it shows, those that wait behind it, and what was added.
//! Where it stands is in `model_gate.rs`.

use super::*;

/// The add dialog and what waits for it.
pub struct Adding {
    pub gate: Option<Gate>,
    /// It has a window of its own (`model_gate.rs`).
    pub apart: bool,
    /// What is being taken right now came from outside, and the main window stays where it is
    /// (`AppModel::opened_with`).
    pub outside: bool,
    /// Dropped or passed files waiting for the add dialog, one after another, with the network
    /// each was meant for.
    pub inbox: Vec<(Kind, Source)>,
    /// Which of the things added together the add dialog shows ("2 of 20"), from 1.
    pub at: usize,
    /// Links whose files are looked for without the dialog: added without it (`quick::add_now`), or let go of
    /// by it (`one::start_early`).
    pub sought: Vec<Source>,
    /// Torrents the engine was asked to add and has not answered about (`under_way.rs`).
    pub under_way: Vec<super::under_way::UnderWay>,
    pub(super) last_way: u64,
    /// When the list was last made anew for them, and the next time while it waits (`redraw_soon`).
    pub(super) ways_drawn: Option<std::time::Instant>,
    pub(super) ways_wait: Option<Task<()>>,
    /// «Повторить» after a refusal: what the dialog that opens now gets back (`gate::kept`).
    pub again: Option<crate::views::dialogs::gate::Kept>,
    /// Links added in this run and the torrents they gave (`views::have`).
    pub added_links: HashMap<String, String>,
    /// What a search plugin fetched and the link it was offered under.
    pub fetched_links: HashMap<String, String>,
}

impl Default for Adding {
    fn default() -> Adding {
        Adding {
            gate: None,
            apart: false,
            outside: false,
            inbox: Vec::new(),
            at: 1,
            sought: Vec::new(),
            under_way: Vec::new(),
            last_way: 0,
            ways_drawn: None,
            ways_wait: None,
            again: None,
            added_links: HashMap::new(),
            fetched_links: HashMap::new(),
        }
    }
}

impl Adding {
    /// The add dialog lies over the main window.
    pub fn here(&self) -> bool {
        self.gate.is_some() && !self.apart
    }

    /// The torrents the add dialog is about: a download and the ones that came with it or after
    /// it, or one for Air.
    pub fn sources(&self) -> impl Iterator<Item = &Source> {
        let downloads = self.gate.as_ref().is_some_and(|g| g.kind == Kind::Intake);
        let first = self.gate.as_ref().and_then(|g| g.source.as_ref());
        let rest = self.inbox.iter().filter(move |(k, _)| downloads && *k == Kind::Intake);
        first.into_iter().chain(rest.map(|(_, s)| s))
    }
}

impl AppModel {
    /// Dropped paths, pasted text or command-line items for the add dialog. Under the lock
    /// they wait for the password.
    pub fn take_incoming(&mut self, items: &[String], cx: &mut Context<Self>) {
        if self.win.locked {
            use crate::views::session_ctl::{Held, hold};
            if !items.is_empty() {
                hold(self, Held::Items(items.to_vec()), cx);
            }
            return;
        }
        let sources: Vec<Source> = items.iter().filter_map(|s| source_of(s)).collect();
        if sources.is_empty() {
            if !items.is_empty() {
                self.toast(
                    L(
                        "Drop a .torrent file or a magnet link",
                        "Перетащите .torrent-файл или magnet-ссылку",
                    ),
                    ToastTone::Info,
                    None,
                    None,
                    cx,
                );
            }
            return;
        }
        self.receive_as(self.incoming_kind(), sources, cx);
    }

    /// What comes while the dialog is open joins what is in it.
    fn incoming_kind(&self) -> Kind {
        self.adding.gate.as_ref().map_or(self.mode, |g| g.kind)
    }

    /// What comes in now goes straight to the list: there is nothing to ask.
    pub(crate) fn asks_nothing(&self) -> bool {
        self.skips_dialog(self.open_kind(self.incoming_kind()))
    }

    /// "Show the add dialog" is off, and none waits for a torrent.
    fn skips_dialog(&self, kind: Kind) -> bool {
        // The dialog opened by hand asks for a torrent: this is it.
        let asked = self.adding.gate.as_ref().is_some_and(|g| g.source.is_none());
        !asked && crate::views::dialogs::quick::skips_dialog(self, kind)
    }

    /// Files or links to add to the open tab's network.
    pub fn receive(&mut self, sources: Vec<Source>, cx: &mut Context<Self>) {
        self.receive_as(self.mode, sources, cx);
    }

    /// `receive` for a network chosen otherwise (the half of the window they were dropped on).
    pub fn receive_as(&mut self, kind: Kind, sources: Vec<Source>, cx: &mut Context<Self>) {
        let kind = self.open_kind(kind);
        if self.goes_to_server(kind, &sources, cx) {
            return;
        }
        if self.skips_dialog(kind) {
            // Straight to the list with the defaults.
            crate::views::dialogs::quick::add_now(self, sources, cx);
            return;
        }
        self.ask_about(kind, sources, cx);
    }

    /// The add dialog about these, whatever the settings say of showing it. Downloads are a list
    /// in one dialog; what goes into Air is asked about one after another, for each has a folder
    /// of its own to show.
    pub fn ask_about(&mut self, kind: Kind, sources: Vec<Source>, cx: &mut Context<Self>) {
        let kind = self.open_kind(kind);
        if self.goes_to_server(kind, &sources, cx) {
            return;
        }
        let fresh = self.adding.gate.is_none();
        self.place_gate(fresh, cx);
        if fresh {
            self.uncover_gate();
            self.check_add_folder(cx);
        }
        for source in sources {
            // Opened twice (a double click on the same file): once in the dialog is enough.
            // The dialog would not notice that the next one, equal to the last, is another.
            let next = Gate {
                kind,
                source: Some(source.clone()),
            };
            if self.adding.gate.as_ref() == Some(&next) || self.adding.inbox.contains(&(kind, source.clone())) {
                continue;
            }
            match &mut self.adding.gate {
                Some(g) if g.source.is_none() => *g = next,
                Some(_) => self.adding.inbox.push((kind, source)),
                None => {
                    self.adding.at = 1;
                    self.adding.gate = Some(next);
                }
            }
        }
        cx.notify();
    }

    /// These torrents of the add dialog are dealt with: the rest stays in it (what came while they
    /// were being added too), and with none left it goes. For Air the next one's turn comes.
    pub fn leave_gate(&mut self, done: &[Source], cx: &mut Context<Self>) {
        self.adding.inbox.retain(|(k, s)| *k != Kind::Intake || !done.contains(s));
        let Some(gate) = self.adding.gate.as_mut() else {
            return;
        };
        if gate.kind != Kind::Intake {
            if gate.source.as_ref().is_some_and(|s| done.contains(s)) {
                self.open_gate(None, cx);
            }
            return;
        }
        if gate.source.as_ref().is_some_and(|s| done.contains(s)) {
            let next = self.adding.inbox.iter().position(|(k, _)| *k == Kind::Intake);
            match next {
                Some(i) => gate.source = Some(self.adding.inbox.remove(i).1),
                None => return self.open_gate(None, cx),
            }
        }
        cx.notify();
    }

    /// The files of a link came, or never will.
    pub fn sought_no_more(&mut self, source: &Source) {
        if let Some(i) = self.adding.sought.iter().position(|s| s == source) {
            self.adding.sought.remove(i);
        }
    }

    /// The dialog goes back to its first page: the link in it was wrong.
    pub fn ask_again(&mut self, cx: &mut Context<Self>) {
        if let Some(gate) = &mut self.adding.gate {
            gate.source = None;
            cx.notify();
        }
    }

    /// Closes the add dialog and forgets what waits behind it.
    pub fn cancel_all_gates(&mut self, cx: &mut Context<Self>) {
        self.adding.inbox.clear();
        self.open_gate(None, cx);
    }

    /// Opens or closes the add dialog. The downloads in it go with it; what waits for its turn
    /// behind it (Air's come one by one) opens then.
    pub fn open_gate(&mut self, gate: Option<Gate>, cx: &mut Context<Self>) {
        if let Some(g) = &gate {
            let source: Vec<Source> = g.source.iter().cloned().collect();
            if self.goes_to_server(g.kind, &source, cx) {
                return;
            }
        }
        if self.adding.apart
            && self.adding.gate.is_some()
            && let Some(g) = &gate
        {
            // At work in a window of its own: what is asked for in this one joins it there.
            return match g.source.clone() {
                Some(source) => self.ask_about(g.kind, vec![source], cx),
                None => self.place_gate(false, cx),
            };
        }
        let fresh = gate.is_some() || self.adding.gate.is_none();
        if self.adding.gate.as_ref().is_some_and(|g| g.kind == Kind::Intake) {
            self.adding.inbox.retain(|(k, _)| *k != Kind::Intake);
        }
        self.adding.gate = match gate {
            None if !self.adding.inbox.is_empty() => {
                let (kind, source) = self.adding.inbox.remove(0);
                self.adding.at += 1;
                Some(Gate {
                    kind,
                    source: Some(source),
                })
            }
            g => {
                self.adding.at = 1;
                g.map(|g| Gate {
                    kind: self.open_kind(g.kind),
                    ..g
                })
            }
        };
        if self.adding.gate.is_some() {
            if fresh {
                self.place_gate(true, cx);
            }
            self.uncover_gate();
            self.check_add_folder(cx);
        } else {
            self.take_unsent(cx);
        }
        cx.notify();
    }

    /// The add dialog comes: what is drawn over it (`AppView`) goes. Under one of these it would be
    /// a darker window that has the keys, where Enter starts a download nobody sees. What is asked
    /// from the dialog itself («Освободить место») comes after it, and stays over it.
    fn uncover_gate(&mut self) {
        if self.adding.apart {
            return;
        }
        self.dialogs.space_open = false;
        self.dialogs.month_picture = None;
        self.dialogs.achievements_open = false;
        self.dialogs.achievements_focus = None;
        self.dialogs.palette_open = false;
        self.dialogs.keys_open = false;
    }

    /// Something stands over the add dialog and has the keys: what it was asked from there, or a
    /// question, which waits for its answer over everything.
    pub fn gate_covered(&self) -> bool {
        self.win.confirm.is_some()
            || self.dialogs.palette_open
            || self.dialogs.achievements_open
            || self.dialogs.month_picture.is_some()
            || self.dialogs.space_open
    }

    /// A torrent handed to BoltTorrent was added without the dialog (`dialogs::quick`): it takes
    /// the selection from the one only remembered from the last run, not from the user's own.
    pub fn show_added(&mut self, hash: String, cx: &mut Context<Self>) {
        if self.resume.remembered.take().is_some() && self.mode == Kind::Intake {
            self.select(Some(hash), cx);
        }
    }
}

/// A dropped path, pasted text or command-line item as something to add.
pub fn source_of(item: &str) -> Option<Source> {
    if let Some(read) = crate::views::dialogs::links::copied(item) {
        return read.ok();
    }
    let mended = bolttorrent_core::mended_magnet(item.trim());
    let s = &*mended;
    let lower = s.to_lowercase();
    if lower.starts_with("magnet:?") {
        return Some(Source::Magnet(s.to_owned()));
    }
    if (lower.starts_with("http://") || lower.starts_with("https://"))
        && !s.contains(char::is_whitespace)
    {
        return Some(crate::views::dialogs::gate::web_source(s));
    }
    if lower.ends_with(".torrent") {
        return Some(Source::File(s.to_owned()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_and_files_become_sources() {
        assert_eq!(
            source_of(" magnet:?xt=urn:btih:abc "),
            Some(Source::Magnet("magnet:?xt=urn:btih:abc".into()))
        );
        assert_eq!(
            source_of("magnet:%3Fxt=urn:btih:abc"),
            Some(Source::Magnet("magnet:?xt=urn:btih:abc".into()))
        );
        assert_eq!(
            source_of("https://example.org/a.torrent"),
            Some(Source::Url("https://example.org/a.torrent".into()))
        );
        assert_eq!(
            source_of("C:\\x\\Ubuntu.TORRENT"),
            Some(Source::File("C:\\x\\Ubuntu.TORRENT".into()))
        );
        assert_eq!(source_of("hello"), None);
    }
}
