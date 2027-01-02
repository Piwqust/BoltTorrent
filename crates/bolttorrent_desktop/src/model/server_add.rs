//! What goes to a qBittorrent on another computer (`views::remote`), and the main server (issue #224): the
//! window opens on it, and what a person adds goes there. `goes_to_server` is the one place where that is
//! settled: everything that is added by hand, dropped, pasted or opened from the system comes through it. This computer's
//! own add dialog (`Adding::gate`) never holds what is meant for a server, nor the other way round.

use super::*;
use crate::api::RemoteServer;

/// The dialog «Add to the server» is open.
#[derive(Clone, Debug, PartialEq)]
pub struct ServerAdd {
    pub server: RemoteServer,
    /// Links and .torrent files; empty while it asks for some.
    pub items: Vec<Source>,
    /// What these were for when they came: where they go should the person choose this computer after all.
    pub kind: Kind,
    /// The category it begins with.
    pub category: Option<String>,
}

#[derive(Default)]
pub struct MainServer {
    pub server: Option<RemoteServer>,
    /// What is meant for it and not sent: its dialog had to go (the lock, a sign-in), or cannot open yet.
    pub unsent: Vec<(Kind, Source)>,
    /// Its page comes once the window is unlocked.
    pub after_lock: bool,
    /// A dialog of a server that made way for this computer's own: it comes back after that one.
    pub after: Option<ServerAdd>,
    /// Its page shows the form with the address and the password, once.
    pub form: bool,
    /// How many times something was sent to a server: its page asks for the list at once.
    pub sent: u64,
    /// What is being added now was chosen to go to this computer.
    pub(super) here: bool,
}

/// What ends the name of a file that is no torrent: a server takes only links to torrents.
const PLAIN: [&str; 44] = [
    "7z", "aac", "apk", "avi", "bin", "bz2", "cbr", "cbz", "deb", "dmg", "docx", "epub", "exe", "flac", "flv", "gz", "img", "iso",
    "jar", "jpg", "m4a", "m4v", "mkv", "mov", "mp3", "mp4", "mpg", "msi", "msix", "ogg", "opus", "pdf", "pkg", "png", "rar", "rpm",
    "tar", "tgz", "wav", "webm", "wmv", "xz", "zip", "zst",
];

/// A link to a plain file (issue #46): this computer downloads those, a qBittorrent cannot.
pub fn plain_file(s: &Source) -> bool {
    let Source::Url(link) = s else { return false };
    let path = link.split(['?', '#']).next().unwrap_or_default();
    let Some((_, path)) = path.split_once("://").and_then(|(_, rest)| rest.split_once('/')) else {
        return false;
    };
    let name = path.rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.').is_some_and(|(_, e)| PLAIN.contains(&e.to_ascii_lowercase().as_str()))
}

impl AppModel {
    /// The saved servers changed, or may have: whether there are any, and the main one.
    pub fn look_at_servers(&mut self, cx: &mut Context<Self>) {
        let far = self.backend.remote();
        let (saved, main) = (!far.servers().0.is_empty(), far.main());
        if self.remote_saved == saved && self.main.server == main {
            return;
        }
        (self.remote_saved, self.main.server) = (saved, main);
        if self.main.server.is_none() && !self.main.unsent.is_empty() && !self.win.locked {
            // There is nobody to send them to any more: this computer's dialog asks about them.
            for (kind, source) in std::mem::take(&mut self.main.unsent) {
                self.ask_about(kind, vec![source], cx);
            }
        }
        cx.notify();
    }

    /// Makes a saved server the main one, or none.
    pub fn set_main_server(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if let Err(f) = self.backend.remote().set_main(id) {
            self.say(crate::views::remote::fault_text(&f), ToastTone::Error, cx);
        }
        self.look_at_servers(cx);
    }

    /// Whether these go to the main server: then its dialog has them, and the caller is done. Not
    /// what joins this computer's own dialog, which is open because the person chose so.
    pub(crate) fn goes_to_server(&mut self, kind: Kind, sources: &[Source], cx: &mut Context<Self>) -> bool {
        if self.main.here || self.adding.gate.is_some() {
            return false;
        }
        let Some(server) = self.main.server.clone() else {
            return false;
        };
        self.add_to_server(server, kind, sources.to_vec(), None, cx);
        true
    }

    /// The dialog of a server with these; they join what is in it. Under the lock they wait.
    pub fn add_to_server(
        &mut self,
        server: RemoteServer,
        kind: Kind,
        sources: Vec<Source>,
        category: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let main = self.main.server.as_ref().is_some_and(|m| m.id == server.id);
        // Another server's dialog is open, or this computer's: they come after it.
        let other = self.dialogs.server_add.as_ref().is_some_and(|a| a.server.id != server.id);
        if main && (self.win.locked || other || self.adding.gate.is_some()) {
            let told = self.adding.gate.is_some() && !self.win.locked && !sources.is_empty();
            self.keep_unsent(kind, sources);
            if told {
                let text = Lf!(
                    "Kept for “{server}”: its dialog opens after this one",
                    "Отложено для «{server}»: его окно откроется после этого",
                    server = server.name,
                );
                self.say(text, ToastTone::Info, cx);
            }
            return cx.notify();
        }
        if other {
            // Never into the dialog of another server: the main one's comes back after this.
            self.put_by_server_add();
        }
        let waited = if main { std::mem::take(&mut self.main.unsent) } else { Vec::new() };
        let kind = waited.first().map_or(kind, |w| w.0);
        // The box of the links has one in a line: a name with spaces in a magnet is written as the web does.
        let sources = sources.into_iter().map(|s| match s {
            Source::Magnet(m) if m.contains(char::is_whitespace) => {
                Source::Magnet(m.split_whitespace().collect::<Vec<_>>().join("%20"))
            }
            s => s,
        });
        let fresh = self.dialogs.server_add.is_none();
        let add = self.dialogs.server_add.get_or_insert_with(|| ServerAdd {
            server,
            items: Vec::new(),
            kind,
            category,
        });
        for s in waited.into_iter().map(|w| w.1).chain(sources) {
            if !add.items.contains(&s) {
                add.items.push(s);
            }
        }
        if fresh {
            // What lies over it would take its keys.
            self.dialogs.space_open = false;
            self.dialogs.month_picture = None;
            self.dialogs.achievements_open = false;
            self.dialogs.palette_open = false;
            self.dialogs.keys_open = false;
        }
        cx.notify();
    }

    fn keep_unsent(&mut self, kind: Kind, sources: Vec<Source>) {
        for s in sources {
            if !self.main.unsent.iter().any(|(_, x)| *x == s) {
                self.main.unsent.push((kind, s));
            }
        }
    }

    /// What waits for the main server comes back in its dialog, if nothing stands in its way.
    pub fn take_unsent(&mut self, cx: &mut Context<Self>) {
        if self.win.locked || self.adding.gate.is_some() || self.dialogs.server_add.is_some() {
            return;
        }
        if let Some(back) = self.main.after.take() {
            self.add_to_server(back.server, back.kind, back.items, back.category, cx);
            return;
        }
        if self.main.unsent.is_empty() {
            return;
        }
        if let Some(server) = self.main.server.clone() {
            self.add_to_server(server, Kind::Intake, Vec::new(), None, cx);
        }
    }

    /// The dialog goes without sending; what is meant for the main server waits. `take_unsent` brings it back.
    pub(crate) fn put_by_server_add(&mut self) {
        if let Some(a) = self.dialogs.server_add.take()
            && self.main.server.as_ref().is_some_and(|m| m.id == a.server.id)
        {
            self.keep_unsent(a.kind, a.items);
        }
    }

    /// The links and files in the dialog are these now.
    pub fn set_server_items(&mut self, items: Vec<Source>, cx: &mut Context<Self>) {
        if let Some(a) = &mut self.dialogs.server_add
            && a.items != items
        {
            a.items = items;
            cx.notify();
        }
    }

    /// The server took these: what came meanwhile stays in the dialog, and with nothing left it goes.
    pub fn server_took(&mut self, id: &str, sent: &[Source], cx: &mut Context<Self>) {
        self.main.sent += 1;
        if let Some(a) = self.dialogs.server_add.as_mut().filter(|a| a.server.id == id) {
            a.items.retain(|s| !sent.contains(s));
            if a.items.is_empty() {
                self.close_server_add(cx);
            }
        }
        cx.notify();
    }

    /// The dialog is closed by the person, or has done its work.
    pub fn close_server_add(&mut self, cx: &mut Context<Self>) {
        self.dialogs.server_add = None;
        // What came for the main server while another one was asked about.
        self.take_unsent(cx);
        cx.notify();
    }

    /// «Add to this computer», once: `some`, of what is in the dialog, goes to this computer's own. What is
    /// left is asked about after it.
    pub fn add_here(&mut self, some: Vec<Source>, cx: &mut Context<Self>) {
        let Some(mut a) = self.dialogs.server_add.take() else {
            return;
        };
        a.items.retain(|s| !some.contains(s));
        let kind = a.kind;
        if !a.items.is_empty() {
            self.main.after = Some(a);
        }
        self.main.here = true;
        if some.is_empty() {
            self.open_gate(Some(Gate { kind, source: None }), cx);
        } else {
            self.receive_as(kind, some, cx);
        }
        self.main.here = false;
        // Added without a dialog: the rest need not wait for one.
        self.take_unsent(cx);
        cx.notify();
    }

    /// This computer's dialog about these, whatever the main server is.
    pub fn ask_here(&mut self, kind: Kind, sources: Vec<Source>, cx: &mut Context<Self>) {
        let was = std::mem::replace(&mut self.main.here, true);
        self.ask_about(kind, sources, cx);
        self.main.here = was;
    }

    /// The main server wants to be signed in to first: its page comes with the form, and what was
    /// being added waits there.
    pub fn sign_in_to_main(&mut self, cx: &mut Context<Self>) {
        self.put_by_server_add();
        self.close_all_dialogs(cx);
        self.main.form = true;
        self.open_remote(true, cx);
    }

    /// The window opens on the main server's page, when there is one and nothing else was asked for.
    pub(super) fn begin_on_main(&mut self, asked: bool) {
        if self.main.server.is_none() || asked {
            return;
        }
        if self.win.locked {
            self.main.after_lock = true;
        } else {
            self.dialogs.remote_open = true;
            // Started into the tray nothing draws it, and nothing is begun on it.
            self.dialogs.remote_rests = true;
        }
    }

    /// The lock comes: what is being sent, and the page itself, come back after it.
    pub(crate) fn main_before_lock(&mut self) {
        self.put_by_server_add();
        self.main.after_lock = self.dialogs.remote_open && self.main.server.is_some();
    }

    pub(crate) fn main_after_lock(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.main.after_lock) && self.main.server.is_some() {
            self.open_remote(true, cx);
        }
    }

    /// The main server's page is open with nothing begun on it: another window, or the next BoltTorrent, opens on the same.
    pub(crate) fn main_rests(&self) -> bool {
        self.main.server.is_some() && self.dialogs.remote_rests
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_a_plain_file_is_told_from_one_to_a_torrent() {
        let url = |s: &str| plain_file(&Source::Url(s.into()));
        assert!(url("https://releases.example/ubuntu-26.04.iso"));
        assert!(url("http://x.example/a/Film.MKV?token=1#t"));
        // A torrent, a page that gives one, and what cannot be told are the server's to try.
        for s in [
            "https://x.example/a.iso.torrent",
            "https://x.example/download.php?file=a.iso",
            "https://x.example/get/1234",
            "https://files.zip",
            "https://files.zip/",
            "https://x.example/v1.2",
        ] {
            assert!(!url(s), "{s}");
        }
        assert!(!plain_file(&Source::Magnet("magnet:?xt=urn:btih:aa&dn=a.iso".into())));
        assert!(!plain_file(&Source::File("C:\\a.iso".into())));
    }
}
