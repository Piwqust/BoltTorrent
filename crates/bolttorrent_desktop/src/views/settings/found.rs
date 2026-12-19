//! The rows of Settings for the command palette (Ctrl+P): the pages are searched as Settings'
//! own box searches them, and a row picked there opens its page with the row in sight
//! (`AppModel::open_settings_at`).

use gpui_kit::{Context, SharedString, Window};

use super::{SettingsView, menu_order, row_search, ui};
use crate::{model::SettingsSection, theme};

/// A row of Settings that answers what was typed in the palette.
pub struct Found {
    pub section: SettingsSection,
    pub id: SharedString,
    pub title: SharedString,
}

impl SettingsView {
    /// What some pages show is read from the engine first: asked for as the search begins.
    pub fn ready_for_palette(&mut self, cx: &mut Context<Self>) {
        self.load_for_search(cx);
    }

    /// The rows that hold every word of `q` (lowercase), each at the start of a word: those
    /// called so first, then those known by such words. Rows that only mention them in their
    /// hints come when there are no others. Pages are built only while a frame is drawn.
    pub fn find_rows(
        &mut self,
        q: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Found> {
        let words: Vec<&str> = q.split_whitespace().collect();
        let Some(longest) = words.iter().copied().max_by_key(|w| w.chars().count()) else {
            return Vec::new();
        };
        let (Some(app), Some(snap)) = (self.app(cx), self.model.read(cx).snap.clone()) else {
            return Vec::new();
        };
        let p = theme::colors(cx);
        let mut hits = Vec::new();
        // The shortcuts are the palette's own commands.
        for section in menu_order().filter(|s| row_search(*s) && *s != SettingsSection::Keys) {
            ui::search_begin(longest);
            let _ = self.page(section, &app, &snap, &p, window, cx);
            for (far, id, title) in ui::search_hits(&words, section.label()) {
                hits.push((far, Found { section, id, title }));
            }
        }
        if hits.iter().any(|(far, _)| *far < 2) {
            hits.retain(|(far, _)| *far < 2);
        }
        hits.sort_by_key(|(far, _)| *far);
        hits.into_iter().map(|(_, f)| f).collect()
    }
}
