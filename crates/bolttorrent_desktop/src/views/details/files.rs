//! The Files tab (`Files` of Details.tsx with FileTree.tsx): the tree with ticks and folder
//! totals, progress per file, the priority of each file (Intake), Play in the owner's player,
//! and Apply / Discard for a changed selection.
//!
//! The window has no player of its own: Play opens the file in the owner's player through the
//! local stream server, like "Open playlist in player" does for the whole torrent.
//!
//! In `files/`: `tree` (folders, ticks, search), `bar` (what stands over the list), `lines` (a file, a
//! folder), `cells` (progress and size).

mod tree;
mod bar;
mod lines;
mod cells;
#[cfg(test)]
mod tests;

use crate::theme::{KeyStop as _, Words as _};
use crate::views::list::actions::RenameTorrent;
use std::{
    collections::{BTreeSet, HashMap},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    AnyElement, ClickEvent, Context, Div, Focusable as _, FontWeight, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{FileCheck, FileRow, FileVerdict, Kind, Priority, Torrent},
    format::{bytes, count, percent},
    i18n::{L, Lf, Lang, lang, longer},
    layout::{FileKey, FileOrder},
    theme::{Palette, glyph},
};

use super::{
    DetailsView, OnPick, Popup,
    check_files::picked_line,
    delete_files::is_there,
    file_sort::{self, Facts},
    ui::{self, Variant, button, check_box, icon, icon_button},
};

pub(in crate::views::details) use tree::FileTree;
pub(super) use bar::HeadRoom;
pub(super) use cells::kept_share;
use tree::{Line, Ticked, TreeCtx};
use lines::{file_share, scale};
use cells::{
    Progress, check_cell, check_words, checking_tag, classic_bar, classic_cell, deleted_words, file_progress,
    found_hint, high_mark, kept_words, overhang, progress_cell, progress_of, reading_cell, size_cell,
    unknown_yet,
};

/// How long a new order by how far the files are (or what is left, their priority, their
/// sizes ticked) waits after the last: lines that jump while they are read are lost.
const RESORT: Duration = Duration::from_secs(5);
/// The height of Classic's header over the file list.
const HEAD_H: f32 = 26.;

/// From this many files on there is a box to find one.
const FILTER_FROM: usize = 20;

/// The panel's room (at 100 % text) below which Tablo's file lines take two lines.
const TWO_LINES_BELOW: f32 = 420.;

/// How far a control in a line of two reaches into the air above and below it: the 26 px
/// buttons and the 24 px select come on hover without making the line taller.
const LINE_OVERHANG: f32 = 4.;

/// Whether the file list is put in `order` now. It was in `sorted` since then (None: never);
/// `stale`, what the order reads changed since; `hold`, the lines are pointed at, chosen from or
/// renamed. Another order is taken at once, new values at most every [`RESORT`] and not while
/// held, so lines do not jump under the pointer or under the eye.
fn resort_due(
    sorted: Option<(FileOrder, Instant)>,
    order: FileOrder,
    stale: bool,
    hold: bool,
    now: Instant,
) -> bool {
    match sorted {
        None => true,
        Some((was, _)) if was != order => true,
        Some((_, at)) => stale && !hold && now.saturating_duration_since(at) >= RESORT,
    }
}

/// The width of a file's priority select.
fn prio_width() -> f32 {
    scale()
        * match lang() {
            Lang::Ru => 86.,
            _ => 70. * longer(&[("Normal", "Обычный"), ("High", "Высокий")]),
        }
}

/// Classic's column of how far a file is, in a pane `room` wide: a bar, and the percent where there
/// is room for it (issue #81).
fn done_w(room: f32) -> f32 {
    let s = scale();
    if room < 560. * s { 70. * s } else { bar_and_percent_w() }
}
fn bar_and_percent_w() -> f32 {
    78. + PERCENT_W * scale()
}
const PERCENT_W: f32 = 38.;
/// The name's column in the layout.
const NAME_KEY: &str = "files-name";
/// The least it is dragged to: a tick, an icon and the beginning of a name.
const NAME_LEAST: f32 = 140.;
/// While it has less than this, the columns that matter less give way to it ([`FileCols::make_room`]).
const NAME_ENOUGH: f32 = 200.;
/// Narrower than this it has the names alone, without the pencil, the copy button and the mark of the
/// check beside them: the menu of the line and the bar have it all.
const NAME_ALONE: f32 = 240.;

/// The other columns with a width of their own in the layout (issue #179), in the order of the header.
const KEYS: [&str; 4] = ["files-done", "files-priority", "files-size", "files-left"];
/// The least a bar is dragged to, and a size, which is never cut.
const LEAST_DONE: f32 = 70.;
const LEAST_SIZE: f32 = 58.;
/// Play at the end of the actions' place, with the gap before it.
const PLAY_W: f32 = 32.;

/// The least the columns of [`KEYS`] are dragged to: nothing that stands in them is cut.
fn least_widths() -> [f32; 4] {
    let s = scale();
    [LEAST_DONE * s, prio_width() + PLAY_W, LEAST_SIZE * s, LEAST_SIZE * s]
}

/// How much the name of a column takes in the header, with the arrow of the order beside it.
fn label_w(key: FileKey, window: &Window) -> f32 {
    let size = crate::theme::fs(11.5);
    (crate::views::tablo::text_width(window, key.label(), size, FontWeight::NORMAL) + 3. + 12. + 1.).ceil()
}

/// What the columns beside the name are by themselves in a pane `room` wide: as wide as what stands in them, and
/// as their names, which are longer in some languages.
fn usual_widths(room: f32, window: &Window) -> [f32; 4] {
    let s = scale();
    let least = [done_w(room), 42. + prio_width().max(86. * s), 64. * s, 64. * s];
    let mut keys = [FileKey::Progress, FileKey::Priority, FileKey::Size, FileKey::Left].into_iter();
    least.map(|w| keys.next().map_or(w, |key| w.max(label_w(key, window))))
}

/// The width of what [`DetailsView::file_actions`] puts at the end of Tablo's line: the
/// priority, then Play or its empty place (`play_slot`), or Play alone.
fn actions_width(prio: bool, media: bool, play_slot: bool) -> f32 {
    match (prio, media || play_slot) {
        (true, true) => prio_width() + 6. + 26.,
        (true, false) => prio_width(),
        (false, _) if media => 26.,
        (false, _) => 0.,
    }
}

/// Classic's columns of the files beside the name, and what the name has of the pane.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::views::details) struct FileCols {
    /// The widths of «Done», of the priority with Play, of the size and of what is left.
    done: f32,
    act: f32,
    size: f32,
    left_w: f32,
    /// What is left to download; the priority; Play.
    left: bool,
    pub(in crate::views::details) prio: bool,
    pub(in crate::views::details) play: bool,
    /// Some of them have gone for the name's sake.
    tight: bool,
    /// The name's own width, and what stays empty at the right end.
    name: f32,
    spare: f32,
    /// How much wider a column can be dragged: what is empty, and what the name can do without.
    give: f32,
}

impl FileCols {
    fn of(editable: bool, media: bool, [done, act, size, left_w]: [f32; 4]) -> Self {
        Self { done, act, size, left_w, left: editable, prio: editable, play: media, ..Self::default() }
    }

    /// The width of the actions' place at the end of a line ([`TreeCtx::act_w`]).
    fn act_w(&self) -> f32 {
        match (self.prio, self.play) {
            (true, _) => self.act,
            (false, true) => 26.,
            (false, false) => 0.,
        }
    }

    /// The most the name can have in a pane `room` wide.
    fn name_room(&self, room: f32) -> f32 {
        let mut rest = 24. + 12. + self.done + 8. + self.size + 8.;
        if self.act_w() > 0. {
            rest += self.act_w() + 8.;
        }
        if self.left {
            rest += self.left_w + 8.;
        }
        (room - rest).max(0.)
    }

    /// Columns go, the least needed first, until the name has `enough`.
    fn make_room(&mut self, room: f32, enough: f32) {
        let drops: [fn(&mut Self) -> &mut bool; 3] = [|c| &mut c.left, |c| &mut c.prio, |c| &mut c.play];
        for column in drops {
            if self.name_room(room) >= enough {
                return;
            }
            self.tight |= std::mem::take(column(self));
        }
    }
}
use crate::views::{
    list::viewport::line_key,
    tree::{Node, TreeFile, build},
};

fn file_svg(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "mkv" | "mp4" | "webm" | "avi" | "mov" | "m4v" | "ts" | "wmv" => "film",
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => "music",
        _ => "file",
    }
}

impl DetailsView {
    /// The lines under `node` as its folders are open now.
    fn unfold<'a>(&self, node: &'a Node, depth: usize, out: &mut Vec<Line<'a>>) {
        for d in &node.dirs {
            out.push(Line::Dir(d, depth));
            if self.dir_open(d, depth) {
                self.unfold(d, depth + 1, out);
            }
        }
        out.extend(node.files.iter().map(|f| Line::File(f, depth)));
    }

    /// What stands over the lines, when it stays in sight while they scroll (issue #203), and what scrolls. In a
    /// pane too low for both, all of it scrolls ([`HeadRoom`]).
    pub(super) fn render_files(
        &mut self,
        t: &Torrent,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, AnyElement) {
        self.ensure_inputs(window, cx);
        let q_box = self.inputs.as_ref().map(|i| i.files_q.clone());
        if std::mem::take(&mut self.clear_files_q)
            && let Some(q) = &q_box
        {
            q.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        let q = q_box
            .as_ref()
            .map(|q| q.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        let order = self.file_order(t, cx);
        // The lines keep their places while they are pointed at, chosen from or renamed.
        let hold = self.files_pointed
            || matches!(self.popup, Some(Popup::Priority(_)))
            || self.extra.file_menu.is_some()
            || self.renaming.is_some();
        self.group_files(&q, order, hold);
        let (Some(rows), Some(sel), Some(file_tree)) = (&self.files, &self.sel, &self.file_tree)
        else {
            let note = ui::note(L("Loading the file list…", "Загружаем список файлов…"), p);
            return (None, div().pt(px(14.)).px(px(16.)).pb(px(20.)).child(note).into_any_element());
        };
        let editable = t.kind == Kind::Intake;
        let any_media = file_tree.media;
        // Below ~540 px (at 100 %) the name would get no room beside the bar, the priority,
        // Play and the size.
        let narrow = self
            .room
            .is_some_and(|r| r < 540. * super::panel::text_scale());
        let compact = p.look == crate::prefs::Look::Tablo;
        // Tablo's panel below ~420 px (at 100 %): beside its size and how far it is, a name got
        // 40 to 150 px ("01. С…"). The name takes its line's whole width, the rest a line under it.
        let two_lines = compact
            && self
                .room
                .is_some_and(|r| r < TWO_LINES_BELOW * super::panel::text_scale());

        // A filter shows the matches as a flat list of paths, so none hides in a closed folder.
        let found = file_tree
            .found
            .as_ref()
            .map(|f| f.1.clone())
            .unwrap_or_default();
        let tools = self.files_bar(
            t,
            rows.len(),
            &found,
            &q,
            (compact, order, any_media),
            q_box.as_ref(),
            window,
            p,
            cx,
        );
        let cols = if compact {
            FileCols::of(editable, any_media, [0.; 4])
        } else {
            self.file_columns(editable, any_media, !q.is_empty(), window, cx)
        };
        // Classic: the columns' names over the lines; Tablo orders from its tools above.
        let columns = (!compact)
            .then(|| self.files_head("ft-th", order, editable, any_media, !q.is_empty(), window, p, cx));

        let tc = TreeCtx {
            rows,
            tree: file_tree,
            sel,
            editable,
            hash: t.info_hash.clone(),
            folder: t.folder.clone(),
            p,
            compact,
            narrow,
            two_lines,
            line_w: self.room.unwrap_or(0.),
            act_w: cols.act_w(),
            done_w: cols.done,
            spare: cols.spare,
            cols,
            name_alone: !compact && (cols.tight || cols.name < NAME_ALONE * scale()),
            chosen_check: t.file_check.is_some(),
            play_slot: any_media,
        };
        let mut lines: Vec<Line> = Vec::new();
        if q.is_empty() {
            self.unfold(&file_tree.top, 0, &mut lines);
        } else {
            lines.extend(found.iter().filter_map(|i| tc.row(*i)).map(Line::Found));
        }
        let tree = if lines.is_empty() && !q.is_empty() {
            div()
                .px(px(16.))
                .pt(px(6.))
                .child(ui::note(L("No file matches.", "Таких файлов нет."), p))
        } else {
            // Only the lines in sight, and the one being renamed wherever it is: its box keeps
            // the focus and what was typed.
            let renamed = self.renaming.as_ref().and_then(|r| {
                lines.iter().position(|l| match l {
                    Line::Dir(d, _) => r.is_of(&d.path().unwrap_or_default()),
                    Line::File(f, _) => r.is_of(&f.path),
                    Line::Found(f) => r.is_of(&f.path),
                })
            });
            let part = self.file_lines.part(
                &self.scroll,
                lines.len(),
                if compact { 32. } else { 30. },
                |i| lines[i].key(),
                renamed,
                window,
            );
            let drawn = lines[part.range.clone()]
                .iter()
                .map(|l| {
                    let row = match l {
                        Line::Dir(d, depth) => self.folder_row(d, *depth, &tc, window, cx),
                        Line::File(f, depth) => self.file_row(f, *depth, &tc, window, cx),
                        Line::Found(f) => {
                            let flat = TreeFile {
                                index: f.index,
                                path: vec![f.path.join("/")],
                                length: f.length,
                                have: None,
                            };
                            self.file_row(&flat, 0, &tc, window, cx)
                        }
                    };
                    (l.key(), row)
                })
                .collect();
            self.file_lines
                .list(part, drawn, &self.scroll, cx.entity_id())
        }
        .text_size(crate::theme::fs(13.));
        let tree = div()
            .id("ft-list")
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                if this.files_pointed != *on {
                    this.files_pointed = *on;
                    cx.notify();
                }
            }))
            .child(tree);
        let head = div().relative().flex_shrink_0().col().pt(px(4.)).child(tools).children(columns);
        let head = head.child(self.files_room.measure_head(cx.entity_id()));
        let body = div().col();
        let (head, body) = if self.files_room.stays() {
            // Classic's columns have a line under them; Tablo's bar gets one while lines are cut off under it.
            let cut = compact && self.scroll.offset().y < px(0.);
            let head = head.when(compact, |d| {
                d.border_b_1().border_color(if cut { p.line } else { gpui_kit::transparent_black() })
            });
            (Some(head.into_any_element()), body)
        } else {
            (None, body.child(head))
        };
        let menu = self.file_menu_layer(t, &cols, window, p, cx);
        (head, body.child(tree).children(menu).into_any_element())
    }

    /// Classic's columns in the pane as it is now. The name takes as much as the longest one asks for, or what
    /// the user gave it: with short names in a wide window the eye had to travel across the whole screen to the
    /// rest (issue #81). In a narrow pane the columns that matter less give way to it, as those of the peers do:
    /// what is left, the priority, Play (the line's menu has both).
    fn file_columns(
        &self,
        editable: bool,
        media: bool,
        flat: bool,
        window: &mut Window,
        cx: &Context<Self>,
    ) -> FileCols {
        let room = self.pane_width(window, cx);
        let own = self.own_width(NAME_KEY, cx).map(|w| w.max(NAME_LEAST * scale()));
        let usual = usual_widths(room, window);
        let mut widths = usual;
        for ((w, key), least) in widths.iter_mut().zip(KEYS).zip(least_widths()) {
            *w = self.own_width(key, cx).map_or(*w, |own| own.max(least));
        }
        let mut c = FileCols::of(editable, media, widths);
        // Dragged narrower than that, it needs no more.
        let enough = own.map_or(NAME_ENOUGH * scale(), |w| w.min(NAME_ENOUGH * scale()));
        if c.name_room(room) < enough {
            // Widths kept from a wider pane push no column out of this one.
            let mut own = widths.into_iter();
            c = FileCols::of(editable, media, usual.map(|w| own.next().map_or(w, |own| own.min(w))));
        }
        c.make_room(room, enough);
        let whole = c.name_room(room);
        let wants = own.unwrap_or_else(|| {
            let long = self.file_tree.as_ref().map_or(&[][..], |t| t.longest(flat));
            let size = crate::theme::fs(13.);
            // The tick, the icon, the pencil and the copy button with the gaps between them.
            let beside = if editable { crate::theme::CHECK_BOX + 10. } else { 0. } + 18. + 2. * 32. + 24.;
            let asks = long.iter().map(|(depth, name)| {
                let text = crate::views::tablo::text_width(window, name, size, FontWeight::SEMIBOLD);
                *depth as f32 * 18. + beside + text
            });
            asks.fold(320. * scale(), f32::max)
        });
        (c.name, c.spare) = (whole.min(wants), (whole - wants).max(0.));
        c.give = (whole - enough.min(c.name)).max(0.);
        c
    }

    /// The order the files of `t` are in: the one kept in the layout, by name for a torrent
    /// seeded as it is where the key means nothing for it.
    fn file_order(&self, t: &Torrent, cx: &gpui_kit::App) -> FileOrder {
        self.model.read(cx).prefs.layout.files.of(t.kind == Kind::Air)
    }

    /// The files as their lines stand in the list now, folders closed or a filter on.
    pub(super) fn files_in_sight(&self, cx: &gpui_kit::App) -> Vec<u32> {
        let Some(tree) = &self.file_tree else { return Vec::new() };
        let q = self.inputs.as_ref().map(|i| i.files_q.read(cx).value().trim().is_empty());
        if q == Some(false) {
            return tree.found.as_ref().map(|f| f.1.to_vec()).unwrap_or_default();
        }
        let mut lines = Vec::new();
        self.unfold(&tree.top, 0, &mut lines);
        lines
            .iter()
            .filter_map(|l| match l {
                Line::File(f, _) => Some(f.index),
                _ => None,
            })
            .collect()
    }
}
