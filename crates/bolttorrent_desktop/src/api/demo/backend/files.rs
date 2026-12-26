//! `FilesApi` of the demo.

use super::*;

impl FilesApi for DemoCalls {
    fn rows(&self, hash: &str) -> Call<Vec<FileRow>> {
        self.now(|s| s.files(hash))
    }

    fn haves(&self, hash: &str) -> Call<Haves> {
        self.now(|s| s.haves(hash))
    }

    fn set_files(&self, hash: &str, files: Vec<u32>) -> Call<()> {
        self.now(|s| s.set_files(hash, files))
    }

    fn set_file_priority(&self, hash: &str, indices: Vec<u32>, priority: Priority) -> Call<()> {
        self.now(|s| {
            let n = s.find(hash)?.files.len() as u32;
            let m = s.prio.entry(hash.to_owned()).or_default();
            for i in indices {
                m.insert(i, priority);
            }
            let keep: Vec<u32> = (0..n)
                .filter(|i| m.get(i).copied().unwrap_or(Priority::Normal) != Priority::Skip)
                .collect();
            s.set_files(hash, keep)
        })
    }

    fn file_deletion(&self, hash: &str, indices: Vec<u32>) -> Call<FileDeletion> {
        self.now(|s| s.file_deletion(hash, indices))
    }

    fn delete_files(&self, hash: &str, indices: Vec<u32>) -> Call<DeletedFiles> {
        self.now(|s| s.delete_files(hash, indices))
    }

    fn check_files(&self, hash: &str, indices: Vec<u32>) -> Call<FilesChecked> {
        let asked = self.now(|s| s.ask_check_files(hash, indices)).now_or_never_result();
        if let Err(e) = asked {
            return ready(Err(e));
        }
        let hash = hash.to_owned();
        // Long enough to be seen; the tests do not wait for that.
        self.later(if cfg!(test) { 600 } else { 3200 }, move |s| s.files_checked(&hash))
    }

    fn stop_file_check(&self, hash: &str) -> Call<()> {
        self.now(|s| s.stop_check_files(hash))
    }

    fn cut_extra(&self, hash: &str, indices: Vec<u32>) -> Call<CutFiles> {
        self.now(|s| s.cut_extra(hash, indices))
    }

    fn rename_path(&self, hash: &str, from: Vec<String>, new_name: String) -> Call<()> {
        self.now(|s| {
            bolttorrent_core::disk::validate_file_name(&new_name)?;
            let t = s.find(hash)?;
            if t.t.kind == Kind::Air {
                bail!(
                    "Files seeded in Air are never renamed. Air seeds your originals as they are"
                );
            }
            let depth = from.len();
            if depth == 0 {
                bail!("Choose a file or a folder to rename");
            }
            let is_file = t.files.iter().any(|f| f.path == from);
            let mut paths: Vec<Vec<String>> = t.files.iter().map(|f| f.path.clone()).collect();
            let mut moved = 0;
            for p in &mut paths {
                let hit = if is_file {
                    *p == from
                } else {
                    p.len() > depth && p[..depth] == from[..]
                };
                if hit {
                    p[depth - 1] = new_name.clone();
                    moved += 1;
                }
            }
            if moved == 0 {
                bail!("No such file or folder in the torrent");
            }
            let mut seen = HashSet::new();
            for p in &paths {
                if !seen.insert(p.join("\\").to_lowercase()) {
                    bail!("The torrent already has a file named \"{}\"", p.join("\\"));
                }
            }
            for (f, p) in t.files.iter_mut().zip(paths) {
                f.path = p;
            }
            s.emit();
            Ok(())
        })
    }

    /// Its files are made up. For the pictures of a page, `BT_DEMO_FILES` names a folder of real ones, each with the
    /// name of its torrent.
    fn main_path(&self, hash: &str) -> Call<Option<PathBuf>> {
        let Some(folder) = std::env::var_os("BT_DEMO_FILES") else { return ready(Ok(None)) };
        let hash = hash.to_owned();
        self.now(move |s| {
            let name = s.torrents.iter().find(|t| t.t.info_hash == hash).map(|t| t.t.name.clone());
            let files = std::fs::read_dir(folder)?.flatten().map(|f| f.path());
            let is = |p: &PathBuf| {
                let of = |part: Option<&std::ffi::OsStr>| part.map(|s| s.to_string_lossy().into_owned());
                name.is_some() && (of(p.file_name()) == name || of(p.file_stem()) == name)
            };
            Ok(files.into_iter().find(is))
        })
    }

    fn open_in_player(&self, _hash: &str, _file_index: Option<u32>) -> Call<()> {
        ready(Ok(()))
    }

    fn move_storage(&self, hash: &str, folder: String) -> Call<()> {
        let before = match self
            .now(|s| {
                let t = &mut s.find(hash)?.t;
                if t.kind == Kind::Air {
                    bail!("Air's files are never moved: they are seeded where they are");
                }
                let before = t.state;
                t.state = StateName::Moving;
                t.check_fraction = Some(0.43);
                s.emit();
                Ok(before)
            })
            .now_or_never_result()
        {
            Ok(before) => before,
            Err(e) => return ready(Err(e)),
        };
        let hash = hash.to_owned();
        self.later(900, move |s| {
            let t = s.find(&hash)?;
            // Its own folder goes along by its name.
            let own = t.t.root.clone().unwrap_or_else(|| t.t.original_name.clone());
            t.t.folder = format!("{folder}\\{own}");
            (t.t.state, t.t.check_fraction) = (before, None);
            // It stood on a full disk: from the new place it goes on.
            if t.t.state == StateName::Error {
                t.t.state = StateName::Downloading;
                t.t.error = None;
            }
            let name = t.t.name.clone();
            s.add_log(
                LogLevel::Info,
                "bolttorrent_core::engine",
                format!("{name}: moved to {folder}"),
            );
            s.emit();
            Ok(())
        })
    }

    fn look_at_folder(&self, hash: &str, folder: String) -> Call<FolderLook> {
        self.now(|s| {
            let folder = folder.trim_end_matches(['\\', '/']).to_owned();
            if folder.is_empty() {
                bail!("Choose the folder that holds the files");
            }
            Ok(found_look(s.find(hash)?, &folder))
        })
    }

    fn use_folder(&self, hash: &str, folder: String) -> Call<FoundFiles> {
        let look = self
            .now(|s| {
                let t = s.find(hash)?;
                let folder = folder.trim_end_matches(['\\', '/']).to_owned();
                if folder.is_empty() {
                    bail!("Choose the folder that holds the files");
                }
                if folder.eq_ignore_ascii_case(t.t.folder.trim_end_matches(['\\', '/'])) {
                    bail!("Its files are read from {folder} already. \"Check files\" checks them again");
                }
                let look = found_look(t, &folder);
                if look.sized == 0 {
                    bail!("None of the files of \"{}\" are in {folder}. Nothing was changed", t.t.name);
                }
                // Every piece there is read; the list names the folder only after.
                t.t.state = StateName::Checking;
                t.t.check_fraction = Some(0.0);
                t.t.error = None;
                t.cut = None;
                // Out of its session while it is read: no peers, no speed.
                (t.t.up_bps, t.t.down_bps, t.up_base, t.down_base) = (0, 0, 0.0, 0.0);
                t.sync_check();
                s.emit();
                Ok(look)
            })
            .now_or_never_result();
        let look = match look {
            Ok(look) => look,
            Err(e) => return ready(Err(e)),
        };
        let hash = hash.to_owned();
        self.later(2400, move |s| {
            let t = s.find(&hash)?;
            let found = found_in(t, &look);
            let name = t.t.name.clone();
            let folder = look.folder.display().to_string();
            s.add_log(
                LogLevel::Info,
                "bolttorrent_core::engine",
                format!("{name}: goes on from {folder}"),
            );
            s.emit();
            Ok(found)
        })
    }

    fn download_rest(&self, hash: &str) -> Call<()> {
        self.now(|s| {
            let t = s.find(hash)?;
            if t.t.kind != Kind::Intake {
                bail!("Air only seeds and downloads nothing");
            }
            t.t.found_part = None;
            t.t.state = StateName::Downloading;
            t.t.pause_reason = None;
            s.emit();
            Ok(())
        })
    }

    fn download_again(&self, hash: &str) -> Call<()> {
        self.now(|s| {
            let t = s.find(hash)?;
            if t.t.kind != Kind::Intake {
                bail!("Air only seeds and downloads nothing");
            }
            t.t.error = None;
            t.t.state = StateName::Downloading;
            t.t.pause_reason = None;
            t.t.finished = false;
            t.t.progress_bytes = 0;
            s.emit();
            Ok(())
        })
    }
}
