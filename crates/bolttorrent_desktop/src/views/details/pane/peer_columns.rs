//! The columns of the peers under the user's hand (issue #199), as in Classic's list of torrents: a heading is dragged
//! to another place, its menu hides it and shows the others, and a table wider than the pane scrolls sideways.

use gpui_kit::{DragMoveEvent, FocusHandle, Point};

use super::*;
use crate::layout::{ClassicLayout, PeerColumn, PeerTable};
use crate::views::{classic::ui::quoted, drag};

/// A heading being dragged.
#[derive(Clone, Copy)]
struct Moved(PeerColumn);

/// What of the headings is under way (`Extra::peer_columns`).
#[derive(Default)]
pub(in crate::views::details) struct Columns {
    moving: Option<PeerColumn>,
    /// Where it would land: beside this one, after it or before.
    drop: Option<(PeerColumn, bool)>,
    menu: Option<Menu>,
}

struct Menu {
    at: Point<Pixels>,
    /// The heading it was opened on.
    on: Option<PeerColumn>,
    focus: FocusHandle,
    focused: std::cell::Cell<bool>,
}

impl Columns {
    pub(in crate::views::details) fn close(&mut self) {
        self.menu = None;
    }
}

/// How the columns of this frame are laid out.
pub(super) struct Laid {
    /// With their widths; one of 0 takes what is left.
    pub cols: Vec<(PeerColumn, f32)>,
    /// Those the pane has no room for.
    pub dropped: Vec<PeerColumn>,
    /// The speed that matters less for this torrent.
    pub theirs: PeerColumn,
    /// What the longest address asks for (`DetailsView::peer_name_w`).
    pub name_w: f32,
    /// How wide the table is with its padding, where it is wider than the pane.
    pub wide: Option<f32>,
}

impl DetailsView {
    pub(super) fn peer_table_of<'a>(&self, cx: &'a gpui_kit::App) -> &'a PeerTable {
        &self.model.read(cx).prefs.layout.classic.peer_table
    }

    fn edit_peer_columns(&mut self, edit: impl FnOnce(&mut ClassicLayout), cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.edit_layout(|l| edit(&mut l.classic), cx));
        cx.notify();
    }

    /// A drop that ended outside its targets leaves nothing behind.
    pub(super) fn settle_peer_columns(&mut self, cx: &Context<Self>) {
        if !cx.has_active_drag() {
            (self.extra.peer_columns.moving, self.extra.peer_columns.drop) = (None, None);
        }
    }

    /// Whether a heading is being moved: the edges that resize step aside, they would catch the drop.
    pub(super) fn moves_peer_column(&self) -> bool {
        self.extra.peer_columns.moving.is_some()
    }

    /// The heading `c` with its drag and its menu.
    pub(super) fn peer_heading(
        &self,
        c: PeerColumn,
        cell: gpui_kit::Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<Div> {
        cell.cursor_pointer()
            // It stays behind, faint, while its ghost travels.
            .when(self.extra.peer_columns.moving == Some(c), |d| d.opacity(0.4))
            .on_drag(Moved(c), move |_, at, _, cx| drag::Ghost::new(c.label(), Some("grip-vertical"), at, cx))
            .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<Moved>, _, cx| {
                let moving = Some(ev.drag(cx).0);
                let state = &mut this.extra.peer_columns;
                let (at, b) = (ev.event.position, ev.bounds);
                let drop = if b.contains(&at) { Some((c, at.x > b.center().x)) } else { state.drop };
                if (state.moving, state.drop) != (moving, drop) {
                    (state.moving, state.drop) = (moving, drop);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.open_peer_columns(Some(c), ev.position, cx);
                }),
            )
    }

    /// The line of headings: where one is dropped, and the menu beside them.
    pub(super) fn peer_headings(&self, head: Div, cols: &[(PeerColumn, f32, f32)], p: &Palette, cx: &mut Context<Self>) -> Div {
        let mark = self.extra.peer_columns.drop.and_then(|(target, after)| {
            let (_, x, w) = cols.iter().find(|c| c.0 == target)?;
            Some(drag::marker(true, p.select).left(px(if after { x + w + 4. } else { x - 6. })))
        });
        head.on_drag_move(cx.listener(|this, ev: &DragMoveEvent<Moved>, _, cx| {
            if !ev.bounds.contains(&ev.event.position) && this.extra.peer_columns.drop.take().is_some() {
                cx.notify();
            }
        }))
        .on_drop(cx.listener(|this, m: &Moved, _, cx| {
            let c = m.0;
            this.extra.peer_columns.moving = None;
            if let Some((target, after)) = this.extra.peer_columns.drop.take() {
                this.edit_peer_columns(|l| l.peer_table.move_column(c, target, after), cx);
            }
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.open_peer_columns(None, ev.position, cx);
            }),
        )
        .children(mark)
    }

    /// The button over the table: the same menu for those who do not press the right button, and it says what has no
    /// room.
    pub(super) fn peer_columns_button(&self, dropped: &[PeerColumn], p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let tip = if dropped.is_empty() {
            L("Columns", "Колонки").to_owned()
        } else {
            let names: Vec<&str> = dropped.iter().map(|c| c.label()).collect();
            Lf!("Columns. No room here for: {names}", "Колонки. Здесь не поместились: {names}", names = names.join(crate::i18n::comma()))
        };
        let (hover, ink) = (p.raise_2, p.text);
        div()
            .named("pane-peers-columns")
            .size(px(24.))
            .rounded(theme::r(5.))
            .middle()
            .text_color(if dropped.is_empty() { p.text_3 } else { p.text_2 })
            .cursor_pointer()
            .key_stop()
            .hover(move |s| s.bg(hover).text_color(ink))
            .child(theme::svg_icon_inherit("columns-3", 14.))
            .tooltip(ui::tip(tip))
            .on_click(cx.listener(|this, ev: &gpui_kit::ClickEvent, _, cx| {
                this.open_peer_columns(None, ev.position(), cx);
            }))
            .into_any_element()
    }

    fn open_peer_columns(&mut self, on: Option<PeerColumn>, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.extra.peer_columns.menu =
            Some(Menu { at, on, focus: cx.focus_handle(), focused: std::cell::Cell::new(false) });
        cx.notify();
    }

    fn close_peer_columns(&mut self, cx: &mut Context<Self>) {
        self.extra.peer_columns.close();
        cx.notify();
    }

    /// The menu of the headings. It stays while columns are ticked.
    pub(super) fn peer_columns_menu(
        &self,
        dropped: &[PeerColumn],
        window: &Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.extra.peer_columns.menu.as_ref()?;
        let table = self.peer_table_of(cx).clone();
        let sep = || div().h(px(1.)).mx(px(8.)).my(px(4.)).bg(p.line);
        let mut card = ui::popup_card("peer-columns", 230., true, p).debug_selector(|| "peer-columns".into());
        if let Some(c) = menu.on.filter(|c| *c != PeerColumn::Addr && !table.hidden.contains(c)) {
            let label = Lf!("Hide {column}", "Скрыть {column}", column = quoted(c.label()));
            card = card
                .child(
                    ui::popup_item("peer-columns-hide", &label, false, true, p)
                        .debug_selector(|| "peer-columns-hide".into())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.edit_peer_columns(|l| l.peer_table.toggle_column(c), cx);
                            this.close_peer_columns(cx);
                        })),
                )
                .child(sep());
        }
        for c in table.columns.iter().copied() {
            let on = !table.hidden.contains(&c);
            let stays = c == PeerColumn::Addr;
            let id = format!("peer-column-{c:?}");
            let line = ui::popup_item(id.clone(), c.label(), on, !stays, p)
                .debug_selector(move || id)
                .when(stays, |d| d.text_color(p.text_3))
                .when(dropped.contains(&c), |d| {
                    d.child(div().flex_shrink_0().text_color(p.text_3).child(L("no room", "нет места")))
                })
                .when(!stays, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        this.edit_peer_columns(|l| l.peer_table.toggle_column(c), cx)
                    }))
                });
            card = card.child(line);
        }
        card = card
            .child(sep())
            .child(
                ui::popup_item(
                    "peer-columns-wide",
                    L("Scroll sideways, hide nothing", "Прокручивать вбок, а не прятать"),
                    table.wide,
                    true,
                    p,
                )
                .debug_selector(|| "peer-columns-wide".into())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.edit_peer_columns(|l| l.peer_table.wide = !l.peer_table.wide, cx)
                })),
            )
            .child(
                ui::popup_item("peer-columns-reset", L("Reset the columns", "Сбросить колонки"), false, true, p)
                    .debug_selector(|| "peer-columns-reset".into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.edit_peer_columns(ClassicLayout::reset_peer_columns, cx);
                        this.close_peer_columns(cx);
                    })),
            );
        let esc = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            window.focus(&this.peers_focus, cx);
            this.close_peer_columns(cx);
        };
        let place = (menu.at, &menu.focus, &menu.focused);
        Some(ui::menu_at("peer-columns-menu", place, card, esc, Self::close_peer_columns, window, cx))
    }
}
