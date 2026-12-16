//! The window's building blocks, «Табло» with «Опись» rows (the owner's mix, round 12): the frame
//! (own title bar, the body, the foot), buttons, switches, tick boxes, Tablo's tiles and rows,
//! «Опись»'s ledger, the big percent and the bar, the icons and the mark. Sizes and colours from
//! the concept's mockup (installer-look\proto\window.css: `.sbw[data-dir="a"]` and `"d"`).
//!
//! Every control that takes Tab is made through `Ui::slot`: one focus handle per slot in reading
//! order (the view keeps them), what Enter and Space do on it, a ring drawn while the keyboard
//! is in use, a name for screen readers.

use std::rc::Rc;

use gpui_kit::{
    AnyElement, Context, Div, FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TimedTransformation, Toggled, Transformation, Window, WindowControlArea, div,
    prelude::FluentBuilder as _, px, relative, rgb, svg,
};

use super::{
    SetupView,
    assets::{MARK_PATH, icon},
    motion,
    state::Opt,
    theme::{INTER_DISPLAY, Palette, fs, mix, mono, r, tnum},
};

pub type Act = Rc<dyn Fn(&mut SetupView, &mut Window, &mut Context<SetupView>)>;

pub fn act(f: impl Fn(&mut SetupView, &mut Window, &mut Context<SetupView>) + 'static) -> Act {
    Rc::new(f)
}

/// The controls of one frame.
#[derive(Default)]
pub struct Ctl {
    /// Kept by the view between frames, so focus stays on the same slot.
    pub handles: Vec<FocusHandle>,
    pub acts: Vec<Act>,
    /// The controls' ids (films press them by id).
    pub ids: Vec<SharedString>,
    /// The screen's main button: focused when the screen opens, pressed by Enter when nothing
    /// else has the focus.
    pub primary: Option<usize>,
    /// What Esc does on this screen (Cancel, Back, Close); none while it must not.
    pub escape: Option<Act>,
    /// The slot holding the focus when the frame began, and whether the keyboard is in use.
    pub focused: Option<usize>,
    pub keyboard: bool,
}

pub struct Ui<'a, 'b> {
    pub p: Palette,
    pub ctl: Ctl,
    pub hover: Option<SharedString>,
    pub window: &'a mut Window,
    pub cx: &'a mut Context<'b, SetupView>,
}

impl Ui<'_, '_> {
    /// The next control: its slot, its focus handle.
    pub fn slot(&mut self, id: &SharedString, act: Act) -> (usize, FocusHandle) {
        let i = self.ctl.acts.len();
        if self.ctl.handles.len() <= i {
            let h = self.cx.focus_handle().tab_stop(true).tab_index(i as isize + 1);
            self.ctl.handles.push(h);
        }
        self.ctl.acts.push(act);
        self.ctl.ids.push(id.clone());
        (i, self.ctl.handles[i].clone())
    }

    pub fn ring(&self, slot: usize) -> bool {
        self.ctl.keyboard && self.ctl.focused == Some(slot)
    }

    /// 0..1: the pointer over `id`, fading over HOVER.
    pub fn hovered(&mut self, id: &SharedString) -> f32 {
        let on = self.hover.as_ref() == Some(id);
        motion::fade(self.window, self.cx, SharedString::from(format!("hover:{id}")), on, motion::HOVER)
    }

    /// The control's common wiring: id, focus, click, hover, name.
    fn wire(&mut self, id: &SharedString, role: Role, label: &str, act: Act) -> (gpui_kit::Stateful<Div>, usize) {
        let (slot, handle) = self.slot(id, act.clone());
        let hid = id.clone();
        let el = div()
            .id(id.clone())
            .track_focus(&handle)
            .role(role)
            .aria_label(SharedString::from(label.to_owned()))
            .cursor_pointer()
            .on_hover(self.cx.listener(move |v, h: &bool, _, cx| v.set_hover(&hid, *h, cx)))
            .on_click(self.cx.listener(move |v, _, window, cx| act(v, window, cx)));
        (el, slot)
    }
}

/// A focus ring: 2 px of the text colour, `gap` outside the control (negative: inside).
fn focus_ring(p: &Palette, radius: f32, gap: f32) -> Div {
    let o = -(gap + 2.);
    div()
        .absolute()
        .top(px(o))
        .left(px(o))
        .right(px(o))
        .bottom(px(o))
        .rounded(r(radius + gap + 2.))
        .border_2()
        .border_color(p.text)
}

pub fn ico(name: &str, size: f32, color: Hsla) -> gpui_kit::Svg {
    svg().path(icon(name)).size(px(size)).flex_shrink_0().text_color(color)
}

/// The one spinner, while BoltTorrent is asked to quit (still under reduced motion).
pub fn spinner(size: f32, color: Hsla, still: bool) -> AnyElement {
    let s = ico("loader-circle", size, color);
    if still {
        s.into_any_element()
    } else {
        s.with_timed_transformation(
            TimedTransformation::rotation(motion::d(motion::SPIN), Transformation::default())
                .with_max_fps(40.),
        )
        .into_any_element()
    }
}

/// The program's icon: the bolt on its lemon tile.
pub fn mark(size: f32) -> Div {
    div()
        .flex_shrink_0()
        .size(px(size))
        .rounded(px(size * 0.225))
        .bg(rgb(0xe4f21a))
        .child(svg().path(MARK_PATH).size(px(size)).text_color(rgb(0x0a0a0b)))
}
// ---- the frame --------------------------------------------------------------------------------------

pub const TOP_H: f32 = 40.;

/// A screen: the main area and the foot.
pub struct Page {
    pub body: AnyElement,
    /// Centred in the height (a question, an error, the wait).
    pub mid: bool,
    /// Buttons, left to right; the main one first.
    pub buttons: Vec<AnyElement>,
    /// Small text at the right of the foot.
    pub fine: Option<AnyElement>,
    /// Space above the foot (22 on Tablo; less where a list needs the room).
    pub foot_gap: f32,
}

impl Page {
    pub fn new(body: impl IntoElement) -> Page {
        Page {
            body: body.into_any_element(),
            mid: false,
            buttons: Vec::new(),
            fine: None,
            foot_gap: 22.,
        }
    }
}

fn caption(id: &'static str, glyph: &str, label: &str, area: WindowControlArea, close: bool, p: &Palette) -> AnyElement {
    let (hover_bg, hover_fg) = if close {
        (p.close_hover, gpui_kit::white())
    } else {
        (p.raise_2, p.text)
    };
    div()
        .id(id)
        .group(id)
        .role(Role::Button)
        .aria_label(SharedString::from(label.to_owned()))
        .w(px(44.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(hover_bg))
        .window_control_area(area)
        .child(
            svg()
                .path(icon(glyph))
                .size(px(12.))
                .text_color(p.text_2)
                .group_hover(id, move |s| s.text_color(hover_fg)),
        )
        .into_any_element()
}

/// The window: its own title bar (drag area, minimise, close), the body, the foot. `step_in`
/// (0..1) fades a new step in, rising 8 px.
pub fn frame(page: Page, title: &str, p: &Palette, step_in: f32) -> Div {
    let shift = motion::RISE * (1. - step_in);
    let main = div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .when(page.mid, |d| d.justify_center().pb(px(20.)))
        .child(page.body);
    let foot = div()
        .flex_shrink_0()
        .w_full()
        .mt(px(page.foot_gap))
        .h(px(40.))
        .flex()
        .items_center()
        .gap(px(6.))
        .children(page.buttons)
        .child(div().flex_1())
        .children(page.fine);
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_shrink_0()
                .h(px(TOP_H))
                .flex()
                .items_center()
                .child(
                    div()
                        .id("drag")
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .pl(px(16.))
                        .window_control_area(WindowControlArea::Drag)
                        .child(mark(16.))
                        .child(
                            div()
                                .text_size(fs(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.text_3)
                                .child(title.to_owned()),
                        ),
                )
                .child(caption(
                    "cap-min",
                    "minus",
                    bolttorrent_setup::i18n::L("Minimize", "Свернуть"),
                    WindowControlArea::Min,
                    false,
                    p,
                ))
                .child(caption(
                    "cap-close",
                    "x",
                    bolttorrent_setup::i18n::L("Close", "Закрыть"),
                    WindowControlArea::Close,
                    true,
                    p,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .px(px(40.))
                .pt(px(6.))
                .pb(px(28.))
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .opacity(step_in)
                        .mt(px(shift))
                        .mb(px(-shift))
                        .child(main)
                        .child(foot),
                ),
        )
}

// ---- buttons ----------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Danger,
    /// Text only (Tablo's «Options» beside «Install»).
    Link,
}

pub struct Btn<'s> {
    pub id: &'static str,
    pub label: &'s str,
    pub kind: Kind,
    pub icon: Option<&'static str>,
    pub small: bool,
    /// The text in red (a secondary «Uninstall»).
    pub danger_text: bool,
}

impl<'s> Btn<'s> {
    pub fn new(id: &'static str, label: &'s str, kind: Kind) -> Self {
        Btn {
            id,
            label,
            kind,
            icon: None,
            small: false,
            danger_text: false,
        }
    }
    pub fn icon(mut self, name: &'static str) -> Self {
        self.icon = Some(name);
        self
    }
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn danger_text(mut self) -> Self {
        self.danger_text = true;
        self
    }
}

pub fn button(ui: &mut Ui, b: Btn, act: Act) -> AnyElement {
    let p = ui.p;
    let id = SharedString::from(b.id);
    let t = ui.hovered(&id);
    let (el, slot) = ui.wire(&id, Role::Button, b.label, act);
    let (bg, bg_hover, ink) = match b.kind {
        Kind::Primary => (p.accent, p.accent_hover, p.accent_ink),
        Kind::Secondary => (p.raise_2, p.raise_3, if b.danger_text { p.red } else { p.text }),
        Kind::Danger => (p.red, p.red_hover, p.red_ink),
        Kind::Link => (gpui_kit::transparent_black(), gpui_kit::transparent_black(), p.text_2),
    };
    let ink = if b.kind == Kind::Link { mix(p.text_2, p.text, t) } else { ink };
    let radius = if b.small { 8. } else { 10. };
    el.relative()
        .flex_shrink_0()
        .h(px(if b.small { 30. } else { 40. }))
        .px(px(match (b.kind, b.small) {
            (Kind::Link, _) => 12.,
            (_, true) => 12.,
            _ => 20.,
        }))
        .rounded(r(radius))
        .bg(mix(bg, bg_hover, t))
        .when(b.kind == Kind::Secondary, |d| d.border_1().border_color(p.line))
        .text_color(ink)
        .text_size(fs(if b.small { 12.5 } else { 14. }))
        .font_weight(if b.kind == Kind::Link {
            FontWeight::MEDIUM
        } else {
            FontWeight::SEMIBOLD
        })
        .whitespace_nowrap()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .when_some(b.icon, |d, i| d.child(ico(i, 16., ink)))
        .child(b.label.to_owned())
        .when(ui.ring(slot), |d| d.child(focus_ring(&p, radius, 2.)))
        .into_any_element()
}

/// «Almost done»: a quiet word where a button was.
pub fn quiet(text: &str, p: &Palette) -> AnyElement {
    div()
        .text_size(fs(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(p.text_3)
        .child(text.to_owned())
        .into_any_element()
}

/// Small text at the right of the foot, with an optional icon.
pub fn fine(text: &str, icon_name: Option<&'static str>, icon_color: Hsla, p: &Palette) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(fs(12.5))
        .text_color(p.text_2)
        .when_some(icon_name, |d, i| d.child(ico(i, 16., icon_color)))
        .child(text.to_owned())
        .into_any_element()
}

// ---- switches and tick boxes ------------------------------------------------------------------------

/// Tablo's switch (38 × 22; «Опись» rows use 34 × 20): the knob moves over TOGGLE.
pub fn switch(ui: &mut Ui, key: &str, on: bool, small: bool) -> Div {
    let p = ui.p;
    let t = motion::fade(ui.window, ui.cx, SharedString::from(format!("sw:{key}")), on, motion::TOGGLE);
    let (w, h, knob) = if small { (34., 20., 14.) } else { (38., 22., 16.) };
    let pad = (h - knob) / 2.;
    div()
        .relative()
        .flex_shrink_0()
        .w(px(w))
        .h(px(h))
        .rounded(px(h / 2.))
        .bg(mix(p.raise_3, p.accent, t))
        .border_1()
        .border_color(mix(p.line_2, p.accent, t))
        .child(
            div()
                .absolute()
                .top(px(pad - 1.))
                .left(px(pad - 1. + (w - h) * t))
                .size(px(knob))
                .rounded_full()
                .bg(mix(p.text_2, p.accent_ink, t)),
        )
}

/// A tick box: the set's square, and the solid one with the tick when ticked.
pub fn tick(on: bool, color_on: Hsla, p: &Palette) -> gpui_kit::Svg {
    if on {
        ico("check-fill", 16., color_on)
    } else {
        ico("square", 16., p.text_3)
    }
}

// ---- type -------------------------------------------------------------------------------------------

/// Tablo's big heading (34 px Inter Display).
pub fn h1(text: &str, p: &Palette) -> Div {
    div()
        .font_family(INTER_DISPLAY)
        .text_size(fs(34.))
        .line_height(fs(38.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .child(text.to_owned())
}

/// The heading of a step (26 px Inter Display).
pub fn h2(text: &str, p: &Palette) -> Div {
    div()
        .font_family(INTER_DISPLAY)
        .text_size(fs(26.))
        .line_height(fs(30.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .child(text.to_owned())
}

pub fn lead(text: &str, p: &Palette) -> Div {
    div()
        .mt(px(10.))
        .max_w(px(520.))
        .text_size(fs(15.))
        .line_height(fs(22.5))
        .text_color(p.text_2)
        .child(text.to_owned())
}

pub fn sub(text: &str, p: &Palette) -> Div {
    div()
        .mt(px(4.))
        .text_size(fs(12.5))
        .line_height(fs(17.))
        .text_color(p.text_3)
        .child(text.to_owned())
}

pub fn mono_text(text: &str, size: f32, color: Hsla) -> Div {
    div()
        .font_family(mono())
        .text_size(fs(size))
        .text_color(color)
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text.to_owned())
}

// ---- tiles ------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Mute,
    Warn,
    Red,
    Accent,
}

/// Tablo's icon tile (40 px; 52 px when `big`).
pub fn tile(name: &str, tone: Tone, big: bool, p: &Palette) -> Div {
    let (bg, fg) = match tone {
        Tone::Mute => (p.raise_2, p.text_2),
        Tone::Warn => (p.tint_warn, p.amber),
        Tone::Red => (p.tint_red, p.red),
        Tone::Accent => (p.accent, p.accent_ink),
    };
    let (s, rad, icon_size) = if big { (52., 14., 24.) } else { (40., 11., 20.) };
    div()
        .flex_shrink_0()
        .size(px(s))
        .rounded(r(rad))
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(ico(name, icon_size, fg))
}

/// A tile holding the spinner (the wait for BoltTorrent to quit).
pub fn spin_tile(p: &Palette, still: bool) -> Div {
    div()
        .flex_shrink_0()
        .size(px(40.))
        .rounded(r(11.))
        .bg(p.raise_2)
        .flex()
        .items_center()
        .justify_center()
        .child(spinner(20., p.ok, still))
}

/// The icon tile and the heading in a row.
pub fn titled(tile: Div, text: &str, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .child(tile)
        .child(h2(text, p))
}

/// The welcome page's facts: a small label over a figure.
pub fn fact(label: &str, value: &str, p: &Palette) -> Div {
    div()
        .min_w_0()
        .px(px(14.))
        .pt(px(12.))
        .pb(px(13.))
        .rounded(r(12.))
        .bg(p.raise)
        .border_1()
        .border_color(p.line)
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(div().text_size(fs(12.)).text_color(p.text_3).child(label.to_owned()))
        .child(
            div()
                .font_family(INTER_DISPLAY)
                .text_size(fs(18.))
                .line_height(fs(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .whitespace_nowrap()
                .overflow_hidden()
                .text_ellipsis()
                .child(value.to_owned()),
        )
}

/// A note in a box (after a run: what Windows kept, a file left for later).
pub fn note(text: &str, link: Option<AnyElement>, p: &Palette) -> Div {
    div()
        .mt(px(18.))
        .max_w(px(540.))
        .flex()
        .gap(px(10.))
        .px(px(14.))
        .py(px(10.))
        .rounded(r(10.))
        .bg(p.raise)
        .border_1()
        .border_color(p.line)
        .child(div().pt(px(1.)).child(ico("info", 16., p.text_3)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.))
                .text_size(fs(13.))
                .line_height(fs(18.5))
                .text_color(p.text_2)
                .child(text.to_owned())
                .children(link),
        )
}

/// A link inside a note: underlined text, a button for the keyboard.
pub fn link(ui: &mut Ui, id: &'static str, label: &str, act: Act) -> AnyElement {
    let p = ui.p;
    let sid = SharedString::from(id);
    let (el, slot) = ui.wire(&sid, Role::Link, label, act);
    el.relative()
        .self_start()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_color(p.text)
        .underline()
        .child(label.to_owned())
        .child(ico("external-link", 12., p.text_2))
        .when(ui.ring(slot), |d| d.child(focus_ring(&p, 4., 1.)))
        .into_any_element()
}

// ---- progress ---------------------------------------------------------------------------------------

/// The percent, large (96 px), or smaller (40 px) on «Stop?».
pub fn figure(pct: u32, big: bool, p: &Palette) -> Div {
    let (n, unit, gap) = if big { (96., 36., 6.) } else { (40., 20., 4.) };
    div()
        .flex()
        .items_baseline()
        .gap(px(gap))
        .font_family(INTER_DISPLAY)
        .font_weight(FontWeight::SEMIBOLD)
        .font_features(tnum())
        .child(
            div()
                .text_size(fs(n))
                .line_height(fs(n * 0.95))
                .text_color(p.text)
                .child(pct.to_string()),
        )
        .child(
            div()
                .text_size(fs(unit))
                .line_height(fs(unit))
                .text_color(p.text_3)
                .child("%"),
        )
}

/// Tablo's bar: 4 px, the accent; `shown` is the value already eased (MOVE).
pub fn bar(shown: f32, pct: u32, label: &str, p: &Palette) -> gpui_kit::Stateful<Div> {
    div()
        .id("progress")
        .role(Role::ProgressIndicator)
        .aria_label(SharedString::from(label.to_owned()))
        .aria_numeric_value(pct as f64)
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(100.)
        .w_full()
        .h(px(4.))
        .rounded(px(2.))
        .bg(p.raise_3)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(shown.clamp(0., 1.)))
                .rounded(px(2.))
                .bg(p.accent),
        )
}

// ---- Tablo's rows (Options) ---------------------------------------------------------------------------

/// Rows in a rounded box, a line between them.
pub fn group(rows: Vec<AnyElement>, p: &Palette) -> Div {
    let line = p.line;
    div()
        .w_full()
        .rounded(r(12.))
        .bg(p.raise)
        .border_1()
        .border_color(p.line)
        .overflow_hidden()
        .flex()
        .flex_col()
        .children(rows.into_iter().enumerate().map(move |(i, row)| {
            div()
                .when(i > 0, |d| d.border_t_1().border_color(line))
                .child(row)
        }))
}

fn row_text(label: &str, lines: Vec<AnyElement>, p: &Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .text_size(fs(14.))
                .line_height(fs(19.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.text)
                .child(label.to_owned()),
        )
        .children(lines)
}

pub fn hint(text: &str, p: &Palette) -> AnyElement {
    div()
        .text_size(fs(12.5))
        .line_height(fs(17.))
        .text_color(p.text_3)
        .child(text.to_owned())
        .into_any_element()
}

/// A row that is a switch: the label, a hint under it, the switch at the right; the whole row
/// takes the click.
pub fn switch_row(ui: &mut Ui, opt: Opt, label: &str, hint_text: &str, on: bool, act: Act) -> AnyElement {
    let p = ui.p;
    let id = SharedString::from(format!("opt-{opt:?}").to_lowercase());
    let t = ui.hovered(&id);
    let sw = switch(ui, &id, on, false);
    let (el, slot) = ui.wire(&id, Role::Switch, label, act);
    el.relative()
        .flex()
        .items_center()
        .gap(px(14.))
        .px(px(16.))
        .py(px(11.))
        .min_h(px(56.))
        .bg(mix(gpui_kit::transparent_black(), p.raise_2, t))
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .aria_description(SharedString::from(hint_text.to_owned()))
        .child(row_text(label, vec![hint(hint_text, &p)], &p))
        .child(sw)
        .when(ui.ring(slot), |d| d.child(focus_ring(&p, 9., -4.)))
        .into_any_element()
}

/// The install folder's row: the path, the room, «Change…».
pub fn folder_row(ui: &mut Ui, label: &str, path: &str, full: &str, room: &str, change: Option<(&str, Act)>) -> AnyElement {
    let p = ui.p;
    let button = change.map(|(l, a)| button(ui, Btn::new("change-dir", l, Kind::Secondary).small(), a));
    div()
        .id("folder")
        .role(Role::Group)
        .aria_label(SharedString::from(label.to_owned()))
        .aria_description(SharedString::from(full.to_owned()))
        .flex()
        .items_center()
        .gap(px(14.))
        .px(px(16.))
        .py(px(11.))
        .min_h(px(56.))
        .child(row_text(
            label,
            vec![
                mono_text(path, 12., p.text_2).into_any_element(),
                hint(room, &p),
            ],
            &p,
        ))
        .children(button)
        .into_any_element()
}

// ---- «Опись»: the ledger ------------------------------------------------------------------------------

/// What stands at the right of a ledger row.
pub enum Cell {
    None,
    /// A word: «в порядке», «на месте».
    Word(String, Hsla),
    /// Done, running (a still dot: the one spinner belongs to closing BoltTorrent), waiting.
    Done,
    Running,
    Spin,
    Waiting,
}

pub struct Line {
    pub icon: &'static str,
    pub icon_color: Option<Hsla>,
    pub label: String,
    pub detail: Option<String>,
    /// A line under it (a warning, a hint) and its colour.
    pub below: Option<(String, Hsla)>,
    /// Greyed (a switch that is off).
    pub muted: bool,
    pub cell: Cell,
}

impl Line {
    pub fn new(icon: &'static str, label: impl Into<String>) -> Line {
        Line {
            icon,
            icon_color: None,
            label: label.into(),
            detail: None,
            below: None,
            muted: false,
            cell: Cell::None,
        }
    }
    pub fn detail(mut self, d: impl Into<String>) -> Self {
        let d = d.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }
    pub fn cell(mut self, c: Cell) -> Self {
        self.cell = c;
        self
    }
    pub fn below(mut self, text: impl Into<String>, color: Hsla) -> Self {
        self.below = Some((text.into(), color));
        self
    }
    pub fn icon_color(mut self, c: Hsla) -> Self {
        self.icon_color = Some(c);
        self
    }
    pub fn muted(mut self, m: bool) -> Self {
        self.muted = m;
        self
    }
}

pub const LEDGER_ROW: f32 = 27.;

fn line_body(l: &Line, p: &Palette, still: bool) -> (Div, Option<Div>) {
    let icon_c = l
        .icon_color
        .unwrap_or(if l.muted { p.text_3 } else { p.text_2 });
    let text = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .min_w_0()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(fs(13.))
                        .line_height(fs(18.))
                        .font_weight(if l.muted {
                            FontWeight::NORMAL
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if l.muted { p.text_3 } else { p.text })
                        .whitespace_nowrap()
                        .child(l.label.clone()),
                )
                .when_some(l.detail.as_ref(), |d, t| d.child(mono_text(t, 11., p.text_3))),
        )
        .when_some(l.below.as_ref(), |d, (t, c)| {
            d.child(
                div()
                    .text_size(fs(12.))
                    .line_height(fs(16.5))
                    .text_color(*c)
                    .child(t.clone()),
            )
        });
    let cell = match &l.cell {
        Cell::None => None,
        Cell::Word(w, c) => Some(div().text_size(fs(12.)).text_color(*c).whitespace_nowrap().child(w.clone())),
        Cell::Done => Some(div().child(ico("check", 16., p.ok))),
        Cell::Running => Some(
            div()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .child(div().size(px(8.)).rounded_full().bg(p.ok)),
        ),
        Cell::Spin => Some(div().child(spinner(16., p.ok, still))),
        Cell::Waiting => Some(div().child(ico("circle", 16., p.text_3))),
    };
    let row = div()
        .flex()
        .items_center()
        .gap(px(11.))
        .min_h(px(LEDGER_ROW))
        .py(px(4.))
        .child(
            div()
                .flex_shrink_0()
                .self_start()
                .pt(px(1.))
                .child(ico(l.icon, 16., icon_c)),
        )
        .child(text);
    (row, cell.map(|c| div().flex_shrink_0().min_w(px(22.)).flex().justify_end().child(c)))
}

/// A ledger row that only says something.
pub fn line(l: Line, p: &Palette, still: bool) -> AnyElement {
    let (row, cell) = line_body(&l, p, still);
    row.px(px(8.)).children(cell).into_any_element()
}

/// A ledger row that is a control: a switch (`Some(on)`) or a tick box (`None` → `tick`).
pub enum Control {
    Switch(bool),
    Tick { on: bool, word: String, color: Hsla },
}

pub fn line_control(ui: &mut Ui, id: &str, l: Line, control: Control, name: &str, act: Act) -> AnyElement {
    let p = ui.p;
    let sid = SharedString::from(id.to_owned());
    let t = ui.hovered(&sid);
    let role = match control {
        Control::Switch(_) => Role::Switch,
        Control::Tick { .. } => Role::CheckBox,
    };
    let (right, toggled) = match control {
        Control::Switch(on) => (switch(ui, id, on, true).into_any_element(), on),
        Control::Tick { on, word, color } => (
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(fs(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if on { color } else { p.text_2 })
                .child(tick(on, color, &p))
                .child(word)
                .into_any_element(),
            on,
        ),
    };
    let (el, slot) = ui.wire(&sid, role, name, act);
    let (row, _) = line_body(&l, &p, true);
    el.relative()
        .px(px(8.))
        .rounded(r(7.))
        .bg(mix(gpui_kit::transparent_black(), p.raise_2, t))
        .aria_toggled(if toggled { Toggled::True } else { Toggled::False })
        .flex()
        .items_center()
        .child(row.flex_1().min_w_0())
        .child(div().flex_shrink_0().pl(px(8.)).child(right))
        .when(ui.ring(slot), |d| d.child(focus_ring(&p, 5., -2.)))
        .into_any_element()
}

/// Groups of rows, each with its word in a column at the left («Уберём», «Не трогаем»).
pub fn ledger(groups: Vec<(&str, Vec<AnyElement>)>, p: &Palette) -> Div {
    let line = p.line;
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(10.))
        .children(groups.into_iter().filter(|(_, rows)| !rows.is_empty()).map(move |(word, rows)| {
            div()
                .w_full()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .flex_shrink_0()
                        .w(px(104.))
                        .pt(px(6.))
                        .text_size(fs(11.5))
                        .line_height(fs(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text_3)
                        .child(word.to_owned()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .children(rows.into_iter().enumerate().map(move |(i, row)| {
                            div()
                                .when(i > 0, |d| d.border_t_1().border_color(line))
                                .child(row)
                        })),
                )
        }))
}
