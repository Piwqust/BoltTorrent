//! Whether two paths lead to one file or one folder. The paths alone do not say it: a letter in
//! another case, a link, a junction, a drive letter for a folder or for a share are all other names
//! of the same place. What is copied from one to the other and then deleted would be gone.

use super::*;

/// How a drive tells its files and folders apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileId {
    pub(crate) volume: u64,
    pub(crate) id: u64,
    /// False on FAT, exFAT and network drives, where the number can change when the file is renamed
    /// or the drive is connected again.
    pub(crate) lasting: bool,
}

impl FileId {
    pub(crate) fn of(file: &File) -> std::io::Result<Self> {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::Storage::FileSystem::{
                BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
                GetVolumeInformationByHandleW,
            };
            /// winnt.h: the numbers of files are lasting enough to open files by them.
            const FILE_SUPPORTS_OPEN_BY_FILE_ID: u32 = 0x0100_0000;
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            // SAFETY: the File owns the live handle and info is writable throughout the call.
            if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let mut flags = 0;
            // SAFETY: the handle is live, `flags` is writable, the rest is not asked for.
            let known = unsafe {
                GetVolumeInformationByHandleW(
                    file.as_raw_handle(),
                    std::ptr::null_mut(),
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut flags,
                    std::ptr::null_mut(),
                    0,
                )
            } != 0;
            Ok(Self {
                volume: u64::from(info.dwVolumeSerialNumber),
                id: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
                lasting: known && flags & FILE_SUPPORTS_OPEN_BY_FILE_ID != 0,
            })
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let meta = file.metadata()?;
            Ok(Self { volume: meta.dev(), id: meta.ino(), lasting: true })
        }
    }

    /// Of what the path leads to, a file or a folder.
    fn at(path: &Path) -> std::io::Result<Self> {
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
            // Without this flag a folder cannot be opened. Nothing of it is read.
            options.access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS);
        }
        Self::of(&options.open(path)?)
    }

    fn is(&self, other: &Self) -> bool {
        self.id != 0 && self.volume == other.volume && self.id == other.id
    }
}

/// How a folder is told from others that may be the same one by another address.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FolderId {
    volume: u64,
    id: u64,
    /// On another computer, or on this one by way of the network.
    remote: bool,
    /// The number is the one the other computer gives the folder, whatever the address.
    sure: bool,
    /// When it was made, as the drive has it.
    made: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Same {
    Yes,
    No,
    /// The drives do not tell.
    Unknown,
}

impl FolderId {
    /// Of the folder this path leads to. Nothing of it is read.
    pub(crate) fn at(folder: &Path) -> std::io::Result<Self> {
        let id = Self::ask(folder)?;
        #[cfg(test)]
        let id = id.as_told(folder)?;
        Ok(id)
    }

    #[cfg(windows)]
    fn ask(folder: &Path) -> std::io::Result<Self> {
        use std::os::windows::{fs::OpenOptionsExt as _, io::AsRawHandle as _};
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_REMOTE_PROTOCOL_INFO, FileRemoteProtocolInfo,
            GetFileInformationByHandle, GetFileInformationByHandleEx,
        };
        /// wnnc.h: a Windows share (SMB).
        const WNNC_NET_SMB: u32 = 0x0002_0000;
        let ask = || -> std::io::Result<(BY_HANDLE_FILE_INFORMATION, Option<FILE_REMOTE_PROTOCOL_INFO>)> {
            let file = std::fs::OpenOptions::new()
                .access_mode(0)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
                .open(folder)?;
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            // SAFETY: the File owns the live handle and info is writable throughout the call.
            if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
            let mut share = FILE_REMOTE_PROTOCOL_INFO::default();
            // SAFETY: as above, and the size is that of `share`. Answered only for a share.
            let on_a_share = unsafe {
                GetFileInformationByHandleEx(
                    file.as_raw_handle(),
                    FileRemoteProtocolInfo,
                    (&raw mut share).cast(),
                    size_of::<FILE_REMOTE_PROTOCOL_INFO>() as u32,
                )
            } != 0;
            Ok((info, on_a_share.then_some(share)))
        };
        let number = |info: &BY_HANDLE_FILE_INFORMATION| {
            (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow)
        };
        let (info, share) = ask()?;
        let (id, remote) = (number(&info), share.is_some() || is_on_network(folder));
        // SMB 1 and other kinds of shares may make the numbers up, some anew each time.
        let is_told = share.is_some_and(|s| s.Protocol == WNNC_NET_SMB && s.ProtocolMajorVersion >= 2);
        let sure = id != 0 && (!remote || is_told && number(&ask()?.0) == id);
        let made = info.ftCreationTime;
        Ok(Self {
            volume: u64::from(info.dwVolumeSerialNumber),
            id,
            remote,
            sure,
            made: (u64::from(made.dwHighDateTime) << 32) | u64::from(made.dwLowDateTime),
        })
    }

    /// A share that is mounted twice may have other numbers each time.
    #[cfg(unix)]
    fn ask(folder: &Path) -> std::io::Result<Self> {
        use std::os::unix::fs::MetadataExt as _;
        let meta = std::fs::metadata(folder)?;
        Ok(Self { volume: meta.dev(), id: meta.ino(), remote: is_on_network(folder), sure: false, made: 0 })
    }

    /// What to look it up by among many: two folders that may be one have a mark in common.
    pub(crate) fn marks(&self) -> impl Iterator<Item = (bool, u64)> + use<> {
        std::iter::once((false, self.id)).chain((self.made != 0).then_some((true, self.made)))
    }

    pub(crate) fn is_remote(&self) -> bool {
        self.remote
    }

    pub(crate) fn compare(&self, other: &Self) -> Same {
        let (one_volume, one_id) = (self.volume == other.volume, self.id != 0 && self.id == other.id);
        if one_volume && one_id {
            return Same::Yes;
        }
        // One mounted drive of Linux and macOS numbers its folders once.
        if !(self.remote && other.remote) || cfg!(unix) && one_volume {
            return Same::No;
        }
        if !(self.sure && other.sure) {
            return Same::Unknown;
        }
        // A server may call one drive by another number in each share, and its folders too, as Samba does. Only when they
        // were made is the same in all of them.
        if one_volume || self.made != other.made { Same::No } else { Same::Unknown }
    }
}

/// The path leads to another computer, as far as the system tells.
#[cfg(windows)]
pub(crate) fn is_on_network(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    #[cfg(test)]
    if share_of(path).is_some() {
        return true;
    }
    matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..)))
}

/// The path leads to another computer, as far as the system tells.
#[cfg(unix)]
pub(crate) fn is_on_network(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt as _;
    #[cfg(test)]
    if share_of(path).is_some() {
        return true;
    }
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else { return false };
    // SAFETY: all zeros is a valid statfs, the path ends with a 0.
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: as above.
    if unsafe { libc::statfs(path.as_ptr(), &raw mut s) } != 0 {
        return false;
    }
    #[cfg(target_os = "macos")]
    return s.f_flags & libc::MNT_LOCAL as u32 == 0;
    /// statfs(2): NFS, SMB, CIFS, SMB 2, FUSE (sshfs, rclone), 9p, Ceph, AFS.
    #[cfg(target_os = "linux")]
    const KINDS: [u32; 8] =
        [0x6969, 0x517B, 0xFF53_4D42, 0xFE53_4D42, 0x6573_5546, 0x0102_1997, 0x00C3_6400, 0x5346_414F];
    #[cfg(target_os = "linux")]
    return KINDS.contains(&(s.f_type as u32));
}

/// Folders that are shares for a test: where they really lie is not known from their path.
#[cfg(test)]
pub(crate) static SHARES: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

#[cfg(test)]
pub(crate) fn share_of(path: &Path) -> Option<PathBuf> {
    SHARES.lock().iter().find(|share| path.starts_with(share)).cloned()
}

/// Folders a drive speaks of in its own way in a test: it gives all in them other numbers, moved on by this, or (None) does
/// not let this one be asked.
#[cfg(test)]
pub(crate) static TELLS: Mutex<Vec<(PathBuf, Option<u64>)>> = Mutex::new(Vec::new());

#[cfg(test)]
impl FolderId {
    fn as_told(mut self, folder: &Path) -> std::io::Result<Self> {
        for (at, by) in TELLS.lock().iter() {
            match by {
                Some(by) if folder.starts_with(at) => {
                    (self.volume, self.id, self.sure) = (self.volume + by, self.id + (by << 50), cfg!(windows));
                }
                None if folder == at => return Err(std::io::ErrorKind::PermissionDenied.into()),
                _ => {}
            }
        }
        Ok(self)
    }
}

/// Both paths lead to one file, two hard links to it included. False as well when one of them leads to
/// none.
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    matches!((FileId::at(a), FileId::at(b)), (Ok(a), Ok(b)) if a.is(&b))
}

/// Both paths lead to one folder. A drive that gives no lasting numbers is asked another way: what is
/// made in the one is seen in the other. An error: it cannot be told.
pub(crate) fn same_folder(a: &Path, b: &Path) -> std::io::Result<bool> {
    if a == b {
        return Ok(true);
    }
    let of = |path: &Path| match FileId::at(path) {
        Ok(id) => Ok(Some(id)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    };
    let (Some(first), Some(second)) = (of(a)?, of(b)?) else {
        return Ok(false);
    };
    if first.is(&second) {
        return Ok(true);
    }
    if first.lasting && second.lasting && first.volume == second.volume {
        return Ok(false);
    }
    let probe = tempfile::Builder::new().prefix(".bolttorrent-").tempfile_in(b)?;
    let name = probe.path().file_name().unwrap_or_default();
    Ok(std::fs::symlink_metadata(a.join(name)).is_ok())
}

/// The new file `made` takes the name `to`, in the place of what is there. Never over `from`, which it
/// was made of, whatever the two paths say.
pub(crate) fn put_in_place(made: &Path, to: &Path, from: &Path) -> anyhow::Result<()> {
    let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    // `made` lies beside `to`. Seen beside `from` too, the folders are one.
    let is_beside = std::fs::symlink_metadata(from.with_file_name(made.file_name().unwrap_or_default())).is_ok();
    ensure!(
        !same_file(from, to) && !(is_beside && name(from) == name(to)),
        "{} and {} are one file",
        from.display(),
        to.display()
    );
    std::fs::rename(made, to)?;
    Ok(())
}

/// For tests: another name for the folder `to`, a junction (Windows asks no rights for one) or a link.
#[cfg(test)]
pub(crate) fn link_folder(at: &Path, to: &Path) {
    #[cfg(windows)]
    {
        let mut make = std::process::Command::new("cmd");
        let done = make.args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap();
        assert!(done.status.success(), "{done:?}");
    }
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a server says of its folders, by one share and by another.
    #[test]
    fn two_shares_of_one_server() {
        let id = |volume, id, made| FolderId { volume, id, remote: true, sure: true, made };
        let of = |a: FolderId, b: FolderId| {
            assert_eq!(a.compare(&b), b.compare(&a));
            a.compare(&b)
        };
        let here = FolderId { remote: false, ..id(1, 7, 3) };
        assert_eq!(of(id(1, 7, 3), id(1, 7, 3)), Same::Yes);
        assert_eq!(of(here, id(1, 7, 3)), Same::Yes);
        assert_eq!(of(here, id(2, 7, 3)), Same::No);
        assert_eq!(of(id(1, 7, 3), id(1, 8, 3)), Same::No);
        // It calls the drive of each share by another number.
        assert_eq!(of(id(1, 7, 3), id(2, 7, 3)), Same::Unknown);
        // No numbers, or ones that may be made up.
        assert_eq!(of(id(1, 0, 3), FolderId { sure: false, ..id(2, 0, 3) }), Same::Unknown);
        assert_eq!(of(id(1, 7, 3), FolderId { sure: false, ..id(2, 8, 3) }), Same::Unknown);
        #[cfg(windows)]
        {
            // Samba numbers one folder anew for a share that begins on another of its drives.
            assert_eq!(of(id(1, 7, 3), id(2, 8, 3)), Same::Unknown);
            assert_eq!(of(id(1, 7, 3), id(2, 8, 4)), Same::No);
            assert_eq!(of(id(1, 7, 3), id(2, 7, 4)), Same::No, "the first folder of each of two drives");
        }
    }

    #[test]
    fn one_place_by_two_names() {
        let dir = tempfile::tempdir().unwrap();
        let (one, other) = (dir.path().join("Parts"), dir.path().join("Other"));
        for folder in [&one, &other] {
            std::fs::create_dir(folder).unwrap();
            std::fs::write(folder.join("1.part"), b"ends").unwrap();
        }
        let linked = dir.path().join("Linked");
        link_folder(&linked, &one);
        let mut names = vec![linked, one.join("..").join("Parts")];
        if cfg!(any(windows, target_os = "macos")) {
            names.push(dir.path().join("PARTS"));
        }
        for name in names {
            assert!(same_folder(&one, &name).unwrap(), "{}", name.display());
            assert!(!same_folder(&other, &name).unwrap(), "{}", name.display());
            let (from, to) = (one.join("1.part"), name.join("1.part"));
            assert!(same_file(&from, &to));
            let made = name.join("1.part.new");
            std::fs::write(&made, b"new").unwrap();
            assert!(put_in_place(&made, &to, &from).is_err());
            assert_eq!(std::fs::read(&from).unwrap(), b"ends");
            put_in_place(&made, &to, &other.join("1.part")).unwrap();
            assert_eq!(std::fs::read(&from).unwrap(), b"new");
            std::fs::write(&from, b"ends").unwrap();
        }
        assert!(!same_folder(&one, &dir.path().join("none")).unwrap());
        assert!(!same_file(&one.join("1.part"), &one.join("none")));
        // The answer of a drive without numbers leaves nothing behind.
        assert_eq!(std::fs::read_dir(&one).unwrap().count(), 1);
    }
}
