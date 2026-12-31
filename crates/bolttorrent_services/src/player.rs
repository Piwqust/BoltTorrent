//! "Play in your player" (issue #198): what it opens, and in which program. A file that is complete is opened as the file
//! on the disk, one that still downloads through the stream (`server.rs`), and several stand in a playlist, each by its own
//! way.
//!
//! The player is a program that BoltTorrent starts, so the choice is made in the window alone: no preference of the WebAPI
//! has it, and it is in no copy of the settings (`OWN_WINDOW`), whoever wrote the file.

use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use anyhow::{Context as _, anyhow, bail, ensure};

use crate::{notify::check_started, programs::not_brought, server, state::AppState, sys};

/// What is opened.
#[derive(Debug, PartialEq)]
pub(crate) enum Play {
    File(PathBuf),
    /// The text of a playlist.
    List(String),
}

/// What Play opens for a file of the torrent, or for all of them that are films or music. A download that is not
/// complete is started for it; when nothing of it can play, the reason is the answer (issue #174).
pub(crate) async fn look(state: &AppState, hash: &str, file: Option<usize>) -> anyhow::Result<Play> {
    let media = server::media_files(state, hash)?;
    let files: Vec<usize> = match file {
        Some(i) => vec![i],
        None => media.iter().map(|(i, _)| *i).collect(),
    };
    ensure!(!files.is_empty(), "None of the files chosen for download is a video or audio file");
    let ready = state.engine.ready_to_play(hash, files).await?;
    // Only what is known to be a film or music is handed over as a file: anything else would be started.
    let whole = |i: usize| {
        let path = state.engine.whole_file(hash, i).filter(|_| media.iter().any(|m| m.0 == i))?;
        path.file_name().and_then(|n| n.to_str()).is_some_and(server::is_media).then_some(path)
    };
    if let [one] = ready[..]
        && let Some(path) = whole(one)
    {
        return Ok(Play::File(path));
    }
    let url = |i: usize| -> anyhow::Result<String> {
        let streams = state.streams.lock().clone();
        Ok(streams.context("Player is still starting. Try again in a second")?.stream_url(hash, i))
    };
    let mut text = String::from("#EXTM3U\n");
    for i in ready {
        if file.is_none()
            && let Some((_, name)) = media.iter().find(|m| m.0 == i)
        {
            text.push_str(&format!("#EXTINF:-1,{name}\n"));
        }
        // A name that a line of a playlist cannot hold goes by its address.
        let path = whole(i).and_then(|p| p.to_str().filter(|p| !p.contains(['\n', '\r'])).map(str::to_owned));
        text.push_str(&match path {
            Some(path) => path,
            None => url(i)?,
        });
        text.push('\n');
    }
    Ok(Play::List(text))
}

/// Opens `file` in the player that was chosen, else as the system does. `list`: it is a playlist of ours.
pub(crate) fn open(state: &AppState, file: &Path, list: bool) -> anyhow::Result<()> {
    let chosen = state.settings.lock().player.clone();
    if let Some(player) = chosen {
        ensure!(
            is_there(Path::new(&player)),
            "The player {player} is not there any more. Choose another one in Settings → General → File associations"
        );
        check_player(&player).and_then(|()| not_brought(&state.engine, &player)).map_err(anyhow::Error::msg)?;
        tracing::info!("Play: starting the chosen player {player}");
        return start(command(&player, file)).map_err(|e| anyhow!("Could not start the player {player}: {e}"));
    }
    sys::shell_open(file).map_err(|e| {
        if !list {
            anyhow!("No program on this computer opens this file ({e}). Install a player such as VLC")
        } else if cfg!(target_os = "macos") {
            anyhow!("macOS could not find an app for .m3u8 files ({e}). Install a player such as VLC or IINA")
        } else if cfg!(target_os = "linux") {
            tracing::info!("No player for {}: {e}", file.display());
            anyhow!("No program is set to open .m3u8 files. Install a player such as VLC or mpv")
        } else {
            anyhow!("Windows could not find an app for .m3u8 files ({e}). Install a player such as VLC")
        }
    })
}

fn is_app(player: &Path) -> bool {
    cfg!(target_os = "macos") && player.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

fn is_there(player: &Path) -> bool {
    player.is_file() || (is_app(player) && player.is_dir())
}

/// Refuses what is no program to play with: a shell would read the name of a film as commands.
pub fn check_player(player: &str) -> Result<(), String> {
    let refuse = || {
        let words = crate::notify::localize(
            "this is not a program that BoltTorrent can start",
            "это не программа, которую BoltTorrent может запустить",
        );
        Err(format!("{player}: {words}"))
    };
    let path = Path::new(player);
    if !path.is_absolute() || !is_there(path) {
        return refuse();
    }
    #[cfg(windows)]
    let starts = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    #[cfg(unix)]
    let starts = is_app(path) || {
        use std::os::unix::fs::PermissionsExt as _;
        path.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    };
    if !starts {
        return refuse();
    }
    // As a command line that gives the program a path of the torrent's, as this does.
    check_started("player %F", player)
}

/// The player with one argument, the file. No shell is between them.
fn command(player: &str, file: &Path) -> Command {
    let mut cmd = Command::new(player);
    if is_app(Path::new(player)) {
        cmd = Command::new("/usr/bin/open");
        cmd.arg("-a").arg(player);
    }
    cmd.arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd
}

fn start(cmd: Command) -> std::io::Result<()> {
    #[cfg(target_os = "linux")]
    return crate::linux::start(cmd);
    #[cfg(not(target_os = "linux"))]
    {
        let mut cmd = cmd;
        cmd.spawn().map(drop)
    }
}

/// Play in the window.
pub(crate) async fn play(state: &std::sync::Arc<AppState>, hash: &str, file: Option<usize>) -> anyhow::Result<()> {
    // A file from a link (issue #46) is whole when this is offered.
    let what = match state.engine.direct_file(hash) {
        Some(path) => {
            if !path.file_name().and_then(|n| n.to_str()).is_some_and(server::is_media) {
                bail!("None of the files chosen for download is a video or audio file");
            }
            Play::File(path)
        }
        None => look(state, hash, file).await?,
    };
    let (path, list) = match what {
        Play::File(path) => (path, false),
        Play::List(text) => {
            let file = std::env::temp_dir().join(format!(
                "bolttorrent-{}-{}.m3u8",
                &hash[..8.min(hash.len())],
                file.map_or("all".to_owned(), |i| i.to_string())
            ));
            std::fs::write(&file, text).map_err(|e| anyhow!("Could not write playlist: {e}"))?;
            (file, true)
        }
    };
    let state = state.clone();
    tokio::task::spawn_blocking(move || open(&state, &path, list)).await?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_player_is_a_program_and_gets_one_argument() {
        let dir = tempfile::tempdir().unwrap();
        let made = |name: &str| {
            let file = dir.path().join(name);
            std::fs::copy(std::env::current_exe().unwrap(), &file).unwrap();
            file.display().to_string()
        };
        let player = made(if cfg!(windows) { "player one.exe" } else { "player one" });
        assert_eq!(check_player(&player), Ok(()));
        let film = Path::new("a & b %N \"c\".mkv");
        let cmd = command(&player, film);
        assert_eq!(cmd.get_program(), player.as_str());
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), [film.as_os_str()]);

        // A shell, something that is no program, a name without its folder, what is gone.
        let shell = made(if cfg!(windows) { "powershell.exe" } else { "bash" });
        let text = dir.path().join("list.txt");
        std::fs::write(&text, "x").unwrap();
        let gone = dir.path().join("gone.exe");
        for no in [&shell, &text.display().to_string(), "vlc", &gone.display().to_string()] {
            assert!(check_player(no).is_err(), "{no}");
        }
    }

    /// What is gone is named, with the setting; a player that came with a torrent is not started either.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_player_that_is_gone_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        let gone = dir.path().join("gone.exe").display().to_string();
        state.settings.lock().player = Some(gone.clone());
        let e = open(&state, Path::new("film.mkv"), false).unwrap_err().to_string();
        assert!(e.contains(&gone) && e.contains("Settings → General → File associations"), "{e}");
    }
}
