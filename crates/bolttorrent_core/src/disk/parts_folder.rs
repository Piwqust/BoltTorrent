//! The folder for parts of files left out (issues #55, #180) on the disk, above all the hidden one beside the downloads:
//! what it is called, how it is made and when it goes, and the names no torrent may have because of it.

use super::{naming::hide, *};

/// The folder for parts of files left out beside the downloads saved in `base` (issue #180).
pub(crate) fn parts_beside(base: &Path) -> PathBuf {
    base.join(PARTS_FOLDER)
}

/// It is one of those, by its name: a record says it after a move, an import or an older version too. Also when it
/// is a path of another system. Not one of the person's own (`note_own_folder`).
pub(crate) fn is_beside(folder: &Path) -> bool {
    let text = folder.to_string_lossy();
    text.rsplit(['/', '\\']).next() == Some(PARTS_FOLDER) && !is_own_folder(folder)
}

/// Folders of the person's own that have the name of the hidden ones, from the settings of a version that took it.
pub(crate) static OWN: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// The person chose this folder for the parts of all downloads: they are told when it is away, and it never goes by
/// itself. No new one gets this name (`Engine::set_parts_in`).
pub(crate) fn note_own_folder(folder: &Path) {
    if is_beside(folder) {
        OWN.lock().insert(folder.to_owned());
    }
}

pub(crate) fn is_own_folder(folder: &Path) -> bool {
    OWN.lock().contains(folder)
}

/// A name a drive may take for one of the folders BoltTorrent keeps its own small files in (`KEPT_FOLDER`,
/// `PARTS_FOLDER`): a torrent with such a one in it could write into the parts of others, or read them. In any case, with
/// what Windows drops at the end, the letters a Mac's drive passes over, and the short names Windows gives.
pub(crate) fn is_ours(name: &str) -> bool {
    let name = as_a_drive_reads(name);
    // BOLTTO~1, and from the fifth of them on BO3F2A~1.
    let is_short = name.split_once('~').is_some_and(|(stem, number)| {
        let is_hashed = stem.len() == 6 && stem.starts_with("bo") && stem.bytes().skip(2).all(|b| b.is_ascii_hexdigit());
        (stem == "boltto" || is_hashed) && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
    });
    name == KEPT_FOLDER || name == PARTS_FOLDER || is_short || is_of_a_video(&name)
}

/// The ending of the folder a video's parts are in while it comes (`crate::video`).
pub(crate) const VIDEO_PARTS: &str = ".video-parts";

/// `name`, as a drive reads it, is one of those, or the short name Windows gives one: 3098EE~1.VID.
fn is_of_a_video(name: &str) -> bool {
    let is_short = name.strip_suffix(".vid").and_then(|n| n.split_once('~')).is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    name.ends_with(VIDEO_PARTS) || is_short
}

/// It is the name of the folder for parts beside a download, however it is written.
pub(crate) fn is_parts_name(name: &str) -> bool {
    as_a_drive_reads(name) == PARTS_FOLDER
}

/// The path goes into the folder for the small files of a torrent, `.bolttorrent-parts/<info hash>/`.
pub(crate) fn is_among_parts(path: &Path) -> bool {
    let names: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let is_hash = |name: &str| name.len() == 40 && name.bytes().all(|b| b.is_ascii_hexdigit());
    names.windows(3).any(|n| is_ours(&n[0]) && is_hash(&as_a_drive_reads(&n[1])))
}

/// See `is_ours`.
pub(crate) fn as_a_drive_reads(name: &str) -> String {
    let unseen = |c: &char| {
        matches!(c, '\u{ad}' | '\u{34f}' | '\u{180b}'..='\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}')
    };
    // The long s is an s to a drive that ignores case.
    let folded = name.chars().filter(|c| !unseen(c)).flat_map(char::to_lowercase);
    let mut name: String = folded.map(|c| if c == 'ſ' { 's' } else { c }).collect();
    name.truncate(name.trim_end_matches(['.', ' ']).len());
    name
}

/// Something else has the name of the folder beside the downloads: a file, or a link, which is never followed.
pub(crate) fn is_name_taken(folder: &Path) -> bool {
    is_beside(folder) && std::fs::symlink_metadata(folder).is_ok_and(|m| !m.is_dir())
}

/// What is known of a folder for parts by looking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Here,
    /// It is not there, and its drive is: what was in it is gone.
    Absent,
    /// Something else has its name (`is_name_taken`).
    Taken,
    /// Its drive is not mounted, it is a link that leads nowhere or behind one, or it cannot be asked: nothing can be
    /// said of it.
    Away,
}

/// The drive that can go a folder for parts is on (`mounted_root`): the one at the end of the way, when a link leads to
/// it, so it need not be a part of the path. Else the one the path names, which may have the link.
pub(crate) fn drive_behind(folder: &Path) -> Option<PathBuf> {
    real(folder).and_then(|real| mounted_root(&real)).or_else(|| mounted_root(folder))
}

/// The nearest folder of the path that is there, with the links on the way followed.
fn real(folder: &Path) -> Option<PathBuf> {
    folder.ancestors().find_map(|dir| dir.canonicalize().ok())
}

/// `drive`: the one it was on (`drive_behind`). `has_files`: something of the download's is there, which says more than what
/// is mounted, as for its files (`ensure_drive`): what a drive was mounted on may be a plain folder by now.
pub(crate) fn standing_of(folder: &Path, drive: Option<&Path>, has_files: impl FnOnce() -> bool) -> Standing {
    let real = real(folder);
    let is_there = |path: &Path| volume_is_there(&volume_root(path));
    let is_mounted = drive.is_none_or(is_mounted) && is_there(folder) && real.as_deref().is_none_or(is_there);
    if !is_mounted && !has_files() {
        return Standing::Away;
    }
    match std::fs::symlink_metadata(folder) {
        Ok(m) if m.is_dir() => Standing::Here,
        Ok(m) if m.is_file() || std::fs::metadata(folder).is_ok() => Standing::Taken,
        Ok(_) => Standing::Away,
        // Another way than the one to its drive: the link that led there is gone, with a drive of its own perhaps.
        Err(_) if drive.is_some_and(|d| !folder.starts_with(d) && !real.is_some_and(|r| r.starts_with(d))) => Standing::Away,
        Err(e) if is_gone(folder, &e) => Standing::Absent,
        Err(_) => Standing::Away,
    }
}

/// `e` says that `path` is not there, and the folders above it answer: the nearest one that is there is no link to a drive
/// that is away (as `ensure_reachable` asks for a file).
fn is_gone(path: &Path, e: &std::io::Error) -> bool {
    let is_absent = |e: &std::io::Error| matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory);
    let answers = |dir: &Path| match std::fs::symlink_metadata(dir) {
        Ok(m) => Some(!m.file_type().is_symlink() || std::fs::metadata(dir).is_ok()),
        Err(e) if is_absent(&e) => None,
        Err(_) => Some(false),
    };
    is_absent(e) && path.ancestors().skip(1).find_map(answers).unwrap_or(false)
}

/// Every small file of the torrent in the folder can be read now, or is known not to be there.
pub(crate) fn are_parts_known(folder: &Path, drive: Option<&Path>, hash: &str, files: impl IntoIterator<Item = usize>) -> bool {
    standing_of(folder, drive, || folder.join(hash).is_dir()) != Standing::Away
        && files.into_iter().map(|index| part_path(folder, hash, index)).all(|part| match File::open(&part) {
            Ok(_) => true,
            Err(e) => is_gone(&part, &e),
        })
}

/// One thing at a time is done with such a folder: made, tried or removed. Held for a moment, never over a copy; another
/// folder, on a drive that does not answer say, has a lock of its own.
pub(crate) fn with_folder<T>(folder: &Path, work: impl FnOnce() -> T) -> T {
    static LOCKS: Mutex<BTreeMap<PathBuf, Weak<Mutex<()>>>> = Mutex::new(BTreeMap::new());
    let lock = {
        let mut locks = LOCKS.lock();
        locks.retain(|_, lock| lock.strong_count() > 0);
        let known = locks.get(folder).and_then(Weak::upgrade);
        known.unwrap_or_else(|| {
            let lock = Arc::default();
            locks.insert(folder.to_owned(), Arc::downgrade(&lock));
            lock
        })
    };
    let _held = lock.lock();
    work()
}

/// `create_dir_all`, tried again when somebody else does something with the folder at this very moment: another program, or
/// this one by another name of it. Windows denies what is asked of a folder on its way out.
fn make(dir: &Path) -> std::io::Result<()> {
    use std::io::ErrorKind::{AlreadyExists, NotFound, PermissionDenied};
    let mut tries = 0;
    loop {
        match std::fs::create_dir_all(dir) {
            Err(e) if matches!(e.kind(), AlreadyExists | NotFound | PermissionDenied) && tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(2));
            }
            made => return made,
        }
    }
}

/// Makes the folder of a torrent in the folder for parts. The one beside the downloads is hidden.
pub(crate) fn make_parts_dir(dir: &Path) -> std::io::Result<()> {
    let Some(folder) = dir.parent().filter(|f| is_beside(f)) else { return std::fs::create_dir_all(dir) };
    with_folder(folder, || {
        if is_name_taken(folder) {
            return Err(std::io::Error::other(format!("{} is not a folder", folder.display())));
        }
        make(dir)?;
        hide(folder);
        Ok(())
    })
}

/// The folder beside the downloads goes when nothing is left in it. Any other one is the person's own. Whether a record
/// still needs it is for the caller to know (`Shared::parts_folder_over`).
pub(crate) fn drop_parts_folder(folder: &Path) {
    if is_beside(folder) {
        with_folder(folder, || drop_if_empty(folder));
    }
}

fn drop_if_empty(folder: &Path) {
    if !is_name_taken(folder) {
        let _ = std::fs::remove_dir(folder);
    }
}

/// Makes the folder beside the downloads and writes to it, to see that parts can be there. It stays: a record is to name
/// files in it, and an older version takes a folder that is not there for one that is gone, and never asks anybody for the
/// pieces with a part in it. On an error nothing of it is left. The folder things are saved in is not made for it: when that
/// one is gone, the person renamed or removed it.
pub(crate) fn make_parts_folder(folder: &Path) -> anyhow::Result<()> {
    with_folder(folder, || {
        ensure!(!is_name_taken(folder), "{} is not a folder", folder.display());
        ensure!(is_base_there(folder), "The folder of {} is not there", folder.display());
        let tried = try_folder(folder);
        if tried.is_err() {
            drop_if_empty(folder);
        }
        // A full disk holds nothing now, the download's own files no more than these. It is no reason to give the folder up.
        let tried = if tried.as_ref().is_err_and(is_full) { Ok(()) } else { tried };
        tried.with_context(|| format!("Could not write to {}", folder.display()))
    })
}

/// The folder things are saved in, which the hidden one is in.
pub(crate) fn is_base_there(folder: &Path) -> bool {
    folder.parent().is_some_and(Path::is_dir)
}

fn is_full(e: &std::io::Error) -> bool {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull};
    // One that came with a path has its reason inside.
    let inside = e.get_ref().and_then(|e| e.source()).and_then(|e| e.downcast_ref::<std::io::Error>());
    [Some(e), inside].into_iter().flatten().any(|e| matches!(e.kind(), StorageFull | QuotaExceeded))
}

/// Folders on a disk that is full, for a test.
#[cfg(test)]
pub(crate) static FULL_DISKS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn try_folder(folder: &Path) -> std::io::Result<()> {
    #[cfg(test)]
    if FULL_DISKS.lock().iter().any(|d| folder.starts_with(d)) {
        // As the system says it.
        return Err(std::io::Error::from_raw_os_error(if cfg!(windows) { 112 } else { 28 }));
    }
    make(folder)?;
    hide(folder);
    tempfile::Builder::new().prefix(".bolttorrent-").tempfile_in(folder)?.close()
}
