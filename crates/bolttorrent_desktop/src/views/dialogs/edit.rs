//! "Category, tags, limits": one dialog for one torrent or many (qBittorrent's limit and
//! category dialogs in one). Every box starts as "leave as is": only what the owner changes is
//! sent, to each torrent on top of its own values. Tags are added and removed, not replaced, so
//! the torrents keep the tags they do not share.

use std::{collections::HashMap, rc::Rc};

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AppContext as _, AsyncApp, Context, Entity, EntityId, Focusable as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription,
    WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, LimitChoice, SeedLimits, Torrent, TorrentMeta},
    i18n::{L, Lang, count, lang},
    model::AppModel,
    theme::{self, glyph},
    views::{
        dialogs::{
            Btn, DialogFocus, Frame, Menus, Shown, Size, btn, dialog, field, field_err, hint,
            input_frame, select,
        },
        list::actions::report,
    },
};

/// The ratio choices after "leave as is" (None = no limit), as in the add dialog.
const RATIOS: [Option<f32>; 5] = [Some(1.0), Some(1.5), Some(2.0), Some(3.0), None];

/// What one number box asks for: `Ok(None)` leaves the value, `Ok(Some(None))` removes the
/// limit (0), `Ok(Some(Some(n)))` sets it; anything else is an error.
pub fn change(s: &str) -> Result<Option<Option<u32>>, ()> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    match s.parse::<u64>() {
        Ok(0) => Ok(Some(None)),
        Ok(n) if n <= u32::MAX as u64 => Ok(Some(Some(n as u32))),
        _ => Err(()),
    }
}

/// Tags as typed: comma separated, blanks dropped.
fn tag_list(s: &str) -> Vec<String> {
    s.split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The category choice: leave it, none, or one by name.
#[derive(Clone, Debug, PartialEq)]
pub enum CatChoice {
    Keep,
    None,
    Named(String),
}

/// Everything the dialog asks for, read from its boxes.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub category: CatChoice,
    pub add_tags: Vec<String>,
    pub remove_tags: Vec<String>,
    pub up: Option<Option<u32>>,
    pub down: Option<Option<u32>>,
    pub peers: Option<Option<u32>>,
    /// Intake only.
    pub ratio: Option<Option<f32>>,
    pub seed_mins: Option<Option<u32>>,
}

/// The calls one torrent needs for a change, as the values they send.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Meta {
        name: Option<String>,
        category: Option<String>,
        tags: Vec<String>,
    },
    Limits {
        up: Option<u32>,
        down: Option<u32>,
        peers: Option<u32>,
    },
    /// All the share limits: those not changed stay as they were, "as in Settings" too.
    Share(SeedLimits),
}

/// What has to be sent to `t` for `c`; nothing for what it already has.
pub fn steps(t: &Torrent, c: &Change) -> Vec<Step> {
    let mut out = Vec::new();
    let category = match &c.category {
        CatChoice::Keep => t.category.clone(),
        CatChoice::None => None,
        CatChoice::Named(n) => Some(n.clone()),
    };
    let mut tags: Vec<String> = t
        .tags
        .iter()
        .filter(|x| !c.remove_tags.iter().any(|r| r.eq_ignore_ascii_case(x)))
        .cloned()
        .collect();
    for a in &c.add_tags {
        if !tags.iter().any(|x| x.eq_ignore_ascii_case(a)) {
            tags.push(a.clone());
        }
    }
    if category != t.category || tags != t.tags {
        out.push(Step::Meta {
            name: t.display_name.clone(),
            category,
            tags,
        });
    }
    let intake = t.kind == Kind::Intake;
    let up = c.up.unwrap_or(t.up_limit_kib);
    let down = if intake {
        c.down.unwrap_or(t.down_limit_kib)
    } else {
        t.down_limit_kib
    };
    let peers = c.peers.unwrap_or(t.peer_limit);
    if (up, down, peers) != (t.up_limit_kib, t.down_limit_kib, t.peer_limit) {
        out.push(Step::Limits { up, down, peers });
    }
    if intake {
        let mut share = t.share;
        if let Some(r) = c.ratio {
            share.ratio = r.map_or(LimitChoice::Unlimited, LimitChoice::Own);
        }
        if let Some(m) = c.seed_mins {
            share.seed_time_mins = m.map_or(LimitChoice::Unlimited, LimitChoice::Own);
        }
        if share != t.share {
            out.push(Step::Share(share));
        }
    }
    out
}

/// The text boxes, made on the first draw (an input needs the window).
struct Boxes {
    add_tags: Entity<InputState>,
    remove_tags: Entity<InputState>,
    up: Entity<InputState>,
    down: Entity<InputState>,
    peers: Entity<InputState>,
    seed: Entity<InputState>,
}

pub struct EditView {
    model: Entity<AppModel>,
    focus: DialogFocus,
    shown: Shown<(Vec<Torrent>, Vec<String>)>,
    boxes: Option<Boxes>,
    subs: Vec<Subscription>,
    /// The hashes the dialog was opened for: a new set starts afresh.
    for_hashes: Option<Vec<String>>,
    category: CatChoice,
    /// Index in `RATIOS` + 1; 0 leaves the ratio as it is.
    ratio: usize,
    menus: Menus,
    busy: bool,
    /// The placeholder each box shows.
    placeholders: HashMap<EntityId, String>,
}

impl EditView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        Self {
            model,
            focus: DialogFocus::new(cx),
            shown: Shown::default(),
            boxes: None,
            subs: Vec::new(),
            for_hashes: None,
            category: CatChoice::Keep,
            ratio: 0,
            menus: Menus::default(),
            busy: false,
            placeholders: HashMap::new(),
        }
    }

    fn ensure_boxes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.boxes.is_some() {
            return;
        }
        let mut make = |cx: &mut Context<Self>| {
            let s = cx.new(|cx| InputState::new(window, cx));
            self.subs
                .push(cx.subscribe(&s, |this, _, ev: &InputEvent, cx| match ev {
                    InputEvent::Change => cx.notify(),
                    // Enter in any box applies, as the button does.
                    InputEvent::PressEnter { .. } => this.apply_open(cx),
                    _ => {}
                }));
            s
        };
        self.boxes = Some(Boxes {
            add_tags: make(cx),
            remove_tags: make(cx),
            up: make(cx),
            down: make(cx),
            peers: make(cx),
            seed: make(cx),
        });
    }

    fn close(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.model.update(cx, |m, cx| m.ask_edit(None, cx));
    }

    /// The change the boxes ask for, or the first box that is wrong.
    fn read(&self, cx: &Context<Self>) -> Result<Change, &'static str> {
        let Some(b) = &self.boxes else {
            return Err("");
        };
        let v = |s: &Entity<InputState>| s.read(cx).value().to_string();
        let num = |s: &Entity<InputState>, which: &'static str| change(&v(s)).map_err(|_| which);
        Ok(Change {
            category: self.category.clone(),
            add_tags: tag_list(&v(&b.add_tags)),
            remove_tags: tag_list(&v(&b.remove_tags)),
            up: num(&b.up, "up")?,
            down: num(&b.down, "down")?,
            peers: num(&b.peers, "peers")?,
            ratio: self.ratio.checked_sub(1).map(|i| RATIOS[i]),
            seed_mins: num(&b.seed, "seed")?,
        })
    }

    /// "Apply" for the torrents the dialog is open for (Enter in a box).
    fn apply_open(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let targets: Vec<Torrent> = {
            let m = self.model.read(cx);
            let Some(hashes) = m.editing.as_ref() else {
                return;
            };
            m.snap
                .as_deref()
                .map(|s| {
                    s.torrents
                        .iter()
                        .filter(|t| hashes.contains(&t.info_hash))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        };
        if !targets.is_empty() {
            self.apply(targets, cx);
        }
    }

    fn apply(&mut self, targets: Vec<Torrent>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Ok(c) = self.read(cx) else { return };
        let mut plan: Vec<(String, Vec<Step>)> = targets
            .iter()
            .map(|t| (t.info_hash.clone(), steps(t, &c)))
            .filter(|(_, s)| !s.is_empty())
            .collect();
        if plan.is_empty() {
            self.model.update(cx, |m, cx| m.ask_edit(None, cx));
            return;
        }
        self.busy = true;
        cx.notify();
        let model = self.model.clone();
        let b = model.read(cx).backend();
        let total = plan.len();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut errors = Vec::new();
            // Names, categories and tags of all of them in one change of the list.
            let metas = take_metas(&mut plan);
            if !metas.is_empty() {
                let hashes: Vec<String> = metas.iter().map(|e| e.hash.clone()).collect();
                let failed = match b.set_torrents_meta(metas).await {
                    Ok(batch) => batch.failed,
                    Err(e) => hashes.into_iter().map(|h| (h, format!("{e:#}"))).collect(),
                };
                plan.retain(|(h, _)| !failed.iter().any(|(f, _)| f == h));
                errors.extend(failed.into_iter().map(|(_, why)| anyhow::anyhow!(why)));
            }
            for (h, steps) in plan {
                for s in steps {
                    let r = match s {
                        Step::Meta { .. } => continue,
                        Step::Limits { up, down, peers } => {
                            b.set_torrent_limits(&h, up, down, peers).await
                        }
                        Step::Share(limits) => b.set_share_limits(&h, limits).await,
                    };
                    if let Err(e) = r {
                        errors.push(e);
                        break;
                    }
                }
            }
            let done = total - errors.len();
            let ok = match lang() {
                Lang::En if total == 1 => "Saved".to_owned(),
                Lang::Ru if total == 1 => "Сохранено".to_owned(),
                Lang::PtBr if total == 1 => "Salvo".to_owned(),
                Lang::En => format!("Saved for {done} torrents"),
                Lang::Ru => format!("Сохранено для раздач: {done}"),
                Lang::PtBr if done == 1 => "Salvo para 1 torrent".to_owned(),
                Lang::PtBr => format!("Salvo para {done} torrents"),
            };
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                cx.notify();
            });
            model.update(cx, |m, cx| {
                m.ask_edit(None, cx);
                report(
                    m,
                    L(
                        "Couldn't save the changes",
                        "Не удалось сохранить изменения",
                    ),
                    total,
                    &errors,
                    Some(ok),
                    cx,
                );
            });
        })
        .detach();
    }

    /// A box in its frame; `placeholder` says what is there now. The placeholder is set only
    /// when it changes: setting it redraws the box, and the box redraws this view.
    fn text_box(
        &mut self,
        s: &Entity<InputState>,
        placeholder: String,
        bad: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
        p: &crate::theme::Palette,
    ) -> gpui_kit::Div {
        let id = s.entity_id();
        if self.placeholders.get(&id) != Some(&placeholder) {
            self.placeholders.insert(id, placeholder.clone());
            s.update(cx, |s, cx| s.set_placeholder(placeholder, window, cx));
        }
        let focused = s.focus_handle(cx).is_focused(window);
        input_frame(focused, bad, p).child(
            Input::new(s)
                .appearance(false)
                .bordered(false)
                .h(px(32.))
                .px(px(10.))
                .text_size(theme::fs(13.)),
        )
    }
}

/// Takes the changes of name, category and tags out of the plan.
fn take_metas(plan: &mut [(String, Vec<Step>)]) -> Vec<TorrentMeta> {
    let mut metas = Vec::new();
    for (hash, steps) in plan {
        steps.retain(|s| {
            let Step::Meta {
                name,
                category,
                tags,
            } = s
            else {
                return true;
            };
            metas.push(TorrentMeta {
                hash: hash.clone(),
                name: name.clone(),
                category: category.clone(),
                tags: tags.clone(),
            });
            false
        });
    }
    metas
}

/// "500" when every torrent has 500, "—" when they differ, `none` when none has one.
fn shared_value(values: &[Option<u32>], none: &str) -> String {
    match values.first() {
        Some(first) if values.iter().all(|v| v == first) => {
            first.map_or_else(|| none.to_owned(), |v| v.to_string())
        }
        Some(_) => L("differ", "разные").to_owned(),
        None => none.to_owned(),
    }
}

impl Render for EditView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::colors(cx);
        let m = self.model.read(cx);
        let hashes = m.editing.clone();
        let targets: Vec<Torrent> = m
            .snap
            .as_deref()
            .map(|s| {
                s.torrents
                    .iter()
                    .filter(|t| hashes.as_ref().is_some_and(|h| h.contains(&t.info_hash)))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let categories: Vec<String> = m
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
        let open = hashes.is_some() && !targets.is_empty();
        let opened = self.focus.sync(open, window, cx);
        self.ensure_boxes(window, cx);
        if opened && let Some(b) = &self.boxes {
            // The cursor waits in the first box: tags can be typed or pasted at once.
            super::focus_later(b.add_tags.focus_handle(cx), window, cx);
        }
        // A snapshot can remove part of a group during editing. Keep the draft and any
        // in-flight Apply while the remaining targets still belong to this dialog.
        let changed = hashes != self.for_hashes;
        let shrank = changed
            && self.for_hashes.as_ref().is_some_and(|old| {
                hashes
                    .as_ref()
                    .is_some_and(|now| now.len() < old.len() && now.iter().all(|h| old.contains(h)))
            });
        if open && changed {
            self.for_hashes = hashes;
        }
        if open && (opened || (changed && !shrank)) {
            self.category = CatChoice::Keep;
            self.ratio = 0;
            self.busy = false;
            self.menus.close();
            if let Some(b) = &self.boxes {
                for s in [
                    &b.add_tags,
                    &b.remove_tags,
                    &b.up,
                    &b.down,
                    &b.peers,
                    &b.seed,
                ] {
                    s.update(cx, |s, cx| s.set_value("", window, cx));
                }
            }
        }
        if !open {
            self.menus.close();
        }
        // On its way out it shows the torrents and the values it was editing.
        let Some(((targets, categories), at)) =
            self.shown
                .tick(open.then_some((targets, categories)), window, cx)
        else {
            self.for_hashes = None;
            return div().into_any_element();
        };
        let kind = targets[0].kind;
        let mut p = p;
        (p.k, p.k_ink) = p.accent(kind);
        let intake = targets.iter().any(|t| t.kind == Kind::Intake);
        let n = targets.len();
        let read = self.read(cx);
        let bad = |which: &str| matches!(&read, Err(w) if *w == which);
        let Some(b) = &self.boxes else {
            return div().into_any_element();
        };
        let (b_up, b_down, b_peers, b_seed, b_add, b_remove) = (
            b.up.clone(),
            b.down.clone(),
            b.peers.clone(),
            b.seed.clone(),
            b.add_tags.clone(),
            b.remove_tags.clone(),
        );
        // An empty box keeps each torrent's value (the line under the boxes says so), so the
        // placeholder only tells what that value is.
        let now = |values: Vec<Option<u32>>| {
            let v = shared_value(&values, L("no limit", "без предела"));
            match lang() {
                Lang::En => format!("now: {v}"),
                Lang::Ru => format!("сейчас: {v}"),
                Lang::PtBr => format!("agora: {v}"),
            }
        };

        // Category and tags.
        // "Leave as is" says what that is when the torrents agree.
        let first_cat = targets[0].category.clone();
        let keep = if targets.iter().all(|t| t.category == first_cat) {
            let now = first_cat.unwrap_or_else(|| L("no category", "без категории").to_owned());
            match lang() {
                Lang::En => format!("Leave as is ({now})"),
                Lang::Ru => format!("Не менять ({now})"),
                Lang::PtBr => format!("Manter como está ({now})"),
            }
        } else {
            L("Leave as is", "Не менять").to_owned()
        };
        let mut cat_choices = vec![keep, L("No category", "Без категории").to_owned()];
        cat_choices.extend(categories.iter().cloned());
        let chosen = match &self.category {
            CatChoice::Keep => 0,
            CatChoice::None => 1,
            CatChoice::Named(c) => categories.iter().position(|x| x == c).map_or(0, |i| i + 2),
        };
        let cats = categories.clone();
        let cat_select = select(
            "ed-cat",
            &cat_choices,
            chosen,
            32.,
            &p,
            window,
            cx,
            |this: &mut Self| &mut this.menus,
            Rc::new(move |this: &mut Self, i, _, cx| {
                this.category = match i {
                    0 => CatChoice::Keep,
                    1 => CatChoice::None,
                    i => cats
                        .get(i - 2)
                        .cloned()
                        .map_or(CatChoice::Keep, CatChoice::Named),
                };
                cx.notify();
            }),
            self.menus.open == Some("ed-cat"),
        );
        let mut all_tags: Vec<String> = Vec::new();
        for t in &targets {
            for tag in &t.tags {
                if !all_tags.contains(tag) {
                    all_tags.push(tag.clone());
                }
            }
        }
        let tags_now = if all_tags.is_empty() {
            L("No tags yet.", "Меток пока нет.").to_owned()
        } else {
            match lang() {
                Lang::En => format!("Now: {}.", all_tags.join(", ")),
                Lang::Ru => format!("Сейчас: {}.", all_tags.join(", ")),
                Lang::PtBr => format!("Agora: {}.", all_tags.join(", ")),
            }
        };
        let add_box = self.text_box(
            &b_add,
            L("e.g. linux, iso", "например, linux, iso").to_owned(),
            false,
            window,
            cx,
            &p,
        );
        let remove_box = self.text_box(
            &b_remove,
            L("e.g. old", "например, старое").to_owned(),
            false,
            window,
            cx,
            &p,
        );
        // A box keeps room for its placeholder ("now: no limit"): with bigger text a row of
        // three wraps rather than cutting it mid-word.
        let half = |label: &str, control: gpui_kit::AnyElement| {
            div()
                .flex_1()
                .min_w(theme::fs(13.) * 13.)
                .child(field(label.to_owned(), control, &p))
        };
        let mut body = div()
            .flex()
            .flex_col()
            .child(field(L("Category", "Категория"), cat_select, &p))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .child(half(
                        L("Add tags", "Добавить метки"),
                        add_box.into_any_element(),
                    ))
                    .child(half(
                        L("Remove tags", "Убрать метки"),
                        remove_box.into_any_element(),
                    )),
            )
            .child(hint(
                format!(
                    "{tags_now} {}",
                    L("Separate with commas.", "Через запятую.")
                ),
                &p,
            ));

        // Limits.
        let up_ph = now(targets.iter().map(|t| t.up_limit_kib).collect());
        let down_ph = now(targets.iter().map(|t| t.down_limit_kib).collect());
        let peers_ph = now(targets.iter().map(|t| t.peer_limit).collect());
        let up_box = self.text_box(&b_up, up_ph, bad("up"), window, cx, &p);
        let mut limits = div().flex().flex_wrap().gap_x(px(12.)).child(half(
            L("Upload, KB/s", "Отдача, КБ/с"),
            up_box.into_any_element(),
        ));
        if intake {
            let down_box = self.text_box(&b_down, down_ph, bad("down"), window, cx, &p);
            limits = limits.child(half(
                L("Download, KB/s", "Приём, КБ/с"),
                down_box.into_any_element(),
            ));
        }
        let peers_box = self.text_box(&b_peers, peers_ph, bad("peers"), window, cx, &p);
        limits = limits.child(half(
            L("Peers at most", "Пиров не больше"),
            peers_box.into_any_element(),
        ));
        body = body.child(limits);
        body = match &read {
            Err(w) if *w != "seed" && !w.is_empty() => body.child(field_err(
                L(
                    "Enter a whole number, 0 for no limit, or leave the box empty.",
                    "Введите целое число, 0 — без предела, или оставьте поле пустым.",
                ),
                &p,
            )),
            _ => body.child(hint(
                L(
                    "Empty leaves a torrent's own value; 0 lifts its limit. The overall limits in Settings still apply.",
                    "Пустое поле оставляет значение раздачи; 0 снимает её предел. Общие пределы из настроек действуют всё равно.",
                ),
                &p,
            )),
        };

        // Seeding after download (Intake).
        if intake {
            let mut ratio_choices = vec![L("Leave as is", "Не менять").to_owned()];
            ratio_choices.extend(
                [
                    L("1.0×", "1,0×"),
                    L("1.5×", "1,5×"),
                    L("2.0×", "2,0×"),
                    L("3.0×", "3,0×"),
                    L("no limit", "без предела"),
                ]
                .iter()
                .map(|s| s.to_string()),
            );
            let ratio_select = select(
                "ed-ratio",
                &ratio_choices,
                self.ratio,
                32.,
                &p,
                window,
                cx,
                |this: &mut Self| &mut this.menus,
                Rc::new(|this: &mut Self, i, _, cx| {
                    this.ratio = i;
                    cx.notify();
                }),
                self.menus.open == Some("ed-ratio"),
            );
            let seed_ph = now(targets
                .iter()
                .filter(|t| t.kind == Kind::Intake)
                .map(|t| t.seed_time_limit_mins)
                .collect());
            let seed_box = self.text_box(&b_seed, seed_ph, bad("seed"), window, cx, &p);
            body = body.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(12.))
                    .child(half(
                        L("After download, seed up to", "Раздавать после загрузки до"),
                        ratio_select,
                    ))
                    .child(half(
                        L(
                            "Stop seeding after, minutes",
                            "Остановить раздачу через, минут",
                        ),
                        seed_box.into_any_element(),
                    )),
            );
            if bad("seed") {
                body = body.child(field_err(
                    L(
                        "Enter whole minutes, 0 for no limit, or leave the box empty.",
                        "Введите целое число минут, 0 — без предела, или оставьте поле пустым.",
                    ),
                    &p,
                ));
            }
        }
        // The last row of boxes keeps the room the header leaves above the first (with the
        // dialog's own 8 px, 20 px) from the footer's line.
        let body = body.pb(px(12.));

        let can = read.is_ok() && !self.busy;
        let go_targets = targets.clone();
        let footer = vec![
            btn(
                "ed-cancel",
                Btn::Ghost,
                Size::Md,
                None,
                L("Cancel", "Отмена"),
                false,
                &p,
            )
            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
            .into_any_element(),
            btn(
                "ed-go",
                Btn::Primary,
                Size::Md,
                Some(glyph::CHECK),
                if n > 1 {
                    match lang() {
                        Lang::En => format!("Apply to {n}"),
                        Lang::Ru => format!("Применить к {n}"),
                        Lang::PtBr => format!("Aplicar a {n}"),
                    }
                } else {
                    L("Apply", "Применить").to_owned()
                },
                !can,
                &p,
            )
            .when(can, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| this.apply(go_targets.clone(), cx)))
            })
            .into_any_element(),
        ];
        let sub = if n == 1 {
            targets[0].name.clone()
        } else {
            let names: Vec<&str> = targets.iter().take(3).map(|t| t.name.as_str()).collect();
            let more = if n > 3 { "…" } else { "" };
            format!(
                "{}: {}{more}",
                count(
                    n as u64,
                    ["torrent", "torrents"],
                    ["раздача", "раздачи", "раздач"]
                ),
                names.join(", ")
            )
        };
        dialog(
            Frame {
                id: "edit",
                width: 600.,
                title: L("Category, tags, limits", "Категория, метки, пределы").into(),
                sub: Some(sub.into()),
                body: body.into_any_element(),
                footer: Some(footer),
                at,
                body_scrolls: false,
            },
            &self.focus.handle,
            &p,
            window,
            cx,
            Rc::new(|this: &mut Self, window, cx| {
                if this.menus.close() {
                    cx.notify();
                } else {
                    this.close(window, cx)
                }
            }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api::StateName, views::list::sort::tests::torrent};

    fn keep() -> Change {
        Change {
            category: CatChoice::Keep,
            add_tags: Vec::new(),
            remove_tags: Vec::new(),
            up: None,
            down: None,
            peers: None,
            ratio: None,
            seed_mins: None,
        }
    }

    #[test]
    fn empty_leaves_zero_lifts_a_number_sets() {
        assert_eq!(change(""), Ok(None));
        assert_eq!(change(" 0 "), Ok(Some(None)));
        assert_eq!(change("512"), Ok(Some(Some(512))));
        assert_eq!(change("-1"), Err(()));
        assert_eq!(change("1.5"), Err(()));
        assert_eq!(change("abc"), Err(()));
    }

    #[test]
    fn nothing_changed_sends_nothing() {
        let t = torrent("a", Kind::Intake, StateName::Downloading);
        assert!(steps(&t, &keep()).is_empty());
    }

    #[test]
    fn tags_are_added_and_removed_and_each_torrent_keeps_its_own() {
        let mut a = torrent("a", Kind::Intake, StateName::Downloading);
        a.tags = vec!["linux".into(), "old".into()];
        a.display_name = Some("Mine".into());
        a.category = Some("ISO".into());
        let c = Change {
            add_tags: vec!["new".into(), "Linux".into()],
            remove_tags: vec!["OLD".into()],
            ..keep()
        };
        assert_eq!(
            steps(&a, &c),
            vec![Step::Meta {
                name: Some("Mine".into()),
                category: Some("ISO".into()),
                tags: vec!["linux".into(), "new".into()],
            }]
        );
        let c = Change {
            category: CatChoice::None,
            ..keep()
        };
        assert_eq!(
            steps(&a, &c),
            vec![Step::Meta {
                name: Some("Mine".into()),
                category: None,
                tags: a.tags.clone(),
            }]
        );
    }

    #[test]
    fn limits_go_on_top_of_the_torrents_own() {
        let mut a = torrent("a", Kind::Intake, StateName::Downloading);
        a.down_limit_kib = Some(300);
        a.peer_limit = Some(40);
        let c = Change {
            up: Some(Some(100)),
            peers: Some(None),
            ..keep()
        };
        assert_eq!(
            steps(&a, &c),
            vec![Step::Limits {
                up: Some(100),
                down: Some(300),
                peers: None,
            }]
        );
        // Air never downloads: its download box is ignored.
        let air = torrent("b", Kind::Air, StateName::Seeding);
        let c = Change {
            down: Some(Some(5)),
            ratio: Some(Some(2.0)),
            seed_mins: Some(Some(60)),
            ..keep()
        };
        assert!(steps(&air, &c).is_empty());
    }

    #[test]
    fn a_seeding_limit_changed_leaves_the_others_as_they_were() {
        let mut a = torrent("a", Kind::Intake, StateName::Downloading);
        // The ratio follows Settings (2.0 now); the idle time is the torrent's own.
        a.ratio_limit = Some(2.0);
        a.share = SeedLimits {
            inactive_mins: LimitChoice::Own(30),
            ..SeedLimits::default()
        };
        let c = Change {
            seed_mins: Some(Some(90)),
            ..keep()
        };
        let share = SeedLimits {
            seed_time_mins: LimitChoice::Own(90),
            ..a.share
        };
        assert_eq!(share.ratio, LimitChoice::Global);
        assert_eq!(steps(&a, &c), vec![Step::Share(share)]);
        let c = Change {
            ratio: Some(None),
            ..keep()
        };
        let share = SeedLimits {
            ratio: LimitChoice::Unlimited,
            ..a.share
        };
        assert_eq!(steps(&a, &c), vec![Step::Share(share)]);
    }

    #[test]
    fn a_shared_value_or_a_note_that_they_differ() {
        assert_eq!(shared_value(&[Some(5), Some(5)], "∞"), "5");
        assert_eq!(shared_value(&[None, None], "∞"), "∞");
        assert_ne!(shared_value(&[Some(5), None], "∞"), "5");
    }
}
