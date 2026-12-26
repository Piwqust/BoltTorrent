//! What the add dialog is about: the torrent it shows, those that wait behind it, and what was added.
//! Where it stands is in `model_gate.rs`.

use super::*;

/// The add dialog and what waits for it.
pub struct Adding {
    pub gate: Option<Gate>,
    /// It has a window of its own (`model_gate.rs`).
    pub apart: bool,
    /// Dropped or passed files waiting for the add dialog, one after another, with the network
    /// each was meant for.
    pub inbox: Vec<(Kind, Source)>,
    /// Which of the things added together the add dialog shows ("2 of 20"), from 1.
    pub at: usize,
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
            inbox: Vec::new(),
            at: 1,
            added_links: HashMap::new(),
            fetched_links: HashMap::new(),
        }
    }
}
