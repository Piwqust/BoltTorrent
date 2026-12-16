//! Running BoltTorrent's plugin runner (`py/sbnova.py`, ours) under the detected Python: hidden
//! processes on the regular network, killed when dropped, with a time limit.

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use anyhow::{Context as _, bail};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, BufReader};

use super::meta::{self, ResultLine};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// The runner's files, written next to each other in the data folder.
const FILES: [(&str, &str); 3] = [
    ("sbnova.py", include_str!("py/sbnova.py")),
    ("helpers.py", include_str!("py/helpers.py")),
    ("novaprinter.py", include_str!("py/novaprinter.py")),
];

/// Writes the runner into `dir` where it is missing or differs; returns sbnova.py's path.
pub fn install_runner(dir: &Path) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    for (name, text) in FILES {
        let path = dir.join(name);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
            std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        }
    }
    Ok(dir.join("sbnova.py"))
}

/// Where the runner and the plugins are.
#[derive(Clone, Debug)]
pub struct Runner {
    pub python: PathBuf,
    pub script: PathBuf,
    pub engines: PathBuf,
    /// Where `download_file` saves .torrent files.
    pub tmp: PathBuf,
}

impl Runner {
    fn command(&self, args: &[&str]) -> tokio::process::Command {
        let mut cmd = tokio::process::Command::new(&self.python);
        // -I: no user site, no PYTHON* variables, no current folder on sys.path (the runner
        // puts its own folder and the plugins' there). -X utf8: text is UTF-8 everywhere.
        cmd.args(["-I", "-X", "utf8"])
            .arg(&self.script)
            .args(args)
            .current_dir(&self.engines)
            .env("BOLTTORRENT_PLUGIN_TMP", &self.tmp)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }

    /// Runs to the end (or the time limit): (exit ok, stdout, stderr).
    async fn output(
        &self,
        args: &[&str],
        limit: Duration,
    ) -> anyhow::Result<(bool, String, String)> {
        let child = self.command(args).spawn().context("Python didn't start")?;
        match tokio::time::timeout(limit, child.wait_with_output()).await {
            Ok(out) => {
                let out = out?;
                Ok((
                    out.status.success(),
                    String::from_utf8_lossy(&out.stdout).into_owned(),
                    String::from_utf8_lossy(&out.stderr).into_owned(),
                ))
            }
            Err(_) => bail!("the plugin didn't finish in {} s", limit.as_secs()),
        }
    }

    /// Each plugin's class attributes, one JSON object per id.
    pub async fn info(&self, ids: &[String]) -> anyhow::Result<Vec<serde_json::Value>> {
        let mut args = vec!["info", path_str(&self.engines)?];
        args.extend(ids.iter().map(String::as_str));
        let (_, out, err) = self.output(&args, Duration::from_secs(30)).await?;
        let list: Vec<serde_json::Value> = out
            .lines()
            .filter_map(|l| serde_json::from_str(l.trim()).ok())
            .collect();
        if list.is_empty() {
            bail!(
                "{}",
                last_line(&err).unwrap_or("the plugin runner gave no answer")
            );
        }
        Ok(list)
    }

    /// Searches with one plugin; every result goes to `found` as soon as it is printed.
    /// Returns the plugin's error (its last line on stderr) when it failed or found nothing
    /// and complained.
    pub async fn search(
        &self,
        id: &str,
        category: &str,
        query: &str,
        limit: Duration,
        mut found: impl FnMut(ResultLine),
    ) -> anyhow::Result<()> {
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut args = vec!["search", path_str(&self.engines)?, id, category];
        args.extend(words);
        let mut child = self.command(&args).spawn().context("Python didn't start")?;
        let stdout = child.stdout.take().context("no output")?;
        let mut stderr = child.stderr.take().context("no error output")?;
        let err_task = tokio::spawn(async move {
            let mut s = String::new();
            let _ = stderr.read_to_string(&mut s).await;
            s
        });
        let mut lines = BufReader::new(stdout).lines();
        let mut any = false;
        let read = async {
            while let Some(line) = lines.next_line().await? {
                if let Some(r) = meta::parse_line(&line) {
                    any = true;
                    found(r);
                }
            }
            child.wait().await
        };
        let status = match tokio::time::timeout(limit, read).await {
            Ok(s) => s?,
            Err(_) => {
                err_task.abort();
                bail!("didn't finish in {} s", limit.as_secs());
            }
        };
        let err = err_task.await.unwrap_or_default();
        if !status.success() || (!any && last_line(&err).is_some()) {
            bail!(
                "{}",
                last_line(&err).unwrap_or("the plugin stopped with an error")
            );
        }
        Ok(())
    }

    /// The plugin's own download of a result: the path of the .torrent it saved.
    pub async fn download(&self, id: &str, url: &str) -> anyhow::Result<PathBuf> {
        let args = ["download", path_str(&self.engines)?, id, url];
        let (ok, out, err) = self.output(&args, Duration::from_secs(60)).await?;
        let line = out.lines().map(str::trim).rfind(|l| !l.is_empty());
        match line.and_then(downloaded_path) {
            Some(p) if ok => Ok(p),
            _ => bail!(
                "{}",
                last_line(&err).unwrap_or("the plugin didn't save the torrent")
            ),
        }
    }
}

fn path_str(p: &Path) -> anyhow::Result<&str> {
    p.to_str()
        .context("the data folder's path isn't valid Unicode")
}

/// The last line a plugin wrote to stderr: a Python traceback ends with the error itself.
pub fn last_line(err: &str) -> Option<&str> {
    err.lines().map(str::trim).rfind(|l| !l.is_empty())
}

/// "<path> <url>": the path may hold spaces, so the url is taken off the end when what is
/// left is a file; otherwise the first word, as qBittorrent reads it.
pub fn downloaded_path(line: &str) -> Option<PathBuf> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    if let Some((path, _url)) = line.rsplit_once(' ')
        && Path::new(path).is_file()
    {
        return Some(PathBuf::from(path));
    }
    let first = line.split(' ').next().unwrap_or(line);
    Path::new(first).is_file().then(|| PathBuf::from(first))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_download_printed() {
        let dir = tempfile::tempdir().unwrap();
        let spaced = dir.path().join("a b.torrent");
        std::fs::write(&spaced, b"d").unwrap();
        let line = format!("{} https://e/x.torrent", spaced.display());
        assert_eq!(downloaded_path(&line), Some(spaced.clone()));
        let plain = dir.path().join("c.torrent");
        std::fs::write(&plain, b"d").unwrap();
        assert_eq!(
            downloaded_path(&format!("{} https://e/x y", plain.display())),
            Some(plain)
        );
        assert_eq!(downloaded_path("C:\\nope.torrent https://e"), None);
        assert_eq!(downloaded_path(""), None);
        assert_eq!(
            last_line("Traceback\n  File x\nValueError: bad\n\n"),
            Some("ValueError: bad")
        );
    }

    #[test]
    fn the_runner_is_written_once() {
        let dir = tempfile::tempdir().unwrap();
        let script = install_runner(dir.path()).unwrap();
        assert!(script.ends_with("sbnova.py"));
        for (name, _) in FILES {
            assert!(dir.path().join(name).is_file());
        }
        std::fs::write(dir.path().join("helpers.py"), "changed").unwrap();
        install_runner(dir.path()).unwrap();
        let back = std::fs::read_to_string(dir.path().join("helpers.py")).unwrap();
        assert!(back.contains("def retrieve_url"));
    }
}
