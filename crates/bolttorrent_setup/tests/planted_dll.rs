//! The setup is started from the Downloads folder, where a web page can put a DLL beside it. One
//! named like a DLL of Windows must not be loaded: the genuine setup would run it.
#![cfg(windows)]

use std::{
    os::windows::process::CommandExt as _,
    path::{Path, PathBuf},
    process::Command,
};

/// What the setup imports and Windows does not always take from System32 by itself.
const IMPORTED: [&str; 9] = [
    "dwmapi.dll",
    "dxgi.dll",
    "d3d11.dll",
    "dcomp.dll",
    "dwrite.dll",
    "winmm.dll",
    "userenv.dll",
    "icuuc.dll",
    "uiautomationcore.dll",
];

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn help(exe: &Path) -> Option<i32> {
    Command::new(exe)
        .arg("--help")
        .current_dir(exe.parent().unwrap())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap()
        .status
        .code()
}

#[test]
fn dlls_beside_the_setup_are_not_loaded() {
    // A program whose DLL has not what it needs gets a message box from Windows, unless its parent
    // asked for none.
    unsafe {
        use windows_sys::Win32::System::Diagnostics::Debug::{
            SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
        };
        SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    }
    let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let exe = dir.path().join("bolttorrent-setup.exe");
    let built = env!("CARGO_BIN_EXE_bolttorrent-setup");
    if std::fs::hard_link(built, &exe).is_err() {
        std::fs::copy(built, &exe).unwrap();
    }
    assert_eq!(help(&exe), Some(0), "alone in its folder");
    // version.dll has nothing of what the others are asked for: loaded in their place it ends the
    // program before it starts
    let other = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32\\version.dll");
    for name in IMPORTED {
        let planted = dir.path().join(name);
        std::fs::copy(&other, &planted).unwrap();
        assert_eq!(help(&exe), Some(0), "{name} beside the setup was loaded");
        std::fs::remove_file(&planted).unwrap();
    }
}
