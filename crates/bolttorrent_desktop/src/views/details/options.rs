//! The Options tab (`TorrentOptions` of TorrentOptions.tsx): the name in the list, category and
//! tags, this torrent's own limits, seeding after download, super seeding, forced start and,
//! for Intake, moving the files.

use crate::theme::KeyStop as _;
use std::rc::Rc;

use gpui_kit::Focusable as _;
use gpui_kit::component::input::InputState;
use gpui_kit::{
    AnyElement, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    api::{Kind, LimitChoice, StateName, Torrent},
    i18n::L,
    theme::{Palette, glyph},
};

use super::{
    DetailsView, OnPick, Popup,
    ui::{self, Variant, button, check_box},
};

/// "" means "no limit"; any non-empty value that is not a positive number is invalid.
pub fn num(s: &str) -> Result<Option<u32>, ()> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    match s.parse::<f64>() {
        // Less than a half is still a limit: the smallest there is, not "none".
        Ok(n) if n.is_finite() && n > 0. => {
            Ok(Some(n.round().clamp(1., u32::MAX as f64) as u32))
        }
        _ => Err(()),
    }
}

/// Tags as typed: comma separated, blanks and repeats dropped (as the engine keeps them).
pub fn tag_list(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in s.split(',').map(str::trim).filter(|x| !x.is_empty()) {
        if !out.iter().any(|t| t == tag) {
            out.push(tag.to_owned());
        }
    }
    out
}

/// What the boxes of Options say for a torrent as it is now.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Filled {
    pub name: String,
    pub tags: String,
    pub up: String,
    pub down: String,
    pub peers: String,
    pub seed_time: String,
    pub ratio: String,
    pub idle: String,
    pub category: String,
}

impl Filled {
    pub fn of(t: &Torrent) -> Self {
        let num = |n: Option<u32>| n.map(|v| v.to_string()).unwrap_or_default();
        Self {
            name: t.display_name.clone().unwrap_or_default(),
            tags: t.tags.join(", "),
            up: num(t.up_limit_kib),
            down: num(t.down_limit_kib),
            peers: num(t.peer_limit),
            seed_time: match t.share.seed_time_mins {
                LimitChoice::Own(m) => m.to_string(),
                _ => String::new(),
            },
            ratio: match t.share.ratio {
                LimitChoice::Own(r) => super::share::ratio_digits(r),
                _ => String::new(),
            },
            idle: match t.share.inactive_mins {
                LimitChoice::Own(m) => m.to_string(),
                _ => String::new(),
            },
            category: t.category.clone().unwrap_or_default(),
        }
    }
}

// Whether two texts of a box mean the same.
pub(super) fn same_text(a: &str, b: &str) -> bool {
    a.trim() == b.trim()
}

pub(super) fn same_tags(a: &str, b: &str) -> bool {
    tag_list(a) == tag_list(b)
}

pub(super) fn same_num(a: &str, b: &str) -> bool {
    a.trim() == b.trim() || matches!((num(a), num(b)), (Ok(a), Ok(b)) if a == b)
}

/// `.to-f`: a label over a control, with an optional hint under it.
fn field(label: &str, control: impl IntoElement, hint: Option<&str>, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .mb(px(10.))
        .min_w_0()
        .child(
            div()
                .text_size(crate::theme::fs(12.))
                .text_color(p.text_2)
                .child(label.to_owned()),
        )
        .child(control)
        .children(hint.map(|h| {
            div()
                .text_size(crate::theme::fs(12.))
                .line_height(crate::theme::fs(16.))
                .text_color(p.text_3)
                .child(h.to_owned())
        }))
}

/// `.to-apply`: a button at the right end of its own line.
fn apply_line(b: impl IntoElement) -> Div {
    div().flex().justify_end().mt(px(2.)).mb(px(8.)).child(b)
}

/// `.chk` with `.set-check`: a tick, a bold title and a quiet explanation.
fn check_row(
    id: &'static str,
    on: bool,
    title: &str,
    text: &str,
    p: &Palette,
) -> gpui_kit::Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_start()
        .gap(px(10.))
        .cursor_pointer()
        .key_stop()
        .child(
            div()
                .flex_shrink_0()
                .mt(px(2.))
                .child(check_box(on, false, p)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(crate::theme::fs(14.))
                        .child(title.to_owned()),
                )
                .child(
                    div()
                        .mt(px(2.))
                        .text_size(crate::theme::fs(12.))
                        .line_height(crate::theme::fs(16.8))
                        .text_color(p.text_3)
                        .child(text.to_owned()),
                ),
        )
}

fn value(s: &Entity<InputState>, cx: &Context<DetailsView>) -> String {
    s.read(cx).value().to_string()
}

/// Which button Enter in an Options field presses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EnterIn {
    /// The name and the tags: Save.
    Meta,
    /// The three limits: Apply limits.
    Limits,
    /// An own share limit: its Apply.
    Ratio,
    Time,
    Idle,
}

impl DetailsView {
    /// The torrent the boxes were filled for, as it is now.
    pub(super) fn boxes_torrent(&self, cx: &Context<Self>) -> Option<Torrent> {
        let hash = self.hash.as_deref()?;
        let ours = self.inputs_for.as_ref().is_some_and(|(h, _)| h == hash);
        ours.then(|| self.model.read(cx).torrent(hash).cloned())?
    }

    /// Enter in an Options field does what its button does, when the button is there.
    pub(super) fn enter_in(&mut self, which: EnterIn, cx: &mut Context<Self>) {
        let Some(t) = self.boxes_torrent(cx) else {
            return;
        };
        match which {
            EnterIn::Meta => self.save_meta(&t, cx),
            EnterIn::Limits => self.apply_limits(&t, cx),
            EnterIn::Ratio => self.apply_own_limit(&t, super::share::Which::Ratio, cx),
            EnterIn::Time => self.apply_own_limit(&t, super::share::Which::Time, cx),
            EnterIn::Idle => self.apply_own_limit(&t, super::share::Which::Idle, cx),
        }
    }

    /// The name, the category and the tags as Save would leave them: what was changed here,
    /// and the torrent's own for the rest.
    fn meta_typed(
        &self,
        t: &Torrent,
        cx: &Context<Self>,
    ) -> Option<(Option<String>, Option<String>, Vec<String>)> {
        let i = self.inputs.as_ref()?;
        let name = value(&i.name, cx);
        let name = if same_text(&name, &self.filled.name) {
            t.display_name.clone()
        } else {
            // The engine keeps no name of its own for the torrent's.
            Some(name.trim().to_owned()).filter(|n| !n.is_empty() && *n != t.original_name)
        };
        let category = if self.category == self.filled.category {
            t.category.clone()
        } else {
            Some(self.category.clone()).filter(|c| !c.is_empty())
        };
        let tags = value(&i.tags, cx);
        let tags = if same_tags(&tags, &self.filled.tags) {
            t.tags.clone()
        } else {
            tag_list(&tags)
        };
        Some((name, category, tags))
    }

    /// The three limits as Apply would leave them (upload, download, peers), or what is wrong
    /// with a box.
    #[allow(clippy::type_complexity)]
    fn limits_typed(
        &self,
        t: &Torrent,
        cx: &Context<Self>,
    ) -> Result<(Option<u32>, Option<u32>, Option<u32>), ()> {
        let Some(i) = &self.inputs else {
            return Err(());
        };
        let one = |s: &Entity<InputState>, filled: &str, now: Option<u32>| {
            let v = value(s, cx);
            if same_num(&v, filled) {
                Ok(now)
            } else {
                num(&v)
            }
        };
        Ok((
            one(&i.up, &self.filled.up, t.up_limit_kib)?,
            if t.kind == Kind::Intake {
                one(&i.down, &self.filled.down, t.down_limit_kib)?
            } else {
                t.down_limit_kib
            },
            one(&i.peers, &self.filled.peers, t.peer_limit)?,
        ))
    }

    /// Saves the name, the category and the tags as the boxes have them, if they changed.
    fn save_meta(&mut self, t: &Torrent, cx: &mut Context<Self>) {
        let Some((name, cat, tags)) = self.meta_typed(t, cx) else {
            return;
        };
        if name == t.display_name && cat == t.category && tags == t.tags {
            return;
        }
        let h = t.info_hash.clone();
        self.fire(
            L(
                "Couldn't save the name and category",
                "Не удалось сохранить название и категорию",
            ),
            move |b| b.set_torrent_meta(&h, name, cat, tags),
            cx,
        );
    }

    /// Applies the three limits as the boxes have them, if they are numbers and changed.
    fn apply_limits(&mut self, t: &Torrent, cx: &mut Context<Self>) {
        let Ok((up, down, peers)) = self.limits_typed(t, cx) else {
            return;
        };
        if up == t.up_limit_kib && down == t.down_limit_kib && peers == t.peer_limit {
            return;
        }
        let h = t.info_hash.clone();
        self.fire(
            L("Couldn't set the limits", "Не удалось задать пределы"),
            move |b| b.set_torrent_limits(&h, up, down, peers),
            cx,
        );
    }

    pub(super) fn render_options(
        &mut self,
        t: &Torrent,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(i) = &self.inputs else {
            return div().into_any_element();
        };
        let (name_s, tags_s, up_s, down_s, peers_s) = (
            i.name.clone(),
            i.tags.clone(),
            i.up.clone(),
            i.down.clone(),
            i.peers.clone(),
        );
        let intake = t.kind == Kind::Intake;
        let meta_dirty = self.meta_typed(t, cx).is_some_and(|(name, cat, tags)| {
            name != t.display_name || cat != t.category || tags != t.tags
        });
        let limits = self.limits_typed(t, cx);
        let limits_dirty = limits.map_or(true, |(up, down, peers)| {
            up != t.up_limit_kib || down != t.down_limit_kib || peers != t.peer_limit
        });
        let limits_ok = limits.is_ok();
        let kib_hint = L(
            "KB/s; empty = only the overall limit",
            "КБ/с; пусто — только общий предел",
        );
        // In the panel's narrow column the fields stand one under another: side by side each
        // got a sliver (the tags' label broke into syllables).
        let narrow = self
            .room
            .is_some_and(|r| r < 440. * super::panel::text_scale());
        // The category: the engine's list, and the torrent's own if it is not in it.
        let mut cats: Vec<String> = self
            .model
            .read(cx)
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
        if !self.category.is_empty() && !cats.contains(&self.category) {
            cats.push(self.category.clone());
        }
        let cur = self.category.clone();
        let mut choices = vec![(L("No category", "Без категории").to_owned(), cur.is_empty())];
        choices.extend(cats.iter().map(|c| (c.clone(), *c == cur)));
        let cats_rc = Rc::new(cats);
        let pick: OnPick = Rc::new(move |this: &mut Self, i: usize, cx: &mut Context<Self>| {
            this.category = if i == 0 {
                String::new()
            } else {
                cats_rc.get(i - 1).cloned().unwrap_or_default()
            };
            cx.notify();
        });
        let label = if cur.is_empty() {
            L("No category", "Без категории").to_owned()
        } else {
            cur.clone()
        };
        // Half of the 428 px row, less half the gap; the whole width in a narrow column.
        let half = match self.room {
            Some(r) if narrow => r,
            _ => (428. - 12.) / 2.,
        };
        let select = self.select_with_popup(
            "to-cat",
            &label,
            false,
            false,
            half,
            Popup::Category,
            choices,
            pick,
            window,
            p,
            cx,
        );

        let boxed = |s: &Entity<InputState>, cx: &Context<Self>| {
            let focused = s.read(cx).focus_handle(cx).is_focused(window);
            ui::input(s, focused, p)
        };

        let mut body = div()
            .pt(px(14.))
            .px(px(16.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .child(ui::h4(
                L("Name and category", "Название и категория"),
                4.,
                p,
            ))
            .child(field(
                L("Name in the list", "Название в списке"),
                boxed(&name_s, cx),
                Some(if intake {
                    L(
                        "Files on disk keep their names: the pencil by a file renames it.",
                        "Файлы на диске не переименовываются: для этого есть карандаш у файла.",
                    )
                } else {
                    L(
                        "Files on disk keep their names.",
                        "Файлы на диске не переименовываются.",
                    )
                }),
                p,
            ));
        body = body.child(
            div()
                .flex()
                .when(narrow, |d| d.flex_col())
                .gap(px(if narrow { 0. } else { 12. }))
                .child(
                    div()
                        .when(narrow, |d| d.w_full())
                        .when(!narrow, |d| d.w(px(half)))
                        .child(field(L("Category", "Категория"), select, None, p)),
                )
                .child(div().flex_1().min_w_0().child(field(
                    L("Tags", "Метки"),
                    boxed(&tags_s, cx),
                    Some(L("Separate with commas", "Через запятую")),
                    p,
                ))),
        );
        if meta_dirty {
            body = body.child(apply_line(
                button(
                    "to-save",
                    Variant::Primary,
                    true,
                    None,
                    L("Save", "Сохранить"),
                    false,
                    p,
                )
                .debug_selector(|| "to-save".into())
                .on_click(cx.listener(|this, _, _, cx| this.enter_in(EnterIn::Meta, cx))),
            ));
        }

        body = body.child(ui::h4(
            L("Limits for this torrent", "Пределы этой раздачи"),
            18.,
            p,
        ));
        // Narrow: the three fields in a column, their units said once under them.
        let (speed_hint, peers_hint) = if narrow {
            (None, None)
        } else {
            (
                Some(kib_hint),
                Some(L("Empty = the default", "Пусто — как по умолчанию")),
            )
        };
        let mut limits = div()
            .flex()
            .when(narrow, |d| d.flex_col())
            .gap(px(if narrow { 0. } else { 12. }))
            .child(div().flex_1().min_w_0().child(field(
                L("Upload, KB/s", "Отдача, КБ/с"),
                boxed(&up_s, cx),
                speed_hint,
                p,
            )));
        if intake {
            limits = limits.child(div().flex_1().min_w_0().child(field(
                L("Download, KB/s", "Приём, КБ/с"),
                boxed(&down_s, cx),
                speed_hint,
                p,
            )));
        }
        limits = limits.child(div().flex_1().min_w_0().child(field(
            L("Peers at most", "Пиров не больше"),
            boxed(&peers_s, cx),
            peers_hint,
            p,
        )));
        body = body.child(limits);
        if narrow {
            body = body.child(
                div()
                    .mt(px(-4.))
                    .mb(px(10.))
                    .text_size(crate::theme::fs(12.))
                    .line_height(crate::theme::fs(16.))
                    .text_color(p.text_3)
                    .child(L(
                        "Empty = only the overall limit; for peers, the default.",
                        "Пусто — только общий предел, для пиров — как по умолчанию.",
                    )),
            );
        }
        if limits_dirty {
            if limits_ok {
                body = body.child(apply_line(
                    button(
                        "to-limits",
                        Variant::Primary,
                        true,
                        None,
                        L("Apply limits", "Применить пределы"),
                        false,
                        p,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.enter_in(EnterIn::Limits, cx))),
                ));
            } else {
                body = body.child(
                    div()
                        .mt(px(4.))
                        .text_size(crate::theme::fs(12.))
                        .text_color(p.red)
                        .child(L(
                            "Enter a positive number, or leave empty for no limit.",
                            "Введите положительное число или оставьте поле пустым — без предела.",
                        )),
                );
            }
        }

        // Ratio, seeding time, inactive time and what happens at them (share.rs).
        body = body.child(self.render_share(t, window, p, cx));

        if intake {
            body = self.order_options(body, t, p, cx);
        }

        if t.kind == Kind::Air || t.finished {
            let (h, on) = (t.info_hash.clone(), t.super_seeding);
            body = body
                .child(ui::h4(L("Seeding", "Раздача"), 18., p))
                .child(
                    check_row(
                        "to-super",
                        on,
                        L("Super seeding", "Суперсид"),
                        L(
                            "For a new release with few seeds: each peer gets one rare piece at a time, so every piece leaves you about once and the peers trade the rest among themselves.",
                            "Для нового релиза, где мало раздающих: каждый пир получает по одному редкому куску, так что каждый кусок уходит от вас примерно один раз, а остальным пиры обмениваются сами.",
                        ),
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let h = h.clone();
                        this.fire(
                            L(
                                "Couldn't switch super seeding",
                                "Не удалось переключить суперсид",
                            ),
                            move |b| b.set_super_seeding(&h, !on),
                            cx,
                        );
                    })),
                );
        }

        if intake {
            // Air never waits in a queue.
            let (h, forced) = (t.info_hash.clone(), t.forced);
            body = body.child(ui::h4(L("Queue", "Очередь"), 18., p)).child(
                check_row(
                    "to-force",
                    forced,
                    L("Force start", "Запускать вне очереди"),
                    L(
                        "Runs now and ignores the download and seeding queues until you pause it.",
                        "Работает сразу и не ждёт очереди загрузок и раздач, пока вы не поставите паузу.",
                    ),
                    p,
                )
                .debug_selector(|| "to-force".into())
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(
                        L(
                            "Couldn't change forced start",
                            "Не удалось изменить принудительный запуск",
                        ),
                        move |b| b.set_forced(&h, !forced),
                        cx,
                    );
                })),
            );
            let moving = self.moving;
            let mut mv = button(
                "to-move",
                Variant::Ghost,
                true,
                Some(glyph::MOVE),
                if moving {
                    L("Moving…", "Переносим…")
                } else {
                    L("Move…", "Перенести…")
                },
                moving,
                p,
            );
            if !moving {
                let h = t.info_hash.clone();
                mv = mv.on_click(cx.listener(move |this, _, _, cx| this.move_files(h.clone(), cx)));
            }
            body = body
                .child(ui::h4(L("Where the files are", "Где лежат файлы"), 18., p))
                .child(folder_box(&t.folder, p).child(mv))
                .child(self.use_folder_line(t, p, cx));
            // A one-file download has no Files tab in Tablo's panel: its file is renamed here.
            if let Some([file]) = self.files.as_deref() {
                let path = file.path.clone();
                let line = match self.rename_field(&path, window, p, cx) {
                    Some(field) => field,
                    None => div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .py(px(2.))
                        .pl(px(12.))
                        .pr(px(4.))
                        .rounded(crate::theme::r(7.))
                        .bg(p.raise_2)
                        .text_size(crate::theme::fs(12.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(path.join(std::path::MAIN_SEPARATOR_STR)),
                        )
                        .child(self.rename_button("to-rename", path, false, p, cx))
                        .into_any_element(),
                };
                body = body.child(div().mt(px(10.)).child(field(
                    super::rename::file_name_label(),
                    line,
                    None,
                    p,
                )));
            }
            if let Some(to) = &t.final_folder {
                // Kept in the folder for incomplete downloads until it is complete.
                body = body.child(
                    div()
                        .mt(px(6.))
                        .text_size(crate::theme::fs(12.))
                        .line_height(crate::theme::fs(16.))
                        .text_color(p.text_3)
                        .child(super::l2(
                            format!("When it is complete, it moves to {to}"),
                            format!("Когда загрузится, переедет в {to}"),
                        )),
                );
            }
            // qBittorrent's Automatic Torrent Management, one download at a time. A folder
            // chosen by hand is never moved by a category, so it has none (the engine refuses).
            let (h, on) = (t.info_hash.clone(), t.auto_tmm);
            body = body.when(!t.folder_by_hand, |body| body.child(div().mt(px(8.)).child(
                check_row(
                    "to-tmm",
                    on,
                    L("Automatic management", "Автоуправление"),
                    L(
                        "The folder follows the category: its folder, else the download folder. Turned on, the files move there; a new category moves them again.",
                        "Папка следует за категорией: её папка, иначе папка загрузок. Включите — файлы переедут туда; сменится категория — переедут снова.",
                    ),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(
                        L(
                            "Couldn't switch automatic management",
                            "Не удалось переключить автоуправление",
                        ),
                        move |b| b.set_auto_tmm(&h, !on),
                        cx,
                    );
                })),
            )));
        } else {
            // Air seeds where its files are: it is pointed at another folder, never moved.
            body = body
                .child(ui::h4(L("Where the files are", "Где лежат файлы"), 18., p))
                .child(folder_box(&t.folder, p).pr(px(12.)))
                .child(self.use_folder_line(t, p, cx));
        }
        body.into_any_element()
    }

    /// "Use existing folder…" under the folder's line (issue #14), and what it does, or what a
    /// folder chosen so means for a download.
    fn use_folder_line(&self, t: &Torrent, p: &Palette, cx: &mut Context<Self>) -> Div {
        use crate::views::dialogs::use_folder;
        let busy = self.moving || t.state == StateName::Checking;
        let mut b = button(
            "to-use-folder",
            Variant::Ghost,
            true,
            Some(glyph::FOLDER_OPEN),
            use_folder::label(),
            busy,
            p,
        )
        .debug_selector(|| "to-use-folder".into());
        if !busy {
            let h = t.info_hash.clone();
            b = b.on_click(cx.listener(move |this, _, _, cx| {
                use_folder::use_folder_dialog(this.model.clone(), vec![h.clone()], cx);
            }));
        }
        let note = if t.folder_by_hand {
            L(
                "This folder was chosen by hand: neither the folder for completed downloads nor a category moves its files.",
                "Эту папку указали вручную: ни папка для завершённых, ни категория её файлы не переносят.",
            )
        } else {
            L(
                "Points it at a folder that already holds its files: they are read and checked there, nothing is moved.",
                "Указать папку, где файлы уже лежат: BoltTorrent прочитает и сверит их там, ничего не переносится.",
            )
        };
        div()
            .mt(px(8.))
            .flex()
            .flex_col()
            .items_start()
            .gap(px(6.))
            .child(b)
            .child(
                div()
                    .text_size(crate::theme::fs(12.))
                    .line_height(crate::theme::fs(16.))
                    .text_color(p.text_3)
                    .child(note),
            )
    }

    /// "How it downloads" (Intake): qBittorrent's sequential order and first and last pieces
    /// first, each a tick that applies at once.
    fn order_options(&self, body: Div, t: &Torrent, p: &Palette, cx: &mut Context<Self>) -> Div {
        let (h, seq) = (t.info_hash.clone(), t.sequential);
        let (h2, ends) = (t.info_hash.clone(), t.first_last_pieces);
        let what = L(
            "Couldn't change the download order",
            "Не удалось сменить порядок загрузки",
        );
        body.child(ui::h4(L("Download order", "Порядок загрузки"), 18., p))
            .child(
                check_row(
                    "to-seq",
                    seq,
                    crate::views::list::menu::sequential_label(),
                    L(
                        "Pieces come in order, from the start of each file to its end: you can watch while it downloads. Pieces a player waits for still come first.",
                        "Куски приходят по порядку, от начала файла к концу: можно смотреть, пока качается. Куски, которых ждёт плеер, всё равно идут первыми.",
                    ),
                    p,
                )
                .mb(px(10.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h.clone();
                    this.fire(what, move |b| b.set_sequential(&h, !seq), cx);
                })),
            )
            .child(
                check_row(
                    "to-ends",
                    ends,
                    crate::views::list::menu::first_last_label(),
                    L(
                        "The start and the end of each file come before the rest, so a player can open it early.",
                        "Начало и конец каждого файла приходят раньше остального, и плеер может открыть файл заранее.",
                    ),
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let h = h2.clone();
                    this.fire(what, move |b| b.set_first_last_pieces(&h, !ends), cx);
                })),
            )
    }

    /// Asks for a folder and moves the files there.
    fn move_files(&mut self, hash: String, cx: &mut Context<Self>) {
        crate::views::dialogs::move_storage_dialog(
            self.model.clone(),
            hash,
            |this, busy, cx| {
                this.moving = busy;
                cx.notify();
            },
            cx,
        );
    }
}

/// The folder's line: its path, cut short with the whole in a tooltip.
fn folder_box(folder: &str, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .py(px(6.))
        .pl(px(12.))
        .pr(px(4.))
        .rounded(crate::theme::r(7.))
        .bg(p.raise_2)
        .text_size(crate::theme::fs(12.))
        .child(
            div()
                .id("to-folder")
                .flex_1()
                .min_w_0()
                .truncate()
                .child(folder.to_owned())
                .tooltip(ui::tip(folder.to_owned())),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_means_no_limit_and_bad_numbers_are_rejected() {
        assert_eq!(num(""), Ok(None));
        assert_eq!(num("  "), Ok(None));
        assert_eq!(num("0"), Err(()));
        assert_eq!(num("-5"), Err(()));
        assert_eq!(num("abc"), Err(()));
        assert_eq!(num("12.6"), Ok(Some(13)));
        assert_eq!(num("0.4"), Ok(Some(1)), "a limit, not its absence");
        assert_eq!(num(" 500 "), Ok(Some(500)));
    }

    #[test]
    fn tags_split_on_commas() {
        assert_eq!(tag_list(" linux, iso ,, "), vec!["linux", "iso"]);
        assert!(tag_list("").is_empty());
        assert_eq!(tag_list("iso, linux, iso"), vec!["iso", "linux"]);
        assert!(same_tags("iso,linux,", "iso, linux") && !same_tags("iso", "linux"));
        assert!(same_num(" 13", "12.6") && same_num("", " ") && !same_num("x", "1"));
    }
}
