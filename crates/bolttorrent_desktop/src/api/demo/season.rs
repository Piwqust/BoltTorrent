//! `--scenario season` (issue #170): Plain, and a season whose names no media server understands, with one of everything that
//! "Rename files" asks about: a file without a number, two of one number, a name that would be too long, two episodes in
//! one file, subtitles and sound tracks, specials, a sample. Beside it, recordings on two discs that both begin with 1, and an
//! album, which has no episodes.

use super::{ContentHint, GB, Kind, MB, MockFile, Seed, State, mock::make_torrent};
use crate::i18n::{Lang, lang};

const EN: &str = "First fire|A guest from the mainland|Fog for three days|Somebody else's boat|Salt and kerosene|Letters in a bottle|High water|The key to the upper room|A night without the light|Fish day|A letter without an address|The old telegraph|The weather station|Storm, part 1|Storm, part 2|After the storm|Cargo 1080|The long ebb|White nights|An inspection from town|A dog named Compass|*|Grandfather's map|The broken generator|Gull island|The radio is silent|Two captains|A crate of oranges|The museum in the shed|Autumn guests|Freezing rain|Light in the window|The lost buoy|Debts|The return trip|The last mail|Ice at the shore|The next shift";
const RU: &str = "Первый огонь|Гость с материка|Туман на три дня|Чужая лодка|Соль и керосин|Письма в бутылке|Большая вода|Ключ от верхней комнаты|Ночь без маяка|Рыбный день|Письмо без адреса|Старый телеграф|Метеостанция|Шторм, часть 1|Шторм, часть 2|После шторма|Груз 1080|Долгий отлив|Белые ночи|Проверка из города|Собака Компас|*|Карта деда|Сломанный генератор|Чаячий остров|Радио молчит|Два капитана|Ящик с апельсинами|Музей в сарае|Осенние гости|Ледяной дождь|Свет в окне|Потерянный буй|Долги|Обратный рейс|Последняя почта|Лёд у берега|Смена";
const LONG_EN: &str = "How the keeper, his niece, a postman from the mainland and two goats looked for a missing boat and found an old map, a jar of jam, somebody else's anchor and a letter that nobody had dared to open and read aloud for thirty years";
const LONG_RU: &str = "О том, как смотритель, его племянница, почтальон с материка и две козы искали пропавшую лодку, а нашли старую карту, банку варенья, чужой якорь и письмо, которое тридцать лет никто не решался открыть и прочитать вслух";

/// Names of files are no words of the window: nobody translates them, and the engine reads the numbers of these two languages.
pub(super) fn ours<'a>(en: &'a str, ru: &'a str) -> &'a str {
    if lang() == Lang::Ru { ru } else { en }
}

/// The day of the episode that came out in week `n`.
fn day(n: u64) -> String {
    let first = chrono::NaiveDate::from_ymd_opt(2024, 3, 1).unwrap();
    let day = first + chrono::Days::new(7 * n);
    day.format(ours("%Y-%m-%d", "%d.%m.%Y")).to_string()
}

fn files() -> Vec<MockFile> {
    let mut out = Vec::new();
    let mut add = |folder: &str, name: String, mb: f64| {
        let folder = (!folder.is_empty()).then(|| folder.to_owned());
        out.push(MockFile { path: folder.into_iter().chain([name]).collect(), length: (mb * MB) as u64 });
    };
    let (season, specials) = (ours("Season 1", "Сезон 1"), ours("Specials", "Спецвыпуски"));
    let mut titles = ours(EN, RU).split('|');
    for n in (1..=39).filter(|n| *n != 8) {
        let title = titles.next().unwrap().replace('*', ours(LONG_EN, LONG_RU));
        let number = match n {
            7 => ours("episodes 7-8", "выпуски 7-8").to_owned(),
            _ => format!("{} {n}", ours("episode", "выпуск")),
        };
        let rest = format!("{} - {title}", day(n - 1));
        let size = if n == 7 { 301. } else { (138 + n * 37 % 31) as f64 };
        add(season, format!("{number} - {rest}.mkv"), size);
        if n <= 6 || n == 12 {
            add(season, format!("{number} - {rest}.ru.srt"), 0.04);
        }
        if n <= 2 || n == 7 {
            add(season, format!("{number} - {rest}.mka"), 21.);
        }
        if n == 12 {
            add(season, format!("{} 12 - {rest}.mkv", ours("ep", "серия")), 153.);
        }
    }
    add(season, format!("{} - {} - {}.mkv", ours("finale", "финал"), day(39), ours("Last fire", "Последний огонь")), 212.);
    for (n, title) in [(1, ours("How the lighthouse was built", "Как строили маяк")), (2, ours("Takes that failed", "Неудачные дубли"))] {
        add(specials, format!("{} {n} - {} - {title}.mkv", ours("episode", "выпуск"), day(41 + n)), 88. + n as f64);
    }
    add("", "sample.mkv".to_owned(), 12.);
    add("", format!("{}.nfo", ours("about the release", "о релизе")), 0.01);
    out
}

fn disc_files() -> Vec<MockFile> {
    let of = |disc: u32, n: u32| MockFile {
        path: vec![
            format!("{} {disc}", ours("Disc", "Диск")),
            format!("{} {n}.mkv", ours("episode", "серия")),
        ],
        length: ((90 + n * 7) as f64 * MB) as u64,
    };
    (1..=2).flat_map(|disc| (1..=4).map(move |n| of(disc, n))).collect()
}

fn album_files() -> Vec<MockFile> {
    let titles = ours(
        "Casting off|Harbour lights|The long swell|Two bells|A letter home|Fog signal|Shallow water|Morning, other side",
        "Отдать швартовы|Огни гавани|Долгая зыбь|Две склянки|Письмо домой|Туманный сигнал|Мелководье|Утро, другой берег",
    );
    let tracks = titles.split('|').enumerate().map(|(n, title)| (format!("{:02} - {title}.flac", n + 1), 28. + n as f64));
    let rest = [("cover.jpg".to_owned(), 1.4), ("rip.log".to_owned(), 0.01)];
    tracks.chain(rest).map(|(name, mb)| MockFile { path: vec![name], length: (mb * MB) as u64 }).collect()
}

pub(super) fn set(st: &mut State) {
    // The torrent's own name is the English one in every language: `--pick` finds it by that.
    let lists = [
        ("Keeper of the North Spit", ours("Keeper of the North Spit", "Смотритель Северной косы"), 6.2 * GB, 0.07, files()),
        ("Harbour sounds", ours("Harbour sounds", "Звуки гавани"), 0.9 * GB, 1., disc_files()),
        ("Low Tide - Night Crossing (2019)", ours("Low Tide - Night Crossing (2019)", "Отлив - Ночная переправа (2019)"), 0.25 * GB, 1., album_files()),
    ];
    for (i, (own, name, size, amount, files)) in lists.into_iter().enumerate() {
        let seed = Seed {
            ratio: Some(2.0),
            queue: (amount < 1.).then_some(3),
            down: (amount < 1.).then_some(1.2 * MB),
            finished_ago: (amount == 1.).then_some(7200),
            peers: Some(6),
            ..Seed::new(name, Kind::Intake, size, if i == 2 { ContentHint::Audio } else { ContentHint::Video }, amount)
        };
        let mut t = make_torrent(&mut st.r, &mut st.hash_n, &seed, st.now);
        let total: u64 = files.iter().map(|f| f.length).sum();
        t.t.original_name = own.to_owned();
        t.t.own_folder = true;
        t.files = files;
        (t.t.total_bytes, t.t.selected_bytes) = (total, total);
        t.t.progress_bytes = (total as f64 * amount) as u64;
        t.t.downloaded_bytes = t.t.progress_bytes;
        st.torrents.insert(i, t);
    }
}
