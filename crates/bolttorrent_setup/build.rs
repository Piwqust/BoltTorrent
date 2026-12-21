//! The setup exe's resources: the app's icon and version information for Explorer's Properties;
//! where Windows may look for its DLLs; and the linker's manifest set to `asInvoker` (Windows never asks for administrator rights, even
//! though the name says "setup"). DPI awareness is GPUI's own, as in the app.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let icon = manifest_dir.join("../bolttorrent_desktop/icons/icon.ico");
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed=build.rs");

    let rc_exe = find_rc()
        .expect("Windows SDK rc.exe not found (install Windows SDK or put rc.exe on PATH)");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let esc = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let mut parts: Vec<u32> = version
        .split(['.', '-', '+'])
        .take(3)
        .map(|n| n.parse().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    let commas = parts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let rc = format!(
        r#"1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {commas}
PRODUCTVERSION {commas}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "BoltTorrent"
      VALUE "FileDescription", "BoltTorrent Setup"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "bolttorrent-setup"
      VALUE "LegalCopyright", "GPL-3.0-or-later"
      VALUE "OriginalFilename", "bolttorrent-setup.exe"
      VALUE "ProductName", "BoltTorrent"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
        icon = esc(&icon),
    );
    let rc_file = out_dir.join("setup.rc");
    let res_file = out_dir.join("setup.res");
    fs::write(&rc_file, rc).expect("failed to write setup.rc");
    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .expect("failed to run rc.exe");
    assert!(status.success(), "rc.exe failed with {status}");
    // only the installer carries them; the packer is a build tool
    println!("cargo:rustc-link-arg-bin=bolttorrent-setup={}", res_file.display());
    // The DLLs it is linked with come from System32 only (LOAD_LIBRARY_SEARCH_SYSTEM32), never from
    // the Downloads folder it is started in (tests/planted_dll.rs). What is loaded later: `main`.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=bolttorrent-setup=/DEPENDENTLOADFLAG:0x800");
    }
    // no manifest of our own: the linker embeds one that already says asInvoker (a second one
    // would clash with it: CVT1100)
}

/// As crates/bolttorrent_desktop/build.rs finds it.
fn find_rc() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut versions: Vec<PathBuf> = fs::read_dir(kits)
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for ver in versions.into_iter().rev() {
        for arch in ["x64", "arm64", "x86"] {
            let candidate = ver.join(arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
