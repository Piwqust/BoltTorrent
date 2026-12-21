//! General → «Обновления»: this version and whether a newer one is out, with the one button that
//! is due; what to do about new versions; what the new (or the just installed) one brings. The
//! work is `bolttorrent_services::update`; the window's part of it `model_update.rs`.

use gpui_kit::{Context, SharedString, StatefulInteractiveElement as _};

use super::{SettingsView, defaults, ui};
use crate::{
    api::{AppSettings, UpdateFault, UpdateMode, UpdatePhase, UpdateView},
    format::{ago, bytes, percent},
    i18n::{L, Lang, lang},
    model::unix_now,
    theme::Palette,
};

/// The row with the version: the menus, the palette and the toasts lead to it.
pub const UPDATE_ROW: &str = "set-update-now";
pub const NOTES_ROW: &str = "set-update-notes";

/// How many changes the row shows; the rest is on the release page.
const NOTES: usize = 8;

impl SettingsView {
    pub(super) fn updates(
        &mut self,
        app: &AppSettings,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> ui::Group {
        let v = self.model.read(cx).update.clone();
        let mode = app.behaviour.updates;
        let default = defaults::window().behaviour.updates;

        let here = ui::Row::new(UPDATE_ROW, format!("BoltTorrent {}", v.current))
            .hint(state_words(&v, unix_now()))
            .error(v.fault.as_ref().map(fault_words))
            .keywords("update version release github обновление версия выпуск проверить обновить atualização atualizacao versão versao lançamento lancamento verificar atualizar")
            .control(self.update_button(&v, p, cx));

        let modes = [
            (UpdateMode::Auto, L("Install", "Устанавливать")),
            (UpdateMode::Ask, L("Tell me", "Сообщать")),
            (UpdateMode::Off, L("Don't check", "Не проверять")),
        ];
        let what = ui::Row::new("set-update-mode", L("New versions", "Новые версии"))
            .hint(mode_words(mode, v.installed))
            .keywords("automatic updates автообновление автоматически сами atualizações atualizacoes automáticas automaticas")
            .control(ui::choice("set-update-mode", &modes, mode, p, |m| {
                Box::new(cx.listener(move |this, _, _, cx| {
                    this.edit_app(cx, |a| a.behaviour.updates = m)
                }))
            }))
            .changed(
                mode != default,
                cx.listener(move |this, _, _, cx| {
                    this.edit_app(cx, |a| a.behaviour.updates = default)
                }),
            );

        // The newer version's changes, else those of the one an update has just brought.
        let notes = match (&v.found, &v.news) {
            (Some(f), _) => Some((f.version.clone(), &f.notes)),
            (None, Some(n)) => Some((v.current.clone(), n)),
            _ => None,
        }
        .and_then(|(version, n)| {
            let list = match lang() {
                Lang::Ru if !n.ru.is_empty() => &n.ru,
                _ => &n.en,
            };
            (!list.is_empty()).then(|| (version, notes_text(list)))
        });

        ui::Group::new(L("Updates", "Обновления"))
            .icon("package")
            .about(L(
                "BoltTorrent takes new versions from its page on GitHub and checks their signature",
                "BoltTorrent берёт новые версии со своей страницы на GitHub и проверяет их подпись",
            ))
            .row(here)
            .rows(notes.map(|(version, text)| {
                let page = bolttorrent_services::update::release_page(&version);
                let title = match lang() {
                    Lang::En => format!("What's new in {version}"),
                    Lang::Ru => format!("Что нового в\u{a0}{version}"),
                    Lang::PtBr => format!("Novidades na {version}"),
                };
                ui::Row::new(NOTES_ROW, title)
                    .hint(text)
                    .keywords("changelog changes список изменений novidades alterações alteracoes mudanças mudancas")
                    .control(
                        ui::button(
                            "set-update-page",
                            Some("external-link"),
                            L("On GitHub", "На GitHub"),
                            p,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&page))),
                    )
            }))
            .row(what)
    }

    /// The one thing to do now.
    fn update_button(
        &self,
        v: &UpdateView,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement + use<> {
        let id = "set-update-go";
        match &v.phase {
            UpdatePhase::Idle | UpdatePhase::Fresh => {
                ui::button(id, Some("refresh-cw"), L("Check", "Проверить"), p).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| m.check_update(cx))
                    }),
                )
            }
            UpdatePhase::Checking => {
                ui::button_if(id, Some("refresh-cw"), L("Check", "Проверить"), false, p)
            }
            UpdatePhase::Found if v.installed => {
                ui::button(id, Some("download"), L("Download", "Скачать"), p).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.model.update(cx, |m, cx| m.download_update(cx))
                    }),
                )
            }
            UpdatePhase::Found => {
                let page = v
                    .found
                    .as_ref()
                    .map(|f| bolttorrent_services::update::release_page(&f.version))
                    .unwrap_or_default();
                ui::button(
                    id,
                    Some("external-link"),
                    L("Download page", "Страница загрузки"),
                    p,
                )
                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&page)))
            }
            UpdatePhase::Downloading { .. } => {
                ui::button(id, Some("x"), L("Cancel", "Отменить"), p).on_click(cx.listener(
                    |this, _, _, cx| this.model.update(cx, |m, cx| m.cancel_update(cx)),
                ))
            }
            UpdatePhase::Ready => ui::button(
                id,
                Some("package"),
                L("Restart and update", "Перезапустить и\u{a0}обновить"),
                p,
            )
            .on_click(
                cx.listener(|this, _, _, cx| this.model.update(cx, |m, cx| m.install_update(cx))),
            ),
            UpdatePhase::Installing => ui::button_if(
                id,
                Some("package"),
                L("Updating…", "Обновляем…"),
                false,
                p,
            ),
        }
    }
}

fn notes_text(list: &[String]) -> SharedString {
    let mut text: Vec<String> = list.iter().take(NOTES).map(|n| format!("•\u{a0}{n}")).collect();
    if list.len() > NOTES {
        text.push(L("• …and more on GitHub", "• …и ещё на GitHub").to_owned());
    }
    text.join("\n").into()
}

/// How things stand, under the version.
pub fn state_words(v: &UpdateView, now: u64) -> String {
    let (version, size) = v
        .found
        .as_ref()
        .map(|f| (f.version.as_str(), bytes(f.size)))
        .unwrap_or_default();
    match (&v.phase, lang()) {
        (UpdatePhase::Idle, Lang::En) => "Not checked for a newer version yet.".into(),
        (UpdatePhase::Idle, Lang::Ru) => "Ещё не проверяли, есть ли версия новее".into(),
        (UpdatePhase::Idle, Lang::PtBr) => "Ainda não verificado se há uma versão mais nova.".into(),
        (UpdatePhase::Checking, Lang::En) => "Checking…".into(),
        (UpdatePhase::Checking, Lang::Ru) => "Проверяем…".into(),
        (UpdatePhase::Checking, Lang::PtBr) => "Verificando…".into(),
        (UpdatePhase::Fresh, l) => {
            let at = v.checked_unix.map(|t| ago(t, now)).unwrap_or_default();
            match l {
                Lang::En => format!("This is the latest version · checked {at}"),
                Lang::Ru => format!("Это последняя версия · проверено {at}"),
                Lang::PtBr => format!("Esta é a versão mais recente · verificado {at}"),
            }
        }
        (UpdatePhase::Found, Lang::En) if v.installed => {
            format!("Version {version} is out, {size}.")
        }
        (UpdatePhase::Found, Lang::Ru) if v.installed => format!("Вышла версия {version}, {size}"),
        (UpdatePhase::Found, Lang::PtBr) if v.installed => {
            format!("A versão {version} está disponível, {size}.")
        }
        (UpdatePhase::Found, Lang::En) => format!(
            "Version {version} is out. This is a portable copy: download the new one and replace the files."
        ),
        (UpdatePhase::Found, Lang::Ru) => format!(
            "Вышла версия {version}. Эта копия переносная: скачайте новую и замените файлы"
        ),
        (UpdatePhase::Found, Lang::PtBr) => format!(
            "A versão {version} está disponível. Esta é uma cópia portátil: baixe a nova versão e substitua os arquivos."
        ),
        (UpdatePhase::Downloading { done, total }, l) => {
            let part = percent(*done as f64 / (*total).max(1) as f64);
            match l {
                Lang::En => format!("Downloading version {version}: {part} of {size}"),
                Lang::Ru => format!("Скачиваем версию {version}: {part} из {size}"),
                Lang::PtBr => format!("Baixando a versão {version}: {part} de {size}"),
            }
        }
        (UpdatePhase::Ready, Lang::En) => format!(
            "Version {version} is downloaded and checked. The restart takes about ten seconds; torrents carry on by themselves."
        ),
        (UpdatePhase::Ready, Lang::Ru) => format!(
            "Версия {version} скачана и проверена. Перезапуск займёт секунд десять, раздачи продолжатся сами"
        ),
        (UpdatePhase::Ready, Lang::PtBr) => format!(
            "A versão {version} foi baixada e verificada. A reinicialização leva cerca de dez segundos; os torrents continuam sozinhos."
        ),
        (UpdatePhase::Installing, Lang::En) => {
            format!("Installing version {version}. BoltTorrent is about to restart.")
        }
        (UpdatePhase::Installing, Lang::Ru) => {
            format!("Ставим версию {version}, BoltTorrent сейчас перезапустится")
        }
        (UpdatePhase::Installing, Lang::PtBr) => {
            format!("Instalando a versão {version}. O BoltTorrent será reiniciado em instantes.")
        }
    }
}

fn mode_words(mode: UpdateMode, installed: bool) -> &'static str {
    match mode {
        UpdateMode::Off => L(
            "BoltTorrent never looks by itself. The button above does.",
            "BoltTorrent сам ничего не ищет. Проверить можно кнопкой выше",
        ),
        _ if !installed => L(
            "This is a portable copy: BoltTorrent only tells you about new versions.",
            "Эта копия переносная: о\u{a0}новых версиях BoltTorrent только сообщит",
        ),
        UpdateMode::Auto => L(
            "Downloaded in the background and installed when you quit BoltTorrent, or while it sits in the tray and nothing downloads.",
            "Скачиваются в\u{a0}фоне и ставятся, когда вы выходите из BoltTorrent или он спрятан в\u{a0}трей и ничего не качает",
        ),
        UpdateMode::Ask => L(
            "BoltTorrent tells you when one is out. You decide when to download and install it.",
            "BoltTorrent скажет, что вышла новая. Когда скачать и поставить, решаете вы",
        ),
    }
}

/// What went wrong and what to do about it.
pub fn fault_words(f: &UpdateFault) -> String {
    match f {
        UpdateFault::Offline(_) => L(
            "Couldn't reach GitHub. Check the connection and try again.",
            "Не удалось связаться с GitHub. Проверьте интернет и повторите.",
        )
        .into(),
        UpdateFault::NoRelease => L(
            "There are no releases on GitHub yet.",
            "На GitHub пока нет готовых выпусков.",
        )
        .into(),
        UpdateFault::Untrusted(_) => L(
            "The update did not pass the signature check, so it was not installed.",
            "Обновление не прошло проверку подписи, поэтому мы его не ставим.",
        )
        .into(),
        UpdateFault::NoSpace => L(
            "Not enough space on the disk with BoltTorrent's data folder.",
            "Мало места на диске, где лежит папка данных BoltTorrent.",
        )
        .into(),
        UpdateFault::Disk(e) => match lang() {
            Lang::En => format!("Couldn't save the update: {e}"),
            Lang::Ru => format!("Не удалось сохранить обновление: {e}"),
            Lang::PtBr => format!("Não foi possível salvar a atualização: {e}"),
        },
        UpdateFault::Moving => L(
            "BoltTorrent is moving files to another folder. Update when that is done.",
            "BoltTorrent переносит файлы в\u{a0}другую папку. Обновите, когда перенос закончится.",
        )
        .into(),
        // The installer's exit codes: `bolttorrent_setup::error::code`.
        UpdateFault::Install(Some(3)) => L(
            "BoltTorrent took too long to close, so the version stayed the same. Try again.",
            "BoltTorrent слишком долго закрывался, версия осталась прежней. Попробуйте ещё раз.",
        )
        .into(),
        UpdateFault::Install(Some(8)) => L(
            "Another program holds BoltTorrent's files (an antivirus, perhaps). The version stayed the same.",
            "Файлы BoltTorrent заняты другой программой, например антивирусом. Версия осталась прежней.",
        )
        .into(),
        UpdateFault::Install(Some(6)) => L(
            "Couldn't write BoltTorrent's files. The version stayed the same.",
            "Не удалось записать файлы BoltTorrent. Версия осталась прежней.",
        )
        .into(),
        UpdateFault::Install(code) => {
            let code = code.map(|c| format!(" ({c})")).unwrap_or_default();
            match lang() {
                Lang::En => {
                    format!("The update didn't install{code}. The version stayed the same.")
                }
                Lang::Ru => format!("Обновление не установилось{code}. Версия осталась прежней."),
                Lang::PtBr => {
                    format!("A atualização não foi instalada{code}. A versão continuou a mesma.")
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::FoundUpdate,
        i18n::{TEST_LOCK, set_lang},
    };

    #[test]
    fn the_row_says_where_the_update_stands() {
        let _lang = TEST_LOCK.lock();
        set_lang(Lang::Ru);
        let mut v = UpdateView {
            installed: true,
            found: Some(FoundUpdate {
                version: "2.2.0".into(),
                size: 60 << 20,
                notes: Default::default(),
            }),
            ..UpdateView::default()
        };
        let say = |v: &UpdateView| state_words(v, 1_800_000_000);
        v.phase = UpdatePhase::Found;
        assert_eq!(say(&v), "Вышла версия 2.2.0, 60,0\u{a0}МБ");
        v.phase = UpdatePhase::Downloading { done: 15 << 20, total: 60 << 20 };
        assert!(say(&v).starts_with("Скачиваем версию 2.2.0: 25"), "{}", say(&v));
        v.installed = false;
        v.phase = UpdatePhase::Found;
        assert!(say(&v).contains("переносная"));
        v.phase = UpdatePhase::Fresh;
        v.checked_unix = Some(1_800_000_000 - 300);
        assert_eq!(say(&v), "Это последняя версия · проверено 5 мин назад");
        set_lang(Lang::En);
        assert_eq!(say(&v), "This is the latest version · checked 5 min ago");
        set_lang(Lang::PtBr);
        assert_eq!(say(&v), "Esta é a versão mais recente · verificado há 5 min");
        v.installed = true;
        v.phase = UpdatePhase::Found;
        assert_eq!(say(&v), "A versão 2.2.0 está disponível, 60,0\u{a0}MB.");
        v.phase = UpdatePhase::Downloading { done: 15 << 20, total: 60 << 20 };
        assert_eq!(say(&v), "Baixando a versão 2.2.0: 25% de 60,0\u{a0}MB");
        set_lang(Lang::En);
    }

    #[test]
    fn a_long_list_of_changes_is_cut() {
        let list: Vec<String> = (0..12).map(|i| format!("change {i}")).collect();
        let text = notes_text(&list);
        assert_eq!(text.lines().count(), NOTES + 1);
        assert_eq!(notes_text(&list[..2]).lines().count(), 2);
    }
}
