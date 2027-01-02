//! One folder by two addresses: a share by the name of its computer and by its number, a share inside another one, a
//! share of this very computer. The paths do not tell it, so the drives are asked (`disk::FolderId`), and an address is
//! read as it would be written from the folder of the torrent. Changes nothing on any drive.

use super::*;
use crate::disk::{FolderId, Same};

/// Where a folder is.
#[derive(Clone)]
pub(super) struct Address {
    /// As `fold` gives it, by the address of the torrent's folder when it lies in the same place as that one.
    pub(super) key: String,
    /// It may be the torrent's folder, one in it or around it: its drive does not tell, or does not answer.
    pub(super) unknown: bool,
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
    /// Whether these drives and shares answer: one that is away may take long to say so.
    drives: HashMap<PathBuf, bool>,
    found: HashMap<PathBuf, Address>,
    /// Folders of somebody whose address has nothing in common with the torrent's, and those above them, by their
    /// number: somebody's is what lies in them under this path.
    met: HashMap<u64, Vec<(FolderId, String)>>,
}

impl Addresses {
    pub(super) fn of(folder: &Path) -> anyhow::Result<Self> {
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
        *self.asked.entry(folder.to_owned()).or_insert_with(|| ask(folder))
    }

    /// Between two drives of this computer the paths of Windows say everything: they lead to one place by one address.
    fn is_told_by_path(&self, real: &Path) -> bool {
        cfg!(windows) && !self.own[0].2.is_remote() && !crate::disk::is_on_network(real)
    }

    pub(super) fn find(&mut self, folder: &Path) -> Address {
        if let Some(address) = self.found.get(folder) {
            return address.clone();
        }
        let address = self.look(folder);
        self.found.insert(folder.to_owned(), address.clone());
        address
    }

    fn look(&mut self, folder: &Path) -> Address {
        let up = up(folder);
        let (real, key) = up[0].clone();
        if self.is_told_by_path(&real) {
            return Address { key, unknown: false };
        }
        let one_tree = is_one_tree(&real, &self.own[0].0);
        let drive = crate::disk::volume_root(folder);
        let is_there = *self.drives.entry(drive).or_insert_with_key(|drive| crate::disk::volume_is_there(drive));
        let may_hide = self.own[0].2.is_remote() && !one_tree;
        if !is_there {
            return Address { key, unknown: may_hide };
        }
        let (mut unknown, mut answers, mut met) = (self.is_blind, false, Vec::new());
        for (path, path_key) in &up {
            // From here up the two addresses are one.
            if self.own.iter().any(|(_, own, _)| own == path_key) {
                answers = true;
                break;
            }
            let id = match self.ask(path) {
                Answer::Is(id) => id,
                Answer::Absent => continue,
                Answer::Silent => {
                    unknown = true;
                    continue;
                }
            };
            answers = true;
            let under = key[path_key.len()..].trim_start_matches('/').to_owned();
            for (_, own, own_id) in &self.own {
                match own_id.compare(&id) {
                    Same::Yes => return Address { key: under_of(own, &under), unknown: false },
                    Same::Unknown => unknown = true,
                    Same::No => {}
                }
            }
            met.push((id, under));
        }
        for (id, under) in met {
            self.meets(id, under);
        }
        Address { key, unknown: (unknown || !answers) && may_hide }
    }

    fn meets(&mut self, id: FolderId, under: String) {
        let all = self.met.entry(id.number()).or_default();
        if !all.iter().any(|(known, path)| *path == under && matches!(known.compare(&id), Same::Yes)) {
            all.push((id, under));
        }
    }

    /// A folder whose address begins above that of the torrent's (a share inside that one): the folders of `files`, paths
    /// in it, that are those above the torrent's. Each with the key of that one.
    pub(super) fn above_in(&mut self, folder: &Path, files: &[PathBuf]) -> Vec<(PathBuf, String)> {
        let real = up(folder).swap_remove(0).0;
        if self.is_told_by_path(&real) || is_one_tree(&real, &self.own[0].0) {
            return Vec::new();
        }
        let root = self.own[0].1.clone();
        let above: Vec<(String, String, FolderId)> = (self.own.iter().skip(1))
            .map(|(_, key, id)| (format!("/{}/", root[key.len()..].trim_start_matches('/')), key.clone(), *id))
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
        let all = self.met.get(&id.number()).into_iter().flatten();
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
