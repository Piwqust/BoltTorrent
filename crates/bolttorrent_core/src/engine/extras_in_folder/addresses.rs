//! One folder by two addresses: a share by the name of its computer and by its number, a share inside another one, a
//! share of this very computer. The paths do not tell it, so the drives are asked (`disk::FolderId`), and an address is
//! read as it would be written from the folder of the torrent. Changes nothing on any drive.
//!
//! A computer that is away takes 15 to 20 s to say so, for each path that is asked for. So each drive and share is asked
//! once in a look, all of them side by side, and nothing more is asked of one that is away (`ask_drives`).

use std::{
    sync::{atomic::AtomicU64, mpsc},
    time::Instant,
};

use super::*;
use crate::disk::{FolderId, Same};

/// So long the drives are waited for. One that says nothing until then is away.
const DRIVES_ANSWER_IN: Duration = Duration::from_secs(20);

/// Where a folder is.
#[derive(Clone)]
pub(super) struct Address {
    /// As `fold` gives it, by the address of the torrent's folder when it lies in the same place as that one.
    pub(super) key: String,
    /// It may be the torrent's folder, one in it or around it.
    pub(super) unsure: Option<Unsure>,
    /// It may be that one too, and the drives say no: one of the two is on a drive of this computer, the other on a mount
    /// that may show the same files with numbers of its own (mergerfs, a share of this very computer).
    pub(super) is_mixed: bool,
    /// Where it really is. None: its drive is away.
    real: Option<PathBuf>,
}

/// Why it is not known whether two folders are one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unsure {
    Silent,
    /// Both drives answer, and do not tell.
    Untold,
}

/// Goes on as long as a look does, for who waits for it.
#[derive(Default)]
pub(super) struct Pulse {
    steps: AtomicU64,
    /// What is asked for now.
    at: Mutex<PathBuf>,
}

impl Pulse {
    pub(super) fn asks(&self, folder: &Path) {
        folder.clone_into(&mut self.at.lock());
        self.steps.fetch_add(1, Ordering::Relaxed);
    }

    pub(super) fn steps(&self) -> u64 {
        self.steps.load(Ordering::Relaxed)
    }

    pub(super) fn at(&self) -> PathBuf {
        self.at.lock().clone()
    }
}

fn is_drive_there(root: &Path) -> bool {
    #[cfg(test)]
    if let Some(takes) = tests::away(root) {
        std::thread::sleep(takes);
        return false;
    }
    crate::disk::volume_is_there(root)
}

/// What a drive says of a folder.
#[derive(Clone, Copy)]
enum Answer {
    Is(FolderId),
    Absent,
    Silent,
}

fn ask(folder: &Path) -> Answer {
    match FolderId::at(folder) {
        Ok(id) => Answer::Is(id),
        Err(e) if paths::is_absent(&e) => Answer::Absent,
        Err(_) => Answer::Silent,
    }
}

/// A folder and those above it as far as its address goes, each as it is and as `fold` gives it, the nearest first.
fn up(folder: &Path) -> Vec<(PathBuf, String)> {
    let real = real(folder);
    let all = real.ancestors().map(|p| (p.to_owned(), fold(p)));
    #[cfg(test)]
    if let Some(share) = crate::disk::share_of(&real) {
        return all.take_while(|(p, _)| p.starts_with(&share)).collect();
    }
    all.collect()
}

/// Two such paths of one drive letter or one share: what the drive does not say of them, the paths do.
fn is_one_tree(a: &Path, b: &Path) -> bool {
    use std::path::Component;
    #[cfg(test)]
    if crate::disk::share_of(a) != crate::disk::share_of(b) {
        return false;
    }
    let drive = |path: &Path| match path.components().next() {
        Some(Component::Prefix(drive)) => Some(drive.as_os_str().to_string_lossy().to_lowercase()),
        _ => None,
    };
    drive(a).is_some_and(|a| drive(b) == Some(a))
}

pub(super) struct Addresses {
    /// The folder of the torrent and those above it.
    own: Vec<(PathBuf, String, FolderId)>,
    /// One of those above it did not answer.
    is_blind: bool,
    asked: HashMap<PathBuf, Answer>,
    /// Whether these drives and shares are there.
    drives: HashMap<PathBuf, bool>,
    pulse: Arc<Pulse>,
    found: HashMap<PathBuf, Address>,
    /// Folders of somebody whose address has nothing in common with the torrent's, and those above them, by their
    /// marks: somebody's is what lies in them under this path.
    met: HashMap<(bool, u64), Vec<(FolderId, String)>>,
}

impl Addresses {
    pub(super) fn of(folder: &Path, pulse: Arc<Pulse>) -> anyhow::Result<Self> {
        let (mut own, mut is_blind) = (Vec::new(), false);
        // Where its links lead has to be known, other than of the folders it is compared with.
        paths::real_path(folder)?;
        for (path, key) in up(folder) {
            match ask(&path) {
                Answer::Is(id) => own.push((path, key, id)),
                _ if own.is_empty() => bail!("Could not check {}", folder.display()),
                _ => is_blind = true,
            }
        }
        Ok(Self {
            own,
            is_blind,
            asked: HashMap::new(),
            drives: HashMap::new(),
            pulse,
            found: HashMap::new(),
            met: HashMap::new(),
        })
    }

    /// The folder of the torrent as it really is.
    pub(super) fn home(&self) -> &Path {
        &self.own[0].0
    }

    /// How many folders further down from this one, its own or one above it, its folder is.
    pub(super) fn steps_from(&self, key: &str) -> usize {
        self.own.iter().position(|(_, own, _)| own == key).unwrap_or(0)
    }

    fn ask(&mut self, folder: &Path) -> Answer {
        self.pulse.asks(folder);
        *self.asked.entry(folder.to_owned()).or_insert_with(|| ask(folder))
    }

    /// Between two drives of this computer the paths of Windows say everything: they lead to one place by one address.
    fn is_told_by_path(&self, real: &Path) -> bool {
        cfg!(windows) && !self.own[0].2.is_remote() && !crate::disk::is_on_network(real)
    }

    /// Asks the drives of these folders whether they are there, side by side: all take as long as the slowest one.
    pub(super) fn ask_drives<'a>(&mut self, folders: impl IntoIterator<Item = &'a Path>) {
        let mut roots: HashSet<PathBuf> = folders.into_iter().map(crate::disk::volume_root).collect();
        roots.retain(|root| !self.drives.contains_key(root));
        let (tell, hear) = mpsc::channel();
        let mut asked = 0;
        for root in roots {
            self.pulse.asks(&root);
            let (tell, of) = (tell.clone(), root.clone());
            // Nobody waits for the end of this thread: a dead mount of Linux may hold it for good.
            let ask = move || drop(tell.send((of.clone(), is_drive_there(&of))));
            asked += usize::from(std::thread::Builder::new().name("drive".into()).spawn(ask).is_ok());
            self.drives.insert(root, false);
        }
        let until = Instant::now() + DRIVES_ANSWER_IN;
        for _ in 0..asked {
            let Ok((root, is_there)) = hear.recv_timeout(until.saturating_duration_since(Instant::now())) else { break };
            self.drives.insert(root, is_there);
        }
    }

    pub(super) fn find(&mut self, folder: &Path) -> Address {
        self.pulse.asks(folder);
        if let Some(address) = self.found.get(folder) {
            return address.clone();
        }
        let address = self.look(folder);
        self.found.insert(folder.to_owned(), address.clone());
        address
    }

    fn look(&mut self, folder: &Path) -> Address {
        let is_ours_remote = self.own[0].2.is_remote();
        self.ask_drives([folder]);
        if !self.drives[&crate::disk::volume_root(folder)] {
            // Compared as it is written.
            let written = paths::listed_key(folder).unwrap_or_else(|_| folder.to_owned());
            let may_be_ours = is_ours_remote && !is_one_tree(&written, self.home());
            let unsure = (may_be_ours && (cfg!(unix) || crate::disk::is_on_network(folder))).then_some(Unsure::Silent);
            // The drive under a mount that is away has its files all the same.
            return Address { key: fold(&written), unsure, is_mixed: cfg!(unix) && !is_ours_remote, real: None };
        }
        let up = up(folder);
        let (real, key) = up[0].clone();
        let at = |key, unsure, is_mixed| Address { key, unsure, is_mixed, real: Some(real.clone()) };
        if self.is_told_by_path(&real) {
            return at(key, None, false);
        }
        let (mut unsure, mut answers, mut met) = (self.is_blind.then_some(Unsure::Silent), false, Vec::new());
        // As the nearest folder that is there is.
        let mut is_remote = None;
        for (path, path_key) in &up {
            // From here up the two addresses are one.
            if let Some((.., own_id)) = self.own.iter().find(|(_, own, _)| own == path_key) {
                is_remote.get_or_insert(own_id.is_remote());
                answers = true;
                break;
            }
            let id = match self.ask(path) {
                Answer::Is(id) => id,
                Answer::Absent => continue,
                Answer::Silent => {
                    is_remote.get_or_insert_with(|| crate::disk::is_on_network(path));
                    unsure = Some(Unsure::Silent);
                    continue;
                }
            };
            is_remote.get_or_insert(id.is_remote());
            answers = true;
            let under = key[path_key.len()..].trim_start_matches('/').to_owned();
            for (_, own, own_id) in &self.own {
                match own_id.compare(&id) {
                    Same::Yes => return at(under_of(own, &under), None, false),
                    Same::Unknown => unsure = Some(Unsure::Untold),
                    Same::No => {}
                }
            }
            met.push((id, under));
        }
        for (id, under) in met {
            self.meets(id, &under);
        }
        let is_remote = is_remote.unwrap_or_else(|| crate::disk::is_on_network(&real));
        if !answers {
            unsure = Some(Unsure::Silent);
        }
        // A folder of this computer is known by its number, whatever the folders above it say.
        let may_be_ours = is_ours_remote && is_remote && !is_one_tree(&real, self.home());
        at(key, unsure.filter(|_| may_be_ours), cfg!(unix) && is_ours_remote != is_remote)
    }

    fn meets(&mut self, id: FolderId, under: &str) {
        for mark in id.marks() {
            let all = self.met.entry(mark).or_default();
            if !all.iter().any(|(known, path)| path == under && matches!(known.compare(&id), Same::Yes)) {
                all.push((id, under.to_owned()));
            }
        }
    }

    /// A folder whose address begins above that of the torrent's (a share inside that one): the folders of `files`, paths
    /// in it, that are those above the torrent's. Each with the key of that one.
    pub(super) fn above_in(&mut self, folder: &Path, files: &[PathBuf]) -> Vec<(PathBuf, String)> {
        let Some(real) = self.find(folder).real else { return Vec::new() };
        if self.is_told_by_path(&real) || is_one_tree(&real, &self.own[0].0) {
            return Vec::new();
        }
        let root = self.own[0].1.clone();
        // Where nothing is known of the folder above it, as of one that is a share itself, the torrent's own is looked for.
        let is_bare = self.is_blind || self.own.len() == 1;
        let way = |key: &str| match root[key.len()..].trim_start_matches('/') {
            "" => "/".to_owned(),
            way => format!("/{way}/"),
        };
        let above: Vec<(String, String, FolderId)> = (self.own.iter().skip(usize::from(!is_bare)))
            .map(|(_, key, id)| (way(key), key.clone(), *id))
            .collect();
        let dirs: HashSet<&Path> = files.iter().filter_map(|f| f.parent()).collect();
        let mut looked = HashSet::new();
        let mut out = Vec::new();
        for of_files in dirs {
            for dir in of_files.ancestors().filter(|d| !d.as_os_str().is_empty()) {
                let Ok(rest) = of_files.strip_prefix(dir) else { continue };
                let rest = format!("/{}/", fold(rest));
                let fits: Vec<_> = above.iter().filter(|(way, ..)| rest.starts_with(way.as_str())).collect();
                if fits.is_empty() || !looked.insert(dir.to_owned()) {
                    continue;
                }
                if let Answer::Is(id) = self.ask(&real.join(dir)) {
                    let same = fits.into_iter().filter(|(.., own)| !matches!(own.compare(&id), Same::No));
                    out.extend(same.map(|(_, key, _)| (dir.to_owned(), key.clone())));
                }
            }
        }
        out
    }

    /// What is somebody's in this folder inside the torrent's, as paths in it; an empty one is all of it.
    pub(super) fn met_at(&self, folder: &Path) -> Vec<String> {
        if self.met.is_empty() {
            return Vec::new();
        }
        let id = match ask(folder) {
            Answer::Is(id) => id,
            Answer::Absent => return Vec::new(),
            Answer::Silent => return vec![String::new()],
        };
        let all = id.marks().filter_map(|mark| self.met.get(&mark)).flatten();
        all.filter(|(known, _)| !matches!(known.compare(&id), Same::No)).map(|(_, under)| under.clone()).collect()
    }

    /// Somebody has this folder, or one in it, by another address.
    pub(super) fn is_somebodys(&self, folder: &Path) -> bool {
        let Answer::Is(id) = ask(folder) else { return false };
        self.asked.values().any(|known| matches!(known, Answer::Is(known) if !matches!(known.compare(&id), Same::No)))
    }
}

/// `under` in `folder`, both as `fold` gives them.
fn under_of(folder: &str, under: &str) -> String {
    if under.is_empty() { folder.to_owned() } else { joined(folder, under) }
}
