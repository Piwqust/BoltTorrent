//! Starting an extension's program: the manifest's `entry` in the extension's folder, its
//! stdin and stdout carrying the protocol, its stderr going to the log.

use std::path::Path;

use anyhow::{Context as _, Result};
use tokio::{
    io::{AsyncBufReadExt as _, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
};

use crate::manifest::Manifest;

/// A started extension's ends of the pipe and the child that owns them. Dropping the child
/// kills it (`kill_on_drop`), so letting a `Session` go ends its program.
pub struct Spawned {
    pub stdin: ChildStdin,
    pub stdout: ChildStdout,
    pub child: Child,
}

pub fn spawn(manifest: &Manifest, dir: &Path) -> Result<Spawned> {
    let (program, args) = manifest
        .entry
        .split_first()
        .context("entry names no program")?;
    let mut cmd = Command::new(program);
    cmd.args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashes up.
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd
        .spawn()
        .with_context(|| format!("could not start {program}"))?;
    let stdin = child.stdin.take().context("no stdin")?;
    let stdout = child.stdout.take().context("no stdout")?;
    let stderr = child.stderr.take().context("no stderr")?;
    let id = manifest.id.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let line = line.trim_end();
            if !line.is_empty() {
                tracing::info!(target: "bolttorrent::extensions", "[{id}] {line}");
            }
        }
    });
    Ok(Spawned {
        stdin,
        stdout,
        child,
    })
}
