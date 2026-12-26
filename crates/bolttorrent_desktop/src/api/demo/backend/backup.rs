//! `BackupApi` of the demo.

use super::*;

impl BackupApi for DemoCalls {
    fn export(&self, to: PathBuf, parts: BackupParts, secrets: bool) -> Call<BackupMade> {
        #[cfg(test)]
        self.state.lock().settings_file.push(format!(
            "export {parts:?} secrets={secrets} to {}",
            to.file_name().unwrap_or_default().display()
        ));
        self.later(400, move |s| Ok(settings_file::made(s.torrents.len(), to, &parts, secrets)))
    }

    fn look(&self, file: PathBuf, folders: Vec<(String, PathBuf)>) -> Call<BackupLook> {
        #[cfg(test)]
        self.state.lock().settings_file.push(format!("look {folders:?}"));
        self.later(150, move |_| settings_file::look(file, &folders))
    }

    fn import(&self, _: PathBuf, _: String, take: BackupTake) -> Call<BackupDone> {
        #[cfg(test)]
        self.state.lock().settings_file.push(format!(
            "import {:?} secrets={} folders={}",
            take.parts,
            take.secrets,
            take.folders.len()
        ));
        self.later(700, move |_| Ok(settings_file::done(&take)))
    }

    fn qb_look(&self) -> Call<QbLook> {
        self.now(|s| {
            Ok(QbLook {
                total: DEMO_QB,
                fresh: if s.qb_imported { 0 } else { DEMO_QB },
                limits: Some(DEMO_QB_LIMITS),
                ..QbLook::default()
            })
        })
    }

    fn qb_progress(&self) -> Option<(usize, usize)> {
        self.state.lock().qb_at.map(|i| (i, DEMO_QB))
    }

    fn qb_import(&self, take: QbTake) -> Call<QbImported> {
        self.state.lock().qb_at = Some(DEMO_QB / 3);
        self.later(900, move |s| {
            s.qb_at = None;
            s.qb_imported = true;
            if take.limits {
                s.settings.default_ratio_limit = DEMO_QB_LIMITS.ratio;
                s.settings.default_seed_time_mins = DEMO_QB_LIMITS.seed_mins;
                s.settings.share.inactive_mins = DEMO_QB_LIMITS.inactive_mins;
                s.settings.share.action = DEMO_QB_LIMITS.action;
                s.settings.share.match_all = DEMO_QB_LIMITS.match_all;
                s.resolve_shares();
                s.emit();
            }
            // Two downloads of the list stand for the ones that came without their files: one
            // has a folder beside that holds them all (renamed by hand), one has none.
            let lost = ["Kdenlive", "Freesound"]
                .iter()
                .filter_map(|name| s.torrents.iter().find(|t| t.t.name.starts_with(name)))
                .enumerate()
                .map(|(i, t)| QbLost {
                    info_hash: t.t.info_hash.clone(),
                    name: t.t.name.clone(),
                    folder: t.t.folder.clone().into(),
                    beside: (i == 0).then(|| format!("{}{DEMO_RENAMED}", t.t.folder).into()),
                })
                .collect();
            Ok(QbImported {
                added: DEMO_QB - 1,
                lost,
                failed: vec![("Old show".into(), "No file of it is chosen in qBittorrent".into())],
                limits_taken: take.limits,
                ..QbImported::default()
            })
        })
    }
}
