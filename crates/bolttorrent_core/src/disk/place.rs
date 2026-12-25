//! Where one file of a download belongs, and where it is now.
//!
//! A long list has tens of thousands of files, and each of their paths is some hundred bytes. So the folder is one for
//! all the files in it, and the path of a file found where it belongs, as nearly all are, is not written down again.

use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    sync::Arc,
};

use librqbit::KeptEnds;

/// A file of the torrent: where it belongs and where it is now.
pub(super) struct Place {
    /// The folder its path starts from: the torrent's, or for a while another one
    /// (`Seed::split`). Every name of the file is looked for, made and changed only there.
    folder: Arc<Path>,
    /// Its path inside that folder.
    rel: Box<Path>,
    pub length: u64,
    /// Deleted from the disk (issue #34): `rel` has only these ends of it. It has one name
    /// whatever the option for unfinished files, and no pass over the files touches it.
    pub kept: Option<KeptEnds>,
    /// `kept`, for a file left out: its parts are in the folder for them (issue #55), and one that
    /// is not there takes nothing from the others.
    pub apart: bool,
    /// It got its full size on disk, so it must not become sparse.
    pub preallocated: bool,
    found: Found,
}

/// Where the storage found or created it.
enum Found {
    Nowhere,
    /// Under its own name, `Place::full`.
    There,
    At(Box<Path>),
}

impl Place {
    pub fn new(folder: Arc<Path>, rel: &Path, length: u64) -> Self {
        let (kept, apart, preallocated) = (None, false, false);
        Self { folder, rel: rel.into(), length, kept, apart, preallocated, found: Found::Nowhere }
    }

    pub fn folder(&self) -> &Arc<Path> {
        &self.folder
    }

    pub fn rel(&self) -> &Path {
        &self.rel
    }

    /// Its own name in its folder, without the `.!qB` ending.
    pub fn full(&self) -> PathBuf {
        self.folder.join(&self.rel)
    }

    /// Where it is on the disk; None until it was found or created.
    pub fn on_disk(&self) -> Option<Cow<'_, Path>> {
        match &self.found {
            Found::Nowhere => None,
            Found::There => Some(self.full().into()),
            Found::At(path) => Some(Cow::Borrowed(path)),
        }
    }

    pub fn is_found(&self) -> bool {
        !matches!(self.found, Found::Nowhere)
    }

    /// It is on the disk under its own name. No path is put together for this: every file of every download is
    /// asked each second.
    pub fn has_its_name(&self) -> bool {
        matches!(self.found, Found::There)
    }

    pub fn found(&mut self, at: Option<&Path>) {
        self.found = match at {
            None => Found::Nowhere,
            Some(at) if at.as_os_str() == self.full().as_os_str() => Found::There,
            Some(at) => Found::At(at.into()),
        };
    }

    /// It belongs elsewhere from now on. Where it is found does not change by that.
    pub fn move_to(&mut self, folder: Arc<Path>, rel: Option<&Path>) {
        let on_disk = self.on_disk().map(Cow::into_owned);
        self.folder = folder;
        if let Some(rel) = rel {
            self.rel = rel.into();
        }
        self.found(on_disk.as_deref());
    }

    /// It lies in qBittorrent's folder `.unwanted` (issue #54), which may still look for it by the
    /// name it has.
    pub fn is_aside(&self) -> bool {
        let folder = self.rel.parent().and_then(Path::file_name);
        folder.is_some_and(|name| name == crate::unwanted::FOLDER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_where_it_was_found_wherever_it_belongs() {
        let folder = |name: &str| Arc::<Path>::from(Path::new(name));
        let mut place = Place::new(folder("/a"), Path::new("sub/b.bin"), 5);
        assert!(!place.is_found() && !place.has_its_name() && place.on_disk().is_none());
        let own = place.full();
        place.found(Some(&own));
        assert!(place.is_found() && place.has_its_name());
        assert_eq!(place.on_disk().as_deref(), Some(own.as_path()));
        // Another folder and another name: it is still where it was.
        place.move_to(folder("/c"), Some(Path::new("d.bin")));
        assert!(place.is_found() && !place.has_its_name());
        assert_eq!(place.on_disk().as_deref(), Some(own.as_path()));
        place.found(Some(&place.full()));
        assert!(place.has_its_name());
        let half = Path::new("/c").join("d.bin.!qB");
        place.found(Some(&half));
        assert!(!place.has_its_name() && place.on_disk().as_deref() == Some(half.as_path()));
        place.move_to(folder("/c"), Some(Path::new("d.bin.!qB")));
        assert!(place.has_its_name(), "its name now");
        place.found(None);
        assert!(!place.is_found());
        assert!(size_of::<Place>() <= 96, "{}", size_of::<Place>());
    }
}
