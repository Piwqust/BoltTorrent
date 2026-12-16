//! bolttorrent-pack: appends the app's exes to a built bolttorrent-setup.exe (tools\make-setup.ps1).
//!
//!   bolttorrent-pack --setup <bolttorrent-setup.exe> --out <dist\bolttorrent-setup.exe>
//!                 --version 2.0.0+<commit> [--built <unix seconds>] [--level 19] <file>...
//!
//! Each file goes in under its own name. The result is checked after it is written.

use std::path::PathBuf;

fn main() {
    if let Err(e) = run() {
        eprintln!("bolttorrent-pack: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let (mut setup, mut out, mut version, mut built, mut level) = (None, None, None, None, 19);
    let mut files: Vec<PathBuf> = Vec::new();
    while let Some(a) = args.next() {
        let mut value = || {
            args.next()
                .ok_or_else(|| format!("{} needs a value", a.to_string_lossy()))
        };
        match a.to_str() {
            Some("--setup") => setup = Some(PathBuf::from(value()?)),
            Some("--out") => out = Some(PathBuf::from(value()?)),
            Some("--version") => version = Some(value()?.to_string_lossy().into_owned()),
            Some("--built") => {
                built = Some(
                    value()?
                        .to_string_lossy()
                        .parse::<u64>()
                        .map_err(|e| format!("--built: {e}"))?,
                )
            }
            Some("--level") => {
                level = value()?
                    .to_string_lossy()
                    .parse()
                    .map_err(|e| format!("--level: {e}"))?
            }
            _ => files.push(PathBuf::from(a)),
        }
    }
    let setup = setup.ok_or("--setup is missing")?;
    let out = out.ok_or("--out is missing")?;
    let version = version.ok_or("--version is missing")?;
    if files.is_empty() {
        return Err("no files to pack".into());
    }
    let named: Vec<(String, PathBuf)> = files
        .iter()
        .map(|f| {
            (
                f.file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                f.clone(),
            )
        })
        .collect();
    let manifest = bolttorrent_setup::payload::pack(&setup, &named, &version, built, &out, level)
        .map_err(|e| e.to_string())?;
    let p = bolttorrent_setup::payload::Payload::open(&out)
        .map_err(|e| e.to_string())?
        .ok_or("the payload did not stick")?;
    p.verify(&mut |_, _| {}).map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
    println!(
        "{} {} ({} files, {:.1} MB unpacked, {:.1} MB in all)",
        out.display(),
        manifest.version,
        manifest.files.len(),
        manifest.total() as f64 / 1048576.,
        size as f64 / 1048576.
    );
    Ok(())
}
