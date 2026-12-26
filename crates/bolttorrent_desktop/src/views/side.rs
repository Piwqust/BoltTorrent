//! The side column (components/Side.tsx, `.rcol` of app.css), 384 px wide (300 in a narrow
//! window) unless the user drags its edge; on the right or the left as the layout has it; in
//! the table view it opens on demand. With a torrent selected the column holds its details
//! instead (`views::details`, the panel).
//!
//! What it tells with nothing selected, the more pressing first, and nothing the tiles over the list say
//! already: what needs attention, what comes next and when, what was finished lately (a press opens the
//! folder), the rules new downloads go by, changed right there, with the room on their disk, and the
//! last of the log. Air has its upload by day and its Full / Quiet speed in the place of the
//! downloads' part. What to do when everything is downloaded stands here only while no tile over the
//! list has that choice.
//!
//! The words and numbers are read with each snapshot (`side/facts.rs`) and the column is drawn when they
//! change, not each time. A line that does something on a press says so: a hand, and a plate that comes
//! in under the pointer; the others have neither. In `side/`: `facts`, `log`, `rules`.

mod facts;
mod log;
mod rules;

use crate::motion::{alive, touch::Touch as _};
use crate::views::{popup::RightMenu as _, right};
use crate::theme::Words as _;
use crate::theme::KeyStop as _;
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant, UNIX_EPOCH},
};

use gpui_kit::{
    AnyElement, App, AppContext as _, BoxShadow, Context, Div, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, point,
    prelude::FluentBuilder as _, px, rgba,
};

use crate::{
    api::{AfterDone, ContentHint, DiskRoom, Kind, SpeedMode, StateName, Torrent},
    format::{ago, bytes, journal_time, ratio, speed},
    i18n::{L, Lf},
    model::{AppModel, SettingsSection},
    prefs::Look,
    present::{content_glyph, event_for},
    theme::{self, Palette, glyph},
    views::{after::After as _, heatmap::HeatmapView, tip::tip},
};

use facts::{After, Facts, Finished, Next, Room, Rules, Trouble};

/// The room on the disk of new downloads is asked again after so long.
const ROOM_EVERY: Duration = Duration::from_secs(30);

pub struct SideView {
    model: Entity<AppModel>,
    heatmap: Entity<HeatmapView>,
    scroll: ScrollHandle,
    /// What it tells, as last read (`read`).
    facts: Facts,
    /// The log as last gathered, and what it was gathered from.
    log: (Option<LogKey>, Vec<log::Group>),
    /// The disk of new downloads: its folder, what it answered, and when it was asked.
    room: Option<(String, DiskRoom)>,
    asked: Option<(String, Instant)>,
    /// The line under the pointer.
    hovered: Option<SharedString>,
}

/// What the log's words depend on: while it is the same the events are not gathered again.
type LogKey = (Kind, crate::i18n::Lang, u64, (usize, u64, usize), usize);

impl SideView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |this, _, cx| {
            if this.read(cx) {
                cx.notify();
            }
        })
        .detach();
        cx.observe_global::<Palette>(|_, cx| cx.notify()).detach();
        let heatmap = cx.new(|cx| HeatmapView::new(model.clone(), cx));
        Self {
            model,
            heatmap,
            scroll: ScrollHandle::new(),
            facts: Facts::default(),
            log: (None, Vec::new()),
            room: None,
            asked: None,
            hovered: None,
        }
    }

    /// Reads what the column tells; true when it is not what it told before. Out of sight it reads
    /// nothing: it does when it is drawn.
    fn read(&mut self, cx: &mut Context<Self>) -> bool {
        let m = self.model.read(cx);
        let there = m.look() == Look::Tablo && !m.stats_open && m.column_shown();
        if !there || (m.tablo_panel() && m.selected_torrent().is_some()) {
            return false;
        }
        let (now, mode) = (now_unix(), m.mode);
        let hidden = m.journal.events.iter().filter(|e| e.hidden).count();
        let events = (m.journal.events.len(), m.journal.events.first().map_or(0, |e| e.id), hidden);
        let torrents = m.snap.as_deref().map_or(0, |s| s.torrents.len());
        let key = (mode, crate::i18n::lang(), now / 60, events, torrents);
        if self.log.0 != Some(key) {
            self.log = (Some(key), log::gather(&log::of_tab(m, mode), now));
        }
        let facts = Facts::of(m, self.room.as_ref(), self.log.1.clone(), now);
        self.ask_room(cx);
        if self.facts == facts {
            return false;
        }
        self.facts = facts;
        true
    }

    /// Asks how much room the disk of new downloads has, now and then while the column is looked at.
    fn ask_room(&mut self, cx: &mut Context<Self>) {
        let m = self.model.read(cx);
        let Some(folder) = m.app.as_ref().map(|a| a.download_dir.clone()) else { return };
        let fresh = |(of, at): &(String, Instant)| *of == folder && at.elapsed() < ROOM_EVERY;
        if m.mode != Kind::Intake || self.asked.as_ref().is_some_and(fresh) {
            return;
        }
        let call = m.backend().disks().disk_room(&folder);
        self.asked = Some((folder.clone(), Instant::now()));
        cx.after(call, move |this, room, cx| {
            this.room = room.ok().flatten().map(|r| (folder, r));
            if this.read(cx) {
                cx.notify();
            }
        });
    }
}

// ---- small controls (ui.tsx) -------------------------------------------------------------------

fn shadow(color: u32, y: f32, blur: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// `.card`: a raised box with a title, an optional icon, and on the right a note or a way further.
fn card(title: &str, svg: Option<&'static str>, aside: Option<AnyElement>, p: &Palette) -> Div {
    div()
        .col()
        .flex_shrink_0()
        .bg(p.bg_2)
        .border_1()
        .border_color(p.line)
        .rounded(theme::r(16.))
        .pt(px(10.))
        .px(px(14.))
        .pb(px(11.))
        .child(
            div()
                .flex()
                // The note goes under a title it has no room beside (big text).
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_x_2()
                .mb(px(6.))
                .child(
                    div()
                        .min_h(theme::fs(22.))
                        .row(7.)
                        .when_some(svg, |this, name| {
                            this.child(theme::svg_icon(name, 16., p.text_3))
                        })
                        .child(
                            div()
                                .text_size(theme::fs(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.text)
                                .child(title.to_owned()),
                        ),
                )
                .children(aside),
        )
}

/// The quiet note on the right of a card's title.
fn aside(text: String, p: &Palette) -> AnyElement {
    div()
        .flex_shrink_0()
        .text_size(theme::fs(12.))
        .font_features(theme::tnum())
        .text_color(p.text_3)
        .whitespace_nowrap()
        .child(text)
        .into_any_element()
}

/// The way further on the right of a card's title: «Show all ›».
fn action(id: &'static str, label: &'static str, p: &Palette) -> Stateful<Div> {
    let (hover, press, ink) = (p.raise_2, p.raise_3, p.text);
    div()
        .named(id)
        .flex_shrink_0()
        .row(2.)
        .h(theme::fs(22.))
        .pl(px(8.))
        .pr(px(4.))
        .mr(px(-6.))
        .rounded(theme::r(6.))
        .text_size(theme::fs(12.))
        .text_color(p.text_2)
        .whitespace_nowrap()
        .cursor_pointer()
        .key_stop()
        .hover(move |s| s.bg(hover).text_color(ink))
        .active(move |s| s.bg(press).text_color(ink))
        .child(label)
        .child(theme::svg_icon_inherit("chevron-right", 12.))
}

/// `.cs`: the quiet explanation under a control.
fn note(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .mt(px(6.))
        .text(11.5, 16.)
        .text_color(p.text_3)
        .child(text.into())
}

struct Seg<T> {
    value: T,
    glyph: Option<char>,
    label: &'static str,
    hint: Option<&'static str>,
}

/// `Segmented` of ui.tsx (`.seg`): one choice of a few; a click on another one calls `pick`
/// on the model.
fn segmented<T: Copy + PartialEq + 'static>(
    id: &'static str,
    value: Option<T>,
    options: Vec<Seg<T>>,
    p: &Palette,
    model: &Entity<AppModel>,
    pick: fn(&mut AppModel, T, &mut Context<AppModel>),
) -> Div {
    // Words that do not fit in one line of the column go on to a second one.
    let mut row = div()
        .flex()
        .flex_wrap()
        .gap(px(2.))
        .p(px(3.))
        .rounded(theme::r(11.))
        .bg(p.bg)
        .border_1()
        .border_color(p.line);
    for (i, o) in options.into_iter().enumerate() {
        let on = value == Some(o.value);
        let (hover, press) = (p.text, p.raise_2);
        let model = model.clone();
        let v = o.value;
        let button = div()
            .named(format!("{id}-{i}"))
            .flex_auto()
            .middle()
            .gap(px(6.))
            .px(px(5.))
            .py(px(5.))
            .rounded(theme::r(6.))
            .text(13., 18.)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .text_color(if on { p.text } else { p.text_2 })
            .cursor_pointer()
            .key_stop()
            .when(on, |this| {
                if p.dark {
                    this.bg(p.menu).shadow(shadow(0x00000040, 1., 3.))
                } else {
                    this.bg(gpui_kit::white())
                        .shadow(shadow(0x1a170f1f, 1., 2.))
                }
            })
            // On the chosen one hover and press change nothing, but they keep GPUI tracking the
            // pointer over it, so it does not come back lit when another one is chosen. On the
            // others a press shows the chosen one's surface, faintly.
            .hover(move |s| s.text_color(hover))
            .active(move |s| {
                let s = s.text_color(hover);
                if on { s } else { s.bg(press) }
            })
            .when_some(o.glyph, |this, g| this.child(theme::icon_inherit_as(g, 12., on)))
            .child(o.label)
            .when_some(o.hint, |this, h| this.tooltip(tip(h)))
            .on_click(move |_, _, cx: &mut App| {
                if !on {
                    model.update(cx, |m, cx| pick(m, v, cx));
                }
            });
        row = row.child(button);
    }
    row
}

fn now_unix() -> u64 {
    crate::clock::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

// ---- its lines -----------------------------------------------------------------------------------

impl SideView {
    /// A line a press does something on: a plate comes in under the pointer and goes when it leaves.
    fn pressable(&self, id: impl Into<SharedString>, p: &Palette) -> Stateful<Div> {
        div()
            .named(id.into())
            .px(px(6.))
            .rounded(theme::r(6.))
            .cursor_pointer()
            .key_stop()
            .touch(p.raise_2, p.text, theme::r(6.))
    }

    /// A line of one row: an icon, a name that gives way, and what is said of it on the right; under
    /// the name where the column is too narrow for both.
    fn one_row(
        &self,
        id: String,
        icon: impl IntoElement,
        name: &str,
        said: impl IntoElement,
        p: &Palette,
    ) -> Stateful<Div> {
        self.pressable(id, p)
            .py(px(5.))
            .flex()
            .gap(px(8.))
            .text(12.5, 18.)
            .child(div().h(theme::fs(18.)).flex_shrink_0().middle().child(icon))
            .child(
                div()
                    .rest()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(8.))
                    .child(div().flex_1().min_w(theme::fs(72.)).truncate().text_color(p.text).child(name.to_owned()))
                    .child(
                        div()
                            .flex_shrink_0()
                            .whitespace_nowrap()
                            .text_size(theme::fs(12.))
                            .font_features(theme::tnum())
                            .text_color(p.text_3)
                            .child(said),
                    ),
            )
    }

    /// What is wrong here, in a line each; the list «What to fix» has the rest and what helps.
    fn troubles(&self, list: &[Trouble], p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut rows = div().mx(px(-6.)).col();
        for (i, t) in list.iter().enumerate() {
            let color = if t.red { p.red } else { p.amber };
            rows = rows.child(
                self.pressable(format!("side-trouble-{i}"), p)
                    .py(px(5.))
                    .flex()
                    .gap(px(8.))
                    .text(12.5, 18.)
                    .child(div().h(theme::fs(18.)).flex_shrink_0().middle().child(theme::svg_icon(t.icon, 16., color)))
                    .child(div().rest().line_clamp(2).text_ellipsis().text_color(p.text).child(t.title.clone()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| m.open_fixes(true, cx));
                    })),
            );
        }
        let fix = action("side-fixes", L("Fix", "Починить"), p).on_click(cx.listener(|this, _, _, cx| {
            this.model.update(cx, |m, cx| m.open_fixes(true, cx));
        }));
        let more = (self.facts.all_troubles > list.len()).then(|| {
            let more = self.facts.all_troubles - list.len();
            div().px(px(6.)).text(12., 18.).text_color(p.text_3).child(Lf!("and {more} more", "и\u{a0}ещё {more}"))
        });
        card(L("Needs attention", "Требует внимания"), Some("triangle-alert"), Some(fix.into_any_element()), p)
            .child(rows.children(more))
    }

    /// What is about to happen, the soonest first; a press shows the torrent.
    fn coming(&self, list: &[Next], p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut rows = div().mx(px(-6.)).col();
        for (i, n) in list.iter().enumerate() {
            let hash = n.hash.clone();
            let (name, whose) = (n.name.clone(), n.hash.clone());
            let icon = div().child(alive::mark(format!("side-next-mark-{i}"), n.icon, 16., false, p.text_3));
            rows = rows.child(
                self.one_row(format!("side-next-{i}"), icon, &n.name, n.then.clone(), p)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let hash = hash.clone();
                        this.model.update(cx, |m, cx| m.show_in_list(hash, cx));
                    }))
                    .right_menu(right::of(&self.model, move |m, _| {
                        right::named(name.clone(), None, Some(whose.clone()), m)
                    })),
            );
        }
        let by = self.facts.all_by.clone().map(|t| aside(t, p));
        card(L("What comes next", "Что дальше"), Some("clock"), by, p).child(rows)
    }

    /// The latest finished downloads, a line each: a press opens the folder, the right button a
    /// menu.
    fn finished(&self, list: &[Finished], p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut rows = div().mx(px(-6.)).col();
        for (i, t) in list.iter().enumerate() {
            let hint = format!("{}\n{} · {}\n{}", t.name, t.size, t.when, L("Open folder", "Открыть папку"));
            let (folder, hash) = (t.folder.clone(), t.hash.clone());
            let (name, dir) = (t.name.clone(), t.folder.clone());
            let me = SharedString::from(format!("side-done-{i}"));
            let over = self.hovered.as_ref() == Some(&me);
            // Under the pointer the sign of the file gives way to what the press opens.
            let icon = if over {
                theme::svg_icon("folder-open", 16., p.text)
            } else {
                theme::icon(content_glyph(t.content), 16., p.text_3)
            };
            rows = rows.child(
                self.one_row(me.to_string(), icon, &t.name, t.when.clone(), p)
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        if *over {
                            this.hovered = Some(me.clone());
                        } else if this.hovered.as_ref() == Some(&me) {
                            this.hovered = None;
                        }
                        cx.notify();
                    }))
                    .tooltip(tip(hint))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let folder = folder.clone();
                        this.model.update(cx, |m, cx| {
                            let call = m.backend().disks().reveal(&folder);
                            m.act(L("Couldn't open the folder", "Не удалось открыть папку"), call, cx).detach();
                        });
                    }))
                    .right_menu(right::of(&self.model, move |m, _| {
                        right::named(name.clone(), Some(dir.clone()), Some(hash.clone()), m)
                    })),
            );
        }
        let all = self.facts.all_done.clone().map(|t| aside(t, p));
        card(L("Done", "Готово"), Some("circle-check"), all, p).child(rows)
    }

    // ---- Air -------------------------------------------------------------------------------

    fn by_day(&self, p: &Palette) -> Div {
        let weeks = aside(L("16 weeks", "16 недель").to_owned(), p);
        card(L("Upload by day", "Отдача по дням"), Some("calendar-days"), Some(weeks), p)
            .child(div().min_h(px(108.)).col().child(self.heatmap.clone()))
    }

    fn upload_speed(&self, p: &Palette) -> Div {
        let quiet = &self.facts.quiet;
        let explain = match self.facts.speed() {
            SpeedMode::Full => L(
                "Sending as fast as the adapter allows.",
                "Отдаём сколько пропускает адаптер.",
            )
            .to_owned(),
            SpeedMode::Quiet => Lf!(
                "At most {quiet} in total, so the network stays free for games and calls.",
                "Не больше {quiet} на всё — сеть остаётся свободной для игр и звонков.",
            ),
        };
        let choice = |value, glyph, label| Seg { value, glyph: Some(glyph), label, hint: None };
        let seg = segmented(
            "speed",
            Some(self.facts.speed()),
            vec![
                choice(SpeedMode::Full, glyph::SPEED_HIGH, L("Full", "Полная")),
                choice(SpeedMode::Quiet, glyph::SPEED_LOW, L("Quiet", "Тихо")),
            ],
            p,
            &self.model,
            |m, v, cx| {
                let call = m.backend().network().set_speed_mode(v);
                m.act(L("Couldn't change the speed", "Не удалось сменить скорость"), call, cx).detach();
            },
        );
        card(L("Upload speed", "Скорость отдачи"), Some("gauge"), None, p)
            .right_menu(right::of(&self.model, right::speeds))
            .child(seg)
            .child(note(explain, p))
    }

    // ---- Intake ----------------------------------------------------------------------------

    /// What the computer does when everything is downloaded.
    fn when_done(&self, after: &After, p: &Palette) -> Div {
        let when_note = match after.choice() {
            AfterDone::Sleep => L(
                "When the whole queue is downloaded, the computer goes to sleep. You get a minute's notice to cancel.",
                "Когда всё в очереди скачается, компьютер уснёт. За минуту до этого покажем, чтобы можно было отменить.",
            ),
            AfterDone::Shutdown => L(
                "When the whole queue is downloaded, the computer shuts down. You get a minute's notice to cancel.",
                "Когда всё в очереди скачается, компьютер выключится. За минуту до этого покажем, чтобы можно было отменить.",
            ),
            AfterDone::Quit => L(
                "When the whole queue is downloaded, BoltTorrent quits and the computer stays on. You get a minute's notice to cancel.",
                "Когда всё в очереди скачается, BoltTorrent закроется, а компьютер останется включённым. За минуту до этого покажем, чтобы можно было отменить.",
            ),
            AfterDone::Nothing => L(
                "When everything is downloaded, BoltTorrent keeps seeding up to the ratio limit.",
                "Когда всё скачается, BoltTorrent продолжит раздавать до предела.",
            ),
        };
        // Four words without icons: with them the row would not fit the panel's 300 px.
        let after_seg = segmented(
            "after",
            Some(after.choice()),
            vec![
                Seg {
                    value: AfterDone::Nothing,
                    glyph: None,
                    label: L("Nothing", "Ничего"),
                    hint: Some(L(
                        "Leave the computer as it is",
                        "Оставить компьютер как есть",
                    )),
                },
                Seg {
                    value: AfterDone::Sleep,
                    glyph: None,
                    label: L("Sleep", "Сон"),
                    hint: Some(L("Put the computer to sleep", "Перевести компьютер в сон")),
                },
                Seg {
                    value: AfterDone::Shutdown,
                    glyph: None,
                    label: L("Shut down", "Выключить"),
                    hint: Some(L("Shut the computer down", "Выключить компьютер")),
                },
                Seg {
                    value: AfterDone::Quit,
                    glyph: None,
                    label: L("Quit", "Выйти"),
                    hint: Some(L(
                        "Quit BoltTorrent and leave the computer on",
                        "Выйти из BoltTorrent, компьютер останется включённым",
                    )),
                },
            ],
            p,
            &self.model,
            |m, v, cx| m.set_after_done(v, cx),
        );

        let to_go = Some(aside(after.aside.clone(), p));
        card(L("When done", "После завершения"), Some("power"), to_go, p)
            .child(div().debug_selector(|| "side-after".into()).child(after_seg))
            .child(note(when_note, p))
    }
}

impl Render for SideView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _prof = crate::prof::probe("side");
        let p = theme::colors(cx);
        // Shown again after it was out of sight.
        self.read(cx);
        let room = crate::chrome::room(window);
        let window_w = room.width.as_f32();
        let m = self.model.read(cx);
        // 384 px (300 under 1120 px), or the width the user dragged it to (layout.rs).
        let width = m.prefs.layout.tablo.inspector_width(window_w, crate::layout::LIST_MIN);
        // The queue's tile over the list has the choice of what comes then: a second one here would
        // only repeat it. A narrow row of tiles may have let that tile go.
        let in_tile = crate::views::hero::queue_in_sight(m, m.list_width(window_w));
        let f = self.facts.clone();
        let mut cards: Vec<Div> = Vec::new();
        if !f.troubles.is_empty() {
            cards.push(self.troubles(&f.troubles, &p, cx));
        }
        if f.mode == Kind::Intake && !in_tile {
            cards.push(self.when_done(&f.after, &p));
        }
        if f.mode == Kind::Air {
            cards.push(self.by_day(&p));
        }
        if !f.next.is_empty() {
            cards.push(self.coming(&f.next, &p, cx));
        }
        if !f.done.is_empty() {
            cards.push(self.finished(&f.done, &p, cx));
        }
        if let Some(rules) = &f.rules {
            cards.push(self.rules_card(rules, &p, cx));
        }
        if f.mode == Kind::Air {
            cards.push(self.upload_speed(&p));
        }
        // A high window has room for more of the log, a full column for less.
        let spare = ((room.height.as_f32() - 766.) / 56.).max(0.) as usize;
        let above = f.troubles.len() + f.next.len() + f.done.len();
        // The last card goes down to the foot of the list beside it.
        cards.push(self.log_card((4 + spare.min(8)).saturating_sub(above / 3).max(2), &p, cx).flex_grow(1.));
        // One thing to scroll, whatever is in it.
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .col()
            .child(
                div()
                    .id("side")
                    .track_scroll(&self.scroll)
                    .key_scroll(&self.scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(div().min_h_full().col().gap(px(8.)).children(cards)),
            )
            .children(crate::views::dialogs::scroll_thumb(&self.scroll, p.line_2));
        div()
            .debug_selector(|| "side-column".into())
            .w(px(width))
            .flex_shrink_0()
            .h_full()
            .min_h_0()
            .col()
            .child(body)
    }
}
