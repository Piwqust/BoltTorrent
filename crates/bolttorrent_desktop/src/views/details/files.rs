//! The Files tab (`Files` of Details.tsx with FileTree.tsx): the tree with ticks and folder
//! totals, progress per file, the priority of each file (Intake), Play in the owner's player,
//! and Apply / Discard for a changed selection.
//!
//! The window has no player of its own: Play opens the file in the owner's player through the
//! local stream server, like "Open playlist in player" does for the whole torrent.

use crate::theme::KeyStop as _;
use crate::views::list::actions::RenameTorrent;
use std::{
    collections::{BTreeSet, HashMap},
    rc::Rc,
};

use gpui_kit::{
    AnyElement, Context, Div, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    api::{FileRow, Kind, Priority, Torrent},
    format::{bytes, count, percent},
    i18n::{L, Lang, lang},
    theme::{Palette, glyph},
};

use super::{
    DetailsView, OnPick, Popup, l2,
    ui::{self, Variant, button, check_box, icon, icon_button},
};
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

/// The file list by folders, kept from draw to draw: it is put together again only when the
/// files' names change, its sums when the ticks or the progress do.
pub(super) struct FileTree {
    top: Node,
    /// Where each file (by its index) stands in the list.
    at: HashMap<u32, usize>,
    /// Something in it plays.
    media: bool,
    /// What each folder has ticked, by the folder's id. None: to be added up.
    sums: Option<HashMap<String, Ticked>>,
    /// What the filter finds, and the words it was asked for.
    found: Option<(String, Rc<Vec<u32>>)>,
}

/// The files of a folder, and the ticked ones among them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ticked {
    files: usize,
    on: usize,
    size: u64,
    have: u64,
}

impl FileTree {
    fn new(rows: &[FileRow]) -> Self {
        let files = rows
            .iter()
            .map(|f| TreeFile {
                index: f.index,
                path: f.path.clone(),
                length: f.length,
                have: None,
            })
            .collect();
        Self {
            top: build(files),
            at: rows.iter().enumerate().map(|(i, f)| (f.index, i)).collect(),
            media: rows.iter().any(|f| {
                f.path
                    .last()
                    .is_some_and(|n| bolttorrent_services::is_media(n))
            }),
            sums: None,
            found: None,
        }
    }

    fn add_up(
        node: &Node,
        row: &dyn Fn(u32) -> Option<FileRowSize>,
        sel: &BTreeSet<u32>,
        out: &mut HashMap<String, Ticked>,
    ) -> Ticked {
        let mut sum = Ticked {
            files: node.files.len(),
            ..Ticked::default()
        };
        for f in node.files.iter().filter(|f| sel.contains(&f.index)) {
            sum.on += 1;
            if let Some((length, have)) = row(f.index) {
                sum.size += length;
                sum.have += have;
            }
        }
        for d in &node.dirs {
            let x = Self::add_up(d, row, sel, out);
            sum.files += x.files;
            sum.on += x.on;
            sum.size += x.size;
            sum.have += x.have;
        }
        out.insert(node.id.clone(), sum);
        sum
    }
}

/// A file's size and how much of it is here.
type FileRowSize = (u64, u64);

/// One line of the tree as it is unfolded now, or a file the filter found.
enum Line<'a> {
    Dir(&'a Node, usize),
    File(&'a TreeFile, usize),
    Found(&'a FileRow),
}

impl Line<'_> {
    fn key(&self) -> u64 {
        match self {
            Line::Dir(d, _) => line_key(&d.id),
            Line::File(f, _) => line_key(f.index),
            Line::Found(f) => line_key(f.index),
        }
    }
}

/// The folder's path in the torrent: its id counts the folders down to it.
fn folder_path(node: &Node) -> Option<Vec<String>> {
    let depth = node.id.matches('.').count();
    node.first()
        .and_then(|f| f.path.get(..depth))
        .filter(|p| p.last() == Some(&node.name))
        .map(<[String]>::to_vec)
}

/// The files whose path holds every word of the filter (any case, in any order).
pub fn matching(rows: &[FileRow], q: &str) -> Vec<u32> {
    let words: Vec<String> = q.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return rows.iter().map(|f| f.index).collect();
    }
    rows.iter()
        .filter(|f| {
            let path = f.path.join("/").to_lowercase();
            words.iter().all(|w| path.contains(w.as_str()))
        })
        .map(|f| f.index)
        .collect()
}

/// What one frame of the tree reads.
struct TreeCtx<'a> {
    rows: &'a [FileRow],
    tree: &'a FileTree,
    sel: &'a BTreeSet<u32>,
    editable: bool,
    hash: String,
    /// The torrent's folder on disk (Copy path).
    folder: String,
    p: &'a Palette,
    /// Tablo (its panel, the drawer, the details' own window): one 32 px line per file, its
    /// name, size and how far it is (a short bar and the percent only while something is
    /// left); the priority, Play, rename and copy come on hover (round 13). Classic keeps the
    /// table-like line with every control in view.
    compact: bool,
    /// A column too narrow for a name beside all the controls of its line.
    narrow: bool,
    /// The width of the actions' place at the end of a row, the same in every row so the
    /// progress bars stand in one column: the priority and Play (Intake), Play alone (a
    /// torrent with media), or none.
    act_w: f32,
    /// The torrent has media: a row without Play keeps its place empty, so every priority
    /// stands in one column.
    play_slot: bool,
}

impl<'a> TreeCtx<'a> {
    /// The engine's row of a file, without a walk through the list.
    fn row(&self, index: u32) -> Option<&'a FileRow> {
        self.tree.at.get(&index).and_then(|i| self.rows.get(*i))
    }
}

impl DetailsView {
    /// Puts together what the Files tab reads: the tree, its sums and what the filter finds.
    /// Nothing to do while the files, the ticks and the filter are the same.
    fn group_files(&mut self, q: &str) {
        let (Some(rows), Some(sel)) = (&self.files, &self.sel) else {
            return;
        };
        let tree = self.file_tree.get_or_insert_with(|| FileTree::new(rows));
        if tree.sums.is_none() {
            let row = |i: u32| {
                let f = tree.at.get(&i).and_then(|i| rows.get(*i))?;
                Some((f.length, f.have_bytes))
            };
            let mut sums = HashMap::new();
            FileTree::add_up(&tree.top, &row, sel, &mut sums);
            tree.sums = Some(sums);
        }
        if tree.found.as_ref().is_none_or(|(of, _)| of != q) {
            tree.found = Some((q.to_owned(), Rc::new(matching(rows, q))));
        }
    }

    /// The ticks or the progress changed: the folders' sums are added up anew. Other files:
    /// the whole tree goes.
    pub(super) fn files_changed(&mut self, same_files: bool) {
        match &mut self.file_tree {
            Some(t) if same_files => t.sums = None,
            t => *t = None,
        }
    }

    fn dir_open(&self, node: &Node, depth: usize) -> bool {
        self.open_dirs.get(&node.id).copied().unwrap_or(depth < 2)
    }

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

    pub(super) fn render_files(
        &mut self,
        t: &Torrent,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        self.group_files(&q);
        let (Some(rows), Some(sel), Some(file_tree)) = (&self.files, &self.sel, &self.file_tree)
        else {
            return div()
                .pt(px(14.))
                .px(px(16.))
                .pb(px(20.))
                .child(ui::note(
                    L("Loading the file list…", "Загружаем список файлов…"),
                    p,
                ))
                .into_any_element();
        };
        let editable = t.kind == Kind::Intake;
        let any_media = file_tree.media;
        // Below ~540 px (at 100 %) the name would get no room beside the bar, the priority,
        // Play and the size.
        let narrow = self
            .room
            .is_some_and(|r| r < 540. * super::panel::text_scale());
        let compact = p.look == crate::prefs::Look::Tablo;

        let mut head = div()
            .flex()
            .when(narrow, |d| d.flex_col().items_start())
            .when(!narrow, |d| d.items_center())
            .gap(px(if narrow { 8. } else { 10. }))
            .px(px(16.))
            .mb(px(4.))
            .text_size(crate::theme::fs(12.))
            .child(
                div()
                    .when(!narrow, |d| d.flex_1())
                    .min_w_0()
                    .text_size(crate::theme::fs(12.))
                    .line_height(crate::theme::fs(17.))
                    .text_color(p.text_3)
                    .child(if editable && compact {
                        // The controls of a line come on hover: the hint says where they are.
                        L(
                            "Untick what you don't need. Point at a file for its priority, ▶ and renaming.",
                            "Снимите галочки с ненужного. Приоритет, ▶ и переименование — при наведении на файл.",
                        )
                    } else if editable {
                        L(
                            "Untick what you don't need — those files won't download. High priority files come first. ▶ plays a file while it downloads. The pencil renames a file or a folder on disk.",
                            "Снимите галочки с ненужного — эти файлы не будут скачиваться. Файлы с высоким приоритетом качаются первыми. ▶ — смотреть, пока качается. Карандаш переименовывает файл или папку на диске.",
                        )
                    } else {
                        L(
                            "The files are seeded through the VPN as they are: nothing changes on disk.",
                            "Файлы раздаются через VPN как есть: на диске ничего не меняется.",
                        )
                    }),
            );
        if any_media {
            let h = t.info_hash.clone();
            head = head.child(
                button(
                    "dt-playlist",
                    Variant::Ghost,
                    true,
                    Some(glyph::PLAYER),
                    L("Open playlist in player", "Плейлист в плеере"),
                    false,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(
                        L("Couldn't open the player", "Не удалось открыть плеер"),
                        move |b| b.open_in_player(&h, None),
                        cx,
                    );
                })),
            );
        }

        // Many files: a filter, and ticks for what it shows. A filter shows the matches as a
        // flat list of paths, so none hides in a closed folder.
        let found = file_tree
            .found
            .as_ref()
            .map(|f| f.1.clone())
            .unwrap_or_default();
        let tools = (rows.len() > 1).then(|| {
            self.files_tools(
                rows,
                &found,
                &q,
                editable,
                narrow,
                q_box.as_ref(),
                window,
                p,
                cx,
            )
        });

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
            act_w: match (editable, any_media) {
                (true, _) => 128.,
                (false, true) => 26.,
                (false, false) => 0.,
            },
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
                    Line::Dir(d, _) => r.is_of(&folder_path(d).unwrap_or_default()),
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
        div()
            .pt(px(4.))
            .flex()
            .flex_col()
            .child(head)
            .children(tools)
            .child(tree)
            .into_any_element()
    }

    /// The filter box, the count it finds, and (Intake) ticks for every file it shows.
    #[allow(clippy::too_many_arguments)]
    fn files_tools(
        &self,
        rows: &[FileRow],
        found: &Rc<Vec<u32>>,
        q: &str,
        editable: bool,
        narrow: bool,
        q_box: Option<&gpui_kit::Entity<gpui_kit::component::input::InputState>>,
        window: &Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Narrow: the filter box takes the whole width, the count and the ticks go under it.
        let mut boxed = None;
        let mut bar = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.))
            .px(px(16.))
            .pt(px(4.))
            .pb(px(8.));
        if let Some(b) = q_box {
            let focused = b.focus_handle(cx).is_focused(window);
            let field = div()
                .when(narrow, |d| d.w_full())
                .when(!narrow, |d| d.w(px(240.)).flex_shrink_0())
                .child(ui::input(b, focused, p));
            if narrow {
                boxed = Some(div().px(px(16.)).pt(px(4.)).child(field));
                bar = bar.pt(px(8.));
            } else {
                bar = bar.child(field);
            }
        }
        let shown = if q.is_empty() {
            count(
                rows.len() as u64,
                ["file", "files"],
                ["файл", "файла", "файлов"],
            )
        } else {
            l2(
                format!("{} of {}", found.len(), rows.len()),
                format!("{} из {}", found.len(), rows.len()),
                format!("{} de {}", found.len(), rows.len()),
            )
        };
        bar = bar.child(
            // Never narrower than its words: short of room the ticks wrap under it rather
            // than the count running into them.
            div()
                .flex_grow(1.)
                .flex_shrink_0()
                .whitespace_nowrap()
                .text_size(crate::theme::fs(12.))
                .font_features(crate::theme::tnum())
                .text_color(p.text_3)
                .child(shown),
        );
        if editable && !found.is_empty() {
            let (on, off) = (found.clone(), found.clone());
            let (tick, untick) = if q.is_empty() {
                (L("Tick all", "Отметить все"), L("Untick all", "Снять все"))
            } else {
                (
                    L("Tick these", "Отметить найденные"),
                    L("Untick these", "Снять с найденных"),
                )
            };
            // The two ticks stay together, wrapping as one.
            bar = bar.child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap(px(8.))
                    .child(
                        button("ft-all", Variant::Ghost, true, None, tick, false, p).on_click(
                            cx.listener(move |this, _, _, cx| this.set_ticks(&on, true, cx)),
                        ),
                    )
                    .child(
                        button("ft-none", Variant::Ghost, true, None, untick, false, p).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.set_ticks(&off, false, cx)
                            }),
                        ),
                    ),
            );
        }
        match boxed {
            Some(b) => div()
                .flex()
                .flex_col()
                .child(b)
                .child(bar)
                .into_any_element(),
            None => bar.into_any_element(),
        }
    }

    /// `.dt-apply`: the bar under the tree while the ticks differ from the engine's.
    pub(super) fn render_files_apply(
        &self,
        t: &Torrent,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if t.kind != Kind::Intake || !self.dirty {
            return None;
        }
        let sel = self.sel.as_ref()?;
        let tree = self.file_tree.as_ref()?;
        let size = tree.sums.as_ref()?.get(&tree.top.id)?.size;
        let n = count(
            sel.len() as u64,
            ["file", "files"],
            ["файл", "файла", "файлов"],
        );
        let s = bytes(size);
        let empty = sel.is_empty();
        let h = t.info_hash.clone();
        let mut apply = button(
            "dt-apply",
            Variant::Primary,
            false,
            None,
            L("Apply", "Применить"),
            empty,
            p,
        );
        if !empty {
            apply = apply.on_click(cx.listener(move |this, _, _, cx| {
                let (hash, h) = (h.clone(), h.clone());
                let pick: Vec<u32> = this.sel.iter().flatten().copied().collect();
                let task = this.call(
                    L(
                        "Couldn't change the file selection",
                        "Не удалось сменить выбор файлов",
                    ),
                    move |b| b.set_files(&h, pick),
                    cx,
                );
                cx.spawn(
                    async move |this: gpui_kit::WeakEntity<Self>, cx: &mut gpui_kit::AsyncApp| {
                        if task.await.is_some() {
                            let _ = this.update(cx, |this, cx| {
                                // Another torrent's ticks by now are not applied yet.
                                if this.hash.as_deref() == Some(hash.as_str()) {
                                    this.dirty = false;
                                    this.reload_files(cx);
                                }
                            });
                        }
                    },
                )
                .detach();
            }));
        }
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(12.))
                .px(px(16.))
                .bg(p.surface)
                .border_t_1()
                .border_color(p.line)
                .text_size(crate::theme::fs(13.))
                .child(div().flex_1().text_color(p.text_2).child(l2(
                    format!("{n} selected, {s}"),
                    format!("Выбрано {n}, {s}"),
                    if sel.len() == 1 {
                        format!("{n} selecionado, {s}")
                    } else {
                        format!("{n} selecionados, {s}")
                    },
                )))
                .child(
                    button(
                        "dt-discard",
                        Variant::Ghost,
                        false,
                        None,
                        L("Discard", "Отменить"),
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dirty = false;
                        this.sel = this
                            .files
                            .as_ref()
                            .map(|r| r.iter().filter(|f| f.included).map(|f| f.index).collect());
                        this.files_changed(true);
                        this.reload_files(cx);
                        cx.notify();
                    })),
                )
                .child(apply)
                .into_any_element(),
        )
    }

    fn set_ticks(&mut self, files: &[u32], on: bool, cx: &mut Context<Self>) {
        let Some(sel) = &mut self.sel else { return };
        for i in files {
            if on {
                sel.insert(*i);
            } else {
                sel.remove(i);
            }
        }
        self.dirty = true;
        self.files_changed(true);
        cx.notify();
    }

    fn folder_row(
        &self,
        node: &Node,
        depth: usize,
        tc: &TreeCtx,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = tc.p;
        let open = self.dir_open(node, depth);
        let Ticked {
            files,
            on,
            size,
            have,
        } = tc
            .tree
            .sums
            .as_ref()
            .and_then(|s| s.get(&node.id))
            .copied()
            .unwrap_or_default();
        let all_on = on == files;
        let some_on = on > 0;
        let (id, id_tick) = (node.id.clone(), node.id.clone());
        let hover = p.raise;
        let tw_hover = p.raise_2;

        let folder_path = folder_path(node);
        let renaming = folder_path
            .as_ref()
            .filter(|_| tc.editable)
            .and_then(|path| self.rename_field(path, window, p, cx));
        // Tablo: the folder's pencil and copy come on hover.
        let key = format!("d{}", node.id);
        let hot = !tc.compact || self.line_hot(&key, window, cx);
        let own_path = folder_path.clone();
        let folder_path = folder_path.filter(|_| hot);
        let copy = folder_path.as_ref().filter(|_| renaming.is_none()).map(|path| {
            self.copy_path_button(
                format!("ft-cp-{}", node.id),
                super::copy_path::disk_path(&tc.folder, path),
                p,
                cx,
            )
        });
        let pencil = folder_path
            .filter(|_| tc.editable && renaming.is_none())
            .map(|path| self.rename_button(format!("ft-ren-{}", node.id), path, true, p, cx));
        let twisty = div()
            .id(SharedString::from(format!("ft-tw-{}", node.id)))
            .size(px(if tc.compact { 20. } else { 24. }))
            .when(!tc.compact, |d| d.ml(px(-4.)))
            .flex_shrink_0()
            .rounded(crate::theme::r(4.))
            .flex()
            .items_center()
            .justify_center()
            .text_color(p.text_3)
            .cursor_pointer()
            .key_stop()
            .hover(move |s| s.bg(tw_hover))
            .child(icon(
                if open {
                    glyph::CHEVRON_DOWN
                } else {
                    glyph::CHEVRON_RIGHT
                },
                12.,
            ))
            .tooltip(ui::tip(if open {
                L("Collapse", "Свернуть")
            } else {
                L("Expand", "Развернуть")
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                // Not the folder's tick (Tablo puts the twisty inside the ticking label).
                cx.stop_propagation();
                this.open_dirs.insert(id.clone(), !open);
                cx.notify();
            }));
        // Tablo: tick, twisty, folder, name, so the ticks of a level stand in one column and
        // a folder's files step in under it; Classic: twisty, tick, folder, name.
        let mut name = div().flex().items_center().gap(px(4.)).min_w_0();
        let mut twisty = Some(twisty);
        if tc.compact {
            name = name.children(twisty.take());
        }
        let name = name
            .child(
                crate::theme::svg_icon(if open { "folder-open" } else { "folder" }, 16., p.text_3)
                    .mr(px(2.)),
            )
            .child(div().min_w_0().truncate().child(node.name.clone()))
            .children(pencil)
            .children(copy);
        let tick_gap = if tc.compact { 8. } else { 10. };
        let label: AnyElement = if let Some(field) = renaming {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(tick_gap))
                .child(check_box(all_on, some_on, p))
                .child(field)
                .into_any_element()
        } else if tc.editable {
            div()
                .id(SharedString::from(format!("ft-chk-{}", node.id)))
                .when_some(own_path, |d, path| d.on_action(Self::rename_listener(path, cx)))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(tick_gap))
                .cursor_pointer()
                .key_stop()
                .child(check_box(all_on, some_on, p))
                .child(name)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let dir = this.file_tree.as_ref().and_then(|t| t.top.find(&id_tick));
                    let files: Vec<u32> = dir
                        .map(|d| d.all().iter().map(|f| f.index).collect())
                        .unwrap_or_default();
                    this.set_ticks(&files, !all_on, cx)
                }))
                .into_any_element()
        } else {
            name.flex_1().into_any_element()
        };
        let share = (size > 0).then(|| have as f64 / size as f64);
        let row = div()
            .id(SharedString::from(format!("ft-d-{}", node.id)))
            .flex()
            .items_center()
            .gap(px(8.))
            .pr(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .hover(move |s| s.bg(hover))
            .map(|d| {
                if tc.compact {
                    d.min_h(px(32.))
                        .py(px(2.))
                        .pr(px(16.))
                        .pl(px(16. + depth as f32 * 18.))
                        .border_b_1()
                        .border_color(p.line)
                        .on_hover(self.hover_listener(key.clone(), cx))
                        .on_key_up(self.tab_listener(key.clone(), cx))
                } else {
                    d.min_h(px(30.)).py(px(3.)).pl(px(depth as f32 * 18.))
                }
            })
            .children(twisty)
            .child(label);
        if tc.compact {
            row.child(size_cell(bytes(size), p).min_w(px(56. * scale())))
                .child(progress_cell(
                    format!("ft-dp-{}", node.id),
                    share,
                    some_on || !tc.editable,
                    p,
                ))
                .into_any_element()
        } else {
            let sz = match share {
                Some(s) => format!("{} · {}", percent(s), bytes(size)),
                None => bytes(size),
            };
            row.child(size_cell(sz, p).min_w(px(64.))).into_any_element()
        }
    }

    fn file_row(
        &self,
        f: &TreeFile,
        depth: usize,
        tc: &TreeCtx,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if tc.compact {
            return self.file_row_compact(f, depth, tc, window, cx);
        }
        let p = tc.p;
        let name = f.path.last().cloned().unwrap_or_default();
        let on = tc.sel.contains(&f.index);
        let share = file_share(tc.row(f.index));
        let hover = p.raise;
        let idx = f.index;
        // The file's own path (a filtered list shows it flattened).
        let real = tc
            .row(idx)
            .map_or_else(|| f.path.clone(), |r| r.path.clone());
        let renaming = tc
            .editable
            .then(|| self.rename_field(&real, window, p, cx))
            .flatten();
        let label: AnyElement = if let Some(field) = renaming {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(check_box(on, false, p))
                .child(field)
                .into_any_element()
        } else if tc.editable {
            let pencil =
                self.rename_button(format!("ft-ren-f{idx}"), real.clone(), false, p, cx);
            let copy = self.copy_path_button(
                format!("ft-cp-f{idx}"),
                super::copy_path::disk_path(&tc.folder, &real),
                p,
                cx,
            );
            div()
                .id(SharedString::from(format!("ft-chk-f{idx}")))
                .on_action(Self::rename_listener(real.clone(), cx))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor_pointer()
                .key_stop()
                .child(check_box(on, false, p))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(crate::theme::svg_icon(file_svg(&name), 12., p.text_3))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(if on { p.text } else { p.text_3 })
                                .child(name.clone()),
                        )
                        .child(pencil)
                        .child(copy),
                )
                .on_click(cx.listener(move |this, _, _, cx| this.set_ticks(&[idx], !on, cx)))
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(crate::theme::svg_icon(file_svg(&name), 12., p.text_3))
                .child(div().min_w_0().truncate().child(name.clone()))
                .child(self.copy_path_button(
                    format!("ft-cp-f{idx}"),
                    super::copy_path::disk_path(&tc.folder, &real),
                    p,
                    cx,
                ))
                .into_any_element()
        };
        let bar = share.filter(|_| on).map(|s| {
            div()
                .id(SharedString::from(format!("ft-p-{idx}")))
                .flex_shrink_0()
                .w(px(70.))
                .py(px(4.))
                .child(
                    crate::views::tablo::meters::meter(
                        s as f32,
                        4.,
                        if s >= 1. { p.k } else { p.text },
                        p.piece_miss,
                    )
                    .w_full(),
                )
                .tooltip(ui::tip(percent(s)))
        });
        let act = self.file_actions(f, &name, on, tc, window, cx);
        let row = div()
            .id(SharedString::from(format!("ft-f-{idx}")))
            .py(px(3.))
            .pr(px(12.))
            .pl(px(depth as f32 * 18. + 24.))
            .min_h(px(30.))
            .hover(move |s| s.bg(hover));
        row.flex()
            .items_center()
            .gap(px(8.))
            .child(label)
            .children(bar)
            .when(tc.act_w > 0., |d| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .w(px(tc.act_w))
                        .flex()
                        .justify_end()
                        .children(act),
                )
            })
            .child(size_cell(bytes(f.length), p).w(px(64.)))
            .into_any_element()
    }

    /// Tablo's line of a file (round 13): tick, name, size and how far it is. Under the
    /// pointer (or while its priority's choices are open) the end of the line turns into the
    /// priority and Play, and the pencil and copy follow the name.
    fn file_row_compact(
        &self,
        f: &TreeFile,
        depth: usize,
        tc: &TreeCtx,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = tc.p;
        let name = f.path.last().cloned().unwrap_or_default();
        let on = tc.sel.contains(&f.index);
        let idx = f.index;
        let key = format!("f{idx}");
        let hot = file_line_hot(
            self.line_hot(&key, window, cx),
            self.popup,
            self.popup_gone.get(),
            idx,
        );
        let hover = p.raise;
        // The file's own path (a filtered list shows it flattened).
        let real = tc
            .row(idx)
            .map_or_else(|| f.path.clone(), |r| r.path.clone());
        let renaming = tc
            .editable
            .then(|| self.rename_field(&real, window, p, cx))
            .flatten();
        // The pencil and copy follow the name; in a narrow download's line, where the priority
        // stands too, they take the size's place, so the name is not cut under the pointer (the
        // size is in its tooltip).
        let at_end = tc.narrow && tc.editable;
        let mut tools: Vec<AnyElement> = Vec::new();
        let label: AnyElement = if let Some(field) = renaming {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .when(tc.editable, |d| d.child(check_box(on, false, p)))
                .child(field)
                .into_any_element()
        } else {
            tools = if hot {
                let mut v = Vec::new();
                if tc.editable {
                    v.push(self.rename_button(format!("ft-ren-f{idx}"), real.clone(), false, p, cx));
                }
                v.push(self.copy_path_button(
                    format!("ft-cp-f{idx}"),
                    super::copy_path::disk_path(&tc.folder, &real),
                    p,
                    cx,
                ));
                v
            } else {
                Vec::new()
            };
            let words = div()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(
                    div()
                        .id(SharedString::from(format!("ft-n-{idx}")))
                        .min_w_0()
                        .truncate()
                        .text_color(if on || !tc.editable { p.text } else { p.text_3 })
                        .child(name.clone())
                        .tooltip(ui::tip(format!("{name} · {}", bytes(f.length)))),
                )
                .when(!at_end, |d| d.children(std::mem::take(&mut tools)));
            if tc.editable {
                div()
                    .id(SharedString::from(format!("ft-chk-f{idx}")))
                    .on_action(Self::rename_listener(real.clone(), cx))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .key_stop()
                    .child(check_box(on, false, p))
                    .child(words)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.set_ticks(&[idx], !on, cx)),
                    )
                    .into_any_element()
            } else {
                words.flex_1().into_any_element()
            }
        };
        let high = tc
            .row(idx)
            .is_some_and(|r| r.priority == Priority::High)
            && tc.editable
            && on;
        let size = size_cell(bytes(f.length), p).min_w(px(56. * scale()));
        let row = div()
            .id(SharedString::from(format!("ft-f-{idx}")))
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(32.))
            .py(px(2.))
            .pr(px(16.))
            .pl(px(16. + depth as f32 * 18.))
            .border_b_1()
            .border_color(p.line)
            .debug_selector(move || format!("ft-line-{idx}"))
            .hover(move |s| s.bg(hover))
            .on_hover(self.hover_listener(key.clone(), cx))
            .on_key_up(self.tab_listener(key, cx))
            .child(label);
        let row = if hot {
            let act = self.file_actions(f, &name, on, tc, window, cx);
            row.children(act.map(|a| {
                div()
                    .debug_selector(move || format!("ft-act-{idx}"))
                    .flex_shrink_0()
                    .child(a)
            }))
            .map(|d| {
                if tools.is_empty() {
                    d.child(size)
                } else {
                    d.children(tools)
                }
            })
        } else {
            row.when(high, |d| {
                d.child(
                    div()
                        .id(SharedString::from(format!("ft-hi-{idx}")))
                        .flex_shrink_0()
                        .text_color(p.text_2)
                        .child(icon(glyph::UP, 12.))
                        .tooltip(ui::tip(L("High priority", "Высокий приоритет"))),
                )
            })
            .child(size)
            .child(progress_cell(
                format!("ft-p-{idx}"),
                file_share(tc.row(idx)),
                on || !tc.editable,
                p,
            ))
        };
        row.into_any_element()
    }

    /// Keeps which line of the file list the pointer is over (Tablo shows that line's
    /// controls).
    fn hover_listener(
        &self,
        key: String,
        cx: &mut Context<Self>,
    ) -> impl Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |this, on: &bool, _, cx| {
            if *on {
                if this.file_hover.as_deref() != Some(key.as_str()) {
                    this.file_hover = Some(key.clone());
                    cx.notify();
                }
            } else if this.file_hover.as_deref() == Some(key.as_str()) {
                this.file_hover = None;
                cx.notify();
            }
        })
    }

    /// Whether a compact line shows its controls: the pointer is over it, or the keyboard's
    /// focus is in it.
    fn line_hot(&self, key: &str, window: &Window, cx: &gpui_kit::App) -> bool {
        self.file_hover.as_deref() == Some(key)
            || (self.file_key.as_deref() == Some(key)
                && window.last_input_was_keyboard()
                && self.focus.contains_focused(window, cx))
    }

    /// Tab brought the focus into a line: its controls come, and the next Tab goes on to them.
    fn tab_listener(
        &self,
        key: String,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui_kit::KeyUpEvent, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |this, e: &gpui_kit::KeyUpEvent, _, cx| {
            if e.keystroke.key == "tab" && this.file_key.as_deref() != Some(key.as_str()) {
                this.file_key = Some(key.clone());
                cx.notify();
            }
        })
    }

    /// F2 with the focus on a file's or a folder's line renames it, not the torrent.
    fn rename_listener(
        path: Vec<String>,
        cx: &mut Context<Self>,
    ) -> impl Fn(&RenameTorrent, &mut Window, &mut gpui_kit::App) + 'static {
        cx.listener(move |this, _: &RenameTorrent, window, cx| {
            this.start_rename(path.clone(), window, cx)
        })
    }

    /// `.ft-act`: the priority (Intake, ticked files) and Play for media files.
    fn file_actions(
        &self,
        f: &TreeFile,
        name: &str,
        on: bool,
        tc: &TreeCtx,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = tc.p;
        let media = on && bolttorrent_services::is_media(name);
        let row = tc.row(f.index);
        let prio = (tc.editable && on).then_some(()).and(row).map(|r| {
            let hi = r.priority == Priority::High;
            let idx = f.index;
            let pick: OnPick = Rc::new(move |this: &mut Self, i: usize, cx: &mut Context<Self>| {
                let Some(h) = this.hash.clone() else { return };
                let to = if i == 1 {
                    Priority::High
                } else {
                    Priority::Normal
                };
                let task = this.call(
                    L(
                        "Couldn't change the priority",
                        "Не удалось сменить приоритет",
                    ),
                    move |b| b.set_file_priority(&h, vec![idx], to),
                    cx,
                );
                cx.spawn(
                    async move |this: gpui_kit::WeakEntity<Self>, cx: &mut gpui_kit::AsyncApp| {
                        task.await;
                        let _ = this.update(cx, |this, cx| this.reload_files(cx));
                    },
                )
                .detach();
            });
            let width = match lang() {
                Lang::En | Lang::PtBr => 70.,
                Lang::Ru => 86.,
            };
            self.select_with_popup(
                &format!("ft-prio-{idx}"),
                if hi {
                    L("High", "Высокий")
                } else {
                    L("Normal", "Обычный")
                },
                true,
                hi,
                width,
                Popup::Priority(idx),
                vec![
                    (L("Normal", "Обычный").to_owned(), !hi),
                    (L("High", "Высокий").to_owned(), hi),
                ],
                pick,
                window,
                p,
                cx,
            )
        });
        if !media && prio.is_none() {
            return None;
        }
        let has_prio = prio.is_some();
        let mut act: Div = div().flex().items_center().flex_shrink_0();
        if has_prio {
            act = act.gap(px(6.));
        }
        if let Some(prio) = prio {
            act = act.child(prio);
        }
        if has_prio && !media && tc.play_slot {
            // Play's place, empty (the 26 px button).
            act = act.child(div().w(px(26.)).flex_shrink_0());
        }
        if media {
            let h = tc.hash.clone();
            let idx = f.index;
            let tip = l2(
                format!("Play “{name}”"),
                format!("Смотреть «{name}»"),
                format!("Reproduzir “{name}”"),
            );
            act = act.child(
                icon_button(
                    SharedString::from(format!("ft-play-{idx}")),
                    glyph::PLAY,
                    true,
                    &tip,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(
                        L("Couldn't open the player", "Не удалось открыть плеер"),
                        move |b| b.open_in_player(&h, Some(idx)),
                        cx,
                    );
                })),
            );
        }
        Some(act.into_any_element())
    }
}

/// How much of a file is here (None: the engine did not say, or the file is empty).
fn file_share(f: Option<&FileRow>) -> Option<f64> {
    f.filter(|f| f.length > 0)
        .map(|f| f.have_bytes as f64 / f.length as f64)
}

/// The user's text size against the design's.
fn scale() -> f32 {
    super::panel::text_scale()
}

/// Whether a compact line shows its controls: under the pointer, or while its priority's
/// choices are open or on their way out (they hang under its select).
fn file_line_hot(hovered: bool, popup: Option<Popup>, gone: Option<Popup>, idx: u32) -> bool {
    hovered || popup == Some(Popup::Priority(idx)) || gone == Some(Popup::Priority(idx))
}

/// What a compact line says at its end ([`progress_cell`]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Progress {
    /// Unticked: it is not downloaded.
    Skipped,
    /// The engine said nothing (or the file is empty).
    Unknown,
    /// All here: a faint tick, no bar.
    Done,
    /// Something is left: a short bar and the percent.
    Part(f64),
}

fn progress_of(share: Option<f64>, on: bool) -> Progress {
    match share {
        _ if !on => Progress::Skipped,
        None => Progress::Unknown,
        Some(s) if s >= 1. => Progress::Done,
        Some(s) => Progress::Part(s),
    }
}

/// The end of a compact line, one width in every line so the sizes stand in one column: a
/// 34 px bar and the percent only where something is left to download, a faint tick once all
/// is here, «не качаем» for what is unticked.
fn progress_cell(id: String, share: Option<f64>, on: bool, p: &Palette) -> gpui_kit::Stateful<Div> {
    let pct_w = 38. * scale();
    let cell = div()
        .id(SharedString::from(id))
        .flex_shrink_0()
        .w(px(34. + 8. + pct_w))
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.))
        .whitespace_nowrap()
        .text_size(crate::theme::fs(12.))
        .font_weight(FontWeight::NORMAL)
        .font_features(crate::theme::tnum())
        .text_color(p.text_2);
    match progress_of(share, on) {
        Progress::Skipped => cell.text_color(p.text_3).child(L("skipped", "не качаем")),
        Progress::Unknown => cell,
        Progress::Done => cell
            .text_color(p.text_3)
            .child(icon(glyph::CHECK, 12.))
            .tooltip(ui::tip(L("All here", "Есть целиком"))),
        Progress::Part(s) => cell
            .child(
                div().w(px(34.)).flex_shrink_0().child(
                    crate::views::tablo::meters::meter(s as f32, 3., p.text, p.piece_miss)
                        .w_full(),
                ),
            )
            .child(
                div()
                    .w(px(pct_w))
                    .flex_shrink_0()
                    .flex()
                    .justify_end()
                    .child(percent(s)),
            )
            .tooltip(ui::tip(percent(s))),
    }
}

/// `.ft-sz`: a size at the end of a row.
fn size_cell(text: String, p: &Palette) -> Div {
    div()
        .ml_auto()
        .flex_shrink_0()
        .flex()
        .justify_end()
        .whitespace_nowrap()
        .text_size(crate::theme::fs(12.))
        .font_weight(FontWeight::NORMAL)
        .font_features(crate::theme::tnum())
        .text_color(p.text_3)
        .child(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_wants_every_word_somewhere_in_the_path() {
        let row = |i: u32, path: &[&str]| FileRow {
            index: i,
            path: path.iter().map(|s| s.to_string()).collect(),
            length: 1,
            have_bytes: 0,
            included: true,
            priority: Priority::Normal,
        };
        let rows = [
            row(0, &["Season 1", "E01.mkv"]),
            row(1, &["Season 1", "E01.srt"]),
            row(2, &["Season 2", "E01.MKV"]),
        ];
        assert_eq!(matching(&rows, ""), vec![0, 1, 2]);
        assert_eq!(matching(&rows, "mkv"), vec![0, 2]);
        assert_eq!(matching(&rows, "mkv season 2"), vec![2]);
        assert_eq!(matching(&rows, "SRT"), vec![1]);
        assert!(matching(&rows, "flac").is_empty());
    }

    #[test]
    fn folders_add_up_what_is_ticked_in_them() {
        let row = |i: u32, path: &[&str]| FileRow {
            index: i,
            path: path.iter().map(|s| s.to_string()).collect(),
            length: 10,
            have_bytes: u64::from(i),
            included: true,
            priority: Priority::Normal,
        };
        let rows = [
            row(1, &["Show", "a.mkv"]),
            row(2, &["Show", "Extras", "b.txt"]),
            row(3, &["Show", "Extras", "Deep", "c.txt"]),
        ];
        let t = FileTree::new(&rows);
        assert!(t.media);
        let one = |i: u32| rows.iter().find(|f| f.index == i).map(|f| (f.length, f.have_bytes));
        let mut sums = HashMap::new();
        FileTree::add_up(&t.top, &one, &BTreeSet::from([1, 3]), &mut sums);
        let sum = |files, on, size, have| Ticked {
            files,
            on,
            size,
            have,
        };
        assert_eq!(sums[&t.top.id], sum(3, 2, 20, 4));
        let extras = &t.top.dirs[0];
        assert_eq!(sums[&extras.id], sum(2, 1, 10, 3));
        assert_eq!(folder_path(extras), Some(vec!["Show".into(), "Extras".into()]));
        assert_eq!(folder_path(&extras.dirs[0]).unwrap().last().unwrap(), "Deep");
    }

    /// Round 13, «Файлы» in one line: a bar only where something is left to download.
    #[test]
    fn a_line_ends_with_a_bar_only_while_something_is_left() {
        assert_eq!(progress_of(Some(0.07), true), Progress::Part(0.07));
        assert_eq!(progress_of(Some(0.), true), Progress::Part(0.));
        assert_eq!(progress_of(Some(1.), true), Progress::Done);
        assert_eq!(progress_of(Some(0.5), false), Progress::Skipped);
        assert_eq!(progress_of(None, true), Progress::Unknown);
        // The line's controls stay while its priority's choices are open or leaving.
        assert!(file_line_hot(true, None, None, 3));
        assert!(!file_line_hot(false, None, None, 3));
        assert!(file_line_hot(false, Some(Popup::Priority(3)), None, 3));
        assert!(file_line_hot(false, None, Some(Popup::Priority(3)), 3));
        assert!(!file_line_hot(false, Some(Popup::Priority(4)), None, 3));
    }

    #[test]
    fn media_is_known_by_its_extension() {
        assert!(bolttorrent_services::is_media("01 — part 1.MKV"));
        assert!(bolttorrent_services::is_media("song.flac"));
        assert!(!bolttorrent_services::is_media("readme.txt"));
        assert!(!bolttorrent_services::is_media("mkv"));
    }
}
