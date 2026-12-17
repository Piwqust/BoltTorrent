//! The sidebar (`.t-side`, 214 px unless the user drags its edge): the status groups, the two
//! networks (the tab switch), categories and trackers, each with its count. The chosen item of
//! a section sits in a framed highlight that slides from item to item.
//!
//! The sections are the user's to arrange: a click on a section's name folds it, a drag moves
//! it among the others, a right click offers the same and hiding it (Settings → «Раскладка»
//! brings hidden ones back).

use crate::theme::KeyStop as _;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, Context, Div, DragMoveEvent, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, Link},
    i18n::L,
    layout::Section,
    model::SettingsSection,
    tabs::TabId,
    theme::{self, Palette},
    views::{
        drag,
        list::find::{self, TrackerFilter},
    },
};

use super::{
    ClassicView, Frame, Pop, Status,
    ui::{self, cat_color, tok},
};

/// A section of the sidebar being dragged to another place.
#[derive(Clone, Copy)]
pub(super) struct SectionMove(Section);

fn section_name(s: Section) -> &'static str {
    s.name()
}

/// Height of an item and the step between items (`.t-f` and the 1 px gap of `.t-side`).
const ITEM_H: f32 = 29.;
const PITCH: f32 = 30.;

/// What an item shows on its left.
enum Mark {
    Icon(&'static str, Hsla),
    Dot(Hsla),
    Tag(Hsla),
}

type OnClick = Rc<dyn Fn(&mut ClassicView, &mut Context<ClassicView>)>;

struct Item {
    mark: Mark,
    label: String,
    count: usize,
    on: bool,
    click: OnClick,
    /// The torrents of a filter, for its right-click menu (start, stop, remove them all).
    pass: Option<super::filter_acts::Pass>,
}

fn status_mark(s: Status, p: &Palette) -> Mark {
    match s {
        Status::All => Mark::Icon("layers", p.text),
        Status::Downloading => Mark::Icon("circle-arrow-down", p.blue),
        Status::Seeding => Mark::Icon("circle-arrow-up", p.green),
        Status::Completed => Mark::Icon("circle-check", p.green),
        Status::Paused => Mark::Icon("circle-pause", p.gray),
        Status::Queued => Mark::Icon("clock", p.gray),
        Status::Checking => Mark::Icon("scan-search", p.amber),
        Status::Errors => Mark::Icon("triangle-alert", p.red),
    }
}

impl ClassicView {
    /// `.t-lab`: a section's small upper-case name, with something on its right. A click
    /// folds the section, a drag moves it, a right click opens its menu.
    fn label(
        &self,
        s: Section,
        right: Option<AnyElement>,
        folded: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (hover, press) = (p.text_2, p.text);
        div()
            .id(SharedString::from(format!("cl-lab-{s:?}")))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .pt(px(12.))
            .pb(px(5.))
            .px(px(10.))
            .text_size(theme::fs(10.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text_3)
            .cursor_pointer()
            .key_stop()
            .hover(move |st| st.text_color(hover))
            .active(move |st| st.text_color(press))
            .child(theme::svg_icon_inherit(
                if folded {
                    "chevron-right"
                } else {
                    "chevron-down"
                },
                12.,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(section_name(s).to_uppercase()),
            )
            .children(right)
            .tooltip(ui::tip(if folded {
                L(
                    "Unfold · drag to move · right click for more",
                    "Развернуть · перетащите, чтобы переставить · правый щелчок — ещё",
                )
            } else {
                L(
                    "Fold · drag to move · right click for more",
                    "Свернуть · перетащите, чтобы переставить · правый щелчок — ещё",
                )
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit_layout(cx, |l| l.toggle_fold(s));
            }))
            .on_drag(SectionMove(s), move |_, at, _, cx| {
                drag::Ghost::new(section_name(s), Some("grip-vertical"), at, cx)
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    this.section_menu(s, ev.position, window, cx);
                }),
            )
            .into_any_element()
    }

    fn section_menu(
        &mut self,
        s: Section,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let l = self.layout(cx);
        let i = l.sections.iter().position(|x| *x == s).unwrap_or(0);
        let last = l.sections.len().saturating_sub(1);
        let folded = l.folded(s);
        let items = vec![
            Pop::item(
                if folded {
                    L("Unfold", "Развернуть")
                } else {
                    L("Fold", "Свернуть")
                },
                Some(if folded {
                    "chevron-down"
                } else {
                    "chevron-right"
                }),
                move |this, _, cx| this.edit_layout(cx, |l| l.toggle_fold(s)),
            ),
            Pop::Item {
                label: L("Move up", "Выше").into(),
                icon: Some("circle-chevron-up"),
                checked: false,
                disabled: i == 0,
                run: Rc::new(move |this, _, cx| this.edit_layout(cx, |l| l.step_section(s, true))),
            },
            Pop::Item {
                label: L("Move down", "Ниже").into(),
                icon: Some("circle-chevron-down"),
                checked: false,
                disabled: i >= last,
                run: Rc::new(move |this, _, cx| this.edit_layout(cx, |l| l.step_section(s, false))),
            },
            Pop::item(
                L("Hide the section", "Скрыть раздел"),
                Some("eye-off"),
                move |this, _, cx| this.edit_layout(cx, |l| l.toggle_section(s)),
            ),
            Pop::Sep,
            Pop::item(
                L("Layout settings…", "Настроить раскладку…"),
                Some("layout-dashboard"),
                |this, _, cx| {
                    this.model.update(cx, |m, cx| {
                        m.open_settings(true, Some(SettingsSection::Layout), cx)
                    });
                },
            ),
        ];
        self.popup(at, items, window, cx);
    }

    /// While a section is dragged, the one under the pointer takes it before or after itself.
    fn section_drag_over(
        &mut self,
        s: Section,
        ev: &DragMoveEvent<SectionMove>,
        cx: &mut Context<Self>,
    ) {
        let b = ev.bounds;
        let at = ev.event.position;
        if !b.contains(&at) {
            return;
        }
        let after = at.y > b.center().y;
        if self.section_drop != Some((s, after)) {
            self.section_drop = Some((s, after));
            cx.notify();
        }
    }

    /// One section: its items over the highlight, which stands on the chosen one.
    /// One Tab stop: ↑ and ↓ choose the next item.
    fn section(
        &self,
        id: &str,
        items: Vec<Item>,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<Div> {
        let tk = tok(p);
        let on = items.iter().position(|i| i.on);
        // The highlight stands on the chosen item at once: the filters are clicked all day long,
        // and a highlight sliding after every click only got in the way.
        let shown: f32 = if on.is_some() { 1. } else { 0. };
        let y = on.map_or(0., |i| i as f32 * PITCH);
        let clicks: Vec<_> = items.iter().map(|i| i.click.clone()).collect();
        let keys = cx.listener(move |this, e: &gpui_kit::KeyDownEvent, _, cx| {
            let down = match e.keystroke.key.as_str() {
                "down" => true,
                "up" => false,
                _ => return,
            };
            if e.keystroke.modifiers.modified() {
                return;
            }
            cx.stop_propagation();
            let next = match on {
                None if down => 0,
                None => clicks.len().saturating_sub(1),
                Some(i) if down => i + 1,
                Some(i) => i.wrapping_sub(1),
            };
            if let Some(click) = clicks.get(next) {
                click(this, cx);
            }
        });
        let mut list = div()
            .id(SharedString::from(format!("cl-sec-{id}")))
            .debug_selector(|| format!("cl-sec-{id}"))
            .rounded(theme::r(7.))
            .key_stop()
            .on_key_down(keys)
            .relative()
            .flex()
            .flex_col()
            .gap(px(1.))
            .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(y))
                .h(px(ITEM_H))
                .rounded(theme::r(7.))
                .bg(tk.card2.opacity(shown))
                .border_1()
                .border_color(p.line_2.opacity(shown))
                .when(!p.dark, |d| {
                    d.shadow(vec![gpui_kit::BoxShadow {
                        color: gpui_kit::black().opacity(0.04 * shown),
                        offset: gpui_kit::point(px(0.), px(1.)),
                        blur_radius: px(2.),
                        spread_radius: px(0.),
                        inset: false,
                    }])
                }),
        );
        for (i, it) in items.into_iter().enumerate() {
            let (hover_bg, press_bg) = (p.raise_2, p.raise_3);
            let fg = if it.on { p.text } else { p.text_2 };
            let mark = match it.mark {
                // The chosen filter's icon is filled; dots and tags sit in the icons' 16 px.
                Mark::Icon(name, c) => theme::svg_icon_as(name, 16., c, it.on).into_any_element(),
                Mark::Dot(c) => div()
                    .flex_shrink_0()
                    .mx(px(4.))
                    .size(px(8.))
                    .rounded_full()
                    .bg(c)
                    .into_any_element(),
                Mark::Tag(c) => div()
                    .flex_shrink_0()
                    .mx(px(3.5))
                    .size(px(9.))
                    .rounded(theme::r(3.))
                    .bg(c)
                    .into_any_element(),
            };
            let click = it.click.clone();
            let pass = it.pass.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("cl-side-{id}-{i}")))
                    .relative()
                    .h(px(ITEM_H))
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .px(px(10.))
                    .rounded(theme::r(7.))
                    .text_color(fg)
                    .cursor_pointer()
                    .when(!it.on, |d| {
                        d.hover(move |s| s.bg(hover_bg))
                            .active(move |s| s.bg(press_bg))
                    })
                    .child(mark)
                    .child(div().flex_1().min_w_0().truncate().child(it.label))
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_size(theme::fs(11.5))
                            .text_color(p.text_3)
                            .child(it.count.to_string()),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| click(this, cx)))
                    .when_some(pass, |d, pass| {
                        d.on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                this.filter_menu(pass.clone(), ev.position, window, cx);
                            }),
                        )
                    }),
            );
        }
        list
    }

    pub(super) fn render_side(&self, f: &Frame, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let stats = f.stats_open;

        // Status.
        let statuses: Vec<Item> = Status::ALL
            .into_iter()
            .map(|s| Item {
                mark: status_mark(s, &p),
                label: s.label().to_owned(),
                count: f.all.iter().filter(|t| s.passes(t)).count(),
                on: !stats && self.status == s,
                click: Rc::new(
                    move |this: &mut ClassicView, cx: &mut Context<ClassicView>| {
                        this.status = s;
                        this.model.update(cx, |m, cx| {
                            m.close_stats(cx);
                            m.set_picked(Vec::new(), cx);
                        });
                        cx.notify();
                    },
                ),
                pass: Some(Rc::new(move |t: &crate::api::Torrent| s.passes(t))),
            })
            .collect();

        // Networks: the tab switch.
        let vpn = match m.snap.as_deref().map(|s| &s.link) {
            Some(Link::Up { adapter, .. }) => adapter.clone(),
            _ => m
                .adapter_name()
                .unwrap_or_else(|| L("Adapter", "Адаптер").to_owned()),
        };
        // In the user's order and names; merged, «all» first and the networks filter it. «All»
        // is no third network: it has the merged tab's icon, as «Все» of the statuses has its
        // own, not a network's dot.
        let merged = m.merged();
        let net = self.net;
        let mut nets: Vec<Item> = Vec::new();
        if merged {
            nets.push(Item {
                mark: Mark::Icon(TabId::All.icon(), p.text),
                label: m.tab_name(TabId::All),
                count: m.list_torrents().len(),
                on: !stats && net.is_none(),
                click: Rc::new(
                    move |this: &mut ClassicView, cx: &mut Context<ClassicView>| {
                        this.net = None;
                        this.model.update(cx, |m, cx| m.close_stats(cx));
                        cx.notify();
                    },
                ),
                pass: None,
            });
        }
        let order: Vec<Kind> = m.tabs().order.iter().filter_map(|t| t.kind()).collect();
        for k in order {
            let name = m.kind_name(k);
            nets.push(Item {
                mark: Mark::Dot(if k == Kind::Intake { p.blue } else { p.green }),
                label: match k {
                    // No adapter was ever chosen: none to name.
                    Kind::Air if !m.needs_adapter() => format!("{name} · {vpn}"),
                    _ => name,
                },
                count: m.torrents_of(k).len(),
                on: !stats && if merged { net == Some(k) } else { f.mode == k },
                click: Rc::new(
                    move |this: &mut ClassicView, cx: &mut Context<ClassicView>| {
                        if this.model.read(cx).merged() {
                            this.net = Some(k);
                        }
                        this.model.update(cx, |m, cx| m.set_mode(k, cx));
                        cx.notify();
                    },
                ),
                pass: None,
            });
        }

        // Categories: those of Settings, then those only torrents have.
        let mut cats: Vec<String> = m
            .snap
            .as_deref()
            .map(|s| {
                s.settings
                    .categories
                    .iter()
                    .map(|c| c.name.clone())
                    .collect()
            })
            .unwrap_or_default();
        for t in &f.all {
            if let Some(c) = &t.category
                && !cats.contains(c)
            {
                cats.push(c.clone());
            }
        }
        let cat_items: Vec<Item> = cats
            .into_iter()
            .map(|c| {
                let count = f
                    .all
                    .iter()
                    .filter(|t| t.category.as_deref() == Some(c.as_str()))
                    .count();
                let name = c.clone();
                let of = c.clone();
                Item {
                    pass: Some(Rc::new(move |t: &crate::api::Torrent| {
                        t.category.as_deref() == Some(of.as_str())
                    })),
                    mark: Mark::Tag(cat_color(&c, &p)),
                    // Statistics in the main area: no filter of the list is lit, as above.
                    on: !stats && self.category.as_deref() == Some(c.as_str()),
                    label: c,
                    count,
                    click: Rc::new(
                        move |this: &mut ClassicView, cx: &mut Context<ClassicView>| {
                            // A second click lets the filter go; from Statistics (where it is
                            // not lit) a click shows the list with it.
                            let lit = !this.model.read(cx).stats_open
                                && this.category.as_deref() == Some(name.as_str());
                            this.category = if lit { None } else { Some(name.clone()) };
                            this.model.update(cx, |m, cx| m.close_stats(cx));
                            cx.notify();
                        },
                    ),
                }
            })
            .collect();

        // Trackers (qBittorrent's tracker filter): trackerless, tracker error, other error and
        // warning, then the sites, the busiest first. The groups show once a torrent has a
        // tracker; a group without torrents is faint but there, as in qBittorrent.
        let refs: Vec<&crate::api::Torrent> = f.all.to_vec();
        let any_tracker = f.all.iter().any(|t| !t.trackers.is_empty());
        let tracker_items: Vec<Item> = if any_tracker {
            find::tracker_groups(&refs, 8, self.tracker.as_ref())
        } else {
            Vec::new()
        }
        .into_iter()
        .map(|(tf, count)| {
            let color = match &tf {
                TrackerFilter::TrackerError | TrackerFilter::OtherError if count > 0 => p.red,
                TrackerFilter::Warning if count > 0 => p.amber,
                _ => p.text_3,
            };
            let (pick, of) = (tf.clone(), tf.clone());
            Item {
                mark: Mark::Icon(tf.icon(), color),
                on: !stats && self.tracker.as_ref() == Some(&tf),
                label: tf.label(),
                count,
                click: Rc::new(
                    move |this: &mut ClassicView, cx: &mut Context<ClassicView>| {
                        let lit = !this.model.read(cx).stats_open
                            && this.tracker.as_ref() == Some(&pick);
                        this.tracker = if lit { None } else { Some(pick.clone()) };
                        this.model.update(cx, |m, cx| m.close_stats(cx));
                        cx.notify();
                    },
                ),
                pass: Some(Rc::new(move |t: &crate::api::Torrent| of.passes(t))),
            }
        })
        .collect();

        let (hover, hover_bg, press_bg) = (p.text, p.raise_2, p.raise_3);
        // A 20 px target for a sign of a few pixels, as wide as the label line is high.
        let add_cat = div()
            .id("cl-side-add-cat")
            .flex_shrink_0()
            .size(px(20.))
            .my(px(-4.))
            .mr(px(-4.))
            .rounded(theme::r(5.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .key_stop()
            .hover(move |s| s.text_color(hover).bg(hover_bg))
            .active(move |s| s.text_color(hover).bg(press_bg))
            .child(theme::svg_icon_inherit("plus", 12.))
            .tooltip(ui::tip(L(
                "Categories are in Settings → Downloads",
                "Категории — в настройках, раздел «Загрузки»",
            )))
            .on_click(cx.listener(|this, _, _, cx| {
                cx.stop_propagation();
                this.model.update(cx, |m, cx| {
                    m.open_settings(true, Some(SettingsSection::Downloads), cx)
                });
            }))
            .into_any_element();

        let l = self.layout(cx);
        let (mut statuses, mut nets, mut cat_items, mut tracker_items) = (
            Some(statuses),
            Some(nets),
            Some(cat_items),
            Some(tracker_items),
        );
        let mut add_cat = Some(add_cat);
        let mut side = div()
            .id("cl-side")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.side_scroll)
            .key_scroll(&self.side_scroll)
            .bg(p.bg_2)
            .border_r_1()
            .border_color(p.line)
            .px(px(8.))
            .pt(px(0.))
            .pb(px(12.))
            .flex()
            .flex_col()
            .on_drop(cx.listener(|this, m: &SectionMove, _, cx| {
                if let Some((target, after)) = this.section_drop.take() {
                    let s = m.0;
                    this.edit_layout(cx, |l| l.move_section(s, Some(target), after));
                }
                cx.notify();
            }));
        for s in l.shown_sections() {
            let folded = l.folded(s);
            let body: Option<AnyElement> = match s {
                Section::Status => statuses
                    .take()
                    .map(|it| self.section("status", it, &p, cx).into_any_element()),
                Section::Network => nets
                    .take()
                    .map(|it| self.section("net", it, &p, cx).into_any_element()),
                Section::Categories => cat_items.take().map(|it| {
                    if it.is_empty() {
                        div()
                            .px(px(10.))
                            .py(px(4.))
                            .text_size(theme::fs(11.5))
                            .text_color(p.text_3)
                            .child(L("None yet", "Пока нет"))
                            .into_any_element()
                    } else {
                        self.section("cat", it, &p, cx).into_any_element()
                    }
                }),
                Section::Trackers => tracker_items
                    .take()
                    .filter(|it| !it.is_empty())
                    .map(|it| self.section("trk", it, &p, cx).into_any_element()),
            };
            // Trackers show only once a torrent has one.
            let Some(body) = body else { continue };
            let right = if s == Section::Categories {
                add_cat.take()
            } else {
                None
            };
            let marker = match self.section_drop {
                Some((t, after)) if t == s => Some(drag::marker(false, p.blue).map(|m| {
                    if after {
                        m.bottom(px(-1.))
                    } else {
                        m.top(px(3.))
                    }
                })),
                _ => None,
            };
            side = side.child(
                div()
                    .id(SharedString::from(format!("cl-sec-{s:?}")))
                    .relative()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .on_drag_move(cx.listener(
                        move |this, ev: &DragMoveEvent<SectionMove>, _, cx| {
                            this.section_drag_over(s, ev, cx)
                        },
                    ))
                    .child(self.label(s, right, folded, &p, cx))
                    .when(!folded, |d| d.child(body))
                    .children(marker),
            );
        }
        div()
            .relative()
            .flex_shrink_0()
            .w(px(width))
            .h_full()
            .child(side)
            .children(crate::views::dialogs::scroll_thumb(
                &self.side_scroll,
                p.line_2,
            ))
            .into_any_element()
    }
}
