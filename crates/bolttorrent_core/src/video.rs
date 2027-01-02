//! A page with a video (issue #227), handed to a yt-dlp that the person has installed: what it is asked, what is read
//! out of its answers, and what is kept of it. BoltTorrent neither brings that program nor updates it.
//! `engine/direct/video.rs` runs it.
//!
//! What it prints is a stranger's text: the page's. Of it only numbers, a title and the names of the formats are taken,
//! each checked, and never a path.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::status::sanitize;

/// The first version that has every option used here (`--no-plugin-dirs`).
pub const OLDEST: (u32, u32, u32) = (2025, 3, 21);
/// The qualities offered beside the best one.
const LOWER: [u32; 3] = [1080, 720, 480];
/// Longer than any page's address.
const LONGEST_LINK: usize = 8000;
/// What begins each line of progress that is ours.
const MARK: &str = "bt227|";
/// Endings a finished video or sound may have.
const ENDINGS: [&str; 19] = [
    "mp4", "m4v", "mkv", "webm", "mov", "avi", "flv", "ts", "3gp", "mpg", "m4a", "mp3", "ogg", "opus", "aac", "wav", "flac", "mka", "weba",
];

/// The programs, as the services found them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoTools {
    /// yt-dlp; None: there is none.
    pub program: Option<PathBuf>,
    /// ffmpeg: without it only what is one file already is offered.
    pub joins: Option<PathBuf>,
    /// Why the yt-dlp that is there cannot be asked (`TOO_OLD`, `NOT_IT`).
    pub refused: Option<&'static str>,
    /// The environment they get.
    pub env: Vec<(OsString, OsString)>,
}

/// A page, and what was chosen on it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VideoLink {
    pub url: String,
    /// What the page calls it (`VideoLook::title`): the file's name, unless another was given.
    pub title: String,
    /// None: it is only looked at.
    pub pick: Option<VideoPick>,
}

/// One of the ways to have the video.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VideoPick {
    /// yt-dlp's names of its formats: one, or the picture and the sound that ffmpeg joins.
    pub formats: Vec<String>,
    /// "1080" of 1080p; None: the page does not say, or it is sound.
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub sound: bool,
    /// The file's likely ending.
    #[serde(default)]
    pub ending: String,
    #[serde(default)]
    pub bytes: Option<u64>,
    /// `bytes` is a guess of the page or yt-dlp.
    #[serde(default)]
    pub about: bool,
}

/// What a page has, as the add dialog shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoLook {
    pub title: String,
    /// The best one first, the sound alone last.
    pub picks: Vec<VideoPick>,
    /// There is a better one whose picture and sound come apart, and no ffmpeg joins them.
    pub wants_ffmpeg: bool,
}

/// Which way it goes out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Way {
    Straight,
    /// Through the proxy of the downloads.
    Proxy(String),
    /// Through the system's proxies, as the settings say.
    System,
}

pub(crate) const NO_PROGRAM: &str = "yt-dlp was not found. Choose it in Settings → Downloads → Video pages";
pub const TOO_OLD: &str = "This yt-dlp is too old. Update it";
pub const NOT_IT: &str = "yt-dlp does not start, or it is another program. Choose it in Settings → Downloads → Video pages";
/// Windows and yt-dlp look for more programs beside the one that runs.
pub const BESIDE: &str = "A torrent put a program beside yt-dlp or ffmpeg, and they would run it. Keep them in a folder of their own";
const WITH_A_SIGN_IN: &str = "This link has a name or a password in it, and videos from pages are downloaded without a sign-in only";
pub(crate) const TIED: &str =
    "Downloads are tied to a network adapter or a VPN, and yt-dlp would go past it. So videos from pages are not downloaded while that is chosen";
pub(crate) const OLD_VERSION: &str =
    "This download is a video from a page, and this version of BoltTorrent cannot go on with it. Remove it and add the page again";

pub(crate) fn is_old_version(error: &str) -> bool {
    error.starts_with("This download is a video from a page, and this version of BoltTorrent")
}

/// What the variables of the program are called that say where the files go and where ffmpeg is. In the command stand
/// only these: yt-dlp puts them in once (`expand_path`), so a folder called "100%", "$HOME" or "~" is itself.
const TO: &str = "BT_VIDEO_TO";
const FFMPEG: &str = "BT_VIDEO_FFMPEG";
/// Nothing is at this name in the empty folder the program is started in, and for a path that is not there yt-dlp does
/// without ffmpeg (`FFmpegPostProcessor._determine_executables`); a folder it would look into.
const NOWHERE: &str = "no-ffmpeg";

/// The ending of a new folder for the parts of a video: nobody can know its name before it is made.
pub(crate) fn new_ending() -> String {
    format!(".{:016x}{}", rand::random::<u64>(), crate::disk::VIDEO_PARTS)
}

pub(crate) fn is_parts_ending(ending: &str) -> bool {
    let own = ending.strip_prefix('.').and_then(|e| e.strip_suffix(crate::disk::VIDEO_PARTS));
    own.is_some_and(|n| n.len() == 16 && n.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// What the files of this choice are called in that folder, before their endings. Ours, and not the formats' names, which
/// yt-dlp changes where a drive would not take them.
pub(crate) fn file_stem(pick: &VideoPick) -> String {
    format!("video.{}", &crate::direct::id_of(&pick.formats.join("+"))[..8])
}

/// Only http and https, in one line of its own, and without somebody's sign-in: that would be saved with the download.
pub(crate) fn link_ok(link: &str) -> Result<(), &'static str> {
    let url = url::Url::parse(link).ok().filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host());
    let url = url.filter(|_| link.len() <= LONGEST_LINK && !link.contains(|c: char| c.is_whitespace() || c.is_control()));
    let url = url.ok_or("Paste a link that starts with http:// or https://")?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(WITH_A_SIGN_IN);
    }
    Ok(())
}

/// The link as a line of the input: every letter in ASCII, as it goes to the server. The standalone yt-dlp for Windows
/// reads its input in the system's own code page, whatever it is told.
pub(crate) fn line_of(link: &str) -> String {
    url::Url::parse(link).map_or_else(|_| link.to_owned(), |u| u.to_string()) + "\n"
}

/// What goes before every question. No settings of the person, no plugins, no update; nothing of it can run a program.
fn basics(way: &Way) -> Vec<String> {
    let mut args: Vec<String> = ["--ignore-config", "--no-plugin-dirs", "--no-update", "--color", "never"].map(str::to_owned).into();
    args.extend(["--no-playlist", "--playlist-items", "1", "--socket-timeout", "30"].map(str::to_owned));
    if *way == Way::Straight {
        // Without this it takes the proxy of the system's settings.
        args.extend(["--proxy".to_owned(), String::new()]);
    }
    args
}

/// The link comes on the standard input: a command can be read by every program of this computer.
pub(crate) fn args_to_look(way: &Way) -> Vec<String> {
    let mut args = basics(way);
    args.extend(["--dump-single-json", "--no-warnings", "--batch-file", "-"].map(str::to_owned));
    args
}

/// `joins`: there is an ffmpeg, which `environment` has to be told of.
pub(crate) fn args_to_bring(pick: &VideoPick, way: &Way, joins: bool, limit: Option<u64>) -> Vec<String> {
    let proxied = *way != Way::Straight;
    let (joins, guard) = match joins && may_join(&pick.formats, proxied) {
        // ffmpeg knows no SOCKS proxy and would go straight out with a stream it is given: it may see only what yt-dlp
        // has brought, so nothing it could be given a stream of is chosen.
        true => (format!("${FFMPEG}"), if proxied { "[protocol!*=m3u8]" } else { "" }),
        false => (NOWHERE.to_owned(), ""),
    };
    let formats: Vec<String> = pick.formats.iter().map(|f| format!("b*[format_id='{f}']{guard}")).collect();
    let mut args = basics(way);
    args.extend(["--format".to_owned(), formats.join("+")]);
    args.extend(["--ffmpeg-location", &joins, "--downloader", "native", "--match-filters", "!is_live"].map(str::to_owned));
    args.extend(["--abort-on-unavailable-fragments", "--continue", "--no-mtime"].map(str::to_owned));
    args.extend(["--paths".to_owned(), format!("${TO}"), "--output".to_owned(), format!("{}.%(ext)s", file_stem(pick))]);
    args.extend(["--quiet", "--progress", "--newline", "--progress-delta", "0.5"].map(str::to_owned));
    args.extend([
        "--progress-template".to_owned(),
        format!("download:{MARK}%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(info.format_id)s"),
    ]);
    if let Some(bytes) = limit {
        args.extend(["--limit-rate".to_owned(), bytes.max(1).to_string()]);
    }
    args.extend(["--batch-file", "-"].map(str::to_owned));
    args
}

/// Behind a proxy a file that is one already needs no ffmpeg, and gets none (`args_to_bring`).
fn may_join(formats: &[String], proxied: bool) -> bool {
    !proxied || formats.len() > 1
}

/// The environment of the program: `tools.env`, with no proxy in it but the one that is meant. `to`: the folder for what it
/// brings.
pub(crate) fn environment(tools: &VideoTools, way: &Way, to: Option<&Path>) -> Vec<(OsString, OsString)> {
    let is_proxy = |name: &OsString| name.to_string_lossy().to_ascii_lowercase().ends_with("_proxy");
    let mut env: Vec<_> = tools.env.iter().filter(|(name, _)| *way == Way::System || !is_proxy(name)).cloned().collect();
    // A place that is meant from wherever one stands is no place to take programs from.
    for (_, path) in env.iter_mut().filter(|(name, _)| name.eq_ignore_ascii_case("PATH")) {
        let whole: Vec<PathBuf> = std::env::split_paths(path).filter(|p| p.is_absolute()).collect();
        *path = std::env::join_paths(whole).unwrap_or_default();
    }
    env.extend(to.map(|to| (TO.into(), to.into())));
    env.extend(tools.joins.as_ref().map(|at| (FFMPEG.into(), at.into())));
    let mut put = |name: &str, value: &str| env.push((name.into(), value.into()));
    if let Way::Proxy(proxy) = way {
        // Here and not in the command, which every program on the computer can read, for the proxy's password. With
        // these set, no list of exceptions of the system is asked either.
        let proxy = match proxy.strip_prefix("socks5://") {
            // The names are asked at the proxy as well.
            Some(rest) => format!("socks5h://{rest}"),
            None => proxy.clone(),
        };
        for name in if cfg!(windows) { &["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"][..] } else { &["http_proxy", "https_proxy", "all_proxy"] } {
            put(name, &proxy);
        }
    }
    put("PYTHONIOENCODING", "utf-8");
    put("YTDLP_NO_PLUGINS", "1");
    // The current folder is empty (`child::EmptyFolder`) and has nothing to offer.
    put("NoDefaultCurrentDirectoryInExePath", "1");
    env
}

// ---- what it says -------------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    is_live: Option<bool>,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    formats: Vec<Format>,
    #[serde(default)]
    entries: Vec<Option<Page>>,
}

#[derive(Deserialize)]
struct Format {
    format_id: Option<String>,
    ext: Option<String>,
    protocol: Option<String>,
    vcodec: Option<String>,
    acodec: Option<String>,
    width: Option<f64>,
    height: Option<f64>,
    filesize: Option<f64>,
    filesize_approx: Option<f64>,
    tbr: Option<f64>,
    has_drm: Option<serde_json::Value>,
}

impl Format {
    fn id(&self) -> &str {
        self.format_id.as_deref().unwrap_or_default()
    }

    /// yt-dlp can bring it by itself, and its name can stand in a command between quotes.
    fn usable(&self) -> bool {
        let known = ["http", "https", "m3u8", "m3u8_native", "http_dash_segments"];
        let id = self.id();
        let plain = |c: char| c.is_alphanumeric() || " _-.+=:".contains(c);
        let drm = self.has_drm.as_ref().is_some_and(|d| *d != serde_json::Value::Bool(false) && !d.is_null());
        (1..=100).contains(&id.len()) && id.chars().all(plain) && !drm
            && self.protocol.as_deref().is_some_and(|p| known.contains(&p))
            && (self.picture() || self.sound())
    }

    /// Only "none" says that it has none: of many it is not known.
    fn picture(&self) -> bool {
        self.vcodec.as_deref() != Some("none")
    }

    fn sound(&self) -> bool {
        self.acodec.as_deref() != Some("none")
    }

    /// Of a film on its side it is the width that people call the height.
    fn quality(&self) -> Option<u32> {
        let side = match (self.width, self.height) {
            (Some(w), Some(h)) if w > 0. => w.min(h),
            (_, h) => h?,
        };
        (1. ..=20_000.).contains(&side).then_some(side as u32)
    }

    fn bytes(&self, secs: Option<f64>) -> Option<(u64, bool)> {
        let fine = |n: f64| (1. ..1e15).contains(&n).then_some(n as u64);
        let guess = || self.filesize_approx.or_else(|| Some(self.tbr? * 125. * secs?));
        self.filesize.and_then(fine).map(|n| (n, false)).or_else(|| Some((fine(guess()?)?, true)))
    }

    fn is_stream(&self) -> bool {
        self.protocol.as_deref().is_some_and(|p| p.starts_with("m3u8"))
    }

    fn ending(&self) -> &str {
        self.ext.as_deref().unwrap_or_default()
    }
}

/// What the page's video is called and the ways to have it. `joins`: ffmpeg is there.
pub(crate) fn read_page(answer: &[u8], joins: bool, proxied: bool) -> Result<VideoLook, String> {
    let mut page: Page = serde_json::from_slice(answer).map_err(|_| "yt-dlp gave an answer that cannot be read. Update yt-dlp, sites change often".to_owned())?;
    // A page that is a list gives its first one, as it was asked to.
    for _ in 0..3 {
        if !page.formats.is_empty() {
            break;
        }
        match std::mem::take(&mut page.entries).into_iter().flatten().next() {
            Some(first) => page = first,
            None => break,
        }
    }
    if page.is_live == Some(true) {
        return Err("This is a live broadcast, and only videos that are complete can be downloaded".into());
    }
    let none = || "There is no video on this page that can be downloaded".to_owned();
    let all: Vec<&Format> = page.formats.iter().filter(|f| f.usable()).collect();
    if all.is_empty() && page.formats.iter().any(|f| f.has_drm.as_ref().is_some_and(|d| d.as_bool() == Some(true))) {
        return Err("This video is protected against copying and cannot be downloaded".into());
    }
    // yt-dlp puts the better ones last.
    let sounds = || all.iter().rev().copied().filter(|f| !f.picture());
    let pair_for = |f: &Format| {
        let fits = |s: &&Format| match f.ending() {
            "mp4" => s.ending() == "m4a",
            e => s.ending() == e,
        };
        sounds().find(fits).or_else(|| sounds().next())
    };
    let made = |f: &Format, sound: Option<&Format>| {
        let sizes = f.bytes(page.duration).and_then(|(n, about)| match sound {
            None => Some((n, about)),
            Some(s) => s.bytes(page.duration).map(|(m, a)| (n + m, about || a)),
        });
        let same = sound.is_none_or(|s| s.ending() == f.ending() || (f.ending(), s.ending()) == ("mp4", "m4a"));
        let ending = if same { f.ending() } else { "mkv" };
        VideoPick {
            formats: std::iter::once(f).chain(sound).map(|f| f.id().to_owned()).collect(),
            height: f.quality().filter(|_| f.picture()),
            sound: !f.picture(),
            ending: if is_media(ending) { ending.to_owned() } else { "mp4".to_owned() },
            bytes: sizes.map(|(n, _)| n),
            about: sizes.is_some_and(|(_, about)| about),
        }
    };
    let pick = |most: Option<u32>, joins: bool| {
        let mut films = all.iter().rev().filter(|f| f.picture() && most.is_none_or(|m| f.quality().is_some_and(|q| q <= m)));
        films.find_map(|f| {
            if f.sound() {
                return Some(made(f, None));
            }
            match pair_for(f) {
                // A film without sound is one file.
                None => Some(made(f, None)),
                // Behind a proxy a stream goes without ffmpeg, which would go past it: nothing joins its parts.
                Some(s) => (joins && !(proxied && (f.is_stream() || s.is_stream()))).then(|| made(f, Some(s))),
            }
        })
    };
    let mut picks: Vec<VideoPick> = Vec::new();
    for most in std::iter::once(None).chain(LOWER.map(Some)) {
        if let Some(p) = pick(most, joins)
            && !picks.iter().any(|had| had.formats == p.formats || had.height.is_some() && had.height == p.height)
        {
            picks.push(p);
        }
    }
    let wants_ffmpeg = !joins && pick(None, true).is_some_and(|best| picks.first().is_none_or(|p| p.height < best.height));
    picks.extend(sounds().next().map(|s| made(s, None)));
    if picks.is_empty() {
        return Err(match wants_ffmpeg {
            true => "The picture and the sound of this video come apart, and joining them needs ffmpeg. Choose it in Settings → Downloads → Video pages".into(),
            false => none(),
        });
    }
    // The name of a file is far shorter; this is kept with the link until it is added.
    let title = page.title.unwrap_or_default().chars().take(500).collect();
    Ok(VideoLook { title, picks, wants_ffmpeg })
}

pub(crate) fn is_media(ending: &str) -> bool {
    ENDINGS.iter().any(|e| e.eq_ignore_ascii_case(ending))
}

/// The file's name without the ending of a video.
pub(crate) fn stem_of(name: &str) -> &str {
    name.rsplit_once('.').filter(|(_, e)| is_media(e)).map_or(name, |(stem, _)| stem)
}

/// A name for the file of a video, of a title from the page.
pub(crate) fn name_for(title: &str, ending: &str) -> String {
    let title = title.replace(['/', '\\'], "_");
    let title = if title.trim().is_empty() { "video" } else { title.trim() };
    crate::direct::clean_name(&format!("{title}.{ending}"))
}

/// It is a file of `file_stem`'s, whole or a part.
pub(crate) fn is_part_name(name: &str) -> bool {
    let rest = name.strip_prefix("video.").and_then(|n| n.split_once('.'));
    rest.is_some_and(|(id, _)| id.len() == 8 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Of a line of progress: the format, and how large it is when that is known.
pub(crate) fn read_progress(line: &str) -> Option<(&str, Option<u64>)> {
    let (_, said) = line.split_once(MARK)?;
    let mut parts = said.trim_end().splitn(3, '|');
    let (total, guess, id) = (parts.next()?, parts.next()?, parts.next()?);
    let number = |s: &str| s.trim().parse::<f64>().ok().filter(|n| (1. ..1e15).contains(n)).map(|n| n as u64);
    Some((id, number(total).or_else(|| number(guess))))
}

/// What yt-dlp or ffmpeg would run or load when it lies beside them: `_find_exe` and `_determine_executables` look there,
/// and so does Windows for libraries.
pub(crate) fn runs_beside(name: &str) -> bool {
    let name = name.to_lowercase();
    let (stem, ending) = name.split_once('.').unwrap_or((&name, ""));
    ["deno", "node", "bun", "qjs", "ffmpeg", "ffprobe"].contains(&stem) || cfg!(windows) && (ending == "dll" || ending.ends_with(".dll"))
}

/// Why it ended without the file, in plain words, and whether asking again may help. `link` is kept out of them.
pub(crate) fn why(err: &str, link: &str) -> (String, bool) {
    let lines = || err.lines().map(str::trim).filter(|l| !l.is_empty());
    let errors: Vec<&str> = lines().filter(|l| l.starts_with("ERROR:")).collect();
    // What went wrong first is the reason; what comes after it is often only a file that is not there then.
    let first = errors.first().copied().or_else(|| lines().next_back()).unwrap_or_default();
    let low = if errors.is_empty() { first.to_lowercase() } else { errors.join("\n").to_lowercase() };
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    let fixed = |text: &str| (text.to_owned(), false);
    if has(&["no such option"]) {
        return fixed("This yt-dlp is too old. Update it");
    }
    if has(&["drm"]) {
        return fixed("This video is protected against copying and cannot be downloaded");
    }
    if has(&["unsupported url", "no video formats found", "no video could be found"]) {
        return fixed("There is no video on this page that can be downloaded");
    }
    if has(&["requested format is not available"]) {
        return fixed("The page does not offer this quality any more. Add it again and choose another one");
    }
    if has(&["sign in", "log in", "login", "logged in", "cookies", "private video", "members-only"]) {
        return fixed("This page gives its video only after a sign-in, and that is not possible here");
    }
    if has(&["ffmpeg could not be found", "ffmpeg not found", "ffmpeg is not installed"]) {
        return fixed("Only ffmpeg can bring this stream. Without it that is not possible, nor behind a proxy, which ffmpeg would go past");
    }
    if has(&["not found, unable to continue"]) {
        return ("A part of the video did not come".to_owned(), true);
    }
    if has(&["unable to download webpage: http error 404", "unable to download webpage: http error 410"]) {
        return fixed("There is no such page");
    }
    if has(&["no space left", "errno 28", "winerror 112"]) {
        return fixed("Not enough space on the disk for the file");
    }
    if has(&["timed out", "timeout", "getaddrinfo", "connection", "resolve", "http error 5", "http error 429", "incompleteread", "proxy"]) {
        return ("The page or its video did not answer".to_owned(), true);
    }
    if has(&["http error 4", "unable to extract", "unable to download", "failed to extract", "please report"]) {
        return fixed("yt-dlp could not get the video. Update yt-dlp, sites change often");
    }
    let said = first.trim_start_matches("ERROR:").trim().replace(link, "…").replace(line_of(link).trim_end(), "…");
    let said: String = sanitize(&said).chars().filter(|c| !c.is_control()).take(200).collect();
    if said.is_empty() {
        return fixed("yt-dlp ended without a file");
    }
    (format!("yt-dlp stopped: {said}"), false)
}

/// "2026.11.04" and the like; a nightly has more numbers after them.
pub fn read_version(said: &str) -> Option<(u32, u32, u32)> {
    let mut parts = said.trim().split('.').map(|p| p.parse::<u32>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    (2020..3000).contains(&year).then_some((year, month, day))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn film(id: &str, height: u32, mb: u64) -> serde_json::Value {
        json!({ "format_id": id, "ext": "mp4", "protocol": "https", "vcodec": "avc1", "acodec": "none", "width": height * 16 / 9, "height": height, "filesize": mb << 20 })
    }

    fn sound() -> serde_json::Value {
        json!({ "format_id": "140", "ext": "m4a", "protocol": "https", "vcodec": "none", "acodec": "mp4a", "filesize_approx": 5 << 20 })
    }

    fn look(page: serde_json::Value, joins: bool, proxied: bool) -> Result<VideoLook, String> {
        read_page(page.to_string().as_bytes(), joins, proxied)
    }

    fn ids(l: &VideoLook) -> Vec<String> {
        l.picks.iter().map(|p| p.formats.join("+")).collect()
    }

    #[test]
    fn the_best_and_the_lower_ones_are_offered() {
        let whole = json!({ "format_id": "18", "ext": "mp4", "protocol": "https", "height": 360, "tbr": 800. });
        let page = json!({ "title": "A", "duration": 100, "formats": [sound(), whole, film("135", 480, 20), film("136", 720, 50), film("137", 1080, 90), film("313", 2160, 400)] });
        let all = look(page.clone(), true, false).unwrap();
        assert_eq!(ids(&all), ["313+140", "137+140", "136+140", "135+140", "140"]);
        assert_eq!(all.picks.iter().map(|p| p.height).collect::<Vec<_>>(), [Some(2160), Some(1080), Some(720), Some(480), None]);
        assert_eq!((all.picks[1].bytes, all.picks[1].about, all.picks[1].ending.as_str()), (Some(95 << 20), true, "mp4"));
        assert!(all.picks[4].sound && !all.wants_ffmpeg);
        // Without ffmpeg only what is one file, and that there is more is told.
        let few = look(page, false, false).unwrap();
        assert_eq!(ids(&few), ["18", "140"]);
        assert_eq!((few.picks[0].bytes, few.wants_ffmpeg), (Some(10_000_000), true));
        // A film on its side is called by its shorter side.
        let tall = json!({ "formats": [{ "format_id": "1", "protocol": "https", "width": 1080, "height": 1920 }] });
        assert_eq!(look(tall, true, false).unwrap().picks[0].height, Some(1080));
    }

    /// ffmpeg would go past a SOCKS proxy with a stream.
    #[test]
    fn behind_a_proxy_no_stream_meets_ffmpeg() {
        let stream = |id: &str, acodec: &str| json!({ "format_id": id, "ext": "mp4", "protocol": "m3u8_native", "vcodec": "avc1", "acodec": acodec, "height": 720 });
        let page = json!({ "formats": [sound(), film("137", 1080, 9), stream("hls-whole", "mp4a"), stream("hls-1", "none")] });
        assert_eq!(ids(&look(page.clone(), true, false).unwrap())[0], "hls-1+140");
        assert_eq!(ids(&look(page, true, true).unwrap())[0], "hls-whole");
        let args = |formats: &[&str], way: &Way| {
            let pick = VideoPick { formats: formats.iter().map(|f| (*f).to_owned()).collect(), ..VideoPick::default() };
            args_to_bring(&pick, way, true, None)
        };
        let after = |args: &[String], name: &str| args[args.iter().position(|a| a == name).unwrap() + 1].clone();
        let proxy = Way::Proxy("socks5://me:geheim@127.0.0.1:1".into());
        let one = args(&["hls-whole"], &proxy);
        assert_eq!(after(&one, "--ffmpeg-location"), NOWHERE);
        let two = args(&["137", "140"], &proxy);
        assert_eq!(after(&two, "--ffmpeg-location"), "$BT_VIDEO_FFMPEG");
        assert_eq!(after(&two, "--format"), "b*[format_id='137'][protocol!*=m3u8]+b*[format_id='140'][protocol!*=m3u8]");
        assert_eq!(after(&args(&["hls-whole"], &Way::Straight), "--ffmpeg-location"), "$BT_VIDEO_FFMPEG");
        assert!(!two.iter().any(|a| a.contains("geheim")), "no password in a command");
    }

    #[test]
    fn a_command_holds_nothing_it_should_not() {
        let link = "https://h.example/watch?v=--exec";
        let pick = VideoPick { formats: vec!["1".into()], ..VideoPick::default() };
        for args in [args_to_look(&Way::Straight), args_to_bring(&pick, &Way::Straight, false, Some(5000))] {
            assert_eq!(args[args.len() - 2..], ["--batch-file", "-"], "the link is in no command");
            for must in ["--ignore-config", "--no-plugin-dirs", "--no-update", "--no-playlist"] {
                assert!(args.iter().any(|a| a == must), "{must}");
            }
            assert!(!args.iter().any(|a| a.contains("exec") || a.contains("cookies")));
            let at = args.iter().position(|a| a == "--proxy").unwrap();
            assert_eq!(args[at + 1], "", "not the proxy of the system's settings");
        }
        for no in ["ftp://h/a", "file:///etc/passwd", "--exec", "https://h/a b", "https://", "javascript:1"] {
            assert!(link_ok(no).is_err(), "{no}");
        }
        assert!(link_ok(link).is_ok() && link_ok(&format!("https://h/{}", "a".repeat(LONGEST_LINK))).is_err());
        // Saved with the download, it would be somebody's password in a file.
        for with in ["https://me:geheim@h.example/a", "https://me@h.example/a", "http://:geheim@h.example/a"] {
            assert!(link_ok(with).unwrap_err().contains("password"), "{with}");
        }
        assert!(link_ok("https://h.example/@me:x").is_ok());
    }

    #[test]
    fn the_proxy_that_is_meant_is_the_only_one() {
        let given = [("PATH", "/bin"), ("https_proxy", "http://other"), ("NO_PROXY", "h.example")].map(|(a, b)| (OsString::from(a), OsString::from(b)));
        let said = |way: &Way| -> Vec<String> {
            let env = environment(&VideoTools { env: given.to_vec(), ..VideoTools::default() }, way, None).into_iter().map(|(a, b)| format!("{}={}", a.display(), b.display()).to_lowercase());
            env.filter(|l| l.contains("_proxy")).collect()
        };
        assert!(said(&Way::Straight).is_empty());
        assert_eq!(said(&Way::System).len(), 2);
        let own = said(&Way::Proxy("socks5://u:p@h:1".into()));
        assert_eq!(own, ["http_proxy=socks5h://u:p@h:1", "https_proxy=socks5h://u:p@h:1", "all_proxy=socks5h://u:p@h:1"]);
    }

    #[test]
    fn a_link_goes_in_letters_every_code_page_has() {
        let said = line_of("https://films.example/смотреть/фильм?имя=ё&b=1#я");
        assert!(said.is_ascii() && said.ends_with('\n') && said.lines().count() == 1, "{said}");
        assert!(said.starts_with("https://films.example/%D1%81") && said.contains("&b=1#%D1%8F"), "{said}");
        assert_eq!(line_of("https://пример.рф/a"), "https://xn--e1afmkfd.xn--p1ai/a\n");
        assert_eq!(line_of("https://h.example/a%20b?c=%D1%8F"), "https://h.example/a%20b?c=%D1%8F\n", "never twice");
    }

    /// The folders stand in variables, and a place that depends on where one stands gives no programs.
    #[test]
    fn folders_go_by_the_environment() {
        let whole = std::env::temp_dir();
        let path = std::env::join_paths([Path::new("."), Path::new("bin"), Path::new(""), &whole]).unwrap();
        let odd = Path::new("/a/100%(title)s $HOME ~");
        let tools = VideoTools { env: vec![("Path".into(), path)], joins: Some("/b/ffmpeg".into()), ..VideoTools::default() };
        let env = environment(&tools, &Way::Straight, Some(odd));
        let of = |name: &str| env.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone()).unwrap();
        assert_eq!(of("Path"), whole.as_os_str());
        assert_eq!((of("BT_VIDEO_TO"), of("BT_VIDEO_FFMPEG")), (odd.into(), "/b/ffmpeg".into()));
        let args = args_to_bring(&VideoPick { formats: vec!["a:b".into()], ..VideoPick::default() }, &Way::Straight, true, None);
        assert!(args.windows(2).any(|a| a == ["--paths", "$BT_VIDEO_TO"]));
        assert!(!args.iter().any(|a| a.contains("format_id)s.%")), "the files have names of ours");
        let (one, two) = (new_ending(), new_ending());
        assert!(one != two && is_parts_ending(&one) && crate::disk::is_ours(&one[1..]));
        assert!(!is_parts_ending(".!qB") && !is_parts_ending(".video-parts") && !is_parts_ending("..\\x.video-parts"));
    }

    #[test]
    fn what_a_page_says_is_not_trusted() {
        for bad in ["x'] --exec", "a/b", "", "a|b", "a'", "a]b", "a,b"] {
            let page = json!({ "formats": [{ "format_id": bad, "protocol": "https" }] });
            assert!(look(page, true, false).is_err(), "{bad}");
        }
        for protocol in ["rtmp", "file", "websocket_frag", "mhtml"] {
            assert!(look(json!({ "formats": [{ "format_id": "1", "protocol": protocol }] }), true, false).is_err());
        }
        assert!(look(json!({ "is_live": true, "formats": [film("1", 720, 1)] }), true, false).unwrap_err().contains("live"));
        let locked = json!({ "formats": [{ "format_id": "1", "protocol": "https", "has_drm": true }] });
        assert!(look(locked, true, false).unwrap_err().contains("protected"));
        assert!(read_page(b"<html>", true, false).is_err() && look(json!({}), true, false).is_err());
        let list = json!({ "_type": "playlist", "entries": [null, { "title": "x", "formats": [film("1", 720, 1)] }] });
        assert_eq!(ids(&look(list, true, false).unwrap()), ["1"]);
        for (title, name) in [("..\\..\\a/b", ".._.._a_b.mp4"), ("", "video.mp4"), ("CON", "_CON.mp4"), ("a\u{202e}b: c?", "ab_ c_.mp4")] {
            assert_eq!(name_for(title, "mp4"), name);
        }
        assert_eq!((stem_of("a.b.webm"), stem_of("v1.2"), stem_of("a")), ("a.b", "v1.2", "a"));
    }

    #[test]
    fn what_would_run_beside_a_program_is_known() {
        assert!(["deno.exe", "Deno.EXE", "node.cmd", "ffprobe", "qjs.exe"].iter().all(|n| runs_beside(n)));
        assert_eq!(runs_beside("version.dll") && runs_beside("a.b.DLL"), cfg!(windows));
        assert!(!["film.mkv", "denoise.exe", "readme.txt"].iter().any(|n| runs_beside(n)));
    }

    #[test]
    fn lines_and_errors_are_read() {
        assert_eq!(read_progress("bt227|1000|NA|137"), Some(("137", Some(1000))));
        assert_eq!(read_progress("\u{1b}[Kbt227|NA|2000.7|a b\r"), Some(("a b", Some(2000))));
        assert_eq!(read_progress("bt227|NA|NA|1"), Some(("1", None)));
        assert_eq!((read_progress("[download] 5%"), read_progress("bt227|1")), (None, None));
        let link = "https://h.example/w?key=geheim";
        let (text, again) = why(&format!("WARNING: x\nERROR: [a] 1: Odd thing at {link} and https://h/x?k=geheim2\n"), link);
        assert!(text.contains("Odd thing") && !text.contains("geheim") && !again, "{text}");
        assert!(why("ERROR: [a] 1: Unable to extract x; please report this issue", link).0.contains("Update yt-dlp"));
        assert!(why("ERROR: unable to download video data: <urlopen error timed out>", link).1);
        assert!(!why("", link).0.is_empty());
        // As the real one said it in January 2027.
        for (said, is, again) in [
            ("WARNING: ffmpeg-location ./no-ffmpeg does not exist! Continuing without ffmpeg\nWARNING: Unsupported features have been detected; extraction will be delegated to ffmpeg\nERROR: m3u8 download detected but ffmpeg could not be found. Please install\nERROR: Unable to download video: [WinError 2] The system cannot find the file specified: 'video.0.mp4.part'", "Only ffmpeg", false),
            ("ERROR: [download] Got error: HTTP Error 404: File not found. Giving up after 1 retries\nERROR: fragment 2 not found, unable to continue", "A part of the video", true),
            ("ERROR: [generic] nope: Unable to download webpage: HTTP Error 404: File not found (caused by <HTTPError 404: File not found>)", "no such page", false),
            ("ERROR: Unsupported URL: http://127.0.0.1:1/page.html", "There is no video on this page", false),
            ("ERROR: [generic] a: Unable to download webpage: HTTPConnection(host='127.0.0.1', port=1): Failed to establish a new connection: [WinError 10061] No connection could be made because the target machine actively refused it (caused by TransportError(\"x\"))", "did not answer", true),
            ("ERROR: [generic] a: Unable to download webpage: HTTPConnection(host='h.invalid', port=80): Failed to resolve 'h.invalid' ([Errno 11001] getaddrinfo failed)", "did not answer", true),
            ("ERROR: [generic] s: Unable to download webpage: HTTPConnectionPool(host='127.0.0.1', port=1): Read timed out. (read timeout=30.0)", "did not answer", true),
            ("ERROR: [generic] plain: Requested format is not available. Use --list-formats for a list of available formats", "this quality", false),
        ] {
            let (text, asks) = why(said, link);
            assert!(text.contains(is) && asks == again, "{said}\n{text}");
        }
        assert_eq!(read_version("2026.11.04\n"), Some((2026, 11, 4)));
        assert_eq!(read_version("2026.11.04.232843"), Some((2026, 11, 4)));
        assert_eq!((read_version("3.12.1"), read_version("nope")), (None, None));
    }
}
