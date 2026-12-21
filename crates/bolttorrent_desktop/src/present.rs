//! How a torrent reads in the list: its colour and its one-line story (ui/src/app/present.ts).

use crate::{
    api::{
        CheckPhase, ContentHint, EngineEvent, EventKind, Kind, StateName, Startup, StartupStep, Torrent,
    },
    format::{bytes, count, duration, percent, ratio},
    i18n::{L, Lang, lang},
    theme::glyph,
};

/// green: giving away; blue: busy (checking, downloading); gray: resting; red: needs a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Green,
    Blue,
    Gray,
    Red,
}

pub fn tone(t: &Torrent) -> Tone {
    match t.state {
        StateName::Seeding => Tone::Green,
        StateName::Checking | StateName::Moving | StateName::Downloading => Tone::Blue,
        StateName::Error => Tone::Red,
        // Waiting for the adapter is not the torrent's fault: the title bar and the graph say
        // it once.
        _ => Tone::Gray,
    }
}

pub fn state_word(t: &Torrent) -> &'static str {
    match t.state {
        StateName::Seeding if t.kind == Kind::Intake => L("seeding", "раздаётся"),
        StateName::Seeding => L("sharing", "отдаёт"),
        StateName::Checking if t.check_waits() => L("waiting for check", "ждёт проверки"),
        StateName::Checking => L("checking", "проверка"),
        StateName::Moving => L("moving files", "перенос файлов"),
        StateName::Downloading => L("downloading", "качается"),
        StateName::Queued => L("queued", "в очереди"),
        StateName::Paused => L("paused", "пауза"),
        StateName::Done => L("done", "готово"),
        StateName::Error => L("error", "ошибка"),
        StateName::WaitingAdapter => L("waiting for adapter", "ждёт адаптер"),
        StateName::WaitingNetwork => L("waiting for network", "ждёт сеть"),
        StateName::Loading => L("waiting to load", "ждёт загрузки"),
    }
}

/// How many full copies were given away (uploaded / chosen size).
pub fn copies(t: &Torrent) -> f64 {
    if t.selected_bytes > 0 {
        t.uploaded_bytes as f64 / t.selected_bytes as f64
    } else {
        0.0
    }
}

fn tracker_host(t: &Torrent) -> Option<&str> {
    t.trackers
        .iter()
        .find(|x| x.error.is_none() && x.contacted)
        .or_else(|| t.trackers.first())
        .map(|x| x.host.as_str())
}

fn peers(t: &Torrent) -> String {
    if t.peers_connected > 0 {
        count(
            t.peers_connected as u64,
            ["peer", "peers"],
            ["пир", "пира", "пиров"],
        )
    } else {
        L("no peers yet", "пиров пока нет").to_owned()
    }
}

fn ordinal(n: u32) -> String {
    let suffix = if (11..=13).contains(&(n % 100)) {
        "th"
    } else {
        ["th", "st", "nd", "rd"]
            .get((n % 10) as usize)
            .unwrap_or(&"th")
    };
    format!("{n}{suffix}")
}

/// "queued, 2nd in line".
fn queued_text(n: Option<u32>) -> String {
    match n {
        Some(n) if n > 0 => match lang() {
            Lang::En => format!("queued, {} in line", ordinal(n)),
            Lang::Ru => format!("в очереди, {n}-я"),
        },
        _ => L("queued", "в очереди").to_owned(),
    }
}

/// Two texts with the same values; picks the one of the current language.
fn l2(en: String, ru: String) -> String {
    match lang() {
        Lang::En => en,
        Lang::Ru => ru,
    }
}

/// Issue #9: the check of its files was paused midway (the engine keeps where it stood). It reads
/// every file again once started: what is whole on disk is not known till then.
pub fn check_paused(t: &Torrent) -> bool {
    t.state == StateName::Paused && t.check.is_some()
}

/// What is on disk waits for a check: its turn has not come, or the check was paused midway. No
/// share of it is shown then, neither the last one nor 0 %: a dash, and the words of
/// [`check_aside`].
pub fn share_unknown(t: &Torrent) -> bool {
    t.check_waits() || check_paused(t)
}

/// A time left would mean nothing now: a dash for it, not the ∞ of a download that stands for
/// want of speed (queued, paused, nobody to download from). Nothing is left (finished, or seeded
/// through the VPN as it is), its files are checked or moved, it is in error, what it has waits
/// for a check, or it waits for its session or its turn to be loaded.
pub fn no_time_left(t: &Torrent) -> bool {
    t.finished
        || t.kind == Kind::Air
        || t.state.on_files()
        || share_unknown(t)
        || matches!(
            t.state,
            StateName::Error
                | StateName::Loading
                | StateName::WaitingNetwork
                | StateName::WaitingAdapter
        )
}

/// A check that reads nothing now, as the details say it: the word, then what follows. The same
/// words in Tablo's status line and under Classic's bars.
pub fn check_aside(t: &Torrent) -> Option<(&'static str, &'static str)> {
    // Short: a narrow column cuts what follows the word.
    if t.check_waits() {
        Some((
            L("Waiting for check", "Ждёт проверки"),
            L("in the line of checks", "в очереди проверок"),
        ))
    } else if check_paused(t) {
        Some((
            L("Check paused", "Проверка на паузе"),
            L("starts over when resumed", "начнётся заново"),
        ))
    } else {
        None
    }
}

/// Issue #9: what the check of the files reads now, as the details say it: the word, then the
/// file and how far into it («Checking» · «Episode 3.mkv, 1.2 GB of 4.0 GB»). A quick check of
/// the saved progress reads a few pieces of each file: it counts them. None while nothing is read.
pub fn check_now(t: &Torrent) -> Option<(&'static str, String)> {
    let c = t.check.as_ref().filter(|_| t.state == StateName::Checking)?;
    let f = c.file.as_ref()?;
    let name = f.path.last().cloned().unwrap_or_default();
    Some(match c.phase {
        CheckPhase::Quick { done, total } => (
            L("Quick check", "Быстрая проверка"),
            l2(
                format!("{name}, piece {done} of {total}"),
                format!("{name}, кусок {done} из {total}"),
            ),
        ),
        CheckPhase::Full | CheckPhase::Waiting => {
            let (a, b) = (bytes(f.checked), bytes(f.length));
            (
                L("Checking", "Проверяется"),
                l2(format!("{name}, {a} of {b}"), format!("{name}, {a} из {b}")),
            )
        }
    })
}

/// The second line of a list row. `queue_no` is the place in line among queued torrents.
pub fn line(t: &Torrent, queue_no: Option<u32>) -> String {
    match t.state {
        StateName::Error => {
            // In the row's lower case, like the other lines; the details say it as a sentence.
            // A torrent's error is its own (files, storage), not a tracker's: a path holding a
            // network word must not read as "the tracker's address was not found".
            return t.error.as_deref().map_or_else(
                || L("error", "ошибка").to_owned(),
                |e| after_colon(&engine_text(e)),
            );
        }
        StateName::Checking if t.check_waits() => {
            // The words of `check_aside`: the row, the details and Classic's pane say the same.
            return L(
                "waiting for check · in the line of checks",
                "ждёт проверки · в очереди проверок",
            )
            .to_owned();
        }
        StateName::Checking => {
            let p = percent(t.check_fraction.unwrap_or(0.0) as f64);
            // A quick check reads a few pieces against the progress saved last time.
            if t.check.as_ref().is_some_and(|c| matches!(c.phase, CheckPhase::Quick { .. })) {
                return l2(
                    format!("quick check · {p}"),
                    format!("быстрая проверка · {p}"),
                );
            }
            return l2(
                format!("checking files · {p}"),
                format!("проверка файлов · {p}"),
            );
        }
        // What it had is not known until the check runs again: no «0 B of 4 GB».
        StateName::Paused if check_paused(t) => {
            return L(
                "check paused · starts over when resumed",
                "проверка на паузе · начнётся заново",
            )
            .to_owned();
        }
        StateName::Moving => {
            let p = percent(t.check_fraction.unwrap_or(0.0) as f64);
            return l2(format!("moving files · {p}"), format!("перенос файлов · {p}"));
        }
        _ => {}
    }
    let mut parts: Vec<String> = Vec::new();
    if t.kind == Kind::Air {
        let sent = bytes(t.uploaded_bytes);
        parts.push(l2(format!("{sent} sent"), format!("отдано {sent}")));
        if t.state == StateName::Paused {
            parts.insert(0, L("paused", "пауза").to_owned());
        } else if t.state != StateName::WaitingAdapter {
            parts.push(peers(t));
        }
        if let Some(host) = tracker_host(t) {
            parts.push(host.to_owned());
        }
        return parts.join(" · ");
    }
    let of = |a: u64, b: u64| {
        let (a, b) = (bytes(a), bytes(b));
        l2(format!("{a} of {b}"), format!("{a} из {b}"))
    };
    let c = ratio(copies(t));
    match t.state {
        StateName::Downloading => {
            parts.push(of(t.progress_bytes, t.selected_bytes));
            if let Some(eta) = t.eta_secs.filter(|_| t.down_bps > 0) {
                let d = crate::format::eta(eta);
                parts.push(l2(format!("{d} left"), format!("ещё {d}")));
            }
            parts.push(peers(t));
        }
        StateName::Queued => {
            parts.push(queued_text(queue_no));
            parts.push(bytes(t.selected_bytes));
        }
        // Its sign and the right column say that it stands.
        StateName::Paused => parts.push(if t.finished {
            l2(
                format!("downloaded, shared {c}"),
                format!("скачано, роздано {c}"),
            )
        } else {
            of(t.progress_bytes, t.selected_bytes)
        }),
        StateName::Seeding => {
            parts.push(match t.ratio_limit {
                Some(limit) => {
                    let limit = ratio(limit as f64);
                    l2(
                        format!("downloaded · seeding to {limit}"),
                        format!("скачано · раздаём до {limit}"),
                    )
                }
                None => match (t.seed_time_limit_mins, t.inactive_limit_mins) {
                    (Some(m), _) => {
                        let d = duration(u64::from(m) * 60);
                        l2(
                            format!("downloaded · seeding for {d} at most"),
                            format!("скачано · раздаём не дольше {d}"),
                        )
                    }
                    (None, Some(m)) => {
                        let d = duration(u64::from(m) * 60);
                        l2(
                            format!("downloaded · seeding until idle for {d}"),
                            format!("скачано · раздаём до простоя в {d}"),
                        )
                    }
                    (None, None) => l2(
                        "downloaded · seeding with no limit".to_owned(),
                        "скачано · раздаём без предела".to_owned(),
                    ),
                },
            });
            if t.peers_connected > 0 {
                parts.push(peers(t));
            }
        }
        StateName::Done => parts.push(l2(
            format!("done · shared {c}, seeding stopped"),
            format!("готово · роздано {c}, раздача остановлена"),
        )),
        // The chip says what is going on; the line keeps the numbers: nothing is lost while it
        // waits to be loaded.
        StateName::WaitingAdapter | StateName::WaitingNetwork | StateName::Loading => {
            // Nothing else in the row says it waits to be loaded: its word first, as a check
            // waiting its turn has («ждёт проверки · …»).
            if t.state == StateName::Loading {
                parts.push(state_word(t).to_owned());
            }
            parts.push(if t.finished {
                l2(
                    format!("downloaded · shared {c}"),
                    format!("скачано · роздано {c}"),
                )
            } else {
                of(t.progress_bytes, t.selected_bytes)
            })
        }
        StateName::Error | StateName::Checking | StateName::Moving => {}
    }
    if t.note.is_some() {
        // The details say which file and why.
        parts.push(L("a moved file's original stays", "оригинал перенесённого файла остался").to_owned());
    }
    parts.join(" · ")
}

/// A tracker's or a torrent's error in plain words. Network errors come from the OS in its own
/// wording, and the common ones read better said simply; the rest goes through
/// [`engine_text`]. Where a view keeps the original in a tooltip, it stays there.
pub fn human_error(text: &str) -> String {
    let host = text
        .split_once(" · ")
        .map(|(h, _)| h)
        .filter(|h| !h.is_empty() && !h.contains(char::is_whitespace) && !h.contains('·'));
    let say = |s: &str| match host {
        Some(h) => format!("{h}: {s}"),
        None => s.to_owned(),
    };
    let rest = match host {
        Some(h) => &text[h.len() + " · ".len()..],
        None => text,
    };
    // A torrent's own trouble first: its text may mention a path or a size that looks like a
    // network word.
    if let Some(s) = whole_text(rest) {
        return say(&s);
    }
    let t = rest.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| t.contains(w));
    if has(&["actively refused", "10061", "connection refused"]) {
        return say(L(
            "the tracker refuses connections",
            "трекер не принимает соединения",
        ));
    }
    if has(&["timed out", "timedout", "time out", "timeout", "10060"]) {
        return say(L(
            "the tracker did not answer in time",
            "трекер не ответил вовремя",
        ));
    }
    if has(&[
        "no such host",
        "failed to lookup",
        "looking up",
        "dns",
        "name resolution",
        "11001",
    ]) {
        return say(L(
            "the tracker's address was not found",
            "не найден адрес трекера",
        ));
    }
    if has(&["certificate", "tls", "ssl"]) {
        return say(L(
            "secure connection failed",
            "ошибка защищённого соединения",
        ));
    }
    if has(&["unreachable", "10051", "10065"]) {
        return say(L("the tracker can't be reached", "трекер недоступен"));
    }
    if has(&["reset by peer", "10054", "broken pipe"]) {
        return say(L(
            "the tracker dropped the connection",
            "трекер оборвал соединение",
        ));
    }
    // The tracker answered, but with an error of its own: its words are kept.
    if let Some(code) = rest.strip_prefix("tracker responded with HTTP ") {
        return say(&l2(
            format!("the tracker answered with HTTP {code}"),
            format!("трекер ответил ошибкой HTTP {code}"),
        ));
    }
    let refusal = rest
        .strip_prefix("tracker returned failure. Failure reason: ")
        .or_else(|| rest.strip_prefix("remote errored: "));
    if let Some(why) = refusal {
        return say(&l2(
            format!("the tracker refused: {why}"),
            format!("трекер отказал: {why}"),
        ));
    }
    say(&engine_text(rest))
}

/// The download session's start with its list (issue #12): the title bar, the status bar, the
/// big card and the tray say its step and how far it got, so a long start does not look like a
/// hang. «Loading torrents 1250 / 3163 · 40%».
pub fn startup_text(s: &Startup) -> String {
    let (done, total) = (s.done.min(s.total), s.total);
    let part = percent(startup_part(s).into());
    match (s.step, lang()) {
        (StartupStep::Opening, Lang::En) => "Opening the network…".to_owned(),
        (StartupStep::Opening, Lang::Ru) => "Открываем сеть…".to_owned(),
        (StartupStep::Loading, Lang::En) => format!("Loading torrents {done} / {total} · {part}"),
        (StartupStep::Loading, Lang::Ru) => format!("Загружаем торренты: {done} из {total} · {part}"),
        (StartupStep::Checking, Lang::En) => format!("Checking torrents {done} / {total} · {part}"),
        (StartupStep::Checking, Lang::Ru) => format!("Проверяем торренты: {done} из {total} · {part}"),
    }
}

/// Its short form, for a narrow title bar: «1250 / 3163».
pub fn startup_short(s: &Startup) -> String {
    match s.step {
        StartupStep::Opening => L("Opening…", "Открываем…").to_owned(),
        _ => format!("{} / {}", s.done.min(s.total), s.total),
    }
}

/// How far its step got, 0..=1, for a bar: none while the session opens.
pub fn startup_part(s: &Startup) -> f32 {
    match s.step {
        StartupStep::Opening => 0.0,
        _ => s.done.min(s.total) as f32 / s.total.max(1) as f32,
    }
}

/// The rest of it, for a tooltip: the time left, the download it is at, and where the downloads
/// are. «About 2 min left · now: Ubuntu 24.04» and «Waiting to load 1913 · waiting for check
/// 12 · checking 2 · ready 1100 · seeding 136».
pub fn startup_details(s: &Startup) -> String {
    let mut now = Vec::new();
    if let Some(secs) = s.eta_secs {
        now.push(match lang() {
            Lang::En => format!("About {} left", duration(secs.max(1))),
            Lang::Ru => format!("Осталось около {}", duration(secs.max(1))),
        });
    }
    if let Some(name) = &s.current {
        now.push(format!("{} {name}", L("now:", "сейчас:")));
    }
    let where_ = [
        (s.load_waiting, L("waiting to load", "ждут загрузки")),
        (s.check_waiting, L("waiting for check", "ждут проверки")),
        (s.checking, L("checking", "проверяются")),
        (s.ready, L("ready", "готовы")),
        (s.seeding, L("seeding", "раздаются")),
    ]
    .into_iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, what)| format!("{what} {n}"))
    .collect::<Vec<_>>()
    .join(" · ");
    let mut lines: Vec<String> = Vec::new();
    if !now.is_empty() {
        lines.push(upper_first(&now.join(" · ")));
    }
    if !where_.is_empty() {
        lines.push(upper_first(&where_));
    }
    lines.join("\n")
}

/// What the engine said (an error, a notice), in the reader's words. The engine writes
/// English, as a chain of reasons "outer: inner: cause"; in Russian each link it sends often
/// is said in Russian, and a link it does not know keeps the engine's words (a reason in
/// English beats none). A path or a name in it stays as it is.
pub fn engine_text(text: &str) -> String {
    let text = text.trim();
    if let Some(s) = whole_text(text) {
        return s;
    }
    if lang() == Lang::En {
        return text.to_owned();
    }
    let parts: Vec<String> = text
        .split(": ")
        .enumerate()
        .map(|(i, part)| match ru_part(part) {
            // Only the first link starts the sentence.
            Some(ru) if i > 0 => after_colon(&ru),
            Some(ru) => ru,
            None => part.to_owned(),
        })
        .collect();
    parts.join(": ")
}

/// `s` to follow a colon: its first letter in lower case, unless it starts a name or an
/// abbreviation ("HTTP", "TorrentVPN", "E:\").
pub fn after_colon(s: &str) -> String {
    let word = s.split_whitespace().next().unwrap_or("");
    let mut chars = word.chars();
    let plain = matches!(
        (chars.next(), chars.next()),
        (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase()
    ) && !chars.any(char::is_uppercase);
    if !plain {
        return s.to_owned();
    }
    let mut chars = s.chars();
    chars
        .next()
        .map(|a| a.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The engine's messages that are one sentence with colons inside, which [`engine_text`] must
/// not cut at them: they are said whole, in English too where the engine's numbers would read
/// badly (raw byte counts).
fn whole_text(text: &str) -> Option<String> {
    // librqbit, a torrent set to seed only whose files are gone or changed.
    if let Some(rest) = text.strip_prefix("The files do not match the torrent: verified ") {
        let (done, rest) = rest.split_once(" of ")?;
        let (total, _) = rest.split_once(" bytes")?;
        let (done, total) = (bytes(done.parse().ok()?), bytes(total.parse().ok()?));
        return Some(l2(
            format!(
                "The files do not match the torrent: {done} of {total} verified. Choose the folder with the complete original files and check again"
            ),
            format!(
                "Файлы не совпадают с торрентом: сверено {done} из {total}. Укажите папку с полными исходными файлами и проверьте снова"
            ),
        ));
    }
    if lang() == Lang::Ru && text.trim_end_matches('.') == "Expected a magnet: link" {
        return Some("Нужна magnet-ссылка".to_owned());
    }
    // bolttorrent_core's check of a folder for Air (`Analysis::problem`).
    if lang() == Lang::Ru
        && let Some(rest) = text.strip_prefix("In ")
        && let Some((folder, rest)) = rest.split_once(", found ")
        && let Some((found, rest)) = rest.split_once(" of ")
        && let Some((total, rest)) = rest.split_once(" files. ")
    {
        let n: u64 = total.parse().ok()?;
        let files = if n % 10 == 1 && n % 100 != 11 {
            "файла"
        } else {
            "файлов"
        };
        let list = |s: &str| match s.rsplit_once(" and ") {
            Some((head, more)) => match more.strip_suffix(" more") {
                Some(k) => format!("{head} и ещё {k}"),
                None => s.to_owned(),
            },
            None => s.to_owned(),
        };
        let parts: Vec<String> = rest
            .split("; ")
            .map(|part| {
                if let Some(names) = part.strip_prefix("missing files: ") {
                    format!("нет файлов: {}", list(names))
                } else if let Some(names) = part.strip_prefix("size mismatch: ") {
                    format!("другой размер: {}", list(names))
                } else {
                    part.to_owned()
                }
            })
            .collect();
        let parts = upper_first(&parts.join("; "));
        return Some(format!(
            "В {folder} найдено {found} из {total} {files}. {parts}"
        ));
    }
    // A port fallback ("Air port 51413 is reserved or in use. Using port 50122."; without
    // "Air" for the regular network, and with "Intake" in journals up to 2.2.0).
    if lang() == Lang::Ru
        && let Some((of, rest)) = text.split_once(" is reserved or in use. Using port ")
        && let Some((whose, old)) = of.rsplit_once(' ')
    {
        let new = rest.trim_end_matches('.');
        let tab = match whose {
            "Air port" => "Эфир",
            "Port" | "Intake port" => "BoltTorrent",
            _ => return None,
        };
        return Some(if cfg!(target_os = "macos") {
            format!("Порт {old} занят: {tab} слушает порт {new}")
        } else {
            format!("Порт {old} занят или зарезервирован Windows: {tab} слушает порт {new}")
        });
    }
    None
}

/// `s` with its first letter in upper case.
fn upper_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(a) => a.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// One link of the engine's chain of reasons, in Russian; None for one not known here.
fn ru_part(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('.');
    // What a move of single files left (bolttorrent_core's engine/moves/files.rs): the reason
    // first, then the way out.
    const LEFT: &[(&str, &str)] = &[
        (
            ". Close the program that holds it, or delete it yourself; Check again tries at once",
            ". Закройте программу, которая его держит, или удалите его сами; «Проверить снова» \
             попробует сразу",
        ),
        // Of a download taken off the list: nothing to check again.
        (
            ". Close the program that holds it, or delete it yourself",
            ". Закройте программу, которая его держит, или удалите его сами",
        ),
        (". Delete it if you do not need it", ". Удалите его, если он не нужен"),
        (
            ". Its other files move once that is done; Check again tries at once",
            ". Остальные файлы перенесутся после этого; «Проверить снова» попробует сразу",
        ),
    ];
    for (en, ru) in LEFT {
        if let Some(why) = s.strip_suffix(en) {
            let why = ru_part(why).unwrap_or_else(|| why.to_owned());
            return Some(format!("{why}{ru}"));
        }
    }
    const FIXED: &[(&str, &str)] = &[
        ("Engine stopped", "Движок остановлен"),
        // What a move of single files left (bolttorrent_core's engine/moves).
        ("A move of its files cannot be ended", "Перенос файлов не удаётся закончить"),
        (
            "The original of a moved file is still open in another program. Try again in a few \
             minutes",
            "Оригинал перенесённого файла ещё открыт в другой программе. Попробуйте через \
             несколько минут",
        ),
        (
            "its copy was renamed or moved since, so it is not deleted",
            "его копию с тех пор переименовали или перенесли, поэтому он не удалён",
        ),
        (
            "the file has another name in the torrent now, so it is not deleted",
            "у файла теперь другое имя в торренте, поэтому он не удалён",
        ),
        (
            "the download has its file there again, so it is not deleted",
            "загрузка снова держит там свой файл, поэтому он не удалён",
        ),
        // The import from qBittorrent (bolttorrent_services::qb_import).
        (
            "qBittorrent is open. Close it first",
            "qBittorrent открыт. Сначала закройте его",
        ),
        (
            "it saves its list when it quits",
            "он сохраняет список при выходе",
        ),
        ("The import is already running", "Перенос уже идёт"),
        (
            "There is no qBittorrent on this computer",
            "На этом компьютере нет qBittorrent",
        ),
        ("qBittorrent's list is empty", "Список qBittorrent пуст"),
        // BEP 52 (v2 and hybrid torrents) and the torrent creator.
        ("Torrent creation cancelled", "Создание торрента отменено"),
        ("Invalid web seed URL", "Неверный адрес веб-сида"),
        ("Magnet link has no info hash", "В magnet-ссылке нет хеша"),
        (
            "no peer sent the v2 piece layers of this torrent",
            "ни один пир не прислал хеши v2 этого торрента",
        ),
        (
            "the peers did not send all piece layers",
            "пиры прислали не все хеши v2",
        ),
        (
            "a v2 torrent needs a piece size that is a power of two of at least 16 KiB",
            "торренту v2 нужен размер куска — степень двойки, не меньше 16 КБ",
        ),
        // Renaming files of a download (bolttorrent_core::disk) and the piece order.
        ("Type a name", "Введите имя"),
        (
            "A name cannot contain any of \\/:*?\"<>|",
            "В имени не может быть знаков \\/:*?\"<>|",
        ),
        (
            "A name cannot contain control characters",
            "В имени не может быть управляющих символов",
        ),
        (
            "A name cannot end with a dot or a space",
            "Имя не может кончаться точкой или пробелом",
        ),
        (
            "A name cannot end with .!qB, which marks unfinished files",
            "Имя не может кончаться на .!qB: так помечаются недокачанные файлы",
        ),
        ("The name is too long", "Слишком длинное имя"),
        (
            "Choose a file or a folder to rename",
            "Выберите файл или папку",
        ),
        (
            "No such file or folder in the torrent",
            "В торренте нет такого файла или папки",
        ),
        (
            "Air only seeds, it has no pieces to download",
            "Эфир только раздаёт, качать ему нечего",
        ),
        (
            "Files seeded in Air are never renamed. Air seeds your originals as they are",
            "Файлы Эфира не переименовываются: Эфир раздаёт ваши оригиналы как есть",
        ),
        ("Internal error", "Внутренняя ошибка"),
        ("Torrent error", "Ошибка торрента"),
        ("Torrent not found in the list", "Раздачи нет в списке"),
        (
            "Torrent is not open in the session",
            "Раздача не открыта в сессии",
        ),
        (
            "The torrent is not open in the session yet. Try again in a moment",
            "Раздача ещё не открыта в сессии. Попробуйте чуть позже",
        ),
        (
            "The download waits for its turn to load. Try again in a moment",
            "Загрузка ждёт своей очереди при запуске. Попробуйте чуть позже",
        ),
        ("Torrent is not running", "Раздача не запущена"),
        ("Torrent is still being checked", "Раздача ещё проверяется"),
        ("Torrent is in an error state", "У раздачи ошибка"),
        ("Torrent metadata unavailable", "Нет данных торрента"),
        (
            "Could not add torrent to the session",
            "Не удалось добавить торрент в сессию",
        ),
        ("Could not pause torrent", "Не удалось поставить на паузу"),
        ("Could not start torrent", "Не удалось запустить"),
        (
            "Saved .torrent file does not match the record",
            "Сохранённый .torrent-файл не совпадает с записью",
        ),
        (
            "The .torrent file contains no files",
            "В .torrent-файле нет файлов",
        ),
        ("File not found", "Не найден файл"),
        ("File not found in torrent", "Такого файла нет в торренте"),
        ("Path not found", "Путь не найден"),
        ("Invalid path", "Неверный путь"),
        ("Invalid magnet link", "Неверная magnet-ссылка"),
        ("Expected a magnet", "Нужна magnet-ссылка"),
        (
            "Magnet link has no BitTorrent v1 info hash",
            "В magnet-ссылке нет хеша BitTorrent v1",
        ),
        (
            "Could not fetch magnet metadata within 60 seconds",
            "За минуту никто не прислал список файлов",
        ),
        (
            "Could not fetch magnet metadata",
            "Не удалось получить данные по magnet-ссылке",
        ),
        (
            "The session did not return magnet metadata",
            "Сессия не вернула данные по magnet-ссылке",
        ),
        (
            "Could not download .torrent file",
            "Не удалось скачать .torrent-файл",
        ),
        (
            "The server did not send the .torrent file within 60 seconds",
            "Сервер не прислал .torrent-файл за 60 секунд",
        ),
        (
            "The link gives something other than a .torrent file, most often a web page or a sign-in page",
            "По ссылке не .torrent-файл, а что-то другое, чаще всего веб-страница или страница входа",
        ),
        ("Corrupt .torrent file", "Повреждённый .torrent-файл"),
        ("Could not start the download session", "Сеть не запустилась"),
        // As journals up to 2.2.0 have it.
        ("Could not start Intake session", "Сеть не запустилась"),
        ("Could not start session", "Сессия не запустилась"),
        (
            "Could not find a free TCP and UDP port",
            "Не нашлось свободного порта TCP и UDP",
        ),
        ("Adapter address changed", "Сменился адрес адаптера"),
        (
            "Choose an adapter or use system routing",
            "Выберите адаптер или обычную маршрутизацию",
        ),
        (
            "Binding to a network adapter is available only on Windows",
            "Привязка к адаптеру есть только в Windows",
        ),
        ("Could not create torrent", "Не удалось создать торрент"),
        (
            "Torrent created but could not be added to Air",
            "Торрент создан, но в Эфир не добавился",
        ),
        (
            "Torrent created but could not be added to the list",
            "Торрент создан, но в список не добавился",
        ),
    ];
    if let Some((_, ru)) = FIXED.iter().find(|(en, _)| *en == s) {
        return Some((*ru).to_owned());
    }
    if let Some(ru) = crate::engine_ru::say(s) {
        return Some(ru);
    }
    // bolttorrent_core's sizes: "Not enough room in D:\\ (12.4 GB needed, 3.1 GB free)".
    if let Some((folder, sizes)) = s
        .strip_prefix("Not enough room in ")
        .and_then(|r| r.strip_suffix(" free)")?.rsplit_once(" ("))
        && let Some((needed, free)) = sizes.split_once(" needed, ")
    {
        let ru = |size: &str| {
            let mut size = size.replace('.', ",").replace(' ', "\u{a0}");
            for (en, ru) in [("TB", "ТБ"), ("GB", "ГБ"), ("MB", "МБ"), ("KB", "КБ"), ("B", "Б")] {
                if let Some(n) = size.strip_suffix(en) {
                    size = format!("{n}{ru}");
                    break;
                }
            }
            size
        };
        return Some(format!(
            "В {folder} не хватает места: нужно {}, свободно {}",
            ru(needed),
            ru(free)
        ));
    }
    // What follows these is a path or a name, kept as it is.
    const LEAD: &[(&str, &str)] = &[
        ("Could not read ", "Не удалось прочитать "),
        ("Could not save ", "Не удалось сохранить "),
        ("Could not create ", "Не удалось создать "),
        ("Could not move ", "Не удалось переместить "),
        ("Could not copy ", "Не удалось скопировать "),
        ("Could not delete ", "Не удалось удалить "),
        ("Could not write ", "Не удалось записать "),
        ("error writing to ", "Не удалось записать "),
        ("Could not check ", "Не удалось проверить "),
        ("Air already seeds it from ", "Она уже раздаётся через VPN из "),
        ("Invalid .torrent file", "Неверный .torrent-файл"),
        (
            "Could not open a free TCP and UDP port",
            "Не нашлось свободного порта TCP и UDP",
        ),
        ("Could not open ", "Не удалось открыть "),
        (
            "The original of a moved file stays at ",
            "Не удалён оригинал перенесённого файла ",
        ),
    ];
    for (en, ru) in LEAD {
        if let Some(rest) = s.strip_prefix(en) {
            return Some(match *en {
                // The parser's detail and the session's name add nothing in Russian.
                "Invalid .torrent file" | "Could not open a free TCP and UDP port" => {
                    (*ru).to_owned()
                }
                _ => format!("{ru}{rest}"),
            });
        }
    }
    let between = |pre: &str, post: &str| {
        s.strip_prefix(pre)
            .and_then(|r| r.strip_suffix(post))
            .map(str::to_owned)
    };
    if let Some(name) = between("Adapter \"", "\" not found") {
        return Some(format!("Адаптер {name} не найден"));
    }
    if let Some(name) = between("Adapter \"", "\" is down") {
        return Some(format!("Адаптер {name} отключён"));
    }
    if let Some(name) = between("Adapter \"", "\" has no IP address")
        .or_else(|| between("Adapter \"", "\" has no IPv4 address"))
    {
        return Some(format!("У адаптера {name} нет IP-адреса"));
    }
    if let Some(name) = between("Adapter \"", "\"") {
        return Some(format!("Адаптер {name}"));
    }
    if let Some(line) = between(
        "The port is set in config.toml (",
        "). Change it there and restart BoltTorrent",
    ) {
        return Some(format!(
            "Порт задан в\u{a0}config.toml ({line}). Смените его там и перезапустите BoltTorrent"
        ));
    }
    if let Some(path) = between("error opening ", " in read/write mode") {
        return Some(format!("Не удалось открыть {path}"));
    }
    if let Some(name) = between("The torrent already has a file named \"", "\"") {
        return Some(format!("В торренте уже есть файл «{name}»"));
    }
    if let Some(name) = between("\"", "\" would be both a file and a folder") {
        return Some(format!("«{name}» стал бы сразу и файлом, и папкой"));
    }
    if let Some(name) = between("\"", "\" is reserved by Windows") {
        return Some(format!("Имя «{name}» занято Windows"));
    }
    if let Some(name) = between("\"", "\" cannot be used as a name") {
        return Some(format!("«{name}» не годится в имя"));
    }
    if s == "Every file the magnet link chooses has an excluded name, so there is nothing to download" {
        return Some(
            "Все файлы, выбранные в магнет-ссылке, попадают под исключённые имена — скачивать нечего"
                .to_owned(),
        );
    }
    if let Some(path) = between(
        "",
        " is on a drive without a Recycle Bin, so nothing was deleted. Delete the files by hand, or choose \"Permanently, at once\" in Settings → Downloads",
    ) {
        return Some(format!(
            "{path} на диске без корзины, поэтому ничего не удалено. Удалите файлы вручную или выберите «Сразу насовсем» в\u{a0}настройках загрузок"
        ));
    }
    if let Some(path) = between("", " already exists. Choose a different name") {
        return Some(format!("{path} уже есть. Выберите другое имя"));
    }
    if let Some((path, name)) = s.split_once(" is being seeded in Air (").and_then(|(path, rest)| {
        rest.strip_suffix("). Choose a different name")
            .map(|name| (path, name))
    }) {
        return Some(format!(
            "{path} раздаётся в Эфире («{name}»). Выберите другое имя"
        ));
    }
    if let Some((path, name)) =
        s.split_once(" is being seeded in Air (")
            .and_then(|(path, rest)| {
                rest.strip_suffix("). The download would overwrite it. Choose a different folder")
                    .map(|name| (path, name))
            })
    {
        return Some(format!(
            "{path} раздаётся в Эфире («{name}»): загрузка перезапишет его. Выберите другую папку"
        ));
    }
    if let Some((path, name)) =
        s.split_once(" belongs to the download \"")
            .and_then(|(path, rest)| {
                rest.strip_suffix("\". Remove it from the list first and keep its files")
                    .map(|name| (path, name))
            })
    {
        return Some(format!(
            "{path} принадлежит загрузке «{name}». Сначала уберите её из списка, оставив файлы"
        ));
    }
    os_error(s).map(str::to_owned)
}

/// Windows' own reason ("Access is denied. (os error 5)") in Russian, for the codes the engine
/// meets on files and sockets.
fn os_error(s: &str) -> Option<&'static str> {
    let code = s
        .rsplit_once("(os error ")?
        .1
        .strip_suffix(')')?
        .parse::<u32>()
        .ok()?;
    // A Mac's own numbers end before 110.
    if cfg!(target_os = "macos") && code < 110 {
        return mac_error(code);
    }
    Some(match code {
        2 => "файл не найден",
        3 => "папка не найдена",
        5 => "нет доступа",
        21 => "диск не готов",
        32 | 33 => "файл занят другой программой",
        39 | 112 => "на диске нет места",
        10013 => "Windows не даёт открыть этот порт",
        10048 => "порт уже занят",
        10051 | 10065 => "сеть недоступна",
        10054 => "соединение оборвано",
        10060 => "нет ответа вовремя",
        10061 => "соединение отклонено",
        11001 => "адрес не найден",
        _ => return None,
    })
}

/// The same for a Mac's numbers (`errno`).
fn mac_error(code: u32) -> Option<&'static str> {
    Some(match code {
        1 | 13 => "нет доступа",
        2 => "файл не найден",
        5 => "ошибка чтения или записи диска",
        16 | 26 => "файл занят другой программой",
        17 => "такой файл уже есть",
        20 => "это не папка",
        27 => "файл слишком большой для этого диска",
        28 | 69 => "на диске нет места",
        30 => "диск только для чтения",
        48 => "порт уже занят",
        49 => "у Мака нет такого адреса",
        50 | 51 | 64 | 65 => "сеть недоступна",
        54 => "соединение оборвано",
        60 => "нет ответа вовремя",
        61 => "соединение отклонено",
        63 => "слишком длинное имя",
        _ => return None,
    })
}

/// Whether a torrent's error is about its files: gone, moved or changed.
pub fn files_missing(error: &str) -> bool {
    let e = error.to_lowercase();
    [
        "files do not match the torrent",
        "missing files",
        "missing or unreadable",
        "files are missing",
        "files are not in ",
    ]
    .iter()
    .any(|w| e.contains(w))
}

/// The adapter went away: what it was and that Air stopped, like the torrent's journal says.
fn adapter_lost(reason: &str) -> String {
    let between = |pre: &str, post: &str| {
        reason
            .strip_prefix(pre)
            .and_then(|r| r.strip_suffix(post))
            .map(str::to_owned)
    };
    if let Some(n) = between("Adapter \"", "\" not found") {
        return l2(
            format!("Adapter {n} went away: Air stopped"),
            format!("Адаптер {n} пропал: Эфир встал"),
        );
    }
    if let Some(n) = between("Adapter \"", "\" is down") {
        return l2(
            format!("Adapter {n} is down: Air stopped"),
            format!("Адаптер {n} отключился: Эфир встал"),
        );
    }
    if let Some(n) = between("Adapter \"", "\" has no IP address")
        .or_else(|| between("Adapter \"", "\" has no IPv4 address"))
    {
        return l2(
            format!("Adapter {n} lost its address: Air stopped"),
            format!("Адаптер {n} потерял адрес: Эфир встал"),
        );
    }
    if reason == "Adapter address changed" {
        return L(
            "The adapter's address changed: Air restarted",
            "Адрес адаптера сменился: Эфир перезапустился",
        )
        .to_owned();
    }
    // Any other reason is Windows' own wording: in English it says more than nothing.
    l2(
        format!("The adapter went away: Air stopped ({reason})"),
        "Адаптер пропал: Эфир встал".to_owned(),
    )
}

/// "5 full copies given away" / "Отдано 5 полных копий"; one copy is the first. A milestone that
/// opens a rank names it: "10 full copies given away: a Tree now".
pub fn copies_given(n: u32) -> String {
    let given = if n <= 1 {
        L("First full copy given away", "Ушла первая полная копия").to_owned()
    } else {
        let w = crate::i18n::plural(
            u64::from(n),
            ["full copy", "full copies"],
            ["полная копия", "полные копии", "полных копий"],
        );
        let n = crate::views::classic::grouped(u64::from(n));
        match lang() {
            Lang::En => format!("{n} {w} given away"),
            Lang::Ru => format!("Отдано {n} {w}"),
        }
    };
    match (crate::miles::Rank::opened_by(n.max(1)), lang()) {
        (Some(r), Lang::En) => format!("{given}: a {} now", r.name()),
        (Some(r), Lang::Ru) => format!("{given}: теперь {}", r.name()),
        (None, _) => given,
    }
}

/// A spell of uploading: "Sent 41 GB in 6 h 22 min, up to 9 peers".
pub fn spell_text(s: &crate::api::UploadSpell) -> String {
    let (b, d) = (bytes(s.bytes), duration(s.secs.max(1)));
    let peers = if s.peers > 0 {
        let n = count(
            u64::from(s.peers),
            ["peer", "peers"],
            ["пира", "пиров", "пиров"],
        );
        match lang() {
            Lang::En => format!(", up to {n}"),
            Lang::Ru => format!(", до {n}"),
        }
    } else {
        String::new()
    };
    match lang() {
        Lang::En => format!("Sent {b} in {d}{peers}"),
        Lang::Ru => format!("Отдано {b} за {d}{peers}"),
    }
}

/// What an engine event says. The engine writes English; in Russian the plain events get their
/// own words, and the ones that carry a detail (a tracker's error, a port, the adapter's
/// reason) say it in Russian too where it is known.
pub fn event_text(e: &EngineEvent) -> String {
    match e.kind {
        EventKind::Copies => {
            return copies_given(e.text.trim().parse().unwrap_or(2));
        }
        EventKind::FirstCopy => return copies_given(1),
        EventKind::Upload => {
            if let Some(s) = crate::api::UploadSpell::parse(&e.text) {
                return spell_text(&s);
            }
        }
        _ => {}
    }
    if lang() == Lang::Ru {
        if e.kind == EventKind::RatioReached {
            return share_limit_ru(&e.text);
        }
        let plain = match e.kind {
            EventKind::AdapterBack => Some("Адаптер снова на месте"),
            EventKind::CheckDone => Some("Файлы проверены"),
            EventKind::DownloadDone => Some("Скачано"),
            EventKind::Added => Some("Добавлено"),
            EventKind::Removed => Some("Убрано"),
            _ => None,
        };
        if let Some(p) = plain {
            return p.to_owned();
        }
    }
    match e.kind {
        EventKind::AdapterLost => adapter_lost(e.text.trim()),
        // A torrent's error is its own (files, storage), not a tracker's: see `line`.
        EventKind::PortFallback | EventKind::SessionError | EventKind::TorrentError => {
            engine_text(&e.text)
        }
        _ => human_error(&e.text),
    }
}

/// A share limit event in Russian: which limit, and what was done ("Ratio limit reached ·
/// removing" and the like, see `bolttorrent_core::share`).
fn share_limit_ru(text: &str) -> String {
    let limit = if text.starts_with("Seeding time") {
        "Раздача шла отведённое время"
    } else if text.starts_with("Inactive") {
        "Раздача простаивала отведённое время"
    } else {
        "Роздано до предела"
    };
    let done = if text.ends_with("removing with files") {
        " · убрано вместе с файлами"
    } else if text.ends_with("removing") {
        " · убрано из списка"
    } else if text.ends_with("super seeding on") {
        " · включён суперсид"
    } else {
        ""
    };
    format!("{limit}{done}")
}

/// Which events belong on the graph and the journal of a tab.
pub fn event_for(e: &EngineEvent, kind: Kind, kind_of: impl Fn(&str) -> Option<Kind>) -> bool {
    // The adapter is Air's alone, so its comings and goings stay off Intake's graph and journal.
    let Some(hash) = &e.info_hash else {
        return match e.scope {
            Some(scope) => scope == kind,
            None => !e.kind.is_adapter() || kind == Kind::Air,
        };
    };
    match kind_of(hash) {
        Some(k) => k == kind,
        None => matches!(e.kind, EventKind::Removed | EventKind::Added),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventTone {
    Red,
    Gray,
    Green,
    Blue,
    Amber,
}

pub fn event_tone(e: &EngineEvent) -> EventTone {
    match e.kind {
        EventKind::AdapterLost | EventKind::TorrentError | EventKind::SessionError => {
            EventTone::Red
        }
        EventKind::TrackerError => EventTone::Amber,
        EventKind::FirstCopy
        | EventKind::Copies
        | EventKind::AdapterBack
        | EventKind::CheckDone => EventTone::Green,
        EventKind::DownloadDone | EventKind::Added => EventTone::Blue,
        _ => EventTone::Gray,
    }
}

/// The file type icon of a library tile.
pub fn content_glyph(c: ContentHint) -> char {
    match c {
        ContentHint::Video => glyph::VIDEO,
        ContentHint::Audio => glyph::MUSIC,
        ContentHint::Image => glyph::PHOTO,
        ContentHint::Archive => glyph::ZIP,
        ContentHint::Disk => glyph::DISC,
        ContentHint::Book => glyph::BOOK,
        ContentHint::App => glyph::CODE,
        ContentHint::Other => glyph::DOCUMENT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        api::{Backend, demo::DemoBackend},
        i18n::{TEST_LOCK, set_lang},
    };

    #[test]
    fn rows_tell_their_story() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let demo = DemoBackend::without_clock(Default::default());
        let snap = futures::executor::block_on(demo.snapshot()).unwrap();
        let by = |name: &str| {
            snap.torrents
                .iter()
                .find(|t| t.name.starts_with(name))
                .unwrap()
        };
        let blender = by("Blender");
        assert_eq!(tone(blender), Tone::Green);
        assert_eq!(state_word(blender), "sharing");
        let l = line(blender, None);
        assert!(l.ends_with(" · 5 peers · tracker.opentrackr.org"), "{l}");
        assert_eq!(
            line(by("Shareware"), None),
            "the files do not match the torrent: 2.0\u{a0}GB of 2.4\u{a0}GB verified. Choose \
             the folder with the complete original files and check again"
        );
        assert!(files_missing(by("Shareware").error.as_deref().unwrap()));
        assert_eq!(line(by("Live recordings"), None), "checking files · 42%");
        assert!(line(by("Fedora"), Some(2)).starts_with("queued, 2nd in line · "));
        assert_eq!(ordinal(11), "11th");
        assert_eq!(ordinal(22), "22nd");
    }

    /// Issue #9: the details name the file the check reads and how far into it it is.
    #[test]
    fn the_check_names_the_file_it_reads() {
        use crate::api::{CheckRow, CheckingFile};
        let _g = TEST_LOCK.lock();
        let mut t = crate::views::list::sort::tests::torrent("a", Kind::Air, StateName::Checking);
        assert_eq!(check_now(&t), None, "the engine said nothing");
        let file = CheckingFile {
            index: 3,
            path: vec!["Live".to_owned(), "03 — Encore.flac".to_owned()],
            checked: 512 * 1024 * 1024,
            length: 2048 * 1024 * 1024,
        };
        t.check = Some(CheckRow {
            phase: CheckPhase::Full,
            file: Some(file.clone()),
        });
        set_lang(Lang::En);
        assert_eq!(
            check_now(&t),
            Some((
                "Checking",
                "03 — Encore.flac, 512\u{a0}MB of 2.0\u{a0}GB".to_owned()
            ))
        );
        set_lang(Lang::Ru);
        t.check = Some(CheckRow {
            phase: CheckPhase::Quick { done: 12, total: 70 },
            file: Some(file),
        });
        assert_eq!(
            check_now(&t),
            Some((
                "Быстрая проверка",
                "03 — Encore.flac, кусок 12 из 70".to_owned()
            ))
        );
        set_lang(Lang::En);
        // Paused, the torrent is not being checked: the details say so instead.
        t.state = StateName::Paused;
        assert_eq!(check_now(&t), None);
    }

    /// A download not loaded yet at a start says so in its row, as one waiting for its check does,
    /// and keeps what it had: its share is known, unlike that of a check that has not run.
    #[test]
    fn a_download_waiting_to_load_says_so_and_keeps_its_numbers() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t = crate::views::list::sort::tests::torrent("a", Kind::Intake, StateName::Loading);
        (t.selected_bytes, t.progress_bytes) = (922 << 20, 378 << 20);
        assert_eq!(line(&t, None), "waiting to load · 378\u{a0}MB of 922\u{a0}MB");
        set_lang(Lang::Ru);
        assert_eq!(line(&t, None), "ждёт загрузки · 378\u{a0}МБ из 922\u{a0}МБ");
        set_lang(Lang::En);
    }

    /// A check that waits for its turn, or was paused midway, shows no share of the files: not
    /// the one the torrent had, nor 0 %. The words say why.
    #[test]
    fn a_check_that_reads_nothing_promises_no_share() {
        use crate::api::CheckRow;
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t = crate::views::list::sort::tests::torrent("a", Kind::Intake, StateName::Checking);
        (t.selected_bytes, t.progress_bytes) = (100, 0);
        let waiting = CheckRow {
            phase: CheckPhase::Waiting,
            file: None,
        };
        // In the line of checks: no fraction yet.
        t.check = Some(waiting.clone());
        assert!(t.check_waits() && share_unknown(&t) && !check_paused(&t));
        assert_eq!(check_now(&t), None);
        assert_eq!(check_aside(&t), Some(("Waiting for check", "in the line of checks")));
        assert_eq!(line(&t, None), "waiting for check · in the line of checks");
        // Air's torrents wait in the same line and say the same (issue #17).
        let mut air = t.clone();
        air.kind = Kind::Air;
        assert!(air.check_waits() && share_unknown(&air));
        assert_eq!(line(&air, None), "waiting for check · in the line of checks");
        // Its check runs: the fraction is how far it read.
        t.check_fraction = Some(0.3);
        assert!(!share_unknown(&t) && check_aside(&t).is_none());
        assert_eq!(line(&t, None), "checking files · 30%");
        t.check = Some(CheckRow {
            phase: CheckPhase::Quick { done: 3, total: 9 },
            file: None,
        });
        assert_eq!(line(&t, None), "quick check · 30%");
        t.check = Some(waiting);
        // Paused midway: the engine keeps the check's row.
        (t.state, t.check_fraction) = (StateName::Paused, None);
        assert!(check_paused(&t) && share_unknown(&t));
        assert_eq!(line(&t, None), "check paused · starts over when resumed");
        set_lang(Lang::Ru);
        assert_eq!(check_aside(&t), Some(("Проверка на паузе", "начнётся заново")));
        assert_eq!(line(&t, None), "проверка на паузе · начнётся заново");
        set_lang(Lang::En);
        // Paused before the check read anything (every paused one after a start): no row, the
        // line it always had.
        t.check = None;
        assert!(!share_unknown(&t));
        assert_eq!(line(&t, None), "0\u{a0}B of 100\u{a0}B");
    }

    #[test]
    fn the_line_names_the_limit_that_holds() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t = crate::views::list::sort::tests::torrent("a", Kind::Intake, StateName::Seeding);
        t.finished = true;
        (t.ratio_limit, t.seed_time_limit_mins, t.inactive_limit_mins) = (None, None, None);
        assert!(line(&t, None).contains("with no limit"));
        t.inactive_limit_mins = Some(60);
        assert!(line(&t, None).contains("until idle for 1\u{a0}h"), "{}", line(&t, None));
        t.seed_time_limit_mins = Some(120);
        assert!(line(&t, None).contains("for 2\u{a0}h at most"), "{}", line(&t, None));
    }

    /// An original of a moved file that stays is said on the row, and in full in Russian too.
    #[test]
    fn an_original_left_behind_is_on_the_row_and_reads_in_russian() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let mut t =
            crate::views::list::sort::tests::torrent("a", Kind::Intake, StateName::Downloading);
        assert!(!line(&t, None).contains("original"));
        let busy = if cfg!(target_os = "macos") { 16 } else { 32 };
        t.note = Some(format!(
            "The original of a moved file stays at D:\\inc\\a.mkv: The process cannot access the \
             file because it is being used by another process. (os error {busy}). Close the \
             program that holds it, or delete it yourself; Check again tries at once"
        ));
        assert!(line(&t, None).ends_with(" · a moved file's original stays"), "{}", line(&t, None));
        set_lang(Lang::Ru);
        assert_eq!(
            engine_text(t.note.as_deref().unwrap()),
            "Не удалён оригинал перенесённого файла D:\\inc\\a.mkv: файл занят другой программой. \
             Закройте программу, которая его держит, или удалите его сами; «Проверить снова» \
             попробует сразу"
        );
        // Of a download taken off the list, in the events.
        let gone = t.note.as_deref().unwrap().replace("; Check again tries at once", "");
        assert_eq!(
            engine_text(&gone),
            "Не удалён оригинал перенесённого файла D:\\inc\\a.mkv: файл занят другой программой. \
             Закройте программу, которая его держит, или удалите его сами"
        );
        assert_eq!(
            engine_text(
                "The original of a moved file stays at D:\\inc\\a.mkv: its copy was renamed or moved \
                 since, so it is not deleted. Delete it if you do not need it"
            ),
            "Не удалён оригинал перенесённого файла D:\\inc\\a.mkv: его копию с тех пор \
             переименовали или перенесли, поэтому он не удалён. Удалите его, если он не нужен"
        );
        assert_eq!(
            engine_text(
                "The original of a moved file is still open in another program. Try again in a \
                 few minutes"
            ),
            "Оригинал перенесённого файла ещё открыт в другой программе. Попробуйте через \
             несколько минут"
        );
        set_lang(Lang::En);
    }

    /// A path that holds a network word is a path, not a tracker's trouble.
    #[test]
    fn a_torrents_error_is_not_read_as_a_trackers() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let text = r#"error writing to "D:\Kessler\tls.mkv": Access is denied. (os error 5)"#;
        let e = EngineEvent {
            id: 0,
            at_unix: 0,
            kind: EventKind::TorrentError,
            info_hash: None,
            name: None,
            text: text.to_owned(),
            scope: None,
            hidden: false,
        };
        assert_eq!(event_text(&e), text);
    }

    #[test]
    fn errors_read_in_plain_words() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        assert_eq!(
            human_error("bt.example.org · tracker timed out after 20 s"),
            "bt.example.org: the tracker did not answer in time"
        );
        assert_eq!(human_error("something else"), "something else");
        assert_eq!(
            human_error("tracker.example · tracker responded with HTTP 404"),
            "tracker.example: the tracker answered with HTTP 404"
        );
    }

    /// What the real engine sends (bolttorrent_core, librqbit) reads in Russian in the Russian UI.
    #[test]
    fn engine_words_read_in_russian() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::Ru);
        let ev = |kind, text: &str| EngineEvent {
            id: 0,
            at_unix: 0,
            kind,
            info_hash: None,
            name: None,
            text: text.to_owned(),
            scope: Some(Kind::Air),
            hidden: false,
        };
        assert_eq!(
            event_text(&ev(
                EventKind::AdapterLost,
                "Adapter \"TorrentVPN\" not found"
            )),
            "Адаптер TorrentVPN пропал: Эфир встал"
        );
        assert_eq!(
            event_text(&ev(EventKind::AdapterLost, "Adapter address changed")),
            "Адрес адаптера сменился: Эфир перезапустился"
        );
        assert_eq!(
            event_text(&ev(
                EventKind::PortFallback,
                "Air port 51413 is reserved or in use. Using port 50122."
            )),
            if cfg!(target_os = "macos") {
                "Порт 51413 занят: Эфир слушает порт 50122"
            } else {
                "Порт 51413 занят или зарезервирован Windows: Эфир слушает порт 50122"
            }
        );
        assert_eq!(
            event_text(&ev(
                EventKind::SessionError,
                "Could not start the download session: Could not open a free TCP and UDP port"
            )),
            "Сеть не запустилась: не нашлось свободного порта TCP и UDP"
        );
        assert_eq!(
            human_error(
                "The files do not match the torrent: verified 0 of 1073741824 bytes (0.0%). \
                 This torrent is set to seed only. Choose the folder with the complete original \
                 files and check again"
            ),
            "Файлы не совпадают с торрентом: сверено 0\u{a0}Б из 1,0\u{a0}ГБ. Укажите папку с \
             полными исходными файлами и проверьте снова"
        );
        let denied = if cfg!(target_os = "macos") { 13 } else { 5 };
        assert_eq!(
            engine_text(&format!(
                "Could not add torrent to the session: error opening \"E:\\x.iso\" in \
                 read/write mode: Access is denied. (os error {denied})"
            )),
            "Не удалось добавить торрент в сессию: не удалось открыть \"E:\\x.iso\": нет доступа"
        );
        // A download that ran out of room, as librqbit says it.
        assert_eq!(
            human_error(
                "error writing to \"lesson-02.mkv\": There is not enough space on the disk. \
                 (os error 112)"
            ),
            "Не удалось записать \"lesson-02.mkv\": на диске нет места"
        );
        assert_eq!(
            engine_text(
                "In E:\\Games, found 5 of 8 files. missing files: A.EXE, B.DAT, C.CFG and 1 more"
            ),
            "В E:\\Games найдено 5 из 8 файлов. Нет файлов: A.EXE, B.DAT, C.CFG и ещё 1"
        );
        // Files of a finished download deleted or moved by hand (bolttorrent_core::engine::paths).
        let gone = "The files are not in D:\\dl. Put them back and check again. A check without \
                    them downloads them once more";
        assert!(files_missing(gone));
        assert_eq!(
            engine_text(gone),
            "Файлов нет в D:\\dl. Верните их на место и проверьте снова. Проверка без них \
             скачает их заново"
        );
        assert_eq!(
            engine_text(&gone.replace("The files", "2 of 14 files")),
            "Не хватает файлов (2 из 14) в D:\\dl. Верните их на место и проверьте снова. \
             Проверка без них скачает их заново"
        );
        assert_eq!(
            engine_text("Not enough room in D:\\ (12.4 GB needed, 310 MB free)"),
            "В D:\\ не хватает места: нужно 12,4\u{a0}ГБ, свободно 310\u{a0}МБ"
        );
        assert_eq!(
            engine_text(
                "Removed from the list, but 1 of 3 files could not be deleted and stay in D:\\dl: \
                 D:\\dl\\a.mkv: it does not fit into the Recycle Bin"
            ),
            "Убрано из списка, но файлы удалены не все: осталось 1 из 3 в D:\\dl: \
             D:\\dl\\a.mkv: он не помещается в корзину"
        );
        assert_eq!(
            after_colon(&engine_text("Torrent not found in the list")),
            "раздачи нет в списке"
        );
        // Names keep their case after a colon; an unknown reason keeps the engine's words.
        assert_eq!(after_colon("TorrentVPN пропал"), "TorrentVPN пропал");
        assert_eq!(after_colon("HTTP 404"), "HTTP 404");
        assert_eq!(engine_text("Something new"), "Something new");
        set_lang(Lang::En);
    }
}
