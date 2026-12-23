//! Whether BoltTorrent runs in Flatpak's sandbox, and what is elsewhere there: its own data is in
//! `~/.var/app/<id>`, which the `XDG_…_HOME` variables name, while the Trash, the menu and other
//! programs' data are where they are for everybody.

use std::{path::PathBuf, sync::LazyLock};

static ID: LazyLock<Option<String>> = LazyLock::new(|| {
    // A program started from another Flatpak (a terminal) may inherit the variable, not the file.
    std::path::Path::new("/.flatpak-info").exists().then(|| std::env::var("FLATPAK_ID").ok())?
});

/// The id it is installed under; None outside of Flatpak.
pub fn id() -> Option<&'static str> {
    ID.as_deref()
}

/// The user's own folder that `var` (`XDG_DATA_HOME`) names, or `usual` in the home folder: in
/// Flatpak the one outside of the sandbox.
pub fn user_dir(var: &str, usual: &str) -> Option<PathBuf> {
    let var = if id().is_some() { format!("HOST_{var}") } else { var.to_owned() };
    let named = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute());
    named.or_else(|| Some(std::env::home_dir()?.join(usual)))
}
