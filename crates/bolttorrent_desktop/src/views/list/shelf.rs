//! The pictures of the torrents in sight (`crate::pictures`). The list keeps them while its window is there: a row that
//! comes back has its own at once, and with the window all of them go.

use std::collections::{HashMap, HashSet};

use gpui_kit::{Context, Window};

use crate::{
    api::{StateName, Torrent},
    pictures::{Art, Taker, may_have, twin},
};

use super::{ListView, sort::comes};

/// No more are kept than this.
const MOST: usize = 400;

#[derive(Default)]
pub(super) struct Shelf {
    taker: Taker,
    /// How wide the tiles are they were made for, in device pixels.
    side: u32,
    of: HashMap<String, Got>,
}

enum Got {
    Asked,
    /// It has none: its row shows the kind of the file.
    Nothing,
    Here(Art),
    /// It has the picture of another torrent, the same program for another system.
    Like(String),
}

impl Shelf {
    pub fn art(&self, t: &Torrent) -> Option<&Art> {
        match self.of.get(&t.info_hash)? {
            Got::Here(art) => Some(art),
            Got::Like(other) => match self.of.get(other)? {
                Got::Here(art) => Some(art),
                _ => None,
            },
            Got::Asked | Got::Nothing => None,
        }
    }
}

/// All of it is here and nobody works on it: its picture can be taken.
fn still_there(t: &Torrent) -> bool {
    !comes(t) && !t.state.on_files() && !matches!(t.state, StateName::Loading | StateName::Error)
}

impl ListView {
    /// Asks for the pictures of `rows`, `side` px wide, that nobody has asked for yet.
    pub(super) fn ask_pictures(&mut self, rows: &[&Torrent], side: f32, window: &Window, cx: &mut Context<Self>) {
        let side = (side * window.scale_factor()).round() as u32;
        if self.shelf.side != side || self.shelf.of.len() > MOST {
            let seen: HashSet<&str> = rows.iter().map(|t| t.info_hash.as_str()).collect();
            let same = self.shelf.side == side;
            let gone = self.shelf.of.extract_if(|h, _| !same || !seen.contains(h.as_str()));
            for (_, got) in gone.collect::<Vec<_>>() {
                if let Got::Here(art) = got {
                    cx.drop_image(art.image, None);
                }
            }
            self.shelf.side = side;
        }
        let new = |t: &&&Torrent| still_there(t) && !self.shelf.of.contains_key(&t.info_hash);
        let new: Vec<&Torrent> = rows.iter().filter(new).copied().collect();
        if new.is_empty() {
            return;
        }
        let snap = self.model.read(cx).snap.clone();
        let all = snap.as_deref().map_or(&[][..], |s| &s.torrents);
        for t in new {
            if may_have(t) {
                self.ask_picture(&t.info_hash, cx);
                continue;
            }
            let other = twin(t, all).filter(|x| still_there(x)).map(|x| x.info_hash.clone());
            if let Some(other) = &other {
                self.ask_picture(other, cx);
            }
            self.shelf.of.insert(t.info_hash.clone(), other.map_or(Got::Nothing, Got::Like));
        }
    }

    fn ask_picture(&mut self, hash: &str, cx: &mut Context<Self>) {
        if self.shelf.of.contains_key(hash) {
            return;
        }
        self.shelf.of.insert(hash.to_owned(), Got::Asked);
        let (hash, side) = (hash.to_owned(), self.shelf.side);
        let path = self.model.read(cx).backend().files().main_path(&hash);
        cx.spawn(async move |this, cx| {
            let path = path.await.ok().flatten();
            let taken = match path {
                Some(path) => this.update(cx, |v, _| v.shelf.taker.take(path, side)).ok(),
                None => None,
            };
            let art = match taken {
                Some(taken) => taken.await,
                None => None,
            };
            let _ = this.update(cx, |v, cx| {
                // The window went meanwhile, or its tiles have another size now.
                if v.shelf.side == side && let Some(got) = v.shelf.of.get_mut(&hash) {
                    *got = art.map_or(Got::Nothing, Got::Here);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
