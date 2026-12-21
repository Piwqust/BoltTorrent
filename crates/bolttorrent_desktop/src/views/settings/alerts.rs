//! «Уведомления» (Notifications) and «RSS» in Settings: qBittorrent 5.3's notification
//! switches, "Run external program" on torrent added and finished with its parameters, e-mail
//! on download completion with a test e-mail, and the RSS options (fetching, the interval,
//! articles per feed, auto-download, the smart episode filter). The values come from
//! `Backend::alerts` / `rss_options` when the section opens (or a search starts) and go back
//! whole with each change; the toast's «Отменить» puts the fields that changed back. Both pages
//! are groups of rows (`ui`, «Группы»).

use std::collections::HashMap;

use gpui_kit::component::input::{InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::{
    AppContext as _, AsyncApp, Context, Div, Entity, FocusHandle, Focusable as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

use super::{Key, SettingsView, Turns, carry, defaults, help::Term, newest, tr, ui};
use crate::{
    api::{Alerts, AppSettings, MailSecurity, RssOptions},
    i18n::L,
    theme::{self, Palette},
    views::dialogs::spinner,
};

/// What the settings search finds Notifications by.
pub const ALERTS_KEYWORDS: &str = "notifications notify added finished complete error tracker io e-mail email mail smtp ssl tls starttls password test external program run console parameters уведомления добавлена готова ошибка трекер почта письмо пароль проверка программа запуск консоль параметры";
/// What the settings search finds RSS by.
pub const RSS_KEYWORDS: &str = "rss feeds articles refresh interval auto download smart episode filter repack proper ленты статьи обновление автозагрузка умный фильтр эпизодов";

/// The one-line boxes of the two pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ABox {
    OnAdded,
    From,
    To,
    Server,
    User,
    Password,
    RssMins,
    MaxArticles,
}

/// The two programs started on events: «При добавлении» (`alerts.json`) and «При завершении»
/// (the window's settings, `Key::RunOnDone`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prog {
    Added,
    Done,
}

/// What the pages keep between frames.
#[derive(Default)]
pub(super) struct AlertsPage {
    alerts: Option<Alerts>,
    rss: Option<RssOptions>,
    /// The settings couldn't be read (else «Loading…» would stay for good).
    failed: bool,
    gen_: u64,
    boxes: HashMap<ABox, Entity<InputState>>,
    synced: HashMap<ABox, String>,
    errors: HashMap<ABox, String>,
    /// The title of each box's row: the toast «Сохранено: …» names it when the box is left.
    titles: HashMap<ABox, SharedString>,
    /// A program picked with «Обзор…» that the app refuses: it goes into its box on the next
    /// frame, with the reason under the row (the box needs the window).
    pending: HashMap<ABox, String>,
    pending_done: Option<String>,
    subs: Vec<Subscription>,
    filters: Option<Entity<TextareaState>>,
    filters_synced: Option<String>,
    filters_error: Option<String>,
    /// A test e-mail under way, then its answer: Ok(to whom) or Err(why).
    testing: bool,
    test_result: Option<Result<String, String>>,
    /// The placeholder each box shows, in its language (the password's changes once one is
    /// saved).
    placeholders: HashMap<ABox, (crate::i18n::Lang, String)>,
    /// The SMTP password typed last in this session: the box empties once it is saved, and a
    /// test e-mail sent right after must still use it.
    typed_pw: Option<String>,
    turns: Turns<(Alerts, Option<String>)>,
    rss_turns: Turns<RssOptions>,
}

impl AlertsPage {
    /// The section opens again: the boxes show the saved values again, without errors.
    pub(super) fn forget(&mut self) {
        self.synced.clear();
        self.errors.clear();
        self.pending.clear();
        self.pending_done = None;
        self.filters_synced = None;
        self.filters_error = None;
        if !self.testing {
            self.test_result = None;
        }
    }
}

/// The saved value a box shows.
fn box_value(b: ABox, a: &Alerts, r: &RssOptions, app: &AppSettings) -> String {
    match b {
        ABox::OnAdded => a.run_on_added.clone().unwrap_or_default(),
        ABox::From => a.mail.from.clone(),
        ABox::To => a.mail.to.clone(),
        ABox::Server => a.mail.server.clone(),
        ABox::User => a.mail.username.clone(),
        ABox::Password => String::new(),
        ABox::RssMins => app.rss_refresh_mins.to_string(),
        ABox::MaxArticles => r.max_articles.to_string(),
    }
}

/// An address box: something@something, or several separated by commas.
fn addresses_ok(t: &str, many: bool) -> bool {
    let parts: Vec<&str> = t
        .split([',', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    !parts.is_empty()
        && (many || parts.len() == 1)
        && parts.iter().all(|p| {
            let addr = p
                .rsplit_once('<')
                .map_or(*p, |(_, a)| a.trim_end_matches('>'));
            addr.split_once('@')
                .is_some_and(|(u, d)| !u.is_empty() && d.contains('.') && !d.ends_with('.'))
        })
}

/// The command line `cmd` with its program replaced by `exe` (in quotes); its arguments stay.
fn with_program(cmd: &str, exe: &str) -> String {
    let cmd = cmd.trim();
    let args = match cmd.strip_prefix('"') {
        Some(rest) => rest.find('"').map_or("", |i| &rest[i + 1..]),
        None => cmd.find(char::is_whitespace).map_or("", |i| &cmd[i..]),
    }
    .trim();
    if args.is_empty() {
        format!("\"{exe}\"")
    } else {
        format!("\"{exe}\" {args}")
    }
}

/// The parameters qBittorrent's "Run external program" offers, with their meaning.
pub fn parameters() -> [(&'static str, &'static str); 13] {
    [
        ("%N", L("torrent name", "название раздачи")),
        ("%L", L("category", "категория")),
        (
            "%G",
            L("tags (separated by commas)", "метки (через запятую)"),
        ),
        (
            "%F",
            L(
                "content path (the file, or the torrent's folder)",
                "путь к содержимому (файл или папка раздачи)",
            ),
        ),
        (
            "%R",
            L(
                "root path (the torrent's own folder)",
                "корневой путь (своя папка раздачи)",
            ),
        ),
        ("%D", L("save path", "папка сохранения")),
        ("%C", L("number of files", "число файлов")),
        ("%Z", L("torrent size (bytes)", "размер раздачи (байты)")),
        ("%T", L("current tracker", "текущий трекер")),
        ("%I", L("info hash v1", "инфо-хеш v1")),
        (
            "%J",
            L(
                "info hash v2 (\u{201c}-\u{201d} when none)",
                "инфо-хеш v2 («-», если нет)",
            ),
        ),
        ("%K", L("torrent ID", "ID раздачи")),
        ("%H", L("info hash", "инфо-хеш")),
    ]
}

impl SettingsView {
    /// Reads the notification and RSS settings (when either section opens, a search starts,
    /// after a change).
    pub(super) fn load_alerts(&mut self, cx: &mut Context<Self>) {
        self.alerts.gen_ += 1;
        let gen_ = self.alerts.gen_;
        let b = self.model.read(cx).backend();
        let call: crate::api::Call<(Alerts, RssOptions)> =
            Box::pin(futures::future::try_join(b.alerts(), b.rss_options()));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let got = call.await;
            let _ = this.update(cx, |this, cx| {
                if this.alerts.gen_ == gen_ {
                    match got {
                        Ok((a, r)) => {
                            this.alerts.alerts = Some(a);
                            this.alerts.rss = Some(r);
                            this.alerts.failed = false;
                        }
                        Err(_) => {
                            this.alerts.failed =
                                this.alerts.alerts.is_none() || this.alerts.rss.is_none();
                        }
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// «Loading…», or what failed and «Try again».
    fn alerts_waiting(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        if self.alerts.failed {
            return div().child(self.read_failed(
                "set-alerts-retry",
                L(
                    "Couldn't read the notification and RSS settings.",
                    "Не удалось прочитать настройки уведомлений и RSS.",
                ),
                p,
                cx,
                |this, cx| this.load_alerts(cx),
            ));
        }
        div().child(ui::cs(L("Loading…", "Загрузка…"), false, p))
    }

    /// Saves the notification settings with one change (`password`: a new SMTP password).
    pub(super) fn save_alerts(
        &mut self,
        cx: &mut Context<Self>,
        password: Option<String>,
        edit: impl FnOnce(&mut Alerts),
    ) {
        let Some(cur) = self.alerts.alerts.clone() else {
            return;
        };
        let mut next = cur.clone();
        edit(&mut next);
        if next == cur && password.is_none() {
            return;
        }
        self.alerts_changed(cur, next, password, cx);
    }

    /// Sends `next` over `cur`: one save at a time, the newest last (a new password waiting is
    /// kept), and a reading on its way would show the old value. «Отменить» puts the fields
    /// that changed back; a password cannot be put back, so its save shows no toast.
    fn alerts_changed(
        &mut self,
        cur: Alerts,
        mut next: Alerts,
        password: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let undoable = password.is_none();
        if let Some(pw) = &password {
            next.mail.password = (!pw.is_empty()).then(String::new);
        }
        self.alerts.alerts = Some(next.clone());
        self.alerts.gen_ += 1;
        let merge = |(_, old_pw): (Alerts, Option<String>), (new, new_pw): (Alerts, Option<String>)| {
            (new, new_pw.or(old_pw))
        };
        if let Some(job) = self.alerts.turns.ask((next.clone(), password), merge) {
            self.send_alerts(job, cx);
        }
        if undoable {
            let a = self.announce_later(Box::new(move |this: &mut Self, cx: &mut Context<Self>| {
                this.save_alerts(cx, None, move |a| *a = carry(a, &next, &cur))
            }));
            self.alerts.turns.announce(a);
        }
        cx.notify();
    }

    fn send_alerts(&mut self, (next, password): (Alerts, Option<String>), cx: &mut Context<Self>) {
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().set_alerts(next, password);
            m.act(
                L(
                    "Couldn't save the notification settings",
                    "Не удалось сохранить настройки уведомлений",
                ),
                call,
                cx,
            )
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let ok = task.await.is_some();
            let _ = this.update(cx, |this, cx| {
                let (next, said) = this.alerts.turns.done(ok);
                this.say(said, cx);
                match next {
                    Some(job) => this.send_alerts(job, cx),
                    None if !this.alerts.rss_turns.busy() => this.load_alerts(cx),
                    None => {}
                }
            });
        })
        .detach();
    }

    /// Saves the RSS options with one change.
    pub(super) fn save_rss(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut RssOptions)) {
        let Some(cur) = self.alerts.rss.clone() else {
            return;
        };
        let mut next = cur.clone();
        edit(&mut next);
        if next == cur {
            return;
        }
        self.rss_changed(cur, next, cx);
    }

    /// Sends `next` over `cur`, one save at a time; «Отменить» puts the fields that changed
    /// back.
    fn rss_changed(&mut self, cur: RssOptions, next: RssOptions, cx: &mut Context<Self>) {
        self.alerts.rss = Some(next.clone());
        self.alerts.gen_ += 1;
        if let Some(job) = self.alerts.rss_turns.ask(next.clone(), newest) {
            self.send_rss(job, cx);
        }
        let a = self.announce_later(Box::new(move |this: &mut Self, cx: &mut Context<Self>| {
            this.save_rss(cx, move |r| *r = carry(r, &next, &cur))
        }));
        self.alerts.rss_turns.announce(a);
        cx.notify();
    }

    fn send_rss(&mut self, next: RssOptions, cx: &mut Context<Self>) {
        let task = self.model.update(cx, |m, cx| {
            let call = m.backend().set_rss_options(next);
            m.act(
                L(
                    "Couldn't save the RSS settings",
                    "Не удалось сохранить настройки RSS",
                ),
                call,
                cx,
            )
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let ok = task.await.is_some();
            let _ = this.update(cx, |this, cx| {
                let (next, said) = this.alerts.rss_turns.done(ok);
                this.say(said, cx);
                match next {
                    Some(next) => this.send_rss(next, cx),
                    None if !this.alerts.turns.busy() => this.load_alerts(cx),
                    None => {}
                }
            });
        })
        .detach();
    }

    fn a_box(
        &mut self,
        b: ABox,
        value: String,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if !self.alerts.boxes.contains_key(&b) {
            let state = cx.new(|cx| InputState::new(window, cx).masked(b == ABox::Password));
            self.alerts.subs.push(cx.subscribe_in(
                &state,
                window,
                move |this, _, ev: &InputEvent, _, cx| match ev {
                    // Saved under the name of the box's row; the row pressed to leave the box
                    // keeps its name for its own change.
                    InputEvent::Blur | InputEvent::PressEnter { .. } => {
                        let pressed = ui::take_touched();
                        if let Some(t) = this.alerts.titles.get(&b).cloned() {
                            ui::touch(t);
                        }
                        this.commit_a(b, cx);
                        ui::untouch();
                        if let Some(t) = pressed {
                            ui::touch(t);
                        }
                    }
                    // The error goes once the text is right (a program's, once it is allowed).
                    InputEvent::Change => {
                        let keep = b == ABox::OnAdded
                            && bolttorrent_services::check_program(this.a_text(b, cx).trim()).is_err();
                        if !keep && this.alerts.errors.remove(&b).is_some() {
                            cx.notify();
                        }
                    }
                    InputEvent::Focus => {}
                },
            ));
            self.alerts.boxes.insert(b, state);
        }
        let state = self.alerts.boxes[&b].clone();
        // The placeholder of the current language, and of the password's state.
        let want = (crate::i18n::lang(), placeholder.to_owned());
        if self.alerts.placeholders.get(&b) != Some(&want) {
            state.update(cx, |s, cx| s.set_placeholder(want.1.clone(), window, cx));
            self.alerts.placeholders.insert(b, want);
        }
        let focused = state.read(cx).focus_handle(cx).is_focused(window);
        if !focused && self.alerts.synced.get(&b) != Some(&value) {
            state.update(cx, |s, cx| s.set_value(value.clone(), window, cx));
            self.alerts.synced.insert(b, value);
            self.alerts.errors.remove(&b);
        }
        // A refused program picked with «Обзор…»: in the box, with its reason.
        if let Some(t) = self.alerts.pending.remove(&b) {
            state.update(cx, |s, cx| s.set_value(t, window, cx));
        }
        state
    }

    fn a_text(&self, b: ABox, cx: &Context<Self>) -> String {
        self.alerts
            .boxes
            .get(&b)
            .map(|s| s.read(cx).value().to_string())
            .unwrap_or_default()
    }

    /// A box was left (or Enter pressed): check and save.
    fn commit_a(&mut self, b: ABox, cx: &mut Context<Self>) {
        let t = self.a_text(b, cx).trim().to_owned();
        let bad = |this: &mut Self, e: &str, cx: &mut Context<Self>| {
            this.alerts.errors.insert(b, e.to_owned());
            cx.notify();
        };
        match b {
            ABox::OnAdded => {
                // A program the app would refuse stays in the box with the reason, instead of
                // a toast and the old command back.
                if let Err(e) = bolttorrent_services::check_program(&t) {
                    return bad(self, &e, cx);
                }
                let next = (!t.is_empty()).then_some(t);
                self.save_alerts(cx, None, |a| a.run_on_added = next);
            }
            ABox::From => {
                if !t.is_empty() && !addresses_ok(&t, false) {
                    return bad(
                        self,
                        L(
                            "One address, like bolttorrent@example.org",
                            "Один адрес, например bolttorrent@example.org",
                        ),
                        cx,
                    );
                }
                self.save_alerts(cx, None, |a| a.mail.from = t);
            }
            ABox::To => {
                if !t.is_empty() && !addresses_ok(&t, true) {
                    return bad(
                        self,
                        L(
                            "Addresses separated by commas, like me@example.org, family@example.org",
                            "Адреса через запятую, например me@example.org, family@example.org",
                        ),
                        cx,
                    );
                }
                self.save_alerts(cx, None, |a| a.mail.to = t);
            }
            ABox::Server => {
                let port_ok = match t.rsplit_once(':') {
                    Some((h, p)) if !h.contains(':') || h.ends_with(']') => {
                        p.parse::<u16>().is_ok_and(|p| p > 0)
                    }
                    _ => true,
                };
                if t.contains(char::is_whitespace) || !port_ok {
                    return bad(
                        self,
                        L(
                            "A server like smtp.example.org, or smtp.example.org:587",
                            "Сервер вроде smtp.example.org или smtp.example.org:587",
                        ),
                        cx,
                    );
                }
                self.save_alerts(cx, None, |a| a.mail.server = t);
            }
            ABox::User => self.save_alerts(cx, None, |a| a.mail.username = t),
            ABox::Password => {
                // an empty box keeps the saved password; the cross button removes it
                let typed = self.a_text(b, cx);
                if !typed.is_empty() {
                    self.alerts.typed_pw = Some(typed.clone());
                    self.save_alerts(cx, Some(typed), |_| {});
                    // the next frame empties the box (it is no longer focused then)
                    self.alerts.synced.remove(&b);
                }
            }
            ABox::RssMins => match t.parse::<u32>() {
                Ok(n) if (1..=10_080).contains(&n) => {
                    self.edit_app(cx, move |a| a.rss_refresh_mins = n);
                }
                _ => bad(
                    self,
                    L(
                        "Minutes, from 1 to 10080 (a week)",
                        "Минуты, от 1 до 10080 (неделя)",
                    ),
                    cx,
                ),
            },
            ABox::MaxArticles => match t.parse::<u32>() {
                Ok(n) if n <= bolttorrent_services::MAX_MAX_ARTICLES => {
                    self.save_rss(cx, move |r| r.max_articles = n);
                }
                _ => bad(
                    self,
                    &tr(
                        format!(
                            "A whole number from 0 to {}",
                            bolttorrent_services::MAX_MAX_ARTICLES
                        ),
                        format!(
                            "Целое число от 0 до {}",
                            bolttorrent_services::MAX_MAX_ARTICLES
                        ),
                        format!(
                            "Um número inteiro de 0 a {}",
                            bolttorrent_services::MAX_MAX_ARTICLES
                        ),
                    ),
                    cx,
                ),
            },
        }
    }

    /// The box `b` as a row's control (`unit`: a number box with its unit inside, else a text
    /// box `width` px wide or as wide as the row lets it); its error and focus. `inert`: its
    /// row is a dependent one whose switch is off, so the box takes no text.
    #[allow(clippy::too_many_arguments)]
    fn a_input(
        &mut self,
        b: ABox,
        title: &str,
        value: String,
        placeholder: &str,
        width: Option<f32>,
        unit: Option<&str>,
        inert: bool,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Div, Option<String>, FocusHandle) {
        let state = self.a_box(b, value, placeholder, window, cx);
        let focus = state.read(cx).focus_handle(cx);
        let focused = focus.is_focused(window);
        let error = self.alerts.errors.get(&b).cloned();
        self.alerts.titles.insert(b, title.to_owned().into());
        let bad = error.is_some();
        let control = match unit {
            Some(u) => ui::num_box(&state, focus.clone(), focused, bad, u, inert, p),
            None => ui::text_box_inert(&state, focus.clone(), focused, bad, width, inert, p),
        };
        (control, error, focus)
    }

    /// A row with the box `b` on the right, its hint (or error) under the title; `parent`: a
    /// dependent row, inert while it is false.
    #[allow(clippy::too_many_arguments)]
    fn a_row(
        &mut self,
        b: ABox,
        id: &'static str,
        title: &str,
        hint: String,
        placeholder: &str,
        width: Option<f32>,
        unit: Option<&str>,
        parent: Option<bool>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let (a, r, app) = (
            self.alerts.alerts.clone().unwrap_or_default(),
            self.alerts.rss.clone().unwrap_or_default(),
            self.app(cx),
        );
        let value = app.map_or_else(String::new, |app| box_value(b, &a, &r, &app));
        let (control, error, focus) = self.a_input(
            b,
            title,
            value,
            placeholder,
            width,
            unit,
            parent == Some(false),
            p,
            window,
            cx,
        );
        ui::Row::new(id, title.to_owned())
            .hint(hint)
            .error(error)
            .control(control)
            .focus_on_label(focus)
            .when_some(parent, |r, on| r.sub(on))
    }

    /// An item of «Уведомления Windows» kept in `alerts.json`: a square tick box, inert while
    /// «Показывать уведомления» is off.
    #[allow(clippy::too_many_arguments)]
    fn alert_check(
        &mut self,
        id: &'static str,
        title: &str,
        hint: &str,
        a: &Alerts,
        flag: fn(&mut Alerts) -> &mut bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let on = *flag(&mut a.clone());
        let default = *flag(&mut Alerts::default());
        ui::check_row(id, on, title.to_owned(), p)
            .hint(hint.to_owned())
            .sub(a.show)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.save_alerts(cx, None, |a| {
                    let f = flag(a);
                    *f = !*f;
                })
            }))
            .changed(
                on != default,
                cx.listener(move |this, _, _, cx| {
                    this.save_alerts(cx, None, move |a| *flag(a) = default)
                }),
            )
    }

    /// An item of «Уведомления Windows» kept in the window's settings (`window.json`).
    #[allow(clippy::too_many_arguments)]
    fn app_check(
        &mut self,
        id: &'static str,
        title: &str,
        hint: &str,
        app: &AppSettings,
        show: bool,
        flag: fn(&mut AppSettings) -> &mut bool,
        default: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let on = *flag(&mut app.clone());
        ui::check_row(id, on, title.to_owned(), p)
            .hint(hint.to_owned())
            .sub(show)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit_app(cx, |a| {
                    let f = flag(a);
                    *f = !*f;
                })
            }))
            .changed(
                on != default,
                cx.listener(move |this, _, _, cx| this.edit_app(cx, move |a| *flag(a) = default)),
            )
    }

    /// A switch of `alerts.json`, with its changed mark (`parent`: a dependent row).
    #[allow(clippy::too_many_arguments)]
    fn alert_switch(
        &mut self,
        id: &'static str,
        title: &str,
        hint: &str,
        a: &Alerts,
        flag: fn(&mut Alerts) -> &mut bool,
        parent: Option<bool>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let on = *flag(&mut a.clone());
        let default = *flag(&mut Alerts::default());
        ui::switch_row(id, on, title.to_owned(), p, window, cx)
            .hint(hint.to_owned())
            .when_some(parent, |r, on| r.sub(on))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.save_alerts(cx, None, |a| {
                    let f = flag(a);
                    *f = !*f;
                })
            }))
            .changed(
                on != default,
                cx.listener(move |this, _, _, cx| {
                    this.save_alerts(cx, None, move |a| *flag(a) = default)
                }),
            )
    }

    /// A switch of the RSS options, with its changed mark.
    #[allow(clippy::too_many_arguments)]
    fn rss_switch(
        &mut self,
        id: &'static str,
        title: &str,
        hint: &str,
        r: &RssOptions,
        flag: fn(&mut RssOptions) -> &mut bool,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let on = *flag(&mut r.clone());
        let default = *flag(&mut RssOptions::default());
        ui::switch_row(id, on, title.to_owned(), p, window, cx)
            .hint(hint.to_owned())
            .on_click(cx.listener(move |this, _, _, cx| {
                this.save_rss(cx, |r| {
                    let f = flag(r);
                    *f = !*f;
                })
            }))
            .changed(
                on != default,
                cx.listener(move |this, _, _, cx| this.save_rss(cx, move |r| *flag(r) = default)),
            )
    }

    /// A program started on an event: its command line the whole width, «Обзор…» to pick the
    /// program (its arguments stay), the reason when the app refuses it and a warning about
    /// what it may not get.
    fn program_row(
        &mut self,
        prog: Prog,
        saved: Option<String>,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let (id, pick_id, title, hint, placeholder) = match prog {
            Prog::Added => (
                "set-al-on-added",
                "set-al-on-added-pick",
                L("When a torrent is added", "При добавлении раздачи"),
                L(
                    "A program and its parameters, such as C:\\Tools\\notify.exe \"%N\". Empty: off.",
                    "Программа и её параметры, например C:\\Tools\\notify.exe \"%N\". Пусто\u{a0}— выключено",
                ),
                "\"C:\\Tools\\added.exe\" \"%N\" \"%L\"",
            ),
            Prog::Done => (
                "set-al-on-done",
                "set-al-on-done-pick",
                L("When a download finishes", "При завершении загрузки"),
                L(
                    "Such as C:\\Tools\\unpack.cmd \"%F\": %F is the file or the torrent's folder, %D the save folder. Empty: off.",
                    "Например, C:\\Tools\\unpack.cmd \"%F\": %F\u{a0}— файл или папка раздачи, %D\u{a0}— папка сохранения. Пусто\u{a0}— выключено",
                ),
                "\"C:\\Tools\\done.exe\" \"%N\" \"%F\"",
            ),
        };
        let value = saved.clone().unwrap_or_default();
        let (control, error, focus) = match prog {
            Prog::Added => {
                self.a_input(ABox::OnAdded, title, value, placeholder, None, None, false, p, window, cx)
            }
            Prog::Done => {
                let state = self.field(Key::RunOnDone, Some(value), placeholder, window, cx);
                self.titles.insert(Key::RunOnDone, title.into());
                if let Some(t) = self.alerts.pending_done.take() {
                    state.update(cx, |s, cx| s.set_value(t, window, cx));
                }
                let focus = state.read(cx).focus_handle(cx);
                let error = self.fields.get(&Key::RunOnDone).and_then(|f| f.error.clone());
                let boxed = ui::text_box(&state, focus.clone(), focus.is_focused(window), error.is_some(), None, p);
                (boxed, error, focus)
            }
        };
        let browse = ui::button(pick_id, None, L("Browse…", "Обзор…"), p)
            .on_click(cx.listener(move |this, _, _, cx| this.pick_program(prog, cx)));
        let warning = saved.as_deref().and_then(bolttorrent_services::program_warning);
        ui::Row::new(id, title)
            .hint(hint)
            .error(error)
            .wide()
            .focus_on_label(focus)
            .control(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(control)
                    .child(browse),
            )
            .warn(warning)
            .changed(
                saved.is_some(),
                cx.listener(move |this, _, _, cx| this.clear_program(prog, cx)),
            )
    }

    /// «Обзор…» of a program: the program picked replaces the one in its box.
    fn pick_program(&mut self, prog: Prog, cx: &mut Context<Self>) {
        self.pick_path(false, cx, move |this, exe, cx| this.program_picked(prog, exe, cx));
    }

    /// The program `exe` was picked: with the arguments typed in its box, saved, or left in the
    /// box with the reason the app refuses it.
    fn program_picked(&mut self, prog: Prog, exe: String, cx: &mut Context<Self>) {
        let typed = match prog {
            Prog::Added => self.a_text(ABox::OnAdded, cx),
            Prog::Done => self.text_of(Key::RunOnDone, cx),
        };
        let cmd = with_program(&typed, &exe);
        match (prog, bolttorrent_services::check_program(&cmd)) {
            (Prog::Added, Ok(())) => {
                self.alerts.errors.remove(&ABox::OnAdded);
                self.save_alerts(cx, None, move |a| a.run_on_added = Some(cmd));
            }
            (Prog::Done, Ok(())) => {
                self.set_error(Key::RunOnDone, None, cx);
                self.edit_app(cx, move |a| a.run_on_done = Some(cmd));
            }
            (Prog::Added, Err(e)) => {
                self.alerts.errors.insert(ABox::OnAdded, e);
                self.alerts.pending.insert(ABox::OnAdded, cmd);
                cx.notify();
            }
            (Prog::Done, Err(e)) => {
                self.set_error(Key::RunOnDone, Some(e), cx);
                self.alerts.pending_done = Some(cmd);
                cx.notify();
            }
        }
    }

    /// «Вернуть как было» of a program: none is started.
    fn clear_program(&mut self, prog: Prog, cx: &mut Context<Self>) {
        match prog {
            Prog::Added => {
                self.alerts.errors.remove(&ABox::OnAdded);
                self.save_alerts(cx, None, |a| a.run_on_added = None);
            }
            Prog::Done => {
                self.set_error(Key::RunOnDone, None, cx);
                self.edit_app(cx, |a| a.run_on_done = None);
            }
        }
    }

    /// The parameters of the command lines, with what each stands for.
    fn params_row(&self, p: &Palette) -> ui::Row {
        // Two columns that fill the row.
        let mut grid = div().w_full().flex().flex_wrap().gap_y(px(3.));
        for (k, v) in parameters() {
            grid = grid.child(
                div()
                    .w(gpui_kit::relative(0.5))
                    .pr(px(12.))
                    .flex()
                    .gap(px(8.))
                    .text_size(theme::fs(12.))
                    .line_height(theme::fs(17.))
                    .child(
                        div()
                            .w(px(26.))
                            .flex_shrink_0()
                            .font_family(theme::font_mono())
                            .text_color(p.text)
                            .child(k),
                    )
                    .child(div().flex_1().min_w_0().text_color(p.text_2).child(v)),
            );
        }
        let note = div()
            // As readable a line as a hint's, a little longer.
            .max_w(px(48. * f32::from(theme::fs(12.5))))
            .text_size(theme::fs(12.5))
            .line_height(theme::fs(18.))
            .text_color(p.text_2)
            .child(L(
                "The values also come as BOLTTORRENT_NAME, BOLTTORRENT_FOLDER, BOLTTORRENT_HASH, BOLTTORRENT_CONTENT, BOLTTORRENT_CATEGORY and BOLTTORRENT_TAGS. cmd.exe, PowerShell and other shells are refused as the program: point it at your own .exe, .cmd or .bat. Script hosts (python, wscript, bash, node…) get names and paths only in these variables, never in their arguments, because they can run an argument as code.",
                "Значения приходят и в\u{a0}переменных BOLTTORRENT_NAME, BOLTTORRENT_FOLDER, BOLTTORRENT_HASH, BOLTTORRENT_CONTENT, BOLTTORRENT_CATEGORY и BOLTTORRENT_TAGS. cmd.exe, PowerShell и другие оболочки программой не принимаются: укажите свой .exe, .cmd или .bat. Интерпретаторы скриптов (python, wscript, bash, node…) получают названия и пути только в\u{a0}этих переменных, не в\u{a0}аргументах: аргумент они могут выполнить как код",
            ));
        ui::Row::new(
            "set-al-params",
            L("Parameters", "Параметры"),
        )
        .hint(L(
            "Case sensitive. Each value stays one argument, even with spaces; quotes around a parameter (\"%N\") work too.",
            "С\u{a0}учётом регистра. Каждое значение остаётся одним аргументом, даже с\u{a0}пробелами; кавычки вокруг параметра, например \"%N\", тоже работают",
        ))
        .keywords("%N %L %G %F %R %D %C %Z %T %I %J %K %H BOLTTORRENT_NAME BOLTTORRENT_FOLDER")
        .wide()
        .control(div().w_full().flex().flex_col().gap(px(10.)).child(grid).child(note))
    }

    fn send_test(&mut self, cx: &mut Context<Self>) {
        let Some(a) = self.alerts.alerts.clone() else {
            return;
        };
        // The box, or what was typed in it last (it empties once the password is saved, and
        // the press on this button is what made it save).
        let typed = self.a_text(ABox::Password, cx);
        let password = (!typed.is_empty())
            .then_some(typed)
            .or_else(|| self.alerts.typed_pw.clone());
        self.alerts.testing = true;
        self.alerts.test_result = None;
        let call = self
            .model
            .read(cx)
            .backend()
            .send_test_mail(a.mail, password);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let r = call.await;
            let _ = this.update(cx, |this, cx| {
                this.alerts.testing = false;
                this.alerts.test_result = Some(r.map_err(|e| format!("{e:#}")));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// «Уведомления»: Windows notifications, the programs, the e-mail.
    pub(super) fn notifications(
        &mut self,
        app: &AppSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(a) = self.alerts.alerts.clone() else {
            return self.alerts_waiting(p, cx);
        };
        let da = Alerts::default();
        let dw = defaults::window();

        // ---- Windows notifications ----------------------------------------------------------
        let show = self.alert_switch(
            "set-al-show",
            L("Show notifications", "Показывать уведомления"),
            "",
            &a,
            |a| &mut a.show,
            None,
            p,
            window,
            cx,
        );
        let added = self.alert_check(
            "set-al-added",
            L("Torrent added", "Раздача добавлена"),
            L(
                "From RSS and watch folders too.",
                "И\u{a0}из RSS, и\u{a0}из папок слежения",
            ),
            &a,
            |a| &mut a.added,
            p,
            cx,
        );
        let done = self.app_check(
            "set-notify-done",
            L("Download finished", "Загрузка завершена"),
            L(
                "With a button that opens its folder.",
                "С\u{a0}кнопкой «Открыть папку»",
            ),
            app,
            a.show,
            |a| &mut a.notify_done,
            dw.notify_done,
            p,
            cx,
        );
        let adapter = self.app_check(
            "set-notify-adapter",
            L("Seeding through the VPN stopped", "Раздача через VPN остановилась"),
            L(
                "When the VPN's adapter disappears.",
                "Когда пропал адаптер VPN",
            ),
            app,
            a.show,
            |a| &mut a.notify_adapter,
            dw.notify_adapter,
            p,
            cx,
        );
        let io = self.alert_check(
            "set-al-io",
            L("Torrent errors", "Ошибки раздач"),
            L(
                "When one stops because its files are missing or the disk can't be read or written.",
                "Когда раздача встала: пропали файлы или диск не\u{a0}даёт читать и\u{a0}писать",
            ),
            &a,
            |a| &mut a.io_errors,
            p,
            cx,
        );
        let tracker = self.alert_check(
            "set-al-tracker",
            L("Tracker errors", "Ошибки трекеров"),
            L(
                "At most once an hour for a torrent.",
                "Не\u{a0}чаще раза в\u{a0}час для одной раздачи",
            ),
            &a,
            |a| &mut a.tracker_errors,
            p,
            cx,
        );
        let ranks = self.alert_check(
            "set-al-ranks",
            L("A torrent has grown", "Раздача подросла"),
            L(
                "A note in BoltTorrent's own window when a torrent reaches 1, 10, 100, 1000 or 10,000 copies.",
                "Записка в\u{a0}окне BoltTorrent, когда раздача отдала 1, 10, 100, 1000 или 10\u{a0}000 копий",
            ),
            &a,
            |a| &mut a.ranks,
            p,
            cx,
        );
        let windows = ui::Group::new(L("Windows notifications", "Уведомления Windows"))
            .icon("bell-ring")
            .about(L(
                "What BoltTorrent tells you about in a pop-up",
                "О чём BoltTorrent сообщает всплывающим окном",
            ))
            .row(show)
            .row(added)
            .row(done)
            .rows(self.air_on(cx).then_some(adapter))
            .row(io)
            .row(tracker)
            .row(ranks);

        // ---- programs -----------------------------------------------------------------------
        let on_added = self.program_row(Prog::Added, a.run_on_added.clone(), p, window, cx);
        let on_done = self.program_row(Prog::Done, app.run_on_done.clone(), p, window, cx);
        let console = self.alert_switch(
            "set-al-console",
            L("Show console window", "Показывать окно консоли"),
            L(
                "For a .cmd, .bat or another console program. Off: it runs without a window.",
                "Для .cmd, .bat и других консольных программ. Выключено: они работают без окна",
            ),
            &a,
            |a| &mut a.console,
            None,
            p,
            window,
            cx,
        );
        let programs = ui::Group::new(L("Run a program", "Запуск программы"))
            .icon("square-terminal")
            .about(L(
                "A program or script of yours, run after a torrent is added or finished",
                "Своя программа или скрипт после добавления или завершения загрузки",
            ))
            .row(on_done)
            .row(on_added)
            .rows([self.params_row(p), console]);

        // ---- e-mail -------------------------------------------------------------------------
        let mail_on = a.mail.enabled;
        let auth_on = mail_on && a.mail.auth;
        let mail = self.alert_switch(
            "set-al-mail",
            L(
                "Send an e-mail when a download finishes",
                "Присылать письмо, когда загрузка готова",
            ),
            &ui::and_air(
                self.air_on(cx),
                L(
                    "Name, size, folder and how long it took.",
                    "Название, размер, папка и сколько качалось",
                ),
                L(
                    "Never sent through the VPN's adapter.",
                    "Через адаптер VPN письмо не уходит",
                ),
            ),
            &a,
            |a| &mut a.mail.enabled,
            None,
            p,
            window,
            cx,
        );
        let from = self.a_row(
            ABox::From,
            "set-al-from",
            L("From", "От кого"),
            L("The sender's address.", "Адрес отправителя").to_owned(),
            "bolttorrent@example.org",
            Some(320.),
            None,
            Some(mail_on),
            p,
            window,
            cx,
        );
        let to = self.a_row(
            ABox::To,
            "set-al-to",
            L("To", "Кому"),
            L(
                "One or more addresses, separated by commas.",
                "Один или несколько адресов через запятую",
            )
            .to_owned(),
            "me@example.org, family@example.org",
            Some(320.),
            None,
            Some(mail_on),
            p,
            window,
            cx,
        );
        let port = a.mail.security.default_port();
        let server = self.a_row(
            ABox::Server,
            "set-al-server",
            L("SMTP server", "SMTP-сервер"),
            tr(
                format!("Without a port: {port}, the port of this security."),
                format!("Без порта\u{a0}— {port}, порт этой защиты"),
                format!("Sem porta: {port}, a porta deste tipo de segurança."),
            ),
            "smtp.example.org:587",
            Some(320.),
            None,
            Some(mail_on),
            p,
            window,
            cx,
        )
        .help(Term::Smtp);
        let security = ui::Row::new(
            "set-al-sec-row",
            L("Secure connection", "Защищённое соединение"),
        )
        .help(Term::Tls)
        .hint(L(
            "STARTTLS: port 587 or 25. SSL/TLS: port 465. None only for a server on this computer or your own network.",
            "STARTTLS\u{a0}— порт 587 или 25. SSL/TLS\u{a0}— порт 465. «Нет»\u{a0}— только для сервера на этом компьютере или в\u{a0}своей сети.",
        ))
        .control(ui::choice(
            "set-al-sec",
            &[
                (MailSecurity::None, L("None", "Нет")),
                (MailSecurity::StartTls, "STARTTLS"),
                (MailSecurity::Tls, "SSL/TLS"),
            ],
            a.mail.security,
            p,
            |v| {
                Box::new(cx.listener(move |this, _, _, cx| {
                    this.save_alerts(cx, None, move |a| a.mail.security = v)
                }))
            },
        ))
        .sub(mail_on)
        .changed(
            a.mail.security != da.mail.security,
            cx.listener(|this, _, _, cx| {
                this.save_alerts(cx, None, |a| a.mail.security = MailSecurity::default())
            }),
        );
        let auth = self.alert_switch(
            "set-al-auth",
            L("Sign in to the server", "Вход на сервер"),
            L(
                "With the name and password below. The password is kept encrypted for your Windows user (DPAPI), never as plain text.",
                "С\u{a0}именем и паролем ниже. Пароль хранится зашифрованным для вашей учётной записи Windows (DPAPI), а не открытым текстом",
            ),
            &a,
            |a| &mut a.mail.auth,
            Some(mail_on),
            p,
            window,
            cx,
        );
        let user = self.a_row(
            ABox::User,
            "set-al-user",
            L("Username", "Имя пользователя"),
            L("Often the whole address.", "Часто это весь адрес").to_owned(),
            "me@example.org",
            Some(320.),
            None,
            Some(auth_on),
            p,
            window,
            cx,
        );
        let pw_saved = a.mail.password.is_some();
        let pw_title = L("Password", "Пароль");
        let (pw_box, pw_error, pw_focus) = self.a_input(
            ABox::Password,
            pw_title,
            String::new(),
            if pw_saved { "••••••••" } else { "" },
            Some(320.),
            None,
            !auth_on,
            p,
            window,
            cx,
        );
        let forget = pw_saved.then(|| {
            ui::field_btn(
                "set-al-pw-x",
                "x",
                L("Forget the password", "Забыть пароль"),
                p,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.alerts.typed_pw = None;
                this.save_alerts(cx, Some(String::new()), |_| {})
            }))
        });
        let password = ui::Row::new("set-al-pw", pw_title)
            .hint(if pw_saved {
                L(
                    "Saved. Type a new one to replace it.",
                    "Сохранён. Введите новый, чтобы сменить",
                )
            } else {
                L(
                    "Not saved yet. Saved when you leave the box.",
                    "Пока не сохранён. Сохраняется, когда уходите из поля",
                )
            })
            .error(pw_error)
            .focus_on_label(pw_focus)
            .control(ui::with_btn(pw_box, forget))
            .sub(auth_on);
        let test = self.test_row(mail_on, p, cx);
        let email = ui::Group::new(L("E-mail when a download finishes", "Письмо о\u{a0}готовой загрузке"))
            .icon("mail")
            .about(L(
                "A letter to your mailbox when a download is ready, sent through your mail service",
                "Письмо на почту, когда загрузка готова; уходит через ваш почтовый сервис",
            ))
            .row(mail)
            .rows([from, to, server, security, auth, user, password, test]);

        div()
            .flex()
            .flex_col()
            .child(windows.build(p))
            .child(programs.build(p))
            .child(email.build(p))
    }

    /// «Проверочное письмо»: sends one now with the settings above; the answer under the title.
    fn test_row(&mut self, mail_on: bool, p: &Palette, cx: &mut Context<Self>) -> ui::Row {
        let testing = self.alerts.testing;
        let (hint, error, sent) = match &self.alerts.test_result {
            Some(Ok(to)) => (
                tr(
                    format!("Sent to {to}."),
                    format!("Отправлено: {to}."),
                    format!("Enviado para {to}."),
                ),
                None,
                true,
            ),
            Some(Err(e)) => (
                String::new(),
                Some(tr(
                    format!("Not sent: {e}"),
                    format!("Не отправлено: {e}"),
                    format!("Não enviado: {e}"),
                )),
                false,
            ),
            None => (
                L(
                    "Sends one now with the settings above, the password typed included.",
                    "Отправляет письмо сейчас с\u{a0}настройками выше, включая только что введённый пароль",
                )
                .to_owned(),
                None,
                false,
            ),
        };
        let button = ui::button("set-al-test", Some("send"), L("Send", "Отправить"), p)
        .when(testing, |b| b.opacity(0.5).cursor_default())
        .when(!testing, |b| {
            b.on_click(cx.listener(|this, _, _, cx| this.send_test(cx)))
        });
        ui::Row::new("set-al-test-row", L("Test e-mail", "Проверочное письмо"))
            .hint(hint)
            .error(error)
            .control(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(testing, |d| d.child(spinner("set-al-testing", 16., p)))
                    .when(sent, |d| d.child(theme::svg_icon("check", 16., p.green)))
                    .child(button),
            )
            .sub(mail_on)
    }

    /// The smart filter's expressions, one a line; saved when the box is left.
    fn filters_box(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        if self.alerts.filters.is_none() {
            let state = cx.new(|cx| TextareaState::new(window, cx).rows(4).soft_wrap(false));
            self.alerts.subs.push(cx.subscribe_in(
                &state,
                window,
                |this, s, ev: &InputEvent, _, cx| match ev {
                    InputEvent::Blur => {
                        let text = s.read(cx).value().to_string();
                        let list: Vec<String> = text
                            .lines()
                            .map(|l| l.trim().to_owned())
                            .filter(|l| !l.is_empty())
                            .collect();
                        match bolttorrent_services::validate_smart_filters(&list) {
                            Ok(()) => {
                                this.alerts.filters_error = None;
                                ui::touch(
                                    L("Smart episode filter", "Умный фильтр эпизодов").into(),
                                );
                                this.save_rss(cx, move |r| r.smart_filters = list);
                                ui::untouch();
                            }
                            Err(e) => {
                                this.alerts.filters_error = Some(e.to_string());
                                cx.notify();
                            }
                        }
                    }
                    InputEvent::Change if this.alerts.filters_error.take().is_some() => {
                        cx.notify();
                    }
                    _ => {}
                },
            ));
            self.alerts.filters = Some(state);
        }
        let Some(state) = self.alerts.filters.clone() else {
            unreachable!("the box was just made")
        };
        let focused = state.read(cx).focus_handle(cx).contains_focused(window, cx);
        if !focused && self.alerts.filters_synced.as_deref() != Some(value) {
            state.update(cx, |s, cx| s.set_value(value.to_owned(), window, cx));
            self.alerts.filters_synced = Some(value.to_owned());
        }
        state
    }

    /// «RSS»: the RSS window, fetching, the interval, articles per feed, auto-download, the
    /// smart filter.
    pub(super) fn rss_settings(
        &mut self,
        app: &AppSettings,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(r) = self.alerts.rss.clone().filter(|_| self.alerts.alerts.is_some()) else {
            return self.alerts_waiting(p, cx);
        };
        let dr = RssOptions::default();
        let d_mins = defaults::window().rss_refresh_mins;

        // ---- reading feeds ------------------------------------------------------------------
        let open = ui::Row::new("set-rss-open-row", L("RSS feeds and rules", "RSS-ленты и правила"))
            .hint(L(
                "The feeds, their folders and the auto-download rules are in the RSS window (Ctrl+R).",
                "Ленты, их папки и правила автозагрузки\u{a0}— в\u{a0}окне RSS (Ctrl+R)",
            ))
            .control(
                ui::button("set-rss-open", Some("rss"), L("Open…", "Открыть…"), p).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| {
                            m.open_settings(false, None, cx);
                            m.open_rss(true, cx);
                        })
                    }),
                ),
            );
        let fetch = self.rss_switch(
            "set-rss-fetch",
            L("Check feeds automatically", "Проверять ленты автоматически"),
            L(
                "Off: feeds are checked only when you press Refresh in the RSS window.",
                "Выключено: ленты проверяются, только когда вы нажмёте «Обновить» в\u{a0}окне RSS",
            ),
            &r,
            |r| &mut r.fetching,
            p,
            window,
            cx,
        );
        let mins = self
            .a_row(
                ABox::RssMins,
                "set-rss-mins",
                L("Check every", "Проверять каждые"),
                L(
                    "A feed that keeps failing waits twice as long each time, at most a day.",
                    "Лента, которая не открывается, ждёт каждый раз вдвое дольше, но не больше суток",
                )
                .to_owned(),
                "30",
                None,
                Some(L("min", "мин")),
                Some(r.fetching),
                p,
                window,
                cx,
            )
            .keywords("refresh interval интервал обновления")
            .changed(
                app.rss_refresh_mins != d_mins,
                cx.listener(move |this, _, _, cx| {
                    this.edit_app(cx, move |a| a.rss_refresh_mins = d_mins)
                }),
            );
        let max = self
            .a_row(
                ABox::MaxArticles,
                "set-rss-max",
                L("Articles kept per feed", "Записей хранить в\u{a0}ленте"),
                L(
                    "The newest are kept. 0 keeps none.",
                    "Хранятся самые новые. 0\u{a0}— не хранить",
                )
                .to_owned(),
                "300",
                None,
                Some(""),
                None,
                p,
                window,
                cx,
            )
            .changed(
                r.max_articles != dr.max_articles,
                cx.listener(move |this, _, _, cx| {
                    this.save_rss(cx, move |r| r.max_articles = dr.max_articles)
                }),
            );
        let reading = ui::Group::new(L("Reading feeds", "Чтение лент"))
            .icon("newspaper")
            .about(L(
                "How often feeds are checked and how many items they keep",
                "Как часто проверять ленты и сколько записей хранить",
            ))
            .row(open)
            .row(fetch)
            .row(mins)
            .row(max);

        // ---- auto-download ------------------------------------------------------------------
        let auto = self.rss_switch(
            "set-rss-auto",
            L("Download by the RSS rules", "Скачивать по правилам RSS"),
            "",
            &r,
            |r| &mut r.auto_download,
            p,
            window,
            cx,
        )
        .help(Term::RssRules);
        let repacks = self.rss_switch(
            "set-rss-repack",
            L(
                "Download REPACK/PROPER episodes",
                "Скачивать эпизоды REPACK/PROPER",
            ),
            L(
                "The smart filter takes a corrected release of an episode it already took.",
                "Умный фильтр возьмёт исправленный выпуск уже скачанного эпизода",
            ),
            &r,
            |r| &mut r.download_repacks,
            p,
            window,
            cx,
        )
        .help(Term::Repack);
        let filters = self.filters_box(&r.smart_filters.join("\n"), window, cx);
        let focused = filters.focus_handle(cx).contains_focused(window, cx);
        let err = self.alerts.filters_error.clone();
        let is_default = r.smart_filters == dr.smart_filters;
        let filters_row = ui::Row::new(
            "set-rss-filters",
            L("Smart episode filter", "Умный фильтр эпизодов"),
        )
        .hint(L(
            "Regular expressions, one a line, that find the episode in a title: S01E02, 1x02, a date like 2026.12.11. A rule with the smart filter takes each episode once. Saved when you leave the box.",
            "Регулярные выражения по одному в\u{a0}строке: по ним в\u{a0}названии находится эпизод\u{a0}— S01E02, 1x02, дата вроде 2026.12.11. Правило с\u{a0}умным фильтром берёт каждый эпизод один раз. Сохраняется, когда уходите из поля.",
        ))
        .error(err.clone())
        .keywords("regex regular expressions регулярные выражения")
        .help(Term::EpisodeFilter)
        .wide()
        .control(
            ui::text_area(focused, err.is_some(), p).child(
                Textarea::new(&filters)
                    .appearance(false)
                    .bordered(false)
                    .font_family(theme::font_mono())
                    .text_size(theme::fs(12.))
                    .line_height(theme::fs(18.))
                    .h(px(4. * f32::from(theme::fs(18.)) + 8.)),
            ),
        )
        .changed(
            !is_default,
            cx.listener(|this, _, _, cx| {
                // The defaults are right: an error about the old text goes.
                this.alerts.filters_error = None;
                this.save_rss(cx, |r| r.smart_filters = RssOptions::default().smart_filters)
            }),
        );
        let downloading = ui::Group::new(L("Auto-download", "Автозагрузка"))
            .intake(self.air_on(cx))
            .icon("bot")
            .about(L(
                "New items that match your rules download by themselves",
                "Новые записи, которые подходят под ваши правила, качаются сами",
            ))
            .row(auto)
            .rows([repacks, filters_row]);

        div()
            .flex()
            .flex_col()
            .child(reading.build(p))
            .child(downloading.build(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_boxes() {
        assert!(addresses_ok("me@example.org", false));
        assert!(addresses_ok("BoltTorrent <sb@example.org>", false));
        assert!(!addresses_ok("a@example.org, b@example.org", false));
        assert!(addresses_ok("a@example.org; b@example.org", true));
        assert!(!addresses_ok("me@localhost", true));
        assert!(!addresses_ok("not an address", true));
        assert!(!addresses_ok("", true));
    }

    #[test]
    fn every_parameter_is_explained() {
        let keys: Vec<&str> = parameters().iter().map(|(k, _)| *k).collect();
        for k in [
            "%N", "%L", "%G", "%F", "%R", "%D", "%C", "%Z", "%T", "%I", "%J", "%K",
        ] {
            assert!(keys.contains(&k), "{k}");
        }
    }

    #[test]
    fn a_picked_program_keeps_the_arguments() {
        let exe = "C:\\Tools\\new.exe";
        assert_eq!(with_program("", exe), "\"C:\\Tools\\new.exe\"");
        assert_eq!(
            with_program("\"C:\\Old Tools\\a.exe\" \"%N\" \"%F\"", exe),
            "\"C:\\Tools\\new.exe\" \"%N\" \"%F\""
        );
        assert_eq!(
            with_program("C:\\old.exe %N", exe),
            "\"C:\\Tools\\new.exe\" %N"
        );
        assert_eq!(with_program("  C:\\old.exe  ", exe), "\"C:\\Tools\\new.exe\"");
    }
}
