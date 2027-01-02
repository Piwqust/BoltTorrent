//! The settings of the window's side of the program and of the engine, the categories among them. Those of
//! the network are in `network`, those of the notifications in `alerts`.

use super::{
    AddingSettings, AppSettings, Associations, Call, Category, EngineBehaviour, EngineOptions,
    Filed, OwnLimits, PartsIn, ShareSettings,
};

pub trait SettingsApi: Send + Sync + 'static {
    fn app_settings(&self) -> Call<AppSettings>;
    /// Some saved settings could not be read at this start: the copy of the file as it was.
    fn damaged_settings(&self) -> Option<String> {
        None
    }
    fn set_app_settings(&self, s: AppSettings) -> Call<()>;
    /// Saves only what differs between `base` (the settings as the window last read them) and
    /// `next`, over the settings as they are now.
    fn edit_app_settings(&self, _base: AppSettings, next: AppSettings) -> Call<()> {
        self.set_app_settings(next)
    }
    /// yt-dlp and ffmpeg as they were found last.
    fn video_tools(&self) -> super::VideoToolsView;
    /// Looks for them again.
    fn look_for_video_tools(&self) -> Call<super::VideoToolsView>;
    fn associations(&self) -> Call<Associations>;
    fn set_associations(&self, a: Associations) -> Call<()>;
    fn set_engine_options(&self, o: EngineOptions) -> Call<()>;
    /// Loads the IP blocklist again from its address or file: how many ranges it has now.
    fn reload_blocklist(&self) -> Call<u64>;
    /// Start paused, Mark-of-the-Web, peer timeouts and DHT entry points.
    fn set_engine_behaviour(&self, behaviour: EngineBehaviour) -> Call<()>;
    /// Replaces the adding options; the engine keeps the download folder of automatic mode.
    fn set_adding(&self, adding: AddingSettings) -> Call<()>;
    /// Preallocation, the folder for incomplete downloads (None = off), the `.!qB` ending and
    /// moving each finished file out of that folder at once.
    fn set_disk_options(
        &self,
        preallocate: bool,
        incomplete_folder: Option<String>,
        incomplete_ext: bool,
        move_completed_files: bool,
    ) -> Call<()>;
    /// The ending of unfinished files (`.!qB` by default); the ones there are now are renamed.
    fn set_incomplete_suffix(&self, suffix: String) -> Call<()>;
    /// Issue #55: the folder for parts of files that are not chosen, or None. Also where it is
    /// now, when it was moved.
    fn set_parts_in(&self, place: Option<PartsIn>) -> Call<()>;
    fn set_max_active(&self, n: u32) -> Call<()>;
    fn set_default_ratio(&self, ratio: Option<f32>) -> Call<()>;
    /// The share limit action, inactive seeding time, match all, the overall queue cap and the
    /// slow-torrent exemption.
    fn set_share_settings(&self, share: ShareSettings) -> Call<()>;
    fn set_categories(&self, categories: Vec<Category>) -> Call<()>;
    /// Renames a category for its torrents, the watched folders and the RSS rules.
    fn rename_category(&self, from: &str, to: &str) -> Call<()>;
    /// `set_categories`, and the torrents of `filed` go back where they were filed.
    fn restore_categories(&self, categories: Vec<Category>, filed: Vec<Filed>) -> Call<()>;
    /// Issue #67: the downloads of a category let go of the share limits and the action of their own,
    /// all at once. Answers what they had, for `restore_own_limits`.
    fn follow_category(&self, category: &str) -> Call<Vec<OwnLimits>>;
    fn restore_own_limits(&self, own: Vec<OwnLimits>) -> Call<()>;
}
