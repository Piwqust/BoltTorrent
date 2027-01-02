//! `SettingsApi` of the demo.

use super::*;

impl SettingsApi for DemoCalls {
    fn app_settings(&self) -> Call<AppSettings> {
        self.now(|s| Ok(s.app.clone()))
    }

    fn set_app_settings(&self, settings: AppSettings) -> Call<()> {
        self.now(|s| {
            s.app = AppSettings {
                disk_guard_min_gb: settings.disk_guard_min_gb.max(1),
                ..settings
            };
            Ok(())
        })
    }

    fn video_tools(&self) -> VideoToolsView {
        links::tools(&self.state.lock())
    }

    fn look_for_video_tools(&self) -> Call<VideoToolsView> {
        self.now(|s| Ok(links::tools(s)))
    }

    fn associations(&self) -> Call<Associations> {
        self.now(|s| Ok(s.assoc))
    }

    fn set_associations(&self, a: Associations) -> Call<()> {
        self.now(|s| {
            s.assoc = a;
            Ok(())
        })
    }

    fn set_engine_options(&self, o: EngineOptions) -> Call<()> {
        self.now(|s| {
            let x = &mut s.settings;
            x.peer_limit_global = o.peer_limit_global;
            x.peer_limit_default = o.peer_limit_default;
            x.max_active_seeds = o.max_active_seeds;
            x.default_seed_time_mins = o.default_seed_time_mins;
            x.move_completed_to = o.move_completed_to;
            x.blocklist_count = if o.blocklist.is_some() { 312_406 } else { 0 };
            x.blocklist = o.blocklist;
            x.intake_proxy = o.intake_proxy;
            s.resolve_shares();
            s.emit();
            Ok(())
        })
    }

    /// A list named "missing" does not load, as a file that is gone.
    fn reload_blocklist(&self) -> Call<u64> {
        self.now(|s| {
            let source = s.settings.blocklist.clone().unwrap_or_default();
            anyhow::ensure!(
                !source.contains("missing"),
                "Could not load the blocklist from {source}: error reading {source}. Check the address or the file"
            );
            s.settings.blocklist_count = 312_518;
            s.emit();
            Ok(s.settings.blocklist_count)
        })
    }

    fn set_engine_behaviour(&self, behaviour: EngineBehaviour) -> Call<()> {
        self.demo_engine_behaviour(behaviour)
    }

    fn set_adding(&self, adding: AddingSettings) -> Call<()> {
        self.now(|s| {
            let save_path = s.settings.adding.save_path.clone();
            s.settings.adding = AddingSettings {
                save_path,
                ..adding
            };
            s.emit();
            Ok(())
        })
    }

    fn set_disk_options(
        &self,
        preallocate: bool,
        incomplete_folder: Option<String>,
        incomplete_ext: bool,
        move_completed_files: bool,
    ) -> Call<()> {
        self.now(|s| {
            s.settings.preallocate = preallocate;
            s.settings.incomplete_folder = incomplete_folder
                .map(|f| f.trim().to_owned())
                .filter(|f| !f.is_empty());
            s.settings.incomplete_ext = incomplete_ext;
            s.settings.move_completed_files = move_completed_files;
            s.emit();
            Ok(())
        })
    }

    fn set_incomplete_suffix(&self, suffix: String) -> Call<()> {
        self.now(|s| {
            let suffix = suffix.trim().to_owned();
            bolttorrent_core::disk::validate_incomplete_suffix(&suffix)?;
            s.settings.incomplete_suffix = suffix;
            s.emit();
            Ok(())
        })
    }

    fn set_parts_in(&self, place: Option<PartsIn>) -> Call<()> {
        self.now(|s| {
            s.settings.parts_in = place;
            s.parts_gone = None;
            s.emit();
            Ok(())
        })
    }

    fn set_max_active(&self, n: u32) -> Call<()> {
        self.now(|s| {
            s.settings.max_active_downloads = n.clamp(1, 10);
            s.emit();
            Ok(())
        })
    }

    fn set_default_ratio(&self, ratio: Option<f32>) -> Call<()> {
        self.now(|s| {
            s.settings.default_ratio_limit = ratio;
            s.resolve_shares();
            s.emit();
            Ok(())
        })
    }

    fn set_share_settings(&self, share: ShareSettings) -> Call<()> {
        self.demo_share_settings(share)
    }

    fn set_categories(&self, categories: Vec<Category>) -> Call<()> {
        self.restore_categories(categories, Vec::new())
    }

    fn rename_category(&self, from: &str, to: &str) -> Call<()> {
        use bolttorrent_core::adding::rename_in;
        self.now(|s| {
            for c in &mut s.settings.categories {
                rename_in(&mut c.name, from, to);
            }
            for w in &mut s.settings.adding.watch {
                if let Some(c) = &mut w.category {
                    rename_in(c, from, to);
                }
            }
            for t in &mut s.torrents {
                if let Some(c) = &mut t.t.category {
                    rename_in(c, from, to);
                }
            }
            s.emit();
            Ok(())
        })
    }

    fn restore_categories(&self, categories: Vec<Category>, filed: Vec<Filed>) -> Call<()> {
        self.now(|s| {
            for t in &mut s.torrents {
                if let Some(f) = filed.iter().find(|f| f.info_hash == t.t.info_hash)
                    && t.t.category.as_ref().is_none_or(|c| *c == f.category)
                {
                    t.t.category = Some(f.category.clone());
                    t.t.auto_tmm |= f.auto_tmm;
                }
                if t.t.category.as_ref().is_some_and(|c| !categories.iter().any(|x| x.name == *c)) {
                    t.t.category = None;
                }
            }
            s.settings.categories = categories;
            // Their limits may come from a category that changed.
            let settings = s.settings.clone();
            for t in &mut s.torrents {
                limits::resolve(&mut t.t, &settings);
            }
            s.emit();
            Ok(())
        })
    }

    fn follow_category(&self, category: &str) -> Call<Vec<OwnLimits>> {
        self.demo_follow_category(category)
    }

    fn restore_own_limits(&self, own: Vec<OwnLimits>) -> Call<()> {
        self.demo_restore_own_limits(own)
    }
}
