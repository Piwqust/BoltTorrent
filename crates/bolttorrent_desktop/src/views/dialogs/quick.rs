//! "Show the add dialog" off (Settings → Downloads): a torrent opened, dropped or passed by a
//! second launch goes straight to Intake with the settings' defaults — the download folder,
//! "add stopped", the default ratio, the layout and the excluded names (the engine applies
//! those). Air always gets the dialog: it has to know where the owner's files are.

use gpui_kit::{AsyncApp, Context, WeakEntity};

use super::gate::here::{show_action, tell_it_is_here};
use crate::{
    api::{AddRequest, Kind, Source},
    i18n::{L, Lf, count},
    model::{AppModel, ToastTone, failed_text},
    model_toasts::added_words,
};

/// Whether `receive_as` should add to `kind` without the dialog.
pub fn skips_dialog(m: &AppModel, kind: Kind) -> bool {
    kind == Kind::Intake
        && m.snap
            .as_deref()
            .is_some_and(|s| !s.settings.adding.show_dialog)
}

/// What is said of a torrent that was in the list already and got the trackers of another one.
pub fn merged_text(name: &str) -> String {
    Lf!(
        "“{name}” is already in the list. Its trackers were added.",
        "«{name}» уже в списке. Трекеры добавлены.",
    )
}

/// BoltTorrent quits: the links whose files are still looked for go with it, and so may the torrents the disk is
/// still waited for with. That is said while it can be.
pub fn tell_let_go(m: &mut AppModel) {
    let cut_off = m.adds_cut_off();
    if let Some(name) = cut_off.first() {
        // The engine may still have got to it: that shows only when it starts again.
        let text = match cut_off.len() {
            1 => Lf!(
                "BoltTorrent was closed while “{name}” was being added. If it is not in the list next time, add it again.",
                "BoltTorrent закрыт, пока добавлялся «{name}». Если в следующий раз его не будет в списке, добавьте ещё раз.",
            ),
            n => Lf!(
                "BoltTorrent was closed while {torrents} were being added. Add again those that are not in the list next time.",
                "BoltTorrent закрыт, пока добавлялись {torrents}. Тех, которых в следующий раз не будет в списке, добавьте ещё раз.",
                torrents = count(n as u64, ["torrent", "torrents"], ["торрент", "торрента", "торрентов"]),
            ),
        };
        m.tell(&text);
    }
    // The next BoltTorrent is told what was not sent, one that is started later is not.
    let unsent = m.main.unsent.len();
    if let Some(server) = m.main.server.as_ref().filter(|_| unsent > 0 && !m.win.makes_way) {
        m.tell(&Lf!(
            "BoltTorrent was closed before {torrents} could be sent to “{server}”. Add again what you still need.",
            "BoltTorrent закрыт, а на «{server}» не отправлено: {torrents}. Что ещё нужно, добавьте снова.",
            server = server.name,
            torrents = count(unsent as u64, ["torrent", "torrents"], ["торрент", "торрента", "торрентов"]),
        ));
    }
    let text = match std::mem::take(&mut m.adding.sought).as_slice() {
        [] => return,
        [one] => Lf!(
            "“{name}” was not added: BoltTorrent was closed before its files were found. Open the link again.",
            "«{name}» не добавлен: BoltTorrent закрылся раньше, чем нашлись его файлы. Откройте ссылку ещё раз.",
            name = super::links::name_of(one),
        ),
        all => Lf!(
            "Not added: {links}. BoltTorrent was closed before their files were found. Open them again.",
            "Не добавлено: {links}. BoltTorrent закрылся раньше, чем нашлись их файлы. Откройте их ещё раз.",
            links = count(all.len() as u64, ["link", "links"], ["ссылка", "ссылки", "ссылок"]),
        ),
    };
    m.tell(&text);
}

/// What the list had of an added torrent.
enum Was {
    New,
    /// It was there: only its trackers joined.
    Merged,
    /// It was there, and stays as it is.
    Here,
}

/// Adds every source to Intake, one after another, and says how it went: in the window, or in a
/// notification while nobody sees it there (a link clicked in the browser).
pub fn add_now(m: &mut AppModel, sources: Vec<Source>, cx: &mut Context<AppModel>) {
    if m.goes_to_server(Kind::Intake, &sources, cx) {
        return;
    }
    let b = m.backend();
    let outside = m.adding.outside;
    let folder = m
        .app
        .as_ref()
        .map(|a| a.download_dir.clone())
        .unwrap_or_default();
    let merge = super::links::merges(m);
    let (paused, ratio) = m
        .snap
        .as_deref()
        .map(|s| {
            (
                s.settings.adding.start_paused,
                s.settings.default_ratio_limit,
            )
        })
        .unwrap_or((false, Some(2.0)));
    // The files of a link may take a minute to be found: nobody is to think that the click did nothing.
    let sought: Vec<Source> = sources.iter().filter(|s| !matches!(s, Source::File(_))).cloned().collect();
    if !sought.is_empty() {
        m.tell_unseen(&super::links::search_words(&sought, !paused), outside, cx);
        m.adding.sought.extend(sought);
    }
    cx.spawn(async move |this: WeakEntity<AppModel>, cx: &mut AsyncApp| {
        // Settings may have asked for a notification of each torrent that is added.
        let told = b.alerts().settings().await.is_ok_and(|a| a.show && a.added);
        for source in sources {
            let from = source.clone();
            // The name, the info hash, and whether the list had it before.
            let result: anyhow::Result<(String, String, Was)> = async {
                // The file list first: the name for the note, and a torrent already here.
                let p = b.torrents().preview(source.clone(), None, Kind::Intake).await?;
                let here = p.already.is_some();
                if here && !super::links::merges_into(&p, merge) {
                    return Ok((p.name, p.info_hash, Was::Here));
                }
                let req = AddRequest {
                    source,
                    kind: Kind::Intake,
                    folder: folder.clone(),
                    only_files: None,
                    start_paused: paused,
                    ratio_limit: ratio,
                    opts: Default::default(),
                };
                if here {
                    return Ok((p.name, b.torrents().add(req).await?, Was::Merged));
                }
                let way = this.update(cx, |m, cx| {
                    m.sought_no_more(&from);
                    m.add_begins(&req, &p, true, cx)
                })?;
                let answer = b.torrents().add(req).await;
                this.update(cx, |m, cx| m.add_ends(way, answer.as_deref().ok(), cx))?;
                Ok((p.name, answer?, Was::New))
            }
            .await;
            if this.update(cx, |m, _| m.sought_no_more(&from)).is_err() {
                return;
            }
            let _ = this.update(cx, |m, cx| match result {
                Ok((name, hash, Was::Here)) => tell_it_is_here(m, &name, hash, outside, cx),
                Ok((name, hash, Was::Merged)) => {
                    crate::views::have::added(m, &from, &hash);
                    let text = merged_text(&name);
                    m.tell_unseen(&text, outside, cx);
                    m.toast(text, ToastTone::Ok, None, Some(show_action(hash)), cx);
                }
                Ok((name, hash, Was::New)) => {
                    crate::views::have::added(m, &from, &hash);
                    let show = crate::views::have::show_action(m, &hash);
                    m.show_added(hash, cx);
                    if !told {
                        m.tell_unseen(&added_words(std::slice::from_ref(&name)), outside, cx);
                    }
                    m.toast_joined("added", name, ToastTone::Ok, None, show, added_words, cx);
                }
                Err(e) if super::links::gave_a_page(&e) => {
                    super::links::tell_not_added(m, from, &e, None, outside, cx)
                }
                Err(e) => {
                    let what = L("Couldn't add the torrent", "Не удалось добавить");
                    m.tell_unseen(&failed_text(what, &e), outside, cx);
                    m.failed(what, &e, cx);
                }
            });
        }
    })
    .detach();
}
