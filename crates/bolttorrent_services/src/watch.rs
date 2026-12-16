//! "Watch folders": a .torrent that lands in one of the chosen folders goes to Intake on its
//! own, like rqbit's --watch-folder. Each folder can have its own download folder, category,
//! "start paused" and content layout (qBittorrent's watched folder options). Afterwards the
//! file is renamed to `.added` / `.error` so it is taken only once, or deleted as Settings →
//! Downloads says ("Delete .torrent files afterwards").

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use bolttorrent_core::{
    AddOptions, AddRequest, AddingSettings, EngineSettings, Kind, Source, TorrentFileAfter,
    WatchFolder,
};

use crate::state::AppState;

pub async fn run(state: Arc<AppState>) {
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let (on, dirs, folder) = {
            let s = state.settings.lock();
            (
                s.watch_enabled,
                s.watch_dirs.clone(),
                s.download_dir.clone(),
            )
        };
        if !on || dirs.is_empty() || !state.engine.snapshot().intake_link.is_up() {
            continue;
        }
        for dir in &dirs {
            let Ok(list) = std::fs::read_dir(dir) else {
                continue;
            };
            for entry in list.flatten() {
                let path = entry.path();
                let is_torrent = path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("torrent"));
                if !is_torrent || !path.is_file() {
                    continue;
                }
                // a file still being written (a browser download) waits for the next round
                if std::fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .is_ok_and(|t| t.elapsed().unwrap_or_default() < Duration::from_secs(2))
                {
                    continue;
                }
                let settings = state.engine.snapshot().settings.clone();
                let req = request(&path, Path::new(dir), &folder, &settings);
                let result = state.engine.add_request(req).await;
                if let Err(e) = &result {
                    tracing::warn!("Watch folder: could not add {}: {e:#}", path.display());
                }
                match finish(&path, result.is_ok(), settings.adding.watch_after) {
                    Err(e) => tracing::warn!("Watch folder: {e:#}"),
                    Ok(()) if result.is_ok() => {
                        tracing::info!("Watch folder: added {}", path.display())
                    }
                    Ok(()) => {}
                }
            }
        }
    }
}

/// What a .torrent found in `dir` is added with: the folder's own options, else the defaults.
fn request(path: &Path, dir: &Path, download_dir: &str, settings: &EngineSettings) -> AddRequest {
    let adding: &AddingSettings = &settings.adding;
    let opts: WatchFolder = adding.watch_folder(dir).cloned().unwrap_or_default();
    let category_dir = opts.category.as_deref().and_then(|c| {
        settings
            .categories
            .iter()
            .find(|x| x.name == c)
            .and_then(|x| x.folder.clone())
    });
    let folder = opts
        .save_path
        .clone()
        .or(category_dir)
        .unwrap_or_else(|| PathBuf::from(download_dir));
    AddRequest {
        source: Source::File(path.to_owned()),
        kind: Kind::Intake,
        folder,
        only_files: None,
        start_paused: opts.start_paused.unwrap_or(adding.start_paused),
        ratio_limit: settings.default_ratio_limit,
        opts: AddOptions {
            layout: opts.layout,
            category: opts.category,
            // A folder of its own wins over automatic mode.
            auto_tmm: opts.save_path.is_some().then_some(false),
            ..AddOptions::default()
        },
    }
}

/// The .torrent file after the add: renamed to `.added` / `.error`, or deleted.
fn finish(path: &Path, added: bool, after: TorrentFileAfter) -> anyhow::Result<()> {
    let delete = match after {
        TorrentFileAfter::Never => false,
        TorrentFileAfter::IfAdded => added,
        TorrentFileAfter::Always => true,
    };
    if delete {
        return std::fs::remove_file(path)
            .map_err(|e| anyhow::anyhow!("could not delete {}: {e}", path.display()));
    }
    let mut done = path.to_owned().into_os_string();
    done.push(if added { ".added" } else { ".error" });
    std::fs::rename(path, &done)
        .map_err(|e| anyhow::anyhow!("could not rename {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bolttorrent_core::{Category, ContentLayout};

    #[test]
    fn a_watched_folder_adds_with_its_own_options() {
        let mut settings = EngineSettings::default();
        settings.categories.push(Category {
            name: "Films".into(),
            folder: Some("D:\\Films".into()),
        });
        settings.adding.start_paused = true;
        settings.adding.watch.push(WatchFolder {
            folder: "D:\\Watch\\Films".into(),
            category: Some("Films".into()),
            start_paused: Some(false),
            layout: Some(ContentLayout::NoSubfolder),
            ..WatchFolder::default()
        });
        let f = Path::new("D:\\Watch\\Films\\a.torrent");
        let req = request(f, Path::new("d:\\watch\\films\\"), "D:\\dl", &settings);
        assert_eq!(req.folder, PathBuf::from("D:\\Films"));
        assert!(!req.start_paused);
        assert_eq!(req.opts.category.as_deref(), Some("Films"));
        assert_eq!(req.opts.layout, Some(ContentLayout::NoSubfolder));
        // Another folder takes the defaults.
        let req = request(f, Path::new("D:\\Other"), "D:\\dl", &settings);
        assert_eq!(req.folder, PathBuf::from("D:\\dl"));
        assert!(req.start_paused);
        assert_eq!(req.opts, AddOptions::default());
    }

    #[test]
    fn torrent_files_are_renamed_or_deleted_afterwards() {
        let dir = tempfile::tempdir().unwrap();
        let file = |n: &str| {
            let p = dir.path().join(n);
            std::fs::write(&p, b"d").unwrap();
            p
        };
        let a = file("a.torrent");
        finish(&a, true, TorrentFileAfter::Never).unwrap();
        assert!(dir.path().join("a.torrent.added").exists() && !a.exists());
        let b = file("b.torrent");
        finish(&b, false, TorrentFileAfter::IfAdded).unwrap();
        assert!(dir.path().join("b.torrent.error").exists());
        let c = file("c.torrent");
        finish(&c, true, TorrentFileAfter::IfAdded).unwrap();
        assert!(!c.exists() && !dir.path().join("c.torrent.added").exists());
        let d = file("d.torrent");
        finish(&d, false, TorrentFileAfter::Always).unwrap();
        assert!(!d.exists() && !dir.path().join("d.torrent.error").exists());
    }
}
