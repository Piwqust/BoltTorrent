//! How a torrent reads in the list: its colour and its one-line story (ui/src/app/present.ts).

use crate::{
    api::{ContentHint, EngineEvent, EventKind, Kind, StateName, Torrent},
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
        StateName::Checking => L("checking", "проверка"),
        StateName::Moving => L("moving files", "перенос файлов"),
        StateName::Downloading => L("downloading", "качается"),
        StateName::Queued => L("queued", "в очереди"),
        StateName::Paused => L("paused", "пауза"),
        StateName::Done => L("done", "готово"),
        StateName::Error => L("error", "ошибка"),
        StateName::WaitingAdapter => L("waiting for adapter", "ждёт адаптер"),
        StateName::WaitingNetwork => L("waiting for network", "ждёт сеть"),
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
            Lang::PtBr => format!("na fila, {n}º lugar"),
        },
        _ => L("queued", "в очереди").to_owned(),
    }
}

/// Texts with the same values; picks the one of the current language.
fn l2(en: String, ru: String, pt_br: String) -> String {
    match lang() {
        Lang::En => en,
        Lang::Ru => ru,
        Lang::PtBr => pt_br,
    }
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
        StateName::Checking => {
            let p = percent(t.check_fraction.unwrap_or(0.0) as f64);
            return l2(
                format!("checking files · {p}"),
                format!("проверка файлов · {p}"),
                format!("verificando arquivos · {p}"),
            );
        }
        StateName::Moving => {
            let p = percent(t.check_fraction.unwrap_or(0.0) as f64);
            return l2(
                format!("moving files · {p}"),
                format!("перенос файлов · {p}"),
                format!("movendo arquivos · {p}"),
            );
        }
        _ => {}
    }
    let mut parts: Vec<String> = Vec::new();
    if t.kind == Kind::Air {
        let sent = bytes(t.uploaded_bytes);
        parts.push(l2(
            format!("{sent} sent"),
            format!("отдано {sent}"),
            format!("{sent} enviados"),
        ));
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
        l2(
            format!("{a} of {b}"),
            format!("{a} из {b}"),
            format!("{a} de {b}"),
        )
    };
    let c = ratio(copies(t));
    match t.state {
        StateName::Downloading => {
            parts.push(of(t.progress_bytes, t.selected_bytes));
            if let Some(eta) = t.eta_secs.filter(|_| t.down_bps > 0) {
                let d = crate::format::eta(eta);
                parts.push(l2(
                    format!("{d} left"),
                    format!("ещё {d}"),
                    if d.starts_with("1\u{a0}") && !d.contains(' ') {
                        format!("{d} restante")
                    } else {
                        format!("{d} restantes")
                    },
                ));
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
                format!("baixado, compartilhado {c}"),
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
                        format!("baixado · semeando até {limit}"),
                    )
                }
                None => match (t.seed_time_limit_mins, t.inactive_limit_mins) {
                    (Some(m), _) => {
                        let d = duration(u64::from(m) * 60);
                        l2(
                            format!("downloaded · seeding for {d} at most"),
                            format!("скачано · раздаём не дольше {d}"),
                            format!("baixado · semeando por no máximo {d}"),
                        )
                    }
                    (None, Some(m)) => {
                        let d = duration(u64::from(m) * 60);
                        l2(
                            format!("downloaded · seeding until idle for {d}"),
                            format!("скачано · раздаём до простоя в {d}"),
                            format!("baixado · semeando até ficar inativo por {d}"),
                        )
                    }
                    (None, None) => l2(
                        "downloaded · seeding with no limit".to_owned(),
                        "скачано · раздаём без предела".to_owned(),
                        "baixado · semeando sem limite".to_owned(),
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
            format!("concluído · compartilhado {c}, semeadura parada"),
        )),
        // The chip says what is going on; the line keeps the numbers.
        StateName::WaitingAdapter | StateName::WaitingNetwork => parts.push(if t.finished {
            l2(
                format!("downloaded · shared {c}"),
                format!("скачано · роздано {c}"),
                format!("baixado · compartilhado {c}"),
            )
        } else {
            of(t.progress_bytes, t.selected_bytes)
        }),
        StateName::Error | StateName::Checking | StateName::Moving => {}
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
            format!("o tracker respondeu com HTTP {code}"),
        ));
    }
    let refusal = rest
        .strip_prefix("tracker returned failure. Failure reason: ")
        .or_else(|| rest.strip_prefix("remote errored: "));
    if let Some(why) = refusal {
        return say(&l2(
            format!("the tracker refused: {why}"),
            format!("трекер отказал: {why}"),
            format!("o tracker recusou: {why}"),
        ));
    }
    say(&engine_text(rest))
}

/// What the engine said (an error, a notice), in the reader's words. The engine writes
/// English, as a chain of reasons "outer: inner: cause"; in Russian and Brazilian Portuguese each
/// link it sends often is translated, and a link it does not know keeps the engine's words (a
/// reason in English beats none). A path or a name in it stays as it is.
pub fn engine_text(text: &str) -> String {
    let text = text.trim();
    if let Some(s) = whole_text(text) {
        return s;
    }
    let translate: fn(&str) -> Option<String> = match lang() {
        Lang::En => return text.to_owned(),
        Lang::Ru => ru_part,
        Lang::PtBr => pt_br_part,
    };
    let parts: Vec<String> = text
        .split(": ")
        .enumerate()
        .map(|(i, part)| match translate(part) {
            // Only the first link starts the sentence.
            Some(tr) if i > 0 => after_colon(&tr),
            Some(tr) => tr,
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
            format!(
                "Os arquivos não correspondem ao torrent: {done} de {total} verificados. Escolha a pasta com os arquivos originais completos e verifique novamente"
            ),
        ));
    }
    if text.trim_end_matches('.') == "Expected a magnet: link" {
        match lang() {
            Lang::Ru => return Some("Нужна magnet-ссылка".to_owned()),
            Lang::PtBr => return Some("É necessário um link magnet".to_owned()),
            Lang::En => {}
        }
    }
    // bolttorrent_core's check of a folder for Air (`Analysis::problem`).
    if matches!(lang(), Lang::Ru | Lang::PtBr)
        && let Some(rest) = text.strip_prefix("In ")
        && let Some((folder, rest)) = rest.split_once(", found ")
        && let Some((found, rest)) = rest.split_once(" of ")
        && let Some((total, rest)) = rest.split_once(" files. ")
    {
        let n: u64 = total.parse().ok()?;
        let l = lang();
        let files = match l {
            Lang::Ru if n % 10 == 1 && n % 100 != 11 => "файла",
            Lang::Ru => "файлов",
            Lang::PtBr if n == 1 => "arquivo",
            Lang::PtBr => "arquivos",
            Lang::En => unreachable!(),
        };
        let list = |s: &str| match s.rsplit_once(" and ") {
            Some((head, more)) => match more.strip_suffix(" more") {
                Some(k) => match l {
                    Lang::Ru => format!("{head} и ещё {k}"),
                    Lang::PtBr => format!("{head} e mais {k}"),
                    Lang::En => unreachable!(),
                },
                None => s.to_owned(),
            },
            None => s.to_owned(),
        };
        let parts: Vec<String> = rest
            .split("; ")
            .map(|part| {
                if let Some(names) = part.strip_prefix("missing files: ") {
                    match l {
                        Lang::Ru => format!("нет файлов: {}", list(names)),
                        Lang::PtBr => format!("arquivos ausentes: {}", list(names)),
                        Lang::En => unreachable!(),
                    }
                } else if let Some(names) = part.strip_prefix("size mismatch: ") {
                    match l {
                        Lang::Ru => format!("другой размер: {}", list(names)),
                        Lang::PtBr => format!("tamanho diferente: {}", list(names)),
                        Lang::En => unreachable!(),
                    }
                } else {
                    part.to_owned()
                }
            })
            .collect();
        let parts = upper_first(&parts.join("; "));
        return match l {
            Lang::Ru => Some(format!(
                "В {folder} найдено {found} из {total} {files}. {parts}"
            )),
            Lang::PtBr => {
                let found_word = if found == "1" {
                    "encontrado"
                } else {
                    "encontrados"
                };
                Some(format!(
                    "Em {folder}, {found_word} {found} de {total} {files}. {parts}"
                ))
            }
            Lang::En => None,
        };
    }
    // A port fallback ("Air port 51413 is reserved or in use. Using port 50122."; without
    // "Air" for the regular network, and with "Intake" in journals up to 2.2.0).
    if matches!(lang(), Lang::Ru | Lang::PtBr)
        && let Some((of, rest)) = text.split_once(" is reserved or in use. Using port ")
        && let Some((whose, old)) = of.rsplit_once(' ')
    {
        let new = rest.trim_end_matches('.');
        return match lang() {
            Lang::Ru => {
                let tab = match whose {
                    "Air port" => "Эфир",
                    "Port" | "Intake port" => "BoltTorrent",
                    _ => return None,
                };
                Some(if cfg!(target_os = "macos") {
                    format!("Порт {old} занят: {tab} слушает порт {new}")
                } else {
                    format!("Порт {old} занят или зарезервирован Windows: {tab} слушает порт {new}")
                })
            }
            Lang::PtBr => {
                let tab = match whose {
                    "Air port" => "o Air",
                    "Port" | "Intake port" => "o BoltTorrent",
                    _ => return None,
                };
                Some(if cfg!(target_os = "macos") {
                    format!("A porta {old} está ocupada: {tab} está escutando na porta {new}")
                } else {
                    format!(
                        "A porta {old} está ocupada ou reservada pelo Windows: {tab} está escutando na porta {new}"
                    )
                })
            }
            Lang::En => None,
        };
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
    const FIXED: &[(&str, &str)] = &[
        ("Engine stopped", "Движок остановлен"),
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

/// One link of the engine's chain of reasons, in Brazilian Portuguese; None for one not known here.
fn pt_br_part(s: &str) -> Option<String> {
    let s = s.trim().trim_end_matches('.');
    const FIXED: &[(&str, &str)] = &[
        ("Engine stopped", "Motor parado"),
        // The import from qBittorrent (bolttorrent_services::qb_import).
        (
            "qBittorrent is open. Close it first",
            "O qBittorrent está aberto. Feche-o primeiro",
        ),
        (
            "it saves its list when it quits",
            "ele salva a lista ao sair",
        ),
        (
            "The import is already running",
            "A importação já está em andamento",
        ),
        (
            "There is no qBittorrent on this computer",
            "Não há qBittorrent neste computador",
        ),
        ("qBittorrent's list is empty", "A lista do qBittorrent está vazia"),
        // BEP 52 (v2 and hybrid torrents) and the torrent creator.
        ("Torrent creation cancelled", "Criação do torrent cancelada"),
        ("Invalid web seed URL", "URL de web seed inválida"),
        (
            "Magnet link has no info hash",
            "O link magnet não tem hash de informações",
        ),
        (
            "no peer sent the v2 piece layers of this torrent",
            "nenhum peer enviou as camadas de partes v2 deste torrent",
        ),
        (
            "the peers did not send all piece layers",
            "os peers não enviaram todas as camadas de partes",
        ),
        (
            "a v2 torrent needs a piece size that is a power of two of at least 16 KiB",
            "um torrent v2 precisa de um tamanho de parte que seja potência de dois de pelo menos 16 KiB",
        ),
        // Renaming files of a download (bolttorrent_core::disk) and the piece order.
        ("Type a name", "Digite um nome"),
        (
            "A name cannot contain any of \\/:*?\"<>|",
            "Um nome não pode conter nenhum dos caracteres \\/:*?\"<>|",
        ),
        (
            "A name cannot contain control characters",
            "Um nome não pode conter caracteres de controle",
        ),
        (
            "A name cannot end with a dot or a space",
            "Um nome não pode terminar com ponto ou espaço",
        ),
        (
            "A name cannot end with .!qB, which marks unfinished files",
            "Um nome não pode terminar com .!qB, usado para marcar arquivos incompletos",
        ),
        ("The name is too long", "O nome é longo demais"),
        (
            "Choose a file or a folder to rename",
            "Escolha um arquivo ou uma pasta para renomear",
        ),
        (
            "No such file or folder in the torrent",
            "Esse arquivo ou pasta não existe no torrent",
        ),
        (
            "Air only seeds, it has no pieces to download",
            "O Air apenas semeia; ele não tem partes para baixar",
        ),
        (
            "Files seeded in Air are never renamed. Air seeds your originals as they are",
            "Arquivos semeados no Air nunca são renomeados. O Air semeia seus originais como estão",
        ),
        ("Internal error", "Erro interno"),
        ("Torrent error", "Erro de torrent"),
        ("Torrent not found in the list", "Torrent não encontrado na lista"),
        (
            "Torrent is not open in the session",
            "O torrent não está aberto na sessão",
        ),
        (
            "The torrent is not open in the session yet. Try again in a moment",
            "O torrent ainda não está aberto na sessão. Tente novamente em instantes",
        ),
        ("Torrent is not running", "O torrent não está em execução"),
        (
            "Torrent is still being checked",
            "O torrent ainda está sendo verificado",
        ),
        ("Torrent is in an error state", "O torrent está em estado de erro"),
        ("Torrent metadata unavailable", "Metadados do torrent indisponíveis"),
        (
            "Could not add torrent to the session",
            "Não foi possível adicionar o torrent à sessão",
        ),
        ("Could not pause torrent", "Não foi possível pausar o torrent"),
        ("Could not start torrent", "Não foi possível iniciar o torrent"),
        (
            "Saved .torrent file does not match the record",
            "O arquivo .torrent salvo não corresponde ao registro",
        ),
        (
            "The .torrent file contains no files",
            "O arquivo .torrent não contém arquivos",
        ),
        ("File not found", "Arquivo não encontrado"),
        ("File not found in torrent", "Arquivo não encontrado no torrent"),
        ("Path not found", "Caminho não encontrado"),
        ("Invalid path", "Caminho inválido"),
        ("Invalid magnet link", "Link magnet inválido"),
        ("Expected a magnet", "É necessário um link magnet"),
        (
            "Magnet link has no BitTorrent v1 info hash",
            "O link magnet não tem hash de informações BitTorrent v1",
        ),
        (
            "Could not fetch magnet metadata within 60 seconds",
            "Não foi possível obter os metadados magnet em 60 segundos",
        ),
        (
            "Could not fetch magnet metadata",
            "Não foi possível obter os metadados magnet",
        ),
        (
            "The session did not return magnet metadata",
            "A sessão não retornou os metadados magnet",
        ),
        (
            "Could not download .torrent file",
            "Não foi possível baixar o arquivo .torrent",
        ),
        (
            "The server did not send the .torrent file within 60 seconds",
            "O servidor não enviou o arquivo .torrent em 60 segundos",
        ),
        (
            "The link gives something other than a .torrent file, most often a web page or a sign-in page",
            "O link retorna algo que não é um arquivo .torrent, geralmente uma página web ou de login",
        ),
        ("Corrupt .torrent file", "Arquivo .torrent corrompido"),
        (
            "Could not start the download session",
            "Não foi possível iniciar a sessão de download",
        ),
        // As journals up to 2.2.0 have it.
        (
            "Could not start Intake session",
            "Não foi possível iniciar a sessão de download",
        ),
        ("Could not start session", "Não foi possível iniciar a sessão"),
        (
            "Could not find a free TCP and UDP port",
            "Não foi possível encontrar uma porta TCP e UDP livre",
        ),
        ("Adapter address changed", "O endereço do adaptador mudou"),
        (
            "Choose an adapter or use system routing",
            "Escolha um adaptador ou use o roteamento do sistema",
        ),
        (
            "Binding to a network adapter is available only on Windows",
            "A vinculação a um adaptador de rede está disponível apenas no Windows",
        ),
        ("Could not create torrent", "Não foi possível criar o torrent"),
        (
            "Torrent created but could not be added to Air",
            "Torrent criado, mas não foi possível adicioná-lo ao Air",
        ),
        (
            "Torrent created but could not be added to the list",
            "Torrent criado, mas não foi possível adicioná-lo à lista",
        ),
    ];
    if let Some((_, pt)) = FIXED.iter().find(|(en, _)| *en == s) {
        return Some((*pt).to_owned());
    }
    if let Some(pt) = crate::engine_pt_br::say(s) {
        return Some(pt);
    }
    // bolttorrent_core's sizes: "Not enough room in D:\\ (12.4 GB needed, 3.1 GB free)".
    if let Some((folder, sizes)) = s
        .strip_prefix("Not enough room in ")
        .and_then(|r| r.strip_suffix(" free)")?.rsplit_once(" ("))
        && let Some((needed, free)) = sizes.split_once(" needed, ")
    {
        let pt = |size: &str| size.replace('.', ",").replace(' ', "\u{a0}");
        return Some(format!(
            "Sem espaço suficiente em {folder} ({} necessários, {} livres)",
            pt(needed),
            pt(free)
        ));
    }
    // What follows these is a path or a name, kept as it is.
    const LEAD: &[(&str, &str)] = &[
        ("Could not read ", "Não foi possível ler "),
        ("Could not save ", "Não foi possível salvar "),
        ("Could not create ", "Não foi possível criar "),
        ("Could not move ", "Não foi possível mover "),
        ("Could not copy ", "Não foi possível copiar "),
        ("Could not delete ", "Não foi possível excluir "),
        ("Could not write ", "Não foi possível gravar "),
        ("error writing to ", "Não foi possível gravar em "),
        ("Could not check ", "Não foi possível verificar "),
        ("Air already seeds it from ", "O Air já o semeia a partir de "),
        ("Invalid .torrent file", "Arquivo .torrent inválido"),
        (
            "Could not open a free TCP and UDP port",
            "Não foi possível abrir uma porta TCP e UDP livre",
        ),
        ("Could not open ", "Não foi possível abrir "),
    ];
    for (en, pt) in LEAD {
        if let Some(rest) = s.strip_prefix(en) {
            return Some(match *en {
                "Invalid .torrent file" | "Could not open a free TCP and UDP port" => {
                    (*pt).to_owned()
                }
                _ => format!("{pt}{rest}"),
            });
        }
    }
    let between = |pre: &str, post: &str| {
        s.strip_prefix(pre)
            .and_then(|r| r.strip_suffix(post))
            .map(str::to_owned)
    };
    if let Some(name) = between("Adapter \"", "\" not found") {
        return Some(format!("Adaptador {name} não encontrado"));
    }
    if let Some(name) = between("Adapter \"", "\" is down") {
        return Some(format!("O adaptador {name} está desconectado"));
    }
    if let Some(name) = between("Adapter \"", "\" has no IP address")
        .or_else(|| between("Adapter \"", "\" has no IPv4 address"))
    {
        return Some(format!("O adaptador {name} não tem endereço IP"));
    }
    if let Some(name) = between("Adapter \"", "\"") {
        return Some(format!("Adaptador {name}"));
    }
    if let Some(line) = between(
        "The port is set in config.toml (",
        "). Change it there and restart BoltTorrent",
    ) {
        return Some(format!(
            "A porta está definida em config.toml ({line}). Altere-a lá e reinicie o BoltTorrent"
        ));
    }
    if let Some(path) = between("error opening ", " in read/write mode") {
        return Some(format!("Não foi possível abrir {path}"));
    }
    if let Some(name) = between("The torrent already has a file named \"", "\"") {
        return Some(format!("O torrent já tem um arquivo chamado “{name}”"));
    }
    if let Some(name) = between("\"", "\" would be both a file and a folder") {
        return Some(format!("“{name}” seria ao mesmo tempo um arquivo e uma pasta"));
    }
    if let Some(name) = between("\"", "\" is reserved by Windows") {
        return Some(format!("O nome “{name}” é reservado pelo Windows"));
    }
    if let Some(name) = between("\"", "\" cannot be used as a name") {
        return Some(format!("“{name}” não pode ser usado como nome"));
    }
    if s == "Every file the magnet link chooses has an excluded name, so there is nothing to download"
    {
        return Some(
            "Todos os arquivos escolhidos pelo link magnet têm nomes excluídos, portanto não há nada para baixar"
                .to_owned(),
        );
    }
    if let Some(path) = between(
        "",
        " is on a drive without a Recycle Bin, so nothing was deleted. Delete the files by hand, or choose \"Permanently, at once\" in Settings → Downloads",
    ) {
        return Some(format!(
            "{path} está em uma unidade sem Lixeira, então nada foi excluído. Exclua os arquivos manualmente ou escolha “Permanentemente, de imediato” em Configurações → Downloads"
        ));
    }
    if let Some(path) = between("", " already exists. Choose a different name") {
        return Some(format!("{path} já existe. Escolha outro nome"));
    }
    if let Some((path, name)) =
        s.split_once(" is being seeded in Air (")
            .and_then(|(path, rest)| {
                rest.strip_suffix("). Choose a different name")
                    .map(|name| (path, name))
            })
    {
        return Some(format!(
            "{path} está sendo semeado no Air (“{name}”). Escolha outro nome"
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
            "{path} está sendo semeado no Air (“{name}”): o download o sobrescreveria. Escolha outra pasta"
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
            "{path} pertence ao download “{name}”. Remova-o da lista primeiro mantendo os arquivos"
        ));
    }
    os_error_pt_br(s).map(str::to_owned)
}

/// Windows' own reason ("Access is denied. (os error 5)") in Brazilian Portuguese.
fn os_error_pt_br(s: &str) -> Option<&'static str> {
    let code = s
        .rsplit_once("(os error ")?
        .1
        .strip_suffix(')')?
        .parse::<u32>()
        .ok()?;
    if cfg!(target_os = "macos") && code < 110 {
        return mac_error_pt_br(code);
    }
    Some(match code {
        2 => "arquivo não encontrado",
        3 => "pasta não encontrada",
        5 => "acesso negado",
        21 => "o disco não está pronto",
        32 | 33 => "o arquivo está em uso por outro programa",
        39 | 112 => "não há espaço em disco",
        10013 => "o Windows não permite abrir esta porta",
        10048 => "a porta já está em uso",
        10051 | 10065 => "a rede está inacessível",
        10054 => "a conexão foi encerrada",
        10060 => "tempo limite esgotado",
        10061 => "conexão recusada",
        11001 => "endereço não encontrado",
        _ => return None,
    })
}

/// The same for a Mac's numbers (`errno`), in Brazilian Portuguese.
fn mac_error_pt_br(code: u32) -> Option<&'static str> {
    Some(match code {
        1 | 13 => "acesso negado",
        2 => "arquivo não encontrado",
        5 => "erro de leitura ou gravação no disco",
        16 | 26 => "o arquivo está em uso por outro programa",
        17 => "esse arquivo já existe",
        20 => "isto não é uma pasta",
        27 => "arquivo grande demais para este disco",
        28 | 69 => "não há espaço em disco",
        30 => "disco somente leitura",
        48 => "a porta já está em uso",
        49 => "este Mac não tem esse endereço",
        50 | 51 | 64 | 65 => "a rede está inacessível",
        54 => "a conexão foi encerrada",
        60 => "tempo limite esgotado",
        61 => "conexão recusada",
        63 => "nome longo demais",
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
            format!("Adaptador {n} indisponível: o Air parou"),
        );
    }
    if let Some(n) = between("Adapter \"", "\" is down") {
        return l2(
            format!("Adapter {n} is down: Air stopped"),
            format!("Адаптер {n} отключился: Эфир встал"),
            format!("O adaptador {n} desconectou: o Air parou"),
        );
    }
    if let Some(n) = between("Adapter \"", "\" has no IP address")
        .or_else(|| between("Adapter \"", "\" has no IPv4 address"))
    {
        return l2(
            format!("Adapter {n} lost its address: Air stopped"),
            format!("Адаптер {n} потерял адрес: Эфир встал"),
            format!("O adaptador {n} perdeu o endereço: o Air parou"),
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
        "O adaptador caiu: o Air parou".to_owned(),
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
            Lang::PtBr => format!("{n} {w} enviadas"),
        }
    };
    match (crate::miles::Rank::opened_by(n.max(1)), lang()) {
        (Some(r), Lang::En) => format!("{given}: a {} now", r.name()),
        (Some(r), Lang::Ru) => format!("{given}: теперь {}", r.name()),
        (Some(r), Lang::PtBr) => {
            let art = match r {
                crate::miles::Rank::Shoot | crate::miles::Rank::Grove => "um",
                crate::miles::Rank::Tree
                | crate::miles::Rank::Forest
                | crate::miles::Rank::Taiga => "uma",
            };
            format!("{given}: agora é {art} {}", r.name())
        }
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
            Lang::PtBr => format!(", até {n}"),
        }
    } else {
        String::new()
    };
    match lang() {
        Lang::En => format!("Sent {b} in {d}{peers}"),
        Lang::Ru => format!("Отдано {b} за {d}{peers}"),
        Lang::PtBr => format!("Enviados {b} em {d}{peers}"),
    }
}

/// What an engine event says. The engine writes English; in Russian and Brazilian Portuguese the
/// plain events get their own words, and the ones that carry a detail (a tracker's error, a port,
/// the adapter's reason) say it in the reader's language too where it is known.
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
    match lang() {
        Lang::Ru => {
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
        Lang::PtBr => {
            if e.kind == EventKind::RatioReached {
                return share_limit_pt_br(&e.text);
            }
            let plain = match e.kind {
                EventKind::AdapterBack => Some("Adaptador disponível novamente"),
                EventKind::CheckDone => Some("Arquivos verificados"),
                EventKind::DownloadDone => Some("Download concluído"),
                EventKind::Added => Some("Adicionado"),
                EventKind::Removed => Some("Removido"),
                _ => None,
            };
            if let Some(p) = plain {
                return p.to_owned();
            }
        }
        Lang::En => {}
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

/// A share limit event in Brazilian Portuguese.
fn share_limit_pt_br(text: &str) -> String {
    let limit = if text.starts_with("Seeding time") {
        "Tempo limite de semeadura atingido"
    } else if text.starts_with("Inactive") {
        "Tempo limite de inatividade atingido"
    } else {
        "Limite de proporção atingido"
    };
    let done = if text.ends_with("removing with files") {
        " · removendo com os arquivos"
    } else if text.ends_with("removing") {
        " · removendo da lista"
    } else if text.ends_with("super seeding on") {
        " · super-semeadura ativada"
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

    /// A path that holds a network word is a path, not a tracker's trouble.
    #[test]
    fn a_torrents_error_is_not_read_as_a_trackers() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::En);
        let text = r#"error writing to "D:\Kessler\tls.mkv": Access is denied. (os error 5)"#;
        let e = EngineEvent {
            at_unix: 0,
            kind: EventKind::TorrentError,
            info_hash: None,
            name: None,
            text: text.to_owned(),
            scope: None,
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
            at_unix: 0,
            kind,
            info_hash: None,
            name: None,
            text: text.to_owned(),
            scope: Some(Kind::Air),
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
