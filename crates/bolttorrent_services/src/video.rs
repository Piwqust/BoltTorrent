//! yt-dlp and ffmpeg for videos from pages (issue #227): found in PATH, or chosen in the window; never brought along,
//! installed or updated by BoltTorrent. `bolttorrent_core::video` says what they are asked.
//!
//! They are programs that BoltTorrent starts, so the choice is made in the window alone, as the player's is: no
//! preference of the WebAPI has it and no copy of the settings (`OWN_WINDOW`).

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};

use bolttorrent_core::{
    VideoTools,
    child::{self, Tail},
    video::{OLDEST, read_version},
};

use crate::{
    RunMode,
    player::check_player,
    programs::not_brought,
    state::AppState,
};

/// How long a program may take to say its version: one that unpacks itself needs seconds for that.
const ANSWER: Duration = Duration::from_secs(20);

/// One of the two programs, as Settings shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoTool {
    /// Where it is, or the place that was chosen and has no such program.
    pub path: Option<String>,
    pub version: Option<String>,
    pub trouble: Option<VideoToolTrouble>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoToolTrouble {
    /// What was chosen does not run, or is another program.
    NotIt,
    /// Older than what BoltTorrent can ask.
    TooOld,
}

impl VideoTool {
    pub fn works(&self) -> bool {
        self.path.is_some() && self.trouble.is_none()
    }

    fn usable(&self) -> Option<PathBuf> {
        self.path.as_ref().filter(|_| self.works()).map(PathBuf::from)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoToolsView {
    pub ytdlp: VideoTool,
    pub ffmpeg: VideoTool,
}

fn environment() -> Vec<(OsString, OsString)> {
    #[cfg(target_os = "linux")]
    return crate::linux::outside_env(std::env::vars_os()).into_iter().collect();
    #[cfg(not(target_os = "linux"))]
    std::env::vars_os().collect()
}

/// The places looked at: whole paths of PATH, never the current folder, and where a program is put that a window
/// started by the system does not have in its PATH.
fn places(path: Option<OsString>, home: Option<PathBuf>) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = path.map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if cfg!(target_os = "macos") {
        all.extend(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].map(PathBuf::from));
    }
    if cfg!(unix) {
        all.extend(home.map(|h| h.join(".local/bin")));
    }
    all.retain(|p| p.is_absolute());
    all
}

fn in_places(name: &str, places: &[PathBuf]) -> Option<PathBuf> {
    let name = if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() };
    places.iter().map(|p| p.join(&name)).find(|p| p.is_file())
}

/// What it prints when it is asked for its version; None: it does not run.
async fn said(program: &Path, arg: &str) -> Option<String> {
    let mut cmd = tokio::process::Command::new(program);
    cmd.arg(arg).env_clear().envs(environment()).current_dir(std::env::temp_dir());
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let (mut child, family) = child::start(cmd).ok()?;
    let out = Tail::default();
    let pipe = child.stdout.take()?;
    let read = tokio::spawn({
        let out = out.clone();
        async move { out.read(pipe).await }
    });
    let ended = tokio::time::timeout(ANSWER, child.wait()).await;
    // Before the rest is read: what it has left running holds its output open.
    family.end().await;
    let _ = read.await;
    ended.ok()?.ok()?.success().then(|| out.text())
}

/// "ffmpeg version 8.0.1-full_build-www… Copyright": the word after "version".
fn ffmpeg_version(said: &str) -> Option<String> {
    let rest = said.trim_start().strip_prefix("ffmpeg version ")?;
    let word = rest.split_whitespace().next()?.trim_start_matches('n');
    let short = word.split('-').next().filter(|s| !s.is_empty()).unwrap_or(word);
    Some(short.chars().filter(|c| !c.is_control()).take(24).collect())
}

fn judged(path: String, said: Option<String>, ytdlp: bool) -> VideoTool {
    let (version, trouble) = match said.as_deref() {
        Some(said) if ytdlp => match read_version(said) {
            Some(v) => (
                Some(said.trim().chars().take(24).collect()),
                (v < OLDEST).then_some(VideoToolTrouble::TooOld),
            ),
            None => (None, Some(VideoToolTrouble::NotIt)),
        },
        Some(said) => match ffmpeg_version(said) {
            Some(v) => (Some(v), None),
            None => (None, Some(VideoToolTrouble::NotIt)),
        },
        None => (None, Some(VideoToolTrouble::NotIt)),
    };
    VideoTool { path: Some(path), version, trouble }
}

async fn look_for(state: &AppState, name: &str, arg: &str, chosen: Option<String>, places: &[PathBuf]) -> VideoTool {
    let path = match chosen {
        Some(path) => path,
        None => match in_places(name, places) {
            Some(path) => path.display().to_string(),
            None => return VideoTool::default(),
        },
    };
    let may = check_player(&path).and_then(|()| not_brought(&state.engine, &path));
    if let Err(why) = may {
        tracing::warn!("Videos from pages: {why}");
        return VideoTool { path: Some(path), version: None, trouble: Some(VideoToolTrouble::NotIt) };
    }
    let said = said(Path::new(&path), arg).await;
    judged(path, said, name == "yt-dlp")
}

/// Looks for both and tells the engine.
pub(crate) async fn look(state: &AppState) -> VideoToolsView {
    let _one = state.video_look.lock().await;
    let (ytdlp, ffmpeg) = {
        let s = state.settings.lock();
        (s.ytdlp.clone(), s.ffmpeg.clone())
    };
    // A server has no window to offer them in, and in the sandbox of Flatpak there are none of the person's programs.
    #[cfg(target_os = "linux")]
    let sandbox = bolttorrent_core::flatpak::id().is_some();
    #[cfg(not(target_os = "linux"))]
    let sandbox = false;
    let view = if state.mode == RunMode::Server || sandbox {
        VideoToolsView::default()
    } else {
        // A check looks for nothing by itself.
        let places = match state.mode {
            RunMode::Check => Vec::new(),
            _ => places(std::env::var_os("PATH"), std::env::home_dir()),
        };
        let (ytdlp, ffmpeg) = tokio::join!(
            look_for(state, "yt-dlp", "--version", ytdlp, &places),
            look_for(state, "ffmpeg", "-version", ffmpeg, &places),
        );
        VideoToolsView { ytdlp, ffmpeg }
    };
    state.engine.set_video_tools(VideoTools { program: view.ytdlp.usable(), joins: view.ffmpeg.usable(), env: environment() });
    *state.video_tools.lock() = view.clone();
    view
}

/// Looks at the start, and again when another program is chosen.
pub(crate) async fn run(state: Arc<AppState>) {
    loop {
        look(&state).await;
        state.video_wake.notified().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_paths_are_looked_at() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
        std::fs::write(&file, "x").unwrap();
        let path = std::env::join_paths([Path::new("."), Path::new(""), Path::new("tools"), dir.path()]).unwrap();
        let all = places(Some(path), None);
        assert!(all.iter().all(|p| p.is_absolute()) && all.contains(&dir.path().to_owned()), "{all:?}");
        assert_eq!(in_places("yt-dlp", &all), Some(file));
        assert_eq!(in_places("ffmpeg", &[dir.path().to_owned()]), None);
    }

    #[test]
    fn versions_are_told() {
        let ytdlp = |said: &str| judged("p".into(), Some(said.into()), true);
        assert!(ytdlp("2026.11.04\n").works());
        assert_eq!(ytdlp("2026.11.04\n").version.as_deref(), Some("2026.11.04"));
        assert_eq!(ytdlp("2024.12.01").trouble, Some(VideoToolTrouble::TooOld));
        assert_eq!(ytdlp("Python 3.12").trouble, Some(VideoToolTrouble::NotIt));
        assert_eq!(judged("p".into(), None, true).trouble, Some(VideoToolTrouble::NotIt));
        assert_eq!(ffmpeg_version("ffmpeg version 8.0.1-full_build-www.x.dev Copyright (c)").as_deref(), Some("8.0.1"));
        assert_eq!(ffmpeg_version("ffmpeg version n7.1 Copyright").as_deref(), Some("7.1"));
        assert_eq!(ffmpeg_version("something else"), None);
        assert!(!VideoTool::default().works());
    }

    /// This very test program answers, and it is no yt-dlp; a check looks for none by itself.
    #[tokio::test(flavor = "multi_thread")]
    async fn another_program_is_told_from_it() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        assert_eq!(look(&state).await, VideoToolsView::default());
        state.settings.lock().ytdlp = Some(std::env::current_exe().unwrap().display().to_string());
        state.settings.lock().ffmpeg = Some(dir.path().join("gone.exe").display().to_string());
        let view = look(&state).await;
        assert_eq!((view.ytdlp.trouble, view.ffmpeg.trouble), (Some(VideoToolTrouble::NotIt), Some(VideoToolTrouble::NotIt)));
        assert_eq!(*state.video_tools.lock(), view);
    }
}
