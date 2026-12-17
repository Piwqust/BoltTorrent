//! What can go wrong, in words for the window and as exit codes for `--quiet`.

use std::{io, path::PathBuf};

use crate::i18n::{L, size};

#[derive(Debug)]
pub enum SetupError {
    /// BoltTorrent is still running from the install folder and did not quit when asked.
    AppRunning { names: Vec<String> },
    /// Another setup is at work on the same install.
    Busy,
    /// The folder picked for a first install holds files of something else.
    Foreign { dir: PathBuf },
    /// Another program holds a file the setup has to replace or delete.
    Locked { path: PathBuf },
    /// Not enough free space for the files.
    NoSpace { need: u64, free: u64, dir: PathBuf },
    /// Windows refused access (a folder that needs administrator rights, a read-only file).
    Access { path: PathBuf },
    /// Any other file error: a full disk while writing, a broken drive.
    Disk { path: PathBuf, source: io::Error },
    /// A newer BoltTorrent is installed; installing this one would go back.
    Newer { installed: String, ours: String },
    /// The files inside this setup are damaged (a broken download).
    Damaged { reason: String },
    /// This setup carries no files (a bare build of the setup without its payload).
    NoPayload,
    /// Repair, change or uninstall with nothing installed.
    NotInstalled,
    Registry { what: String, source: io::Error },
    Shortcut { path: PathBuf, source: io::Error },
    Cancelled,
    Other(String),
}

/// `--quiet` exit codes.
pub mod code {
    pub const OK: i32 = 0;
    pub const FAILED: i32 = 1;
    pub const USAGE: i32 = 2;
    pub const APP_RUNNING: i32 = 3;
    pub const NEWER_INSTALLED: i32 = 4;
    pub const DAMAGED: i32 = 5;
    pub const DISK: i32 = 6;
    pub const NOT_INSTALLED: i32 = 7;
    pub const LOCKED: i32 = 8;
    pub const BUSY: i32 = 9;
    pub const CANCELLED: i32 = 10;
}

impl SetupError {
    /// A file error, sorted by what Windows said.
    pub fn io(path: impl Into<PathBuf>, e: io::Error) -> Self {
        let path = path.into();
        match e.raw_os_error() {
            // ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION, ERROR_USER_MAPPED_FILE
            Some(32 | 33 | 1224) => SetupError::Locked { path },
            // ERROR_ACCESS_DENIED: also what a running exe gives to a delete
            Some(5) => SetupError::Access { path },
            // ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL
            Some(112 | 39) => SetupError::NoSpace {
                need: 0,
                free: 0,
                dir: path,
            },
            _ => SetupError::Disk { path, source: e },
        }
    }

    pub fn exit_code(&self) -> i32 {
        match self {
            SetupError::AppRunning { .. } => code::APP_RUNNING,
            SetupError::Busy => code::BUSY,
            SetupError::Locked { .. } => code::LOCKED,
            SetupError::NoSpace { .. }
            | SetupError::Access { .. }
            | SetupError::Foreign { .. }
            | SetupError::Disk { .. } => code::DISK,
            SetupError::Newer { .. } => code::NEWER_INSTALLED,
            SetupError::Damaged { .. } | SetupError::NoPayload => code::DAMAGED,
            SetupError::NotInstalled => code::NOT_INSTALLED,
            SetupError::Cancelled => code::CANCELLED,
            SetupError::Registry { .. } | SetupError::Shortcut { .. } | SetupError::Other(_) => {
                code::FAILED
            }
        }
    }

    /// A short heading.
    pub fn title(&self) -> &'static str {
        match self {
            SetupError::AppRunning { .. } => L("BoltTorrent is still open", "BoltTorrent ещё открыт"),
            SetupError::Busy => L(
                "Another BoltTorrent setup is running",
                "Уже работает другая установка BoltTorrent",
            ),
            SetupError::Foreign { .. } => {
                L("This folder has other files", "В\u{a0}этой папке чужие файлы")
            }
            SetupError::Locked { .. } => L("A file is in use", "Файл занят"),
            SetupError::NoSpace { .. } => L("Not enough disk space", "Мало места на диске"),
            SetupError::Access { .. } => L("No access to the folder", "Нет доступа к папке"),
            SetupError::Disk { .. } => L("Could not write the files", "Не удалось записать файлы"),
            SetupError::Newer { .. } => L(
                "A newer BoltTorrent is installed",
                "Уже установлена более новая версия",
            ),
            SetupError::Damaged { .. } | SetupError::NoPayload => {
                L("This setup file is damaged", "Файл установки повреждён")
            }
            SetupError::NotInstalled => L("BoltTorrent is not installed", "BoltTorrent не установлен"),
            SetupError::Registry { .. } => L(
                "Could not change Windows settings",
                "Не удалось изменить настройки Windows",
            ),
            SetupError::Shortcut { .. } => {
                L("Could not make the shortcut", "Не удалось создать ярлык")
            }
            SetupError::Cancelled => L("Cancelled", "Отменено"),
            SetupError::Other(_) => L("Something went wrong", "Что-то пошло не так"),
        }
    }

    /// What happened and what to do, in a sentence or two.
    pub fn message(&self) -> String {
        match self {
            SetupError::AppRunning { names } => format!(
                "{} {} {}.",
                L(
                    "BoltTorrent did not close when asked. It may be finishing a file move: wait a little and try again. Closing it by force cuts the move short.",
                    "BoltTorrent не закрылся по просьбе. Возможно, он заканчивает перенос файлов: подождите и\u{a0}повторите. Если закрыть принудительно, перенос прервётся.",
                ),
                L("Still open:", "Открыт:"),
                names.join(", ")
            ),
            SetupError::Busy => L(
                "Wait until it has finished and try again.",
                "Подождите, пока она закончит, и\u{a0}повторите.",
            )
            .to_owned(),
            SetupError::Foreign { dir } => format!(
                "{} {}",
                L(
                    "BoltTorrent would replace some of the files there. Pick another folder instead of",
                    "BoltTorrent заменил\u{a0}бы часть файлов в\u{a0}ней. Выберите другую папку вместо",
                ),
                dir.display()
            ),
            SetupError::Locked { path } => format!(
                "{} {}",
                L(
                    "Another program holds this file; close it and try again:",
                    "Этот файл держит другая программа; закройте её и повторите:",
                ),
                path.display()
            ),
            SetupError::NoSpace { need, free, dir } if *need > 0 => format!(
                "{} {} ({} {}, {} {}).",
                L("Free up space on the disk of", "Освободите место на диске с папкой"),
                dir.display(),
                L("needed", "нужно"),
                size(*need),
                L("free", "свободно"),
                size(*free),
            ),
            SetupError::NoSpace { dir, .. } => format!(
                "{} {}",
                L(
                    "The disk filled up while writing. Free up space and try again:",
                    "Диск заполнился во время записи. Освободите место и повторите:",
                ),
                dir.display()
            ),
            SetupError::Access { path } => format!(
                "{} {}",
                L(
                    "Windows did not let the setup write here. Pick a folder of your own, not one that needs administrator rights:",
                    "Windows не дала записать сюда. Выберите свою папку, а не ту, что требует прав администратора:",
                ),
                path.display()
            ),
            SetupError::Disk { path, source } => {
                format!("{}: {source}", path.display())
            }
            SetupError::Newer { installed, ours } => format!(
                "{} {installed}. {} {ours}. {}",
                L("Installed:", "Установлена:"),
                L("This setup carries", "В этом файле"),
                L(
                    "Installing it would replace the newer one with an older one.",
                    "Установка заменит новую версию старой.",
                ),
            ),
            SetupError::Damaged { reason } => format!(
                "{} ({reason})",
                L(
                    "Download the setup again: the files inside it do not match their checksum, so nothing was installed.",
                    "Скачайте установщик заново: файлы внутри не сходятся с контрольной суммой, поэтому ничего не установлено.",
                ),
            ),
            SetupError::NoPayload => L(
                "This copy of the setup carries no BoltTorrent files. Use bolttorrent-setup.exe from the release.",
                "В этой копии установщика нет файлов BoltTorrent. Возьмите bolttorrent-setup.exe из выпуска.",
            )
            .to_owned(),
            SetupError::NotInstalled => L(
                "There is nothing to repair, change or remove.",
                "Нечего исправлять, менять или удалять.",
            )
            .to_owned(),
            SetupError::Registry { what, source } => format!("{what}: {source}"),
            SetupError::Shortcut { path, source } => format!("{}: {source}", path.display()),
            SetupError::Cancelled => String::new(),
            SetupError::Other(text) => text.clone(),
        }
    }
}

impl std::fmt::Display for SetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let m = self.message();
        if m.is_empty() {
            write!(f, "{}", self.title())
        } else {
            write!(f, "{}: {m}", self.title())
        }
    }
}

impl std::error::Error for SetupError {}
