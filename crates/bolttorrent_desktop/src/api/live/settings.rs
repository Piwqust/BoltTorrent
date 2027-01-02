//! `SettingsApi` over the services.

use super::*;

impl SettingsApi for LiveCalls {
    fn app_settings(&self) -> Call<AppSettings> {
        self.call(async move |s| Ok(s.app_settings().into()))
    }

    fn damaged_settings(&self) -> Option<String> {
        let copy = self.services.damaged_settings()?;
        Some(copy.display().to_string())
    }

    fn set_app_settings(&self, s: AppSettings) -> Call<()> {
        self.call(async move |services| services.set_app_settings(s.into()).await)
    }

    fn edit_app_settings(&self, base: AppSettings, next: AppSettings) -> Call<()> {
        self.call(async move |s| s.change_app_settings(base.into(), next.into()).await)
    }

    fn video_tools(&self) -> VideoToolsView {
        self.services.video_tools()
    }

    fn look_for_video_tools(&self) -> Call<VideoToolsView> {
        self.call(async move |s| Ok(s.look_for_video_tools().await))
    }

    fn associations(&self) -> Call<Associations> {
        self.call(async move |s| s.associations().map(Into::into))
    }

    fn set_associations(&self, a: Associations) -> Call<()> {
        self.call(async move |s| s.set_associations(a.torrent, a.magnet).map(|_| ()))
    }

    fn set_engine_options(&self, o: EngineOptions) -> Call<()> {
        fn text(s: Option<String>) -> Option<String> {
            s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
        }
        self.call(async move |s| {
            s.set_engine_options(core::EngineOptions {
                peer_limit_global: o.peer_limit_global,
                peer_limit_default: o.peer_limit_default,
                max_active_seeds: o.max_active_seeds,
                default_seed_time_mins: o.default_seed_time_mins,
                move_completed_to: text(o.move_completed_to).map(PathBuf::from),
                blocklist: text(o.blocklist),
                intake_proxy: text(o.intake_proxy),
            })
            .await
        })
    }

    fn reload_blocklist(&self) -> Call<u64> {
        self.call(async move |s| Ok(s.reload_blocklist().await? as u64))
    }

    fn set_engine_behaviour(&self, behaviour: EngineBehaviour) -> Call<()> {
        self.call(async move |s| s.set_engine_behaviour(behaviour).await)
    }

    fn set_adding(&self, adding: AddingSettings) -> Call<()> {
        self.call(async move |s| s.set_adding(adding).await)
    }

    fn set_disk_options(
        &self,
        preallocate: bool,
        incomplete_folder: Option<String>,
        incomplete_ext: bool,
        move_completed_files: bool,
    ) -> Call<()> {
        self.call(async move |s| {
            s.set_disk_options(preallocate, incomplete_folder, incomplete_ext, move_completed_files)
                .await
        })
    }

    fn set_incomplete_suffix(&self, suffix: String) -> Call<()> {
        self.call(async move |s| s.set_incomplete_suffix(suffix).await)
    }

    fn set_parts_in(&self, place: Option<PartsIn>) -> Call<()> {
        self.call(async move |s| s.set_parts_in(place).await)
    }

    fn set_max_active(&self, n: u32) -> Call<()> {
        self.call(async move |s| s.set_max_active(n).await)
    }

    fn set_default_ratio(&self, ratio: Option<f32>) -> Call<()> {
        self.call(async move |s| s.set_default_ratio(ratio).await)
    }

    fn set_share_settings(&self, share: ShareSettings) -> Call<()> {
        self.call(async move |s| s.set_share_settings(share).await)
    }

    fn set_categories(&self, categories: Vec<Category>) -> Call<()> {
        self.call(async move |s| s.set_categories(core_categories(categories)).await)
    }

    fn rename_category(&self, from: &str, to: &str) -> Call<()> {
        let (from, to) = (from.to_owned(), to.to_owned());
        self.call(async move |s| s.rename_category(&from, &to).await)
    }

    fn restore_categories(&self, categories: Vec<Category>, filed: Vec<Filed>) -> Call<()> {
        self.call(async move |s| s.restore_categories(core_categories(categories), filed).await)
    }

    fn follow_category(&self, category: &str) -> Call<Vec<OwnLimits>> {
        let category = category.to_owned();
        self.call(async move |s| s.follow_category(&category).await)
    }

    fn restore_own_limits(&self, own: Vec<OwnLimits>) -> Call<()> {
        self.call(async move |s| s.restore_own_limits(own).await)
    }
}
