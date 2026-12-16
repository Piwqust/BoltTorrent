//! "Show the add dialog" off (Settings → Downloads): a torrent opened, dropped or passed by a
//! second launch goes straight to Intake with the settings' defaults — the download folder,
//! "add stopped", the default ratio, the layout and the excluded names (the engine applies
//! those). Air always gets the dialog: it has to know where the owner's files are.

use gpui_kit::{AsyncApp, Context, WeakEntity};

use crate::{
    api::{AddRequest, Kind, Source},
    i18n::{L, Lang, lang},
    model::{AppModel, ToastTone},
};

/// Whether `receive_as` should add to `kind` without the dialog.
pub fn skips_dialog(m: &AppModel, kind: Kind) -> bool {
    kind == Kind::Intake
        && m.snap
            .as_deref()
            .is_some_and(|s| !s.settings.adding.show_dialog)
}

/// Adds every source to Intake, one after another, and says how it went.
pub fn add_now(m: &mut AppModel, sources: Vec<Source>, cx: &mut Context<AppModel>) {
    let b = m.backend();
    let folder = m
        .app
        .as_ref()
        .map(|a| a.download_dir.clone())
        .unwrap_or_default();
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
    cx.spawn(async move |this: WeakEntity<AppModel>, cx: &mut AsyncApp| {
        for source in sources {
            let result: anyhow::Result<(String, String)> = async {
                // The file list first: the name for the note, and a torrent already here.
                let p = b.preview(source.clone(), None, Kind::Intake).await?;
                let hash = b.add(AddRequest {
                    source,
                    kind: Kind::Intake,
                    folder: folder.clone(),
                    only_files: None,
                    start_paused: paused,
                    ratio_limit: ratio,
                    opts: Default::default(),
                })
                .await?;
                Ok((p.name, hash))
            }
            .await;
            let _ = this.update(cx, |m, cx| match result {
                Ok((name, hash)) => {
                    let text = match lang() {
                        Lang::En => format!("“{name}” — added to Intake"),
                        Lang::Ru => format!("«{name}» — добавлена в Приёмную"),
                    };
                    m.show_added(hash, cx);
                    m.toast(text, ToastTone::Ok, None, None, cx);
                }
                Err(e) => m.failed(L("Couldn't add the torrent", "Не удалось добавить"), &e, cx),
            });
        }
    })
    .detach();
}
