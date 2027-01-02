//! Files that are not part of a torrent in the demo (discussion #222): "Harbour sounds" of `--scenario season` has some in its
//! folder, the other torrents have none.

use std::path::{Path, PathBuf};

use bolttorrent_core::{ExtraFiles, ExtraLine, ExtrasDone, ExtrasWay};

use super::{KB, MB, State, season::ours};
use crate::api::{EventKind, RemoveMode, StateName};

/// The path, how many files are in it when it is a folder, and the size.
fn lines() -> Vec<(PathBuf, Option<u64>, f64)> {
    let (disc, episode) = (ours("Disc 1", "Диск 1"), ours("episode", "серия"));
    let inside = |name: String| Path::new(disc).join(name);
    vec![
        (ours("Covers", "Обложки").into(), Some(4), 18.2 * MB),
        (inside(format!("{episode} 2.fr.srt")), None, 84. * KB),
        (inside(format!("{episode} 2 ({}).mkv", ours("before the update", "до обновления"))), None, 97. * MB),
        (ours("Disc 3", "Диск 3").into(), Some(6), 431. * MB),
        (ours("my notes.txt", "мои заметки.txt").into(), None, 2.1 * KB),
    ]
}

impl State {
    pub(super) fn has_extras(&self, h: &str) -> bool {
        self.torrents.iter().any(|m| m.t.info_hash == h && m.t.original_name == "Harbour sounds")
    }

    pub(super) fn extra_files(&mut self, h: &str) -> anyhow::Result<ExtraFiles> {
        let to_bin = self.settings.adding.remove_mode == RemoveMode::RecycleBin;
        let folder = self.find(h)?.t.folder.clone();
        let lines: Vec<ExtraLine> = (if self.has_extras(h) { lines() } else { Vec::new() })
            .into_iter()
            .filter(|(path, ..)| !self.extras_gone.contains(path))
            .map(|(path, files_in, bytes)| ExtraLine { path, files_in, bytes: bytes as u64, print: 0 })
            .collect();
        Ok(ExtraFiles {
            to: Some(format!("{folder} (extras)").into()),
            folder: folder.into(),
            files: lines.iter().map(ExtraLine::files).sum(),
            bytes: lines.iter().map(|l| l.bytes).sum(),
            lines,
            to_bin,
            left_out: if self.has_extras(h) { 2 } else { 0 },
            ..Default::default()
        })
    }

    pub(super) fn clear_extras(
        &mut self,
        h: &str,
        asked: Vec<ExtraLine>,
        way: ExtrasWay,
        mode: RemoveMode,
    ) -> anyhow::Result<ExtrasDone> {
        anyhow::ensure!(
            way == ExtrasWay::Move || self.settings.adding.remove_mode == mode,
            "The settings for deleted files have changed meanwhile, so nothing was deleted. Look at the files again"
        );
        let to = self.extra_files(h)?.to;
        let mut done = ExtrasDone::default();
        for line in asked {
            #[cfg(test)]
            if super::A_FILE_STAYS.get() && done.kept.is_empty() {
                done.kept.push(format!("{}: it changed meanwhile, so it was left alone", line.path.display()));
                continue;
            }
            done.files += line.files();
            done.bytes += line.bytes;
            self.extras_gone.insert(line.path);
        }
        done.to = to.filter(|_| way == ExtrasWay::Move && done.files > 0);
        let text = match way {
            ExtrasWay::Move => "Files that are not part of the torrent, moved beside its folder",
            ExtrasWay::Delete => "Files that are not part of the torrent, deleted",
        };
        if done.files > 0 {
            self.event(EventKind::CheckDone, &format!("{text}: {}", done.files), h);
        }
        Ok(done)
    }

    /// The check of this one need not last as long as the others, which nobody waits for.
    pub(super) fn end_check(&mut self, h: &str) -> anyhow::Result<()> {
        let t = self.find(h)?;
        if t.t.state == StateName::Checking {
            t.t.check_fraction = Some(1.);
        }
        Ok(())
    }
}
