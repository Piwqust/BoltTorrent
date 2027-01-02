//! What lies in the folder of a torrent and is not part of it (discussion #222): after a check of its files, or when
//! somebody asks. They can be moved into a folder beside it, or deleted.
//!
//! Such a file may be the person's own, so it is listed only when nothing says that it may be somebody's:
//! * only a torrent of many files in a folder made for it is looked at (`Root::Own`), and not when another torrent has
//!   the same folder or one around it for its own;
//! * a name is compared as any drive may read it (`fold`): in another case, with its letters put together in another way.
//!   Of this torrent every name the program has ever given its files counts, whole or not, wanted or not (`names_of_own`);
//! * when one of its files is there by a name that was not recognised, or is not there at all, whatever may be that file is
//!   left out (`Walk::leave_doubtful`);
//! * the files and folders of every other torrent and download, those removed a moment ago too, the program's own and the
//!   system's are left out, and nothing is looked for behind a link or on another drive;
//! * a folder may have two addresses, as a share has by the name of its computer and by its number: the drives are asked
//!   (`addresses.rs`), and when a share does not tell whether another torrent's folder is this one, nothing is told of.
//!   On Linux and macOS a mount may show the files of a drive of this computer with numbers of its own, and nothing says
//!   so: of two such folders what has the name and length of a file of the other torrent is left out (`Guard::alike`).
//!
//! How many things were left out is told too (`ExtraFiles::left_out`), or the list would seem to be all there is.
//!
//! The look changes nothing and holds no lock while it reads the disk. Nobody waits for a drive that does not answer
//! (`apart`), the end of the program least of all. When something is to be done, the folder is looked
//! at once more: what is not as it was is left alone and named. The names are reserved first, as those of files on
//! their way out are (`Shared::deleting`), so that no torrent can come to have them meanwhile, and only then it is
//! looked whose they are. Each file is looked at for the last time right before it goes.

use std::{
    collections::BTreeMap,
    hash::{Hash as _, Hasher as _},
};

use librqbit::{NameRules, TorrentLayout};
use tokio::sync::oneshot;

use super::{
    moves::{journal, waiting::MoveBusy},
    *,
};

mod addresses;
use addresses::{Addresses, Pulse, Unsure};

use crate::{
    adding::{self, RemoveMode},
    category::DownloadPath,
    disk::{Endings, INCOMPLETE_EXT},
    unwanted,
};

/// So many lines are told of at most: nobody reads more at once.
pub const MOST_LINES: usize = 2000;

/// So many files go between two looks at whether to stop.
const AT_ONCE: usize = 32;

/// What the name of the folder they are moved to ends in. The same in every language: it is found again after
/// the language was changed.
const EXTRAS: &str = " (extras)";

/// A file that is not part of the torrent, or a folder with nothing of it inside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraLine {
    /// Inside the folder of the torrent.
    pub path: PathBuf,
    /// Of a folder: how many files are in it.
    pub files_in: Option<u64>,
    pub bytes: u64,
    /// Tells whether the sizes and times of what is there are still the same.
    pub print: u64,
}

impl ExtraLine {
    pub fn files(&self) -> u64 {
        self.files_in.unwrap_or(1)
    }
}

/// What lies in the folder of a torrent beside its files (`Engine::extra_files`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraFiles {
    /// The folder of the torrent.
    pub folder: PathBuf,
    pub lines: Vec<ExtraLine>,
    /// How many more lines there are (`MOST_LINES`).
    pub more: usize,
    /// Of all lines, those not told of too.
    pub files: u64,
    pub bytes: u64,
    /// What could not be looked at: there may be more in it.
    pub unread: Vec<PathBuf>,
    /// How many files and folders were passed over, for they may be another torrent's, a program's or the system's.
    pub left_out: u64,
    /// Where they would be moved. None: there is no place for them on the same drive.
    pub to: Option<PathBuf>,
    /// Deleted ones go to the Recycle Bin (the Trash), not for good.
    pub to_bin: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtrasWay {
    /// Into the folder beside the torrent's, in the same folders.
    Move,
    /// To the Recycle Bin or for good, as the settings say for a torrent removed with its files.
    Delete,
}

/// What became of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtrasDone {
    pub files: u64,
    pub bytes: u64,
    /// The folder they are in now.
    pub to: Option<PathBuf>,
    /// What stays where it was, with the reason.
    pub kept: Vec<String>,
}

/// Why something stays.
const CHANGED: &str = "it changed meanwhile, so it was left alone";
const GONE: &str = "it is not there any more";
const TAKEN: &str = "it may belong to a torrent in the list, so it was left alone";
const STOPPED: &str = "the program was closed before its turn came";

/// A look is given up when the drives let it take no step for so long, all in all.
const PATIENCE: Duration = Duration::from_secs(30);

/// Another torrent's folder that may be this one.
fn cannot_tell(folder: &Path, why: Unsure) -> anyhow::Error {
    let folder = folder.display();
    match why {
        Unsure::Silent => anyhow!(
            "{folder} does not answer and may be this folder by another address, so what else is there cannot be told apart"
        ),
        Unsure::Untold if cfg!(windows) => {
            anyhow!("{folder} may be this folder by another network address, so what else is there cannot be told apart")
        }
        Unsure::Untold => anyhow!(
            "{folder} may be this folder by another path, and network and FUSE mounts do not tell, so what else is there cannot be told apart"
        ),
    }
}

fn go_on(stop: &CancellationToken) -> anyhow::Result<()> {
    ensure!(!stop.is_cancelled(), "The search of the folder was stopped");
    Ok(())
}

/// Does a part of a look on a thread of its own. When `stop` is told, or its drives let it take no step for too long
/// (`watch`), it is left to itself: a question to a drive that does not answer cannot be taken back, and nothing waits for it.
async fn apart<T: Send + 'static>(
    stop: &CancellationToken,
    watch: Option<(Arc<Pulse>, Duration)>,
    work: impl FnOnce(&CancellationToken) -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    const EACH: Duration = Duration::from_millis(500);
    let could_not = "Could not look at the folder of the torrent";
    let (tell, mut hear) = oneshot::channel();
    let token = stop.child_token();
    let _ends_with_this = token.clone().drop_guard();
    let run = move || drop(tell.send(work(&token)));
    std::thread::Builder::new().name("look".into()).spawn(run).context(could_not)?;
    let (mut steps, mut still) = (0, Duration::ZERO);
    loop {
        tokio::select! {
            biased;
            done = &mut hear => return done.context(could_not)?,
            () = stop.cancelled() => go_on(stop)?,
            () = tokio::time::sleep(EACH) => {}
        }
        let Some((pulse, patience)) = &watch else { continue };
        let now = pulse.steps();
        if now == steps {
            still += EACH;
        }
        steps = now;
        ensure!(
            still < *patience,
            "{} does not answer, so what else is there cannot be told apart",
            pulse.at().display()
        );
    }
}

/// What `Shared` holds of it. Each lock is held alone, for a moment.
#[derive(Default)]
pub(super) struct Beside {
    /// The looks under way, by torrent.
    looks: Mutex<HashMap<String, CancellationToken>>,
    /// Torrents whose folder is being cleared: nothing else is done with their files meanwhile.
    clearing: Mutex<HashSet<String>>,
    /// Who waits for the end of a check somebody asked for.
    checks: Mutex<HashMap<String, Waits>>,
}

struct Waits {
    /// The check has begun: what ended before is not it.
    began: bool,
    over: oneshot::Sender<()>,
}

impl Beside {
    fn wait_for_check(&self, hash: &str) -> oneshot::Receiver<()> {
        let (over, wait) = oneshot::channel();
        self.checks.lock().insert(hash.to_owned(), Waits { began: false, over });
        wait
    }

    /// The torrent is out of its session to be checked from its first piece.
    pub(super) fn check_begins(&self, hash: &str) {
        if let Some(waits) = self.checks.lock().get_mut(hash) {
            waits.began = true;
        }
    }

    /// Every piece of it was read.
    pub(super) fn check_is_over(&self, hash: &str) {
        let mut checks = self.checks.lock();
        if checks.get(hash).is_some_and(|waits| waits.began)
            && let Some(waits) = checks.remove(hash)
        {
            let _ = waits.over.send(());
        }
    }

    /// The check broke off, or the torrent is gone: who waits for it hears that there is nothing.
    pub(super) fn forget(&self, hash: &str) {
        self.checks.lock().remove(hash);
        if let Some(look) = self.looks.lock().remove(hash) {
            look.cancel();
        }
    }

    /// The same of a check that has begun. One that is only asked for may be what mends the torrent.
    pub(super) fn check_broke_off(&self, hash: &str) {
        let mut checks = self.checks.lock();
        if checks.get(hash).is_some_and(|waits| waits.began) {
            checks.remove(hash);
        }
    }
}

/// The folder of a torrent is being cleared as long as this is held.
struct Clearing(Arc<Shared>, String);

impl Drop for Clearing {
    fn drop(&mut self) {
        self.0.beside.clearing.lock().remove(&self.1);
        self.0.deleting.lock().remove(&reserved_key(&self.1));
    }
}

/// The entry of `Shared::deleting` for their names.
fn reserved_key(hash: &str) -> String {
    format!("{hash}/extras")
}

/// A name as any drive may compare it, and more alike than most do: two names that are one on Windows, on a Mac or on a
/// share are one here on every system. What is one too many is left alone, no more.
fn fold_name(name: &str) -> String {
    let apart = icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd();
    let read = crate::disk::as_a_drive_reads(&apart.normalize(name));
    apart.normalize(&read).into_owned()
}

/// A path so, its parts joined with `/`.
fn fold(path: &Path) -> String {
    use std::path::Component;
    let parts = path.components().filter_map(|c| match c {
        Component::Normal(name) => Some(fold_name(&name.to_string_lossy())),
        Component::Prefix(drive) => Some(drive.as_os_str().to_string_lossy().to_lowercase()),
        _ => None,
    });
    parts.collect::<Vec<_>>().join("/")
}

/// Where a folder really is. One that does not answer is where its path says.
fn real(folder: &Path) -> PathBuf {
    paths::real_path(folder).or_else(|_| paths::listed_key(folder)).unwrap_or_else(|_| folder.to_owned())
}

/// The same as `fold` gives it.
fn fold_real(folder: &Path) -> String {
    fold(&real(folder))
}

fn joined(folder: &str, name: &str) -> String {
    if folder.is_empty() { name.to_owned() } else { format!("{folder}/{name}") }
}

/// The folders above `path`, a path as `fold` gives it, the nearest first.
fn above(path: &str) -> impl Iterator<Item = &str> {
    path.rmatch_indices('/').map(|(at, _)| &path[..at])
}

/// Files the system makes by itself, and makes again. Some of its folders keep what was deleted or an earlier state.
fn is_of_the_system(name: &str) -> bool {
    const NAMES: &[&str] = &[
        "desktop.ini", "thumbs.db", "ehthumbs.db", "ehthumbs_vista.db", "folder.htt", "$recycle.bin", "recycler",
        "system volume information", ".ds_store", ".localized", ".apdisk", ".fseventsd", ".spotlight-v100", ".trashes",
        ".trash", ".temporaryitems", ".documentrevisions-v100", ".appledouble", ".appledb", ".appledesktop", "icon\r",
        "@eadir", "#recycle", "@recycle", "@recently-snapshot", "#snapshot", ".snapshot", ".snapshots", ".zfs",
        ".@__thumb", ".@upload_cache", ".directory", "lost+found", ".stfolder", ".stversions", ".stignore", ".sync",
    ];
    const BEGINS: &[&str] = &["._", ".nfs", ".fuse_hidden", ".smbdelete", ".trash-", "~$", ".~lock."];
    let name = name.to_lowercase();
    NAMES.contains(&name.as_str()) || BEGINS.iter().any(|b| name.starts_with(b))
}

/// Files and folders this program makes beside downloads for a while, and those of qBittorrent's that are like them.
fn is_of_a_program(name: &str) -> bool {
    let small = name.to_lowercase();
    let is_hash = |text: &str| text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit());
    crate::disk::is_ours(name)
        || small.contains(".bolttorrent")
        || small.starts_with(crate::disk::BETWEEN)
        || small == unwanted::FOLDER
        || small.strip_prefix('.').and_then(|n| n.strip_suffix(".parts")).is_some_and(is_hash)
}

/// On Windows the program asks for these names and gets another file: `film.mkv.` is `film.mkv`.
fn leads_astray(name: &str) -> bool {
    cfg!(windows) && (name.ends_with(['.', ' ']) || crate::preflight::is_device(name))
}

/// Whether the folder is the root of another drive. On Windows such a one is a link, as a junction is.
fn is_another_drive(path: &Path, meta: &std::fs::Metadata, root: &std::fs::Metadata) -> bool {
    #[cfg(test)]
    if crate::disk::MOUNTS.lock().iter().any(|(drive, _)| drive == path) {
        return true;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt as _;
        meta.dev() != root.dev() || cfg!(target_os = "linux") && crate::disk::is_mounted(path)
    }
    #[cfg(windows)]
    {
        let _ = (path, meta, root);
        false
    }
}

fn is_hidden_by_the_system(meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_SYSTEM;
        meta.file_attributes() & FILE_ATTRIBUTE_SYSTEM != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        false
    }
}

/// Where another folder is, seen from the torrent's.
enum Lies {
    Apart,
    /// Inside it, there.
    Inside(String),
    /// It is the torrent's folder, or one around it: that one.
    Around(String),
    /// Any of these.
    Unknown(Unsure),
}

/// A file of the torrent, or of another one in its folder.
struct Known {
    /// Where it may be now: the whole path, and the one inside the folder as `fold` gives it.
    at: Vec<(PathBuf, String)>,
    /// Of this torrent's.
    length: Option<u64>,
}

/// What in the folder of a torrent is somebody's. All paths as `fold` gives them, inside that folder but for `root` and
/// `places`.
struct Guard {
    root: String,
    addresses: Addresses,
    /// What is this torrent's own of the two below.
    own: HashSet<String>,
    /// Names of files.
    names: HashSet<String>,
    /// Folders that are left alone with all that is in them.
    shut: HashSet<String>,
    /// Folders with something of somebody in them, there or to come.
    held: HashSet<String>,
    files: Vec<Known>,
    /// Names of files that may be here too (`Address::is_mixed`), with the length it then has. None: any.
    alike: HashMap<String, HashSet<Option<u64>>>,
    /// Where the files of anybody are: no such folder is taken for what is moved.
    places: HashSet<String>,
}

impl Guard {
    fn new(folder: &Path, pulse: Arc<Pulse>) -> anyhow::Result<Self> {
        Ok(Self {
            root: fold_real(folder),
            addresses: Addresses::of(folder, pulse)?,
            own: HashSet::new(),
            names: HashSet::new(),
            shut: HashSet::new(),
            held: HashSet::new(),
            files: Vec::new(),
            alike: HashMap::new(),
            places: HashSet::new(),
        })
    }

    /// Where a folder is, as `fold` gives it, by the address of the torrent's. An error when its drive does not tell.
    fn key_of(&mut self, folder: &Path) -> anyhow::Result<String> {
        let address = self.addresses.find(folder);
        address.unsure.map_or(Ok(address.key), |why| Err(cannot_tell(folder, why)))
    }

    /// A file somebody has at this path. Where it is inside the torrent's folder, None when it is not there.
    fn name_at(&mut self, path: &Path) -> anyhow::Result<Option<String>> {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else { return Ok(None) };
        let (key, name) = (self.key_of(dir)?, fold_name(&name.to_string_lossy()));
        if self.addresses.find(dir).is_mixed {
            self.alike.entry(name.clone()).or_default().insert(None);
        }
        Ok(self.name(&joined(&key, &name)))
    }

    /// The files of another torrent may be here as well, and the drives do not say it.
    fn may_have(&mut self, meta: &Metainfo) {
        for f in &meta.files {
            for path in [f.path.as_slice(), meta.own_path(f)] {
                let rel: PathBuf = path.iter().collect();
                for name in names_with(&rel, &meta.endings) {
                    // With the ending of an unfinished one it may be shorter.
                    let length = (name == rel).then_some(f.length);
                    let name = fold_name(&name.file_name().unwrap_or_default().to_string_lossy());
                    self.alike.entry(name).or_default().insert(length);
                }
            }
        }
    }

    fn inside<'a>(&self, path: &'a str) -> Option<&'a str> {
        path.strip_prefix(self.root.as_str())?.strip_prefix('/')
    }

    fn place(&mut self, folder: &Path) -> Lies {
        let address = self.addresses.find(folder);
        let key = address.key;
        self.places.insert(key.clone());
        // The root of a Linux computer has no name.
        let is_around = || key.is_empty() || self.root.strip_prefix(&key).is_some_and(|rest| rest.starts_with('/'));
        if let Some(inside) = self.inside(&key) {
            Lies::Inside(inside.to_owned())
        } else if key == self.root || is_around() {
            Lies::Around(key)
        } else if let Some(why) = address.unsure {
            Lies::Unknown(why)
        } else {
            Lies::Apart
        }
    }

    fn hold_above(&mut self, path: &str) {
        for folder in above(path) {
            if !self.held.insert(folder.to_owned()) {
                break;
            }
        }
    }

    fn shut(&mut self, folder: &str) {
        self.hold_above(folder);
        self.held.insert(folder.to_owned());
        self.shut.insert(folder.to_owned());
    }

    /// A file at this whole path. Its path inside the torrent's folder, None when it is not there.
    fn name(&mut self, path: &str) -> Option<String> {
        let inside = self.inside(path)?.to_owned();
        self.hold_above(&inside);
        self.names.insert(inside.clone());
        Some(inside)
    }

    /// Everything of another torrent, or of this one elsewhere, that is in `folder`. `is_own`: that folder is the
    /// torrent's own, with all that is in it. What is not known of it is not guessed: false.
    fn theirs(&mut self, folder: &Path, meta: Option<&Metainfo>, is_own: bool) -> anyhow::Result<bool> {
        match self.place(folder) {
            Lies::Inside(at) => self.shut(&at),
            Lies::Around(key) => match meta {
                Some(meta) if !is_own => {
                    self.names_in(Path::new(""), &key, meta);
                    // Another folder in that one may be this one too, by a mount.
                    return self.elsewhere(folder, Some(meta), is_own);
                }
                _ => return Ok(false),
            },
            Lies::Unknown(why) => return Err(cannot_tell(folder, why)),
            Lies::Apart => return self.elsewhere(folder, meta, is_own),
        }
        Ok(true)
    }

    /// The same of files in `folder` that are this torrent's folder by another way than their path.
    fn elsewhere(&mut self, folder: &Path, meta: Option<&Metainfo>, is_own: bool) -> anyhow::Result<bool> {
        let is_mixed = self.addresses.find(folder).is_mixed;
        let Some(meta) = meta else {
            ensure!(!is_mixed, cannot_tell(folder, Unsure::Untold));
            return Ok(true);
        };
        if is_mixed {
            self.may_have(meta);
        }
        let files = meta.files.iter().flat_map(|f| [f.path.as_slice(), meta.own_path(f)]);
        let files: Vec<PathBuf> = files.map(|parts| parts.iter().collect()).collect();
        for (dir, key) in self.addresses.above_in(folder, &files) {
            if is_own {
                return Ok(false);
            }
            self.names_in(&dir, &key, meta);
        }
        Ok(true)
    }

    /// The files `meta` of another torrent that are in its folder `dir`, which is `key`, this one or around it.
    fn names_in(&mut self, dir: &Path, key: &str, meta: &Metainfo) {
        // How much of its paths is above the torrent's folder.
        let above = self.addresses.steps_from(key) + dir.components().count();
        let (home, dir) = (self.addresses.home().to_owned(), fold(dir));
        for f in &meta.files {
            for path in [f.path.as_slice(), meta.own_path(f)] {
                let rel: PathBuf = path.iter().collect();
                let names = names_with(&rel, &meta.endings).into_iter();
                let name = |n: PathBuf| {
                    let at = fold(&n);
                    let under = if dir.is_empty() { at.as_str() } else { at.strip_prefix(&dir)?.strip_prefix('/')? };
                    let inside = self.name(&joined(key, under))?;
                    Some((n.components().skip(above).fold(home.clone(), |at, part| at.join(part)), inside))
                };
                let at: Vec<_> = names.filter_map(name).collect();
                if !at.is_empty() {
                    self.files.push(Known { at, length: None });
                }
            }
        }
    }

    fn is_shut(&self, path: &str) -> bool {
        self.shut.contains(path) || above(path).any(|folder| self.shut.contains(folder))
    }

    /// Shuts what somebody has in this folder by another address.
    fn meet(&mut self, folder: &Path, key: &str) {
        for under in self.addresses.met_at(folder) {
            self.shut(&if under.is_empty() { key.to_owned() } else { joined(key, &under) });
        }
    }

    /// Nobody has this file.
    fn is_free(&self, file: &Extra) -> bool {
        !self.names.contains(&file.key) && !self.is_shut(&file.key) && !self.is_alike(file)
    }

    fn is_alike(&self, file: &Extra) -> bool {
        let name = file.key.rsplit('/').next().unwrap_or_default();
        self.alike.get(name).is_some_and(|all| all.contains(&None) || all.contains(&Some(file.bytes)))
    }
}

/// A name with every ending a file of a download may have. qBittorrent's always counts.
fn names_with(rel: &Path, endings: &Endings) -> Vec<PathBuf> {
    let mut names = crate::disk::names_of(rel, endings);
    let qb = crate::disk::with_incomplete_ext(rel, INCOMPLETE_EXT);
    if !names.contains(&qb) {
        names.push(qb);
    }
    names
}

/// Every path the program gives the files of this torrent or gave them, and those other clients do: read by both rules, as
/// Windows allows them, out of the way of our own folders, as they are renamed, with padding. Without endings.
fn names_of_own(seed: &Seed, bytes: &Bytes, meta: &Metainfo) -> anyhow::Result<HashSet<PathBuf>> {
    let path = |parts: &[String]| parts.iter().collect::<PathBuf>();
    let mut names = HashSet::new();
    for f in &meta.files {
        names.extend([path(&f.path), path(meta.own_path(f))]);
    }
    for rules in [NameRules::Legacy, NameRules::Utf8] {
        let read = Metainfo::parse_with(bytes, rules).and_then(|m| Ok((m, TorrentLayout::of(bytes.clone(), rules)?)));
        let (read, layout) = match read {
            Ok(read) => read,
            // The rules it is not read by need not fit it.
            Err(e) if rules != seed.name_rules() => {
                tracing::debug!("\"{}\": {e:#}", seed.shown_name());
                continue;
            }
            Err(e) => return Err(e),
        };
        names.extend(crate::names::off_ours(&read).values().map(|p| path(p)));
        names.extend(read.files.iter().map(|f| path(&f.path)));
        names.extend(layout.files.iter().map(|f| f.relative_filename.clone()));
    }
    if let Ok(qb) = crate::qb_names::QbNames::of(bytes) {
        names.extend(qb.files.values().map(|p| path(p)));
    }
    Ok(names)
}

/// A file nobody has.
#[derive(Debug, Clone)]
struct Extra {
    rel: PathBuf,
    /// The same as `fold` gives it.
    key: String,
    bytes: u64,
    modified: Option<SystemTime>,
}

impl Extra {
    /// It is the same plain file now.
    fn is_as_seen(&self, folder: &Path) -> Result<(), &'static str> {
        match std::fs::symlink_metadata(folder.join(&self.rel)) {
            Ok(m) if m.is_file() && m.len() == self.bytes && m.modified().ok() == self.modified => Ok(()),
            Err(e) if paths::is_absent(&e) => Err(GONE),
            _ => Err(CHANGED),
        }
    }
}

/// What a look at the folder found.
struct Walk {
    files: Vec<Extra>,
    /// Of the names in `Guard`, those that are there.
    seen: HashSet<String>,
    unread: Vec<PathBuf>,
    left_out: u64,
}

/// Goes through the folder. An error when it cannot be read: that is not "nothing there".
fn walk(folder: &Path, guard: &mut Guard, stop: &CancellationToken) -> anyhow::Result<Walk> {
    let could_not = || format!("Could not read {}", folder.display());
    let root = std::fs::metadata(folder).with_context(could_not)?;
    ensure!(root.is_dir(), "{} is not a folder", folder.display());
    let mut out = Walk { files: Vec::new(), seen: HashSet::new(), unread: Vec::new(), left_out: 0 };
    let mut dirs = vec![(PathBuf::new(), String::new())];
    while let Some((dir, dir_key)) = dirs.pop() {
        let entries = match std::fs::read_dir(folder.join(&dir)) {
            Ok(entries) => entries,
            Err(e) if dir.as_os_str().is_empty() => return Err(e).with_context(could_not),
            Err(_) => {
                out.unread.push(dir);
                continue;
            }
        };
        for entry in entries {
            go_on(stop)?;
            let Ok(entry) = entry else {
                ensure!(!dir.as_os_str().is_empty(), could_not());
                out.unread.push(dir.clone());
                break;
            };
            let name = entry.file_name();
            let rel = dir.join(&name);
            let Some(name) = name.to_str().filter(|n| !leads_astray(n)) else {
                // It cannot be asked for by this name.
                guard.held.insert(dir_key.clone());
                guard.hold_above(&dir_key);
                out.unread.push(rel);
                continue;
            };
            let key = joined(&dir_key, &fold_name(name));
            if guard.names.contains(&key) {
                out.left_out += u64::from(!guard.own.contains(&key));
                out.seen.insert(key);
                continue;
            }
            if guard.shut.contains(&key) || is_of_the_system(name) {
                out.left_out += u64::from(!guard.own.contains(&key));
                continue;
            }
            if is_of_a_program(name) {
                out.left_out += 1;
                guard.hold_above(&key);
                continue;
            }
            // Links are not followed by either.
            let (Ok(kind), Ok(meta)) = (entry.file_type(), entry.metadata()) else {
                out.unread.push(rel);
                continue;
            };
            if kind.is_symlink() || meta.is_symlink() || is_hidden_by_the_system(&meta) {
                out.left_out += 1;
                continue;
            }
            if kind.is_dir() {
                let at = folder.join(&rel);
                if is_another_drive(&at, &meta, &root) {
                    out.left_out += 1;
                    guard.hold_above(&key);
                    continue;
                }
                guard.meet(&at, &key);
                if guard.shut.contains(&key) {
                    out.left_out += 1;
                    continue;
                }
                dirs.push((rel, key));
            } else if kind.is_file() {
                out.files.push(Extra { rel, key, bytes: meta.len(), modified: meta.modified().ok() });
            }
        }
    }
    Ok(out)
}

impl Walk {
    /// A file of a torrent that was not seen by any of its names may be there all the same: the drive reads one of them
    /// in a way not known here (a short name of Windows), and then nothing in that folder is told apart. Or it is not there
    /// by its name, and a file of just its length may be it, renamed by hand.
    fn leave_doubtful(&mut self, guard: &mut Guard) {
        let mut lengths = HashSet::new();
        let mut doubtful = Vec::new();
        for Known { at, length } in &std::mem::take(&mut guard.files) {
            if at.iter().any(|(_, key)| self.seen.contains(key)) {
                continue;
            }
            lengths.extend(length.filter(|n| *n > 0));
            for (path, _) in at {
                let is_there = !std::fs::symlink_metadata(path).is_err_and(|e| paths::is_absent(&e));
                doubtful.extend(path.parent().filter(|_| is_there).map(|dir| guard.addresses.find(dir).key));
            }
        }
        let before = self.files.len();
        for key in doubtful {
            match guard.inside(&key).map(str::to_owned) {
                Some(dir) => guard.shut(&dir),
                // Straight in the folder of the torrent: its files are, those in folders of their own can be told.
                None if key == guard.root => self.files.retain(|f| f.key.contains('/')),
                None => {}
            }
        }
        self.files.retain(|f| {
            let may_stay = !lengths.contains(&f.bytes) && !guard.is_shut(&f.key) && !guard.is_alike(f);
            if !may_stay {
                // The folder it is in is not one without anything of the torrent.
                for dir in above(&f.key) {
                    guard.held.insert(dir.to_owned());
                }
            }
            may_stay
        });
        self.left_out += (before - self.files.len()) as u64;
    }

    /// The files by lines: a folder with nothing of anybody in it is one.
    fn lines(&mut self, guard: &Guard) -> BTreeMap<PathBuf, (ExtraLine, Vec<Extra>)> {
        self.files.sort_by(|a, b| a.rel.cmp(&b.rel));
        let mut lines: BTreeMap<PathBuf, (ExtraLine, Vec<Extra>)> = BTreeMap::new();
        for file in self.files.drain(..) {
            let depth = file.key.matches('/').count();
            // The topmost folder nobody has anything in.
            let free = file.key.match_indices('/').position(|(at, _)| !guard.held.contains(&file.key[..at]));
            let (path, is_folder) = match free {
                Some(at) if at < depth => (file.rel.components().take(at + 1).collect(), true),
                _ => (file.rel.clone(), false),
            };
            let line = || ExtraLine { path: path.clone(), files_in: is_folder.then_some(0), bytes: 0, print: 0 };
            let (line, files) = lines.entry(path.clone()).or_insert_with(|| (line(), Vec::new()));
            line.bytes += file.bytes;
            if let Some(n) = &mut line.files_in {
                *n += 1;
            }
            files.push(file);
        }
        for (line, files) in lines.values_mut() {
            let mut print = std::hash::DefaultHasher::new();
            for file in files {
                (&file.rel, file.bytes, file.modified).hash(&mut print);
            }
            line.print = print.finish();
        }
        lines
    }
}

/// A name for the folder beside `folder` the files go to: one that is there is used again, unless it is no folder, or
/// somebody's.
fn folder_beside(folder: &Path, guard: &Guard) -> anyhow::Result<PathBuf> {
    let (Some(parent), Some(name)) = (folder.parent(), folder.file_name().and_then(|n| n.to_str())) else {
        bail!("There is no place beside {} for these files", folder.display());
    };
    ensure!(
        journal::volume(folder)? == journal::volume(parent)?,
        "The place beside {} is on another drive, so nothing was moved",
        folder.display()
    );
    let parent_key = fold_real(parent);
    for n in 1..1000 {
        let ending = if n == 1 { EXTRAS.to_owned() } else { format!("{EXTRAS} {n}") };
        let mut stem = name.to_owned();
        while crate::disk::name_units(&stem) + crate::disk::name_units(&ending) > crate::disk::MAX_NAME {
            stem.pop();
        }
        let name = format!("{}{ending}", stem.trim_end());
        let key = joined(&parent_key, &fold_name(&name));
        let is_somebodys = guard.places.iter().any(|p| *p == key || p.strip_prefix(&key).is_some_and(|r| r.starts_with('/')));
        let path = parent.join(&name);
        let is_fit = match std::fs::symlink_metadata(&path) {
            Ok(m) => m.is_dir() && !m.is_symlink(),
            Err(e) if paths::is_absent(&e) => true,
            Err(e) => return Err(e).with_context(|| format!("Could not check {}", path.display())),
        };
        if is_fit && !is_somebodys && !guard.addresses.is_somebodys(&path) {
            return Ok(path);
        }
    }
    bail!("There is no place beside {} for these files", folder.display())
}

/// Every folder from `folder` down to where `rel` is, is a real one: no link took its place. Known ones are in `known`.
fn is_way_real(folder: &Path, rel: &Path, known: &mut HashSet<PathBuf>) -> bool {
    let dirs: Vec<&Path> = rel.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()).collect();
    dirs.into_iter().rev().all(|dir| {
        known.contains(dir)
            || std::fs::symlink_metadata(folder.join(dir)).is_ok_and(|m| m.is_dir() && !m.is_symlink())
                && known.insert(dir.to_owned())
    })
}

/// The folder a file goes to, made as far as it is not there. Never through a link.
fn make_way(to: &Path, rel: &Path, made: &mut Vec<PathBuf>) -> anyhow::Result<PathBuf> {
    let mut dir = to.to_owned();
    let inside: PathBuf = rel.parent().map(Path::to_owned).unwrap_or_default();
    for part in std::iter::once(None).chain(inside.components().map(Some)) {
        if let Some(part) = part {
            dir.push(part);
        }
        match std::fs::symlink_metadata(&dir) {
            Ok(m) => ensure!(m.is_dir() && !m.is_symlink(), "{} is not a folder", dir.display()),
            Err(e) if paths::is_absent(&e) => {
                std::fs::create_dir(&dir).with_context(|| format!("Could not create {}", dir.display()))?;
                made.push(dir.clone());
            }
            Err(e) => return Err(e).with_context(|| format!("Could not check {}", dir.display())),
        }
    }
    Ok(dir)
}

/// Moves a file there under its name, or that name with a number. Never over another one.
fn move_one(from: &Path, to: &Path, rel: &Path, made: &mut Vec<PathBuf>) -> anyhow::Result<()> {
    let dir = make_way(to, rel, made)?;
    let name = rel.file_name().and_then(|n| n.to_str()).context("bug: a file without a name")?;
    for _ in 0..50 {
        let free = crate::direct::free_name(name, |n| std::fs::symlink_metadata(dir.join(n)).is_ok());
        match crate::disk::rename_noreplace(from, &dir.join(free)) {
            // Somebody took it in this very moment.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            done => return Ok(done?),
        }
    }
    bail!("its place in {} is taken", dir.display())
}

fn told(path: &Path, why: impl std::fmt::Display) -> String {
    format!("{}: {why}", path.display())
}

/// One work on the files.
struct Job {
    seed: Seed,
    mode: RemoveMode,
    way: ExtrasWay,
    /// Somebody is there to answer a question of Windows.
    attended: bool,
    guard: Guard,
    files: Vec<Extra>,
    done: ExtrasDone,
    /// The folders of the files that went.
    left: HashSet<PathBuf>,
}

impl Job {
    fn keep(&mut self, file: &Extra, why: impl std::fmt::Display) {
        self.done.kept.push(told(&file.rel, why));
    }

    fn went(&mut self, file: &Extra) {
        self.done.files += 1;
        self.done.bytes += file.bytes;
        let above = file.rel.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty());
        self.left.extend(above.map(Path::to_owned));
    }

    /// What can go now: as it was looked at, in real folders.
    fn fit(&mut self, files: Vec<Extra>) -> Vec<Extra> {
        let folder = self.seed.folder.clone();
        let mut known = HashSet::new();
        let mut fit = Vec::new();
        for file in files {
            let seen = if is_way_real(&folder, &file.rel, &mut known) { file.is_as_seen(&folder) } else { Err(CHANGED) };
            match seen {
                Ok(()) => fit.push(file),
                Err(why) => self.keep(&file, why),
            }
        }
        fit
    }

    fn run(mut self, stop: &CancellationToken, pace: &Pace) -> anyhow::Result<ExtrasDone> {
        let folder = self.seed.folder.clone();
        let to = match self.way {
            ExtrasWay::Move => Some(folder_beside(&folder, &self.guard)?),
            ExtrasWay::Delete => {
                if self.mode == RemoveMode::RecycleBin {
                    adding::ensure_recycle_bin(&folder)?;
                }
                None
            }
        };
        if let Some(to) = &to {
            pace.goes(&folder, to);
        }
        let total = self.files.len() as u64;
        let begun = std::sync::atomic::AtomicU64::new(0);
        let next = |path: &Path| {
            pace.set(begun.fetch_add(1, Ordering::Relaxed), total);
            pace.file(path);
        };
        let mut made = Vec::new();
        let mut large = Vec::new();
        let mut rest = std::mem::take(&mut self.files).into_iter();
        loop {
            let part: Vec<Extra> = rest.by_ref().take(AT_ONCE).collect();
            if part.is_empty() {
                break;
            }
            if stop.is_cancelled() {
                part.iter().chain(rest.by_ref().collect::<Vec<_>>().iter()).for_each(|f| self.keep(f, STOPPED));
                break;
            }
            let part = self.fit(part);
            match &to {
                Some(to) => {
                    for file in &part {
                        let from = folder.join(&file.rel);
                        next(&from);
                        match move_one(&from, to, &file.rel, &mut made) {
                            Ok(()) => self.went(file),
                            Err(e) => self.keep(file, format!("{e:#}")),
                        }
                    }
                }
                None => large.extend(self.delete(part, false, &next)),
            }
        }
        // Windows asks about those its bin does not take, once for all of them.
        let large = self.fit(large);
        self.delete(large, true, &|_| {});
        pace.set(total, total);
        // Made for a file that stays after all.
        made.iter().rev().for_each(|dir| drop(std::fs::remove_dir(dir)));
        self.done.to = to.filter(|_| self.done.files > 0);
        self.leave_folders();
        Ok(self.done)
    }

    /// Deletes these. Returns those the Recycle Bin has no room for, when somebody can be asked about them.
    fn delete(&mut self, files: Vec<Extra>, ask: bool, next: adding::Next) -> Vec<Extra> {
        let folder = self.seed.folder.clone();
        let paths: Vec<PathBuf> = files.iter().map(|f| folder.join(&f.rel)).collect();
        if paths.is_empty() {
            return Vec::new();
        }
        let kept = match self.mode {
            RemoveMode::Delete => adding::delete_telling(&paths, next),
            RemoveMode::RecycleBin => adding::recycle_telling(&paths, ask, next),
        };
        let kept: HashMap<PathBuf, String> = kept.into_iter().map(|k| (k.path, k.why)).collect();
        let mut large = Vec::new();
        for (file, path) in files.into_iter().zip(&paths) {
            match kept.get(path) {
                Some(why) if why == adding::UNFIT && self.attended && !ask => large.push(file),
                Some(why) if why.is_empty() => self.keep(&file, adding::UNFIT),
                Some(why) => self.keep(&file, why),
                None => self.went(&file),
            }
        }
        large
    }

    /// The folders of the files that went go when nothing is left in them, but for those the torrent needs.
    fn leave_folders(&self) {
        let mut dirs: Vec<&PathBuf> = self.left.iter().collect();
        dirs.sort_by_key(|dir| std::cmp::Reverse(dir.components().count()));
        for dir in dirs {
            let path = self.seed.folder.join(dir);
            // A link to a folder would go whatever is in it.
            if !self.guard.held.contains(&fold(dir)) && is_way_real(&self.seed.folder, &dir.join("x"), &mut HashSet::new()) {
                let _ = std::fs::remove_dir(path);
            }
        }
    }
}

impl Shared {
    /// Nothing is done with the files of a torrent whose folder is being cleared.
    pub(super) fn ensure_not_clearing(&self, hash: &str) -> anyhow::Result<()> {
        if self.beside.clearing.lock().contains(hash) {
            return Err(MoveBusy(
                "Files that are not part of this torrent are being moved or deleted. Wait until that is done".into(),
            )
            .into());
        }
        Ok(())
    }

    /// The torrent, when its folder can be looked at now. Call with `op_lock` held.
    fn to_look_beside(&self, hash: &str) -> anyhow::Result<Seed> {
        ensure!(!self.shutdown.is_cancelled(), "Engine stopped");
        let seed = self.seed(hash)?;
        let multi_file = self.metainfo(hash).is_ok_and(|meta| meta.multi_file);
        ensure!(
            seed.kind == Kind::Intake && multi_file && seed.owns_folder(multi_file),
            "This torrent has no folder of its own, so what else is there cannot be told apart"
        );
        ensure!(
            seed.found_part.is_none(),
            "This torrent waits for your word about the files in its folder. Decide that first"
        );
        self.ensure_not_moving(hash)?;
        self.ensure_drop_over(hash)?;
        self.ensure_no_leftover(hash)?;
        ensure!(
            !self.held_moves.lock().contains_key(hash)
                && !journal::path_of(&self.data_dir, hash).try_exists().unwrap_or(true),
            "A move of its files is not finished yet. Try again when it is done"
        );
        Ok(seed)
    }

    /// Everything that is somebody's in the folder of `seed`, or an error when its drive is away or others keep it waiting.
    async fn guarded(self: &Arc<Self>, seed: &Seed, stop: &CancellationToken) -> anyhow::Result<Guard> {
        let (sh, seed, pulse) = (self.clone(), seed.clone(), Arc::new(Pulse::default()));
        pulse.asks(&seed.folder);
        let watch = Some((pulse.clone(), PATIENCE));
        let look = move |stop: &CancellationToken| {
            let folder = &seed.folder;
            let is_there = crate::disk::volume_is_there(&crate::disk::volume_root(folder))
                && seed.drive.as_deref().filter(|d| folder.starts_with(d)).is_none_or(crate::disk::is_mounted)
                && folder.is_dir();
            ensure!(is_there, "Could not open {}. Is its drive connected?", folder.display());
            sh.guard(&seed, pulse, stop)
        };
        apart(stop, watch, look).await
    }

    fn guard(&self, seed: &Seed, pulse: Arc<Pulse>, stop: &CancellationToken) -> anyhow::Result<Guard> {
        let hash = seed.info_hash.as_str();
        let folder = seed.folder.as_path();
        let (bytes, meta) = read_seed_metainfo(seed)?;
        let mut guard = Guard::new(folder, pulse)?;
        let root = guard.root.clone();
        let settings = self.store.lock().settings.clone();
        let (programs, parts) = self.folders_of_programs(seed, &settings);
        let named = self.files_of_programs(seed)?;
        let in_use = self.folders_in_use();
        let of_named = named.iter().filter_map(|path| path.parent());
        guard.addresses.ask_drives(programs.iter().chain(&in_use).map(PathBuf::as_path).chain(of_named));

        // This torrent's own files.
        let mut endings = meta.endings.clone();
        let chosen = settings.incomplete_suffix.clone();
        endings.before.push(crate::disk::checked_suffix(Some(&chosen)).to_owned());
        for rel in names_of_own(seed, &bytes, &meta)? {
            for name in names_with(&rel, &endings) {
                guard.name(&joined(&root, &fold(&name)));
            }
        }
        for f in meta.files.iter().filter(|f| !meta.deleted.contains_key(&f.index)) {
            let rel: PathBuf = f.path.iter().collect();
            let at = names_with(&rel, &endings).iter().map(|n| (folder.join(n), fold(n))).collect();
            let length = seed.part_of(f.index).is_none().then_some(f.length);
            guard.files.push(Known { at, length });
        }
        // Those it keeps in another folder for a while, and where all of them go in the end.
        let goes = seed.final_folder.as_ref().map(|base| seed.content_in(true, base));
        for other in [seed.split.as_ref().map(|s| &s.folder), goes.as_ref()].into_iter().flatten() {
            match guard.place(other) {
                Lies::Around(key) if key == root => {}
                Lies::Inside(at) => {
                    guard.shut(&at);
                    guard.own.insert(at);
                }
                _ => drop(guard.theirs(other, Some(&meta), false)?),
            }
        }
        let layout = self.layouts.lock().get(hash).cloned();
        for at in layout.iter().flat_map(|l| meta.files.iter().filter_map(|f| l.on_disk(f.index))) {
            if let Ok(rel) = at.strip_prefix(folder) {
                guard.name(&joined(&root, &fold(rel)));
            }
        }
        guard.own.extend(guard.names.iter().cloned());

        for folder in &programs {
            go_on(stop)?;
            match guard.place(folder) {
                Lies::Around(key) if key == guard.root => bail!(
                    "Other downloads are saved in {} too, so what else is there cannot be told apart",
                    folder.display()
                ),
                Lies::Inside(at) => guard.shut(&at),
                // A folder of the settings may be away for good, and the files of the torrents in it are looked at by
                // themselves.
                Lies::Unknown(why) if parts.contains(folder) => return Err(cannot_tell(folder, why)),
                Lies::Around(_) | Lies::Apart | Lies::Unknown(_) => {}
            }
        }
        for path in named {
            go_on(stop)?;
            guard.name_at(&path)?;
        }
        self.guard_others(&mut guard, hash, stop)?;
        Ok(guard)
    }

    /// Where files of torrents and links are or go, those of the settings aside: their drives are asked all at once.
    fn folders_in_use(&self) -> HashSet<PathBuf> {
        let mut all = HashSet::new();
        for seed in &self.store.lock().seeds {
            all.extend(std::iter::once(&seed.folder).chain(seed.split.as_ref().map(|s| &s.folder)).cloned());
        }
        all.extend(self.moving.lock().values().cloned());
        all.extend(self.removed_a_moment_ago().into_iter().map(|(seed, _)| seed.folder));
        all.extend(self.deleting.lock().values().map(|g| g.folder.clone()));
        all.extend(self.directs.all_paths().iter().filter_map(|path| Some(path.parent()?.to_owned())));
        all
    }

    /// The folders of the program and those it saves to, and of these the ones with parts of files.
    fn folders_of_programs(&self, seed: &Seed, settings: &EngineSettings) -> (HashSet<PathBuf>, HashSet<PathBuf>) {
        let adding = &settings.adding;
        let mut folders: HashSet<PathBuf> = [
            &adding.save_path,
            &adding.copy_torrents_to,
            &adding.copy_finished_to,
            &settings.incomplete_folder,
            &settings.move_completed_to,
            &settings.parts_folder,
            &seed.final_folder,
        ]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
        folders.insert(self.data_dir.clone());
        folders.extend(std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_owned())));
        for watch in &adding.watch {
            folders.extend([Some(watch.folder.clone()), watch.save_path.clone()].into_iter().flatten());
        }
        for category in &settings.categories {
            folders.extend(category.folder.clone());
            if let DownloadPath::Folder(folder) = &category.rules.download_path {
                folders.insert(folder.clone());
            }
            // One inside another has a folder in that of the other.
            folders.extend(adding::category_folder(&settings.categories, &category.name, None));
        }
        let parts: HashSet<PathBuf> = {
            let store = self.store.lock();
            store.seeds.iter().filter_map(|s| Some(s.parts.as_ref()?.folder.clone())).collect()
        };
        folders.extend(parts.iter().cloned());
        folders.retain(|folder| folder.is_absolute());
        (folders, parts)
    }

    /// The files the records of the program name.
    fn files_of_programs(&self, seed: &Seed) -> anyhow::Result<Vec<PathBuf>> {
        let mut named = journal::named_files(&self.data_dir)?;
        named.extend(rename::named_files(&self.data_dir)?);
        named.extend(drop_files::named_files(&self.data_dir)?);
        named.push(seed.torrent_file.clone());
        Ok(named)
    }

    /// The files of everybody else: in the list, on their way out of it or to another folder, or just removed from it.
    fn guard_others(&self, guard: &mut Guard, hash: &str, stop: &CancellationToken) -> anyhow::Result<()> {
        let moving = self.moving.lock().clone();
        let listed: Vec<Seed> = self.store.lock().seeds.to_vec();
        let of_list = listed.into_iter().map(|s| {
            let meta = self.metainfo(&s.info_hash).or_else(|_| read_seed_metainfo(&s).map(|(_, m)| Arc::new(m)));
            (s, meta.ok())
        });
        let everybody = of_list.chain(self.removed_a_moment_ago());
        for (other, meta) in everybody.filter(|(s, _)| s.info_hash != hash) {
            go_on(stop)?;
            // Of one that cannot be read nothing is known.
            let is_own = meta.as_ref().is_none_or(|m| other.root(m.multi_file) != Root::None);
            let folders = std::iter::once(&other.folder)
                .chain(other.split.as_ref().map(|s| &s.folder))
                .chain(moving.get(&other.info_hash));
            for folder in folders {
                ensure!(
                    guard.theirs(folder, meta.as_deref(), is_own)?,
                    "The torrent \"{}\" has its files in this folder too, so what else is there cannot be told apart",
                    other.shown_name()
                );
            }
        }
        let going: Vec<placing::Going> = {
            let own = reserved_key(hash);
            self.deleting.lock().iter().filter(|(key, _)| **key != own).map(|(_, g)| g.clone()).collect()
        };
        for going in going {
            go_on(stop)?;
            guard.theirs(&going.folder, Some(&going.meta), false)?;
        }
        for path in self.directs.all_paths() {
            go_on(stop)?;
            if let Some(inside) = guard.name_at(&path)? {
                guard.files.push(Known { at: vec![(path, inside)], length: None });
            }
        }
        Ok(())
    }

    /// Looks at the folder.
    async fn look_in(self: &Arc<Self>, seed: &Seed, stop: &CancellationToken) -> anyhow::Result<(Guard, Walk)> {
        let (mut guard, folder) = (self.guarded(seed, stop).await?, seed.folder.clone());
        let look = move |stop: &CancellationToken| {
            let mut walk = walk(&folder, &mut guard, stop)?;
            walk.leave_doubtful(&mut guard);
            Ok((guard, walk))
        };
        apart(stop, None, look).await
    }

    async fn look_beside(self: &Arc<Self>, hash: &str) -> anyhow::Result<ExtraFiles> {
        let stop = self.shutdown.child_token();
        if let Some(before) = self.beside.looks.lock().insert(hash.to_owned(), stop.clone()) {
            before.cancel();
        }
        let seed = {
            let _guard = self.op_lock.lock().await;
            self.to_look_beside(hash)?
        };
        let mode = self.store.lock().settings.adding.remove_mode;
        let looked = self.look_in(&seed, &stop).await;
        let tell = move |_: &CancellationToken| {
            let (guard, mut walk) = looked?;
            let lines = walk.lines(&guard);
            let mut out = ExtraFiles {
                to: folder_beside(&seed.folder, &guard).ok(),
                folder: seed.folder,
                unread: walk.unread,
                left_out: walk.left_out,
                to_bin: mode == RemoveMode::RecycleBin,
                more: lines.len().saturating_sub(MOST_LINES),
                ..ExtraFiles::default()
            };
            for (line, _) in lines.into_values() {
                out.files += line.files();
                out.bytes += line.bytes;
                if out.lines.len() < MOST_LINES {
                    out.lines.push(line);
                }
            }
            Ok(out)
        };
        let found = apart(&stop, None, tell).await;
        let mut looks = self.beside.looks.lock();
        // Cancelled, the one in the list is the look that came after it.
        if !stop.is_cancelled() {
            looks.remove(hash);
        }
        drop(looks);
        found
    }

    /// A check of all files of the torrent, and once it is over a look at its folder, whose drive is awake then. None: there
    /// is nothing beside them, nothing to look at, or the check broke off.
    async fn check_and_look(self: &Arc<Self>, hash: &str) -> anyhow::Result<Option<ExtraFiles>> {
        let wait = self.beside.wait_for_check(hash);
        self.settle_left_now(hash).await;
        if let Err(e) = self.recheck(hash).await {
            self.beside.checks.lock().remove(hash);
            return Err(e);
        }
        // Paused while the check waited for its turn to begin (`asked.rs`): there is none.
        self.beside.checks.lock().retain(|of, waits| of != hash || waits.began);
        if wait.await.is_err() {
            return Ok(None);
        }
        match self.look_beside(hash).await {
            Ok(found) => Ok(Some(found).filter(|found| found.files > 0)),
            Err(e) => {
                tracing::debug!("\"{hash}\": {e:#}");
                Ok(None)
            }
        }
    }

    async fn clear_extras(
        self: &Arc<Self>,
        hash: &str,
        asked: Vec<ExtraLine>,
        way: ExtrasWay,
        mode: RemoveMode,
        attended: bool,
    ) -> anyhow::Result<ExtrasDone> {
        ensure!(!asked.is_empty(), "Choose what to move or delete");
        // Who was asked about the Recycle Bin did not say yes to files that go for good, nor the other way round.
        let ensure_as_asked = || -> anyhow::Result<()> {
            let now = self.store.lock().settings.adding.remove_mode;
            ensure!(
                way == ExtrasWay::Move || now == mode,
                "The settings for deleted files have changed meanwhile, so nothing was deleted. Look at the files again"
            );
            Ok(())
        };
        ensure_as_asked()?;
        // Closing the program waits for it, as for a move.
        let _in_flight = self.moves_in_flight.read().await;
        let (seed, clearing) = {
            let _guard = self.lock_open().await?;
            let seed = self.to_look_beside(hash)?;
            let handle = torrent_handle(self.session(Kind::Intake).as_ref(), hash);
            let downloads = handle.is_some_and(|h| {
                let stats = h.stats();
                matches!(stats.state, TorrentStatsState::Live) && !h.is_paused() && !stats.finished
            });
            ensure!(!downloads, "The torrent is downloading now. Pause it or wait until it is done, and try again");
            self.beside.clearing.lock().insert(hash.to_owned());
            (seed, Clearing(self.clone(), hash.to_owned()))
        };
        let stop = self.shutdown.child_token();
        let (guard, mut walk) = self.look_in(&seed, &stop).await?;

        let mut done = ExtrasDone::default();
        let mut lines = walk.lines(&guard);
        let mut files = Vec::new();
        for line in asked {
            match lines.remove(&line.path) {
                Some((now, of_line)) if now == line => files.extend(of_line),
                _ => {
                    let is_gone = std::fs::symlink_metadata(seed.folder.join(&line.path))
                        .is_err_and(|e| paths::is_absent(&e));
                    done.kept.push(told(&line.path, if is_gone { GONE } else { CHANGED }));
                }
            }
        }

        // Nobody takes one of these names from here on, and who had one before is seen after that.
        {
            let _guard = self.lock_open().await?;
            ensure_as_asked()?;
            let meta = self.metainfo(hash)?;
            let mut theirs = (*meta).clone();
            theirs.deleted.clear();
            theirs.endings = Endings::default();
            theirs.files = (files.iter().enumerate())
                .map(|(index, f)| PreviewFile {
                    index,
                    path: f.rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect(),
                    length: f.bytes,
                })
                .collect();
            let going = placing::Going {
                folder: seed.folder.clone(),
                meta: Arc::new(theirs),
                name: seed.shown_name().to_owned(),
                pace: Arc::default(),
            };
            self.deleting.lock().insert(reserved_key(hash), going);
        }
        #[cfg(test)]
        tests::reserved(hash);
        let what = if way == ExtrasWay::Move { What::MoveExtras } else { What::DeleteFiles };
        let working = self.works.begin(what, hash, None, Some(files.len()));
        let mut guard = self.guarded(&seed, &stop).await?;
        let (of, pace) = (seed.clone(), working.pace());
        let run = move || {
            // Who came meanwhile by another address is seen in the folders themselves.
            let dirs = files.iter().flat_map(|f| f.rel.ancestors().skip(1));
            let dirs: std::collections::BTreeSet<&Path> = dirs.filter(|d| !d.as_os_str().is_empty()).collect();
            for dir in dirs {
                guard.meet(&of.folder.join(dir), &fold(dir));
            }
            let mut job = Job { seed: of, mode, way, attended, guard, files: Vec::new(), done, left: HashSet::new() };
            for file in files {
                if job.guard.is_free(&file) { job.files.push(file) } else { job.keep(&file, TAKEN) }
            }
            job.run(&stop, &pace)
        };
        let done = tokio::task::spawn_blocking(run).await.context("The work with the files broke off")??;
        drop(clearing);
        if done.files > 0 {
            let text = match way {
                ExtrasWay::Move => format!("Files that are not part of the torrent, moved beside its folder: {}", done.files),
                ExtrasWay::Delete => format!("Files that are not part of the torrent, deleted: {}", done.files),
            };
            tracing::info!("\"{}\": {text}", seed.shown_name());
            self.event(EventKind::CheckDone, Some(&seed), &text);
            self.publish();
        }
        Ok(done)
    }
}

impl Engine {
    /// What lies in the folder of this torrent and is not part of it. Changes nothing. Another look at the same torrent
    /// ends this one, and so does `stop_looking`.
    pub fn extra_files(&self, hash: &str) -> Answer<ExtraFiles> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.look_beside(&hash).await })
    }

    pub fn stop_looking(&self, hash: &str) {
        if let Some(look) = self.shared.beside.looks.lock().get(hash) {
            look.cancel();
        }
    }

    /// `recheck` that is ready when the check is over, with what lies beside the files of the torrent.
    pub fn check_and_look(&self, hash: &str) -> Answer<Option<ExtraFiles>> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.check_and_look(&hash).await })
    }

    /// Moves or deletes what `extra_files` told of. What is not as it was told stays. `mode`: where deleted ones go, as
    /// the person was told; refused when the settings say something else by now. `attended`: somebody is there to answer
    /// a question of Windows.
    pub fn clear_extras(
        &self,
        hash: &str,
        asked: Vec<ExtraLine>,
        way: ExtrasWay,
        mode: RemoveMode,
        attended: bool,
    ) -> Answer<ExtrasDone> {
        let hash = hash.to_owned();
        self.run(|sh| async move { sh.clear_extras(&hash, asked, way, mode, attended).await })
    }
}

#[cfg(test)]
#[path = "extras_in_folder_tests.rs"]
mod tests;
