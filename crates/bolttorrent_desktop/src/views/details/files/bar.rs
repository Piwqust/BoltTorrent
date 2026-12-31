//! What stands over the files: the search, the order, the ticks and what they do.

use std::cell::Cell;

use gpui_kit::{EntityId, canvas};

use super::*;
use crate::views::{check_files, details::delete_files::apply_and_delete, dialogs::rename_files};

/// The room of a button without words; it answers a little past it.
const ICON_W: f32 = 26.;

/// The least of the lines that has to be left under what stays over them: two.
const LINES_LEFT: f32 = 60.;

/// How high the Files tab is, without the bar with Apply, and how high what stands over its lines: as they were
/// last drawn, 0 before.
#[derive(Clone, Default)]
pub(in crate::views::details) struct HeadRoom(Rc<Cell<(f32, f32)>>);

impl HeadRoom {
    /// What stands over the lines stays while they scroll. In a pane that would show next to nothing but it, it
    /// scrolls away with them, and only Classic's columns stay (`files_pinned_head`). Where the lines stand is the
    /// same either way.
    pub(super) fn stays(&self) -> bool {
        let (tab, head) = self.0.get();
        tab <= 0. || tab - head >= LINES_LEFT
    }

    fn measure(&self, view: EntityId, put: fn(&mut (f32, f32), f32)) -> AnyElement {
        let room = self.clone();
        canvas(
            move |b, window, _| {
                let (was, mut now) = (room.stays(), room.0.get());
                put(&mut now, b.size.height.as_f32());
                room.0.set(now);
                if room.stays() != was {
                    window.on_next_frame(move |_, cx| cx.notify(view));
                }
            },
            |_, _, _, _| (),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    pub(super) fn measure_head(&self, view: EntityId) -> AnyElement {
        self.measure(view, |room, high| room.1 = high)
    }
}

fn text_w(text: &str, weight: FontWeight, window: &Window) -> f32 {
    crate::views::tablo::text_width(window, text, crate::theme::fs(12.), weight).ceil()
}

/// How wide the choice of Tablo's order is.
fn order_w(editable: bool, window: &Window) -> f32 {
    let width = match lang() {
        Lang::Ru => 110.,
        // As wide as the longest of them asks for.
        _ => 92. * longer(&[("Done", "Готово"), ("Priority", "Приоритет"), ("Left", "Осталось")]),
    };
    // Wide enough for the longest of them, as wide as its letters are and at any size of the text.
    let widest = FileKey::ALL.into_iter().filter(|k| editable || k.for_air()).map(|k| {
        crate::views::tablo::text_width(window, k.label(), crate::theme::fs(12.), FontWeight::NORMAL)
    });
    widest.fold(width, |w: f32, label| w.max((label + 32.).ceil()))
}

/// A small quiet button with a drawing and these words.
fn button_w(text: &str, window: &Window) -> f32 {
    44. + text_w(text, FontWeight::SEMIBOLD, window)
}

impl DetailsView {
    /// Classic's header over the file list, its columns over the lines' cells: a name orders
    /// the files by it, a second click turns the order round, an arrow shows which way.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn files_head(
        &self,
        id: &'static str,
        order: FileOrder,
        editable: bool,
        media: bool,
        flat: bool,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let shown = self.file_columns(editable, media, flat, window, cx);
        let (act_w, name_w, spare) = (shown.act_w(), shown.name, shown.spare);
        // (key, width (None: what is left), right-aligned), as `file_row` lays its cells out.
        let mut cols: Vec<(Option<FileKey>, Option<f32>, bool)> = vec![
            (Some(FileKey::Name), None, false),
            (Some(FileKey::Progress), Some(shown.done), false),
        ];
        if act_w > 0. {
            // Air's place for ▶ has no name: its files have no priority.
            cols.push((shown.prio.then_some(FileKey::Priority), Some(act_w), false));
        }
        // «Priority» over the select, which stands at the end of its place, before ▶'s; a long word begins earlier.
        let prio_at = act_w - prio_width() - if media { PLAY_W } else { 0. };
        let prio_at = prio_at.min(act_w - label_w(FileKey::Priority, window));
        cols.push((Some(FileKey::Size), Some(shown.size), true));
        if shown.left {
            cols.push((Some(FileKey::Left), Some(shown.left_w), true));
        }
        let mut head = div()
            .flex_shrink_0()
            .row(8.)
            .h(px(HEAD_H))
            .pl(px(24.))
            .pr(px(12. + spare))
            .border_b_1()
            .border_color(p.line)
            .whitespace_nowrap()
            .text_size(crate::theme::fs(11.5))
            .text_color(p.text_3)
            .font_weight(FontWeight::NORMAL);
        for (key, w, right) in cols {
            let cell = div()
                .h_full()
                .row(3.)
                .overflow_hidden()
                .when(right, |d| d.justify_end())
                .map(|d| match w {
                    None => d.rest(),
                    Some(w) => d.w(px(w)).flex_shrink_0(),
                });
            let Some(key) = key else {
                head = head.child(cell);
                continue;
            };
            // The column it is ordered by says so in colour, not weight: its neighbours stay.
            let on = order.by == key;
            let arrow = on.then(|| {
                let way = if order.descending() {
                    "chevron-down"
                } else {
                    "chevron-up"
                };
                crate::theme::svg_icon(way, 12., p.text).flex_shrink_0()
            });
            let (hover, press) = (p.text_2, p.text);
            let next = order.pick(key);
            let sel = format!("ft-th-{key:?}");
            let cell = cell.when(key == FileKey::Priority, |d| d.pl(px(prio_at.max(0.))));
            head = head.child(
                cell.id(SharedString::from(format!("{id}-{key:?}")))
                    .debug_selector(move || sel.clone())
                    .cursor_pointer()
                    .when(on, |d| d.text_color(p.text))
                    .when(!on, |d| d.hover(move |s| s.text_color(hover)))
                    .active(move |s| s.text_color(press))
                    // In a column dragged narrower than its name the end of the name goes, not its beginning.
                    .child(div().min_w_0().truncate().child(key.label()))
                    .children(arrow)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.update(cx, |m, cx| m.set_file_order(next, cx));
                    })),
            );
        }
        // Each is dragged by its right edge: what is empty at the end gives the difference, then the name.
        let edge = |key, x: f32, w, least, room| super::super::pane::edges::Edge { key, x: x + 4., sign: 1., w, least, room };
        let mut x = 24. + name_w;
        let mut edges = vec![edge(NAME_KEY, x, name_w, NAME_LEAST * scale(), spare)];
        let there = [true, act_w > 0., true, shown.left];
        let widths = [shown.done, act_w, shown.size, shown.left_w];
        for (i, (key, least)) in KEYS.into_iter().zip(least_widths()).enumerate().filter(|(i, _)| there[*i]) {
            x += 8. + widths[i];
            // Air's place for ▶ is as wide as ▶.
            if i != 1 || shown.prio {
                edges.push(edge(key, x, widths[i], least, shown.give));
            }
        }
        self.with_edges(head, id, edges, p, cx).into_any_element()
    }

    /// The Files tab between the tabs and the bar with Apply: `head`, which stays, over what scrolls.
    pub(in crate::views::details) fn files_area(
        &self,
        head: Option<AnyElement>,
        lines: Div,
        cx: &Context<Self>,
    ) -> Div {
        let measure = self.files_room.measure(cx.entity_id(), |room, high| room.0 = high);
        div().relative().flex_1().min_h_0().col().child(measure).children(head).child(lines)
    }

    /// Classic's header pinned over the top of a low pane while the one over the lines is
    /// scrolled out of sight; None while it is in sight (or in Tablo, which has none).
    pub(in crate::views::details) fn files_pinned_head(
        &self,
        t: &Torrent,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if p.look == crate::prefs::Look::Tablo || self.files_room.stays() {
            return None;
        }
        let tree = self.file_tree.as_ref()?;
        // Where the header over the lines begins in the pane's content (it stands right above
        // them), and how far the content is scrolled.
        let at = self.file_lines.top() - HEAD_H;
        let scrolled = -self.scroll.offset().y.as_f32();
        if at <= 0. || scrolled <= at {
            return None;
        }
        let editable = t.kind == Kind::Intake;
        let order = self.file_order(t, cx);
        let flat = self.inputs.as_ref().is_some_and(|i| !i.files_q.read(cx).value().trim().is_empty());
        let head = self.files_head("ft-thp", order, editable, tree.media, flat, window, p, cx);
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bg(p.window_bg())
                .child(head)
                .into_any_element(),
        )
    }

    /// The line over the files: a tick for all of them that a download is asked for (with a filter,
    /// for those it finds), how many there are, Tablo's order, and ▶ for the whole as a playlist.
    /// The filter has a line of its own, and only where there is something to look through. What
    /// can be done with one file shows on its line under the pointer.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn files_bar(
        &self,
        t: &Torrent,
        all: usize,
        found: &Rc<Vec<u32>>,
        q: &str,
        (compact, order, media): (bool, FileOrder, bool),
        q_box: Option<&gpui_kit::Entity<gpui_kit::component::input::InputState>>,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let editable = t.kind == Kind::Intake;
        let shown = if q.is_empty() {
            count(all as u64, ["file", "files"], ["файл", "файла", "файлов"])
        } else {
            Lf!("{found} of {all}", "{found} из {all}", found = found.len())
        };
        // What the line has to hold beside the buttons that can do without their words.
        let mut taken = 24. + text_w(&shown, FontWeight::NORMAL, window);
        let words = div()
            .whitespace_nowrap()
            .text_size(crate::theme::fs(12.))
            .font_features(crate::theme::tnum())
            .text_color(p.text_2)
            .child(shown);
        // The tick stands over those of the files. Without a filter the ticks are counted already:
        // a torrent may have ten thousand of them.
        let of = (!q.is_empty()).then(|| found.clone());
        let (n, ticked) = match (&of, &self.sel) {
            (Some(of), Some(sel)) => (of.len(), of.iter().filter(|i| sel.contains(i)).count()),
            (None, Some(sel)) => (all, sel.len()),
            (_, None) => (0, 0),
        };
        let lead = if editable && n > 0 {
            let every = ticked == n;
            let tip = if every {
                L("Untick all", "Снять все")
            } else {
                L("Tick all", "Отметить все")
            };
            div()
                .named("ft-all")
                .row(8.)
                .cursor_pointer()
                .key_stop()
                .child(check_box(every, ticked > 0 && !every, p))
                .child(words)
                .tooltip(ui::tip(tip))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let files = match &of {
                        Some(of) => of.to_vec(),
                        None => this.files.iter().flatten().map(|f| f.index).collect(),
                    };
                    this.set_ticks(&files, !every, cx)
                }))
                .into_any_element()
        } else {
            words.into_any_element()
        };
        let mut bar = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(8.))
            // Classic's lines begin further in, under their columns' names.
            .pl(px(if compact { 16. } else { 24. }))
            .pr(px(if compact { 16. } else { 12. }))
            .py(px(6.))
            .child(div().flex_grow(1.).flex_shrink_0().child(lead));
        if compact && all > 1 {
            taken += 8. + order_w(editable, window) + 4. + ICON_W;
            bar = bar.child(self.files_order_tools(editable, order, window, p, cx));
        }
        let room = match self.room.filter(|_| compact) {
            Some(room) => room,
            // Classic's line has its ends in the pane's.
            None => self.pane_width(window, cx) - 36.,
        };
        let can_rename = rename_files::can(t);
        let has_playlist = media && !self.tight();
        for _ in [can_rename, has_playlist].into_iter().filter(|there| *there) {
            taken += 8. + ICON_W;
        }
        // Never for a second line: where there is no room for it either, the torrent's menu has it.
        let can_check = check_files::has_files(t) && taken + 8. + ICON_W <= room;
        if can_check {
            taken += 8. + ICON_W;
        }
        let unticked = editable.then(|| self.unticked_button(p, cx)).flatten();
        let unticked_w = unticked.as_ref().map_or(0., |(_, words)| 8. + button_w(words, window));
        // Tablo's panel has no room for it beside the order, Classic's narrow pane none beside the
        // playlist: a line of its own, under the ticks.
        let narrow = taken + unticked_w > room
            || if compact {
                self.room.is_some_and(|r| r < 540. * scale())
            } else {
                self.pane_width(window, cx) < 440. * scale()
            };
        if !narrow {
            taken += unticked_w;
        }
        let mut under = None;
        if let Some((unticked, _)) = unticked {
            if narrow {
                under = Some(div().flex().px(px(if compact { 6. } else { 14. })).pb(px(6.)).child(unticked));
            } else {
                bar = bar.child(unticked);
            }
        }
        // Each with its words where there is room for them, else its drawing alone. The names' go last.
        let rename_w = button_w(rename_files::label(), window) - ICON_W;
        let rename_wide = taken + rename_w <= room
            && match self.room.filter(|_| compact) {
                Some(room) => room >= 640. * scale(),
                None => !compact && self.pane_width(window, cx) >= 560. * scale(),
            };
        if can_check {
            let label = L("Check files", "Проверить файлы");
            let rest = if can_rename { rename_w } else { 0. };
            let wide = (rename_wide || !can_rename) && taken + rest + button_w(label, window) - ICON_W <= room;
            // It stands where it is while they are read: what is beside it does not come under the pointer.
            let can = check_files::can_check_all(t);
            let check = if wide {
                button("dt-check-files", Variant::Quiet, true, Some(glyph::RECHECK), label, !can, p)
            } else {
                icon_button("dt-check-files", glyph::RECHECK, true, label, p).when(!can, |b| b.opacity(0.45))
            };
            let hash = t.info_hash.clone();
            bar = bar.child(check.debug_selector(|| "dt-check-files".into()).when(can, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    // The question is the main window's: it comes up from under this one.
                    let asks = this.model.read(cx).app.as_ref().is_some_and(|a| a.behaviour.confirm_recheck);
                    if this.always_docked && asks {
                        cx.defer(crate::views::mini::show_main);
                    }
                    crate::views::list::actions::check_all_files(&this.model, vec![hash.clone()], cx);
                }))
            }));
        }
        if can_rename {
            let all = |this: &mut Self, _: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                this.rename_many(Vec::new(), cx)
            };
            bar = bar.child(if rename_wide {
                button("dt-rename-files", Variant::Quiet, true, Some(glyph::RENAME), rename_files::label(), false, p)
                    .debug_selector(|| "dt-rename-files".into())
                    .on_click(cx.listener(all))
                    .into_any_element()
            } else {
                icon_button("dt-rename-files", glyph::RENAME, true, rename_files::label(), p)
                    .debug_selector(|| "dt-rename-files".into())
                    .on_click(cx.listener(all))
                    .into_any_element()
            });
        }
        // Where there is no room for it, «⋯» at the foot has it.
        if has_playlist {
            let h = t.info_hash.clone();
            bar = bar.child(
                icon_button(
                    "dt-playlist",
                    glyph::PLAYER,
                    true,
                    L("Open playlist in player", "Плейлист в плеере"),
                    p,
                )
                .debug_selector(|| "dt-playlist".into())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(
                        L("Couldn't open the player", "Не удалось открыть плеер"),
                        move |b| b.files().open_in_player(&h, None),
                        cx,
                    );
                })),
            );
        }
        // Nine files are read faster than a word is typed.
        let filter = q_box.filter(|_| all >= FILTER_FROM || !q.is_empty()).map(|b| {
            let focused = b.focus_handle(cx).is_focused(window);
            div().px(px(16.)).pt(px(6.)).child(ui::input(b, focused, p).max_w(px(420.)))
        });
        div().col().children(filter).child(bar).children(under).into_any_element()
    }

    /// Tablo's order of the files, narrow enough for the panel: what by (a select) and which
    /// way round (↑ ↓, a press turns it).
    fn files_order_tools(
        &self,
        editable: bool,
        order: FileOrder,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let keys: Vec<FileKey> = FileKey::ALL
            .into_iter()
            .filter(|k| editable || k.for_air())
            .collect();
        let choices = keys
            .iter()
            .map(|k| (k.label().to_owned(), *k == order.by))
            .collect();
        let pick: OnPick = Rc::new(move |this: &mut Self, i: usize, cx: &mut Context<Self>| {
            let Some(by) = keys.get(i).copied() else {
                return;
            };
            // Another key starts its own way round; the same one stays as it is.
            let next = if by == order.by {
                order
            } else {
                FileOrder { by, turned: false }
            };
            this.model.update(cx, |m, cx| m.set_file_order(next, cx));
        });
        let width = order_w(editable, window);
        let select = self.select_with_popup(
            "ft-order",
            order.by.label(),
            true,
            false,
            width,
            Popup::FileOrder,
            choices,
            pick,
            window,
            p,
            cx,
        );
        let now = match (order.by, order.descending()) {
            (FileKey::Name, false) => L("From A to Z", "От А до Я"),
            (FileKey::Name, true) => L("From Z to A", "От Я до А"),
            (_, true) => L("The most first", "Сначала больше"),
            (_, false) => L("The least first", "Сначала меньше"),
        };
        let tip = Lf!("{now}. A click turns the order round.", "{now}. Щелчок переворачивает порядок.");
        let turned = FileOrder {
            turned: !order.turned,
            ..order
        };
        let way = icon_button(
            "ft-order-way",
            if order.descending() {
                glyph::DOWN
            } else {
                glyph::UP
            },
            true,
            &tip,
            p,
        )
        .debug_selector(|| "ft-order-way".into())
        .on_click(cx.listener(move |this, _, _, cx| {
            this.model.update(cx, |m, cx| m.set_file_order(turned, cx));
        }));
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(4.))
            .child(select)
            .child(way)
            .into_any_element()
    }

    /// `.dt-apply`: the bar under the tree while the ticks differ from the engine's.
    pub(in crate::views::details) fn render_files_apply(
        &self,
        t: &Torrent,
        window: &Window,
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
        let apply = button(
            "dt-apply",
            Variant::Primary,
            false,
            None,
            L("Apply", "Применить"),
            false,
            p,
        )
        .debug_selector(|| "dt-apply".into())
        .on_click(cx.listener(move |this, _, _, cx| {
            let (hash, h) = (h.clone(), h.clone());
            let sent = this.sel.clone();
            let pick: Vec<u32> = sent.iter().flatten().copied().collect();
            let task = this.call(
                L(
                    "Couldn't change the file selection",
                    "Не удалось сменить выбор файлов",
                ),
                move |b| b.files().set_files(&h, pick),
                cx,
            );
            cx.spawn(
                async move |this: gpui_kit::WeakEntity<Self>, cx: &mut gpui_kit::AsyncApp| {
                    if task.await.is_some() {
                        let _ = this.update(cx, |this, cx| {
                            // Another torrent's ticks by now are not applied yet.
                            if this.hash.as_deref() == Some(hash.as_str()) {
                                // Nor are those made since.
                                this.dirty &= this.sel != sent;
                                this.reload_files(cx);
                            }
                        });
                    }
                },
            )
            .detach();
        }));
        let discard = button(
            "dt-discard",
            Variant::Ghost,
            false,
            None,
            L("Discard", "Отменить"),
            false,
            p,
        )
        .debug_selector(|| "dt-discard".into())
        .on_click(cx.listener(|this, _, _, cx| {
            this.dirty = false;
            this.sel = this
                .files
                .as_ref()
                .map(|r| r.iter().filter(|f| f.included).map(|f| f.index).collect());
            this.files_changed(true);
            this.reload_files(cx);
            cx.notify();
        }));
        // Issue #202: the second button stands before Apply, which keeps its place at the end. Where the line has no
        // room for it, it goes over that with its words.
        let room = self.room.unwrap_or_else(|| self.pane_width(window, cx)) - 32.;
        let width = |label: &str| {
            let text = crate::views::tablo::text_width(window, label, crate::theme::fs(13.), FontWeight::SEMIBOLD);
            text.ceil() + 28. + 8.
        };
        let three = [L("Apply", "Применить"), L("Discard", "Отменить"), apply_and_delete()].map(width);
        let is_wide = room >= three.iter().sum::<f32>() + 260. * scale();
        let unticked = self.unticked_part(!is_wide, p, cx);
        // Issue #178: none at all is a choice too, and what becomes of the torrent is said before it.
        let selected = if empty && unticked.is_some() {
            L("Nothing ticked: the torrent will stop", "Ничего не отмечено: раздача остановится").to_owned()
        } else if empty {
            L(
                "Nothing ticked: the torrent will stop, and its files stay on the disk",
                "Ничего не отмечено: раздача остановится, а\u{a0}файлы останутся на\u{a0}диске",
            )
            .to_owned()
        } else {
            Lf!("{n} selected, {s}", "Выбрано {n}, {s}")
        };
        let least = if empty { 240. } else { 110. };
        let buttons = div().flex().gap(px(8.)).child(discard);
        let (over, line) = match unticked {
            Some((words, delete)) if is_wide => {
                let buttons = buttons.child(delete).child(apply);
                (None, self.apply_part(selected, Some(words), least, buttons, p))
            }
            Some((words, delete)) => {
                let over = self.apply_part(words, None, 110., div().child(delete), p);
                (Some(over), self.apply_part(selected, None, least, buttons.child(apply), p))
            }
            None => (None, self.apply_part(selected, None, least, buttons.child(apply), p)),
        };
        Some(
            div()
                .flex()
                .flex_wrap()
                .gap_x(px(24.))
                .gap_y(px(10.))
                .py(px(12.))
                .px(px(16.))
                .bg(p.surface)
                .border_t_1()
                .border_color(p.line)
                .text_size(crate::theme::fs(13.))
                .children(over)
                .child(line)
                .into_any_element(),
        )
    }

    /// Words and their buttons in the bar with Apply. Two such parts stand side by side, or one
    /// under the other where there is no room; in a narrow panel the buttons go under the words, which have
    /// `least` of room beside them. `more`: a quieter line under the words.
    fn apply_part(&self, words: String, more: Option<String>, least: f32, buttons: Div, p: &Palette) -> Div {
        let w = self.room.map_or(300., |r| (r - 32.).min(300.));
        div()
            .flex_1()
            .min_w(px(w))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                div().flex_1().min_w(px(least * scale())).text_color(p.text_2).child(words).children(
                    more.map(|more| div().text_size(crate::theme::fs(12.)).text_color(p.text_3).child(more)),
                ),
            )
            // At the bottom, so Apply does not move when the words take a second line.
            .child(buttons.flex_shrink_0().ml_auto().self_end())
    }
}
