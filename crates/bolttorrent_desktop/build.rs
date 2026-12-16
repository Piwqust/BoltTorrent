use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn main() {
    icon_table();
    trophy_table();
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=icons/icon.ico");

    let rc_exe = find_rc()
        .expect("Windows SDK rc.exe not found (install Windows SDK or put rc.exe on PATH)");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let icon = manifest_dir.join("icons").join("icon.ico");
    let icon_escaped = icon.to_string_lossy().replace('\\', "/");

    let rc_file = out_dir.join("app.rc");
    let res_file = out_dir.join("app.res");
    fs::write(&rc_file, format!("1 ICON \"{icon_escaped}\"\n")).expect("failed to write app.rc");

    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status()
        .expect("failed to run rc.exe");
    assert!(status.success(), "rc.exe failed with {status}");

    println!("cargo:rustc-link-arg-bin=bolttorrent={}", res_file.display());
}

/// Writes `$OUT_DIR/icon_assets.rs`: `FILES`, every SVG under `assets/icons/` as
/// `(asset path, include_bytes!)`, sorted by path (`src/icons.rs` looks paths up by binary search).
fn icon_table() {
    println!("cargo:rerun-if-changed=assets/icons");
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"));
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let mut files = Vec::new();
    collect_svgs(&manifest_dir.join("assets").join("icons"), "icons", &mut files);
    files.sort();
    let mut code = String::from("/// Every bundled icon: `(asset path, SVG)`, sorted by path.\n");
    code.push_str("pub static FILES: &[(&str, &[u8])] = &[\n");
    for (path, file) in &files {
        code.push_str(&format!(
            "    ({path:?}, include_bytes!({:?})),\n",
            file.to_string_lossy()
        ));
    }
    code.push_str("];\n");
    fs::write(out_dir.join("icon_assets.rs"), code).expect("failed to write icon_assets.rs");
}

/// Writes `$OUT_DIR/trophy_assets.rs`: `TROPHIES`, every `assets/trophies/<key>.tgs` as
/// `(key, include_bytes!)`, sorted by key (`views/achievements/art.rs` looks them up).
fn trophy_table() {
    println!("cargo:rerun-if-changed=assets/trophies");
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR not set"))
        .join("assets")
        .join("trophies");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let mut files: Vec<(String, PathBuf)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            Some((name.strip_suffix(".tgs")?.to_owned(), e.path()))
        })
        .collect();
    files.sort();
    let mut code = String::from("/// Every bundled trophy: `(key, .tgs)`, sorted by key.\n");
    code.push_str("pub static TROPHIES: &[(&str, &[u8])] = &[\n");
    for (key, file) in &files {
        code.push_str(&format!(
            "    ({key:?}, include_bytes!({:?})),\n",
            file.to_string_lossy()
        ));
    }
    code.push_str("];\n");
    fs::write(out_dir.join("trophy_assets.rs"), code).expect("failed to write trophy_assets.rs");
}

fn collect_svgs(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
    let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            collect_svgs(&path, &format!("{prefix}/{name}"), out);
        } else if name.ends_with(".svg") {
            out.push((format!("{prefix}/{name}"), path));
        }
    }
}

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
