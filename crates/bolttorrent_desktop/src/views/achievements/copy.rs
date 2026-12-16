//! What the achievements are called and how their progress reads, in both languages.

use crate::{
    api::{Award, AwardGroup, AwardState, Tier, Unit},
    format,
    i18n::{L, Lang, lang, plural},
};

pub fn group_name(g: AwardGroup) -> &'static str {
    match g {
        AwardGroup::Sharing => L("Sharing", "Раздача"),
        AwardGroup::Intake => L("Intake", "Приёмная"),
        AwardGroup::Network => L("Air and network", "Эфир и сеть"),
        AwardGroup::Constancy => L("Constancy", "Постоянство"),
        AwardGroup::Rarity => L("Rarity", "Редкость"),
        AwardGroup::Master => L("Mastery", "Мастер"),
        AwardGroup::Night => L("Night", "Ночные"),
        AwardGroup::Secret => L("Secret", "Секретные"),
    }
}

pub fn tier_name(t: Tier) -> &'static str {
    match t {
        Tier::Bronze => L("Bronze", "Бронза"),
        Tier::Silver => L("Silver", "Серебро"),
        Tier::Gold => L("Gold", "Золото"),
        Tier::Platinum => L("Platinum", "Платина"),
    }
}

/// Its name and how it is earned.
pub fn text(a: Award) -> (&'static str, &'static str) {
    match a {
        Award::FirstCopy => (
            L("First seed", "Первая раздача"),
            L(
                "Give away one whole copy of a torrent",
                "Отдать целую копию раздачи",
            ),
        ),
        Award::Copies10 => (
            L("Ten copies", "Десять копий"),
            L(
                "Give away 10 copies, all torrents together",
                "Отдать 10 копий — все раздачи вместе",
            ),
        ),
        Award::Copies100 => (
            L("A hundred copies", "Сто копий"),
            L(
                "Give away 100 copies, all torrents together",
                "Отдать 100 копий — все раздачи вместе",
            ),
        ),
        Award::Copies1000 => (
            L("A thousand copies", "Тысяча копий"),
            L(
                "Give away 1000 copies, all torrents together",
                "Отдать 1000 копий — все раздачи вместе",
            ),
        ),
        Award::Ratio2 => (
            L("Twice over", "Вдвойне"),
            L("Reach ratio 2 on one torrent", "Рейтинг 2 на одной раздаче"),
        ),
        Award::Ratio5 => (
            L("Fivefold", "Впятеро"),
            L("Reach ratio 5 on one torrent", "Рейтинг 5 на одной раздаче"),
        ),
        Award::Ratio10 => (
            L("Tenfold", "Вдесятеро"),
            L(
                "Reach ratio 10 on one torrent",
                "Рейтинг 10 на одной раздаче",
            ),
        ),
        Award::Up100G => (
            L("A hundred gigabytes", "Сто гигабайт"),
            L("Upload 100 GB in all", "Отдать 100 ГБ за всё время"),
        ),
        Award::Up1T => (
            L("Terabyte", "Терабайт"),
            L("Upload 1 TB in all", "Отдать 1 ТБ за всё время"),
        ),
        Award::Up10T => (
            L("Ten terabytes", "Десять терабайт"),
            L("Upload 10 TB in all", "Отдать 10 ТБ за всё время"),
        ),
        Award::FirstDownload => (
            L("First download", "Первая загрузка"),
            L(
                "Download a torrent to the end in Intake",
                "Скачать раздачу до конца в Приёмной",
            ),
        ),
        Award::Downloads10 => (
            L("Ten downloads", "Десять загрузок"),
            L(
                "Download 10 torrents in Intake",
                "Скачать 10 раздач в Приёмной",
            ),
        ),
        Award::Downloads100 => (
            L("A hundred downloads", "Сто загрузок"),
            L(
                "Download 100 torrents in Intake",
                "Скачать 100 раздач в Приёмной",
            ),
        ),
        Award::Down100G => (
            L("Stocked up", "Запасы"),
            L("Download 100 GB in all", "Скачать 100 ГБ за всё время"),
        ),
        Award::Down1T => (
            L("Full pantry", "Полная кладовая"),
            L("Download 1 TB in all", "Скачать 1 ТБ за всё время"),
        ),
        Award::FirstIncoming => (
            L("Found you", "Вас нашли"),
            L(
                "A peer connects to Air by itself, through the VPN",
                "Пир сам подключился к Эфиру через VPN",
            ),
        ),
        Award::AirDay => (
            L("A day on air", "Сутки в эфире"),
            L(
                "Keep Air up for 24 hours without a drop",
                "24 часа Эфира без обрыва",
            ),
        ),
        Award::AirWeek => (
            L("A week on air", "Неделя в эфире"),
            L(
                "Keep Air up for 7 days without a drop",
                "7 дней Эфира без обрыва",
            ),
        ),
        Award::AirMonth => (
            L("A month on air", "Месяц в эфире"),
            L(
                "Keep Air up for 30 days without a drop",
                "30 дней Эфира без обрыва",
            ),
        ),
        Award::Crowd25 => (
            L("Company", "Компания"),
            L(
                "25 peers connected at once",
                "25 пиров на связи одновременно",
            ),
        ),
        Award::Crowd100 => (
            L("Crowd", "Толпа"),
            L(
                "100 peers connected at once",
                "100 пиров на связи одновременно",
            ),
        ),
        Award::Streak7 => (
            L("A week straight", "Неделя подряд"),
            L("Upload 7 days in a row", "Отдавать 7 дней подряд"),
        ),
        Award::Streak30 => (
            L("Marathon", "Марафон"),
            L("Upload 30 days in a row", "Отдавать 30 дней подряд"),
        ),
        Award::Streak100 => (
            L("A hundred days", "Сто дней"),
            L("Upload 100 days in a row", "Отдавать 100 дней подряд"),
        ),
        Award::Streak365 => (
            L("A whole year", "Целый год"),
            L("Upload 365 days in a row", "Отдавать 365 дней подряд"),
        ),
        Award::Veteran => (
            L("Old-timer", "Старожил"),
            L(
                "A year since the first day in the history",
                "Год с первого дня в истории",
            ),
        ),
        Award::Rescuer => (
            L("Rescuer", "Спасатель"),
            L(
                "Give a whole copy of a torrent that has one seed at most",
                "Отдать целую копию раздачи, у которой не больше одного сида",
            ),
        ),
        Award::LastSeed => (
            L("Last seed", "Последний сид"),
            L(
                "Seed a torrent for 24 hours as its only seed",
                "Сутки раздавать, когда других сидов нет",
            ),
        ),
        Award::Feeds => (
            L("Subscribed", "Подписка"),
            L("Add an RSS feed and a rule", "Добавить RSS-ленту и правило"),
        ),
        Award::Seeker => (
            L("Seeker", "Сыщик"),
            L("Connect a search indexer", "Подключить индексатор поиска"),
        ),
        Award::Author => (
            L("Author", "Автор"),
            L("Create a .torrent of your own", "Создать свой .torrent"),
        ),
        Award::Timetable => (
            L("On schedule", "По расписанию"),
            L("Turn on the speed schedule", "Включить расписание скорости"),
        ),
        Award::Order => (
            L("Tidy", "Порядок"),
            L(
                "Give a torrent a category or a tag",
                "Дать раздаче категорию или метку",
            ),
        ),
        Award::NightShift => (
            L("Night shift", "Ночная смена"),
            L(
                "Upload between 1 and 5 a.m.",
                "Отдавать между часом и пятью утра",
            ),
        ),
        Award::NightOwl => (
            L("Night owl", "Сова"),
            L("30 nights with upload", "30 ночей с отдачей"),
        ),
        Award::Phoenix => (
            L("Phoenix", "Феникс"),
            L(
                "Air came back after its adapter was lost",
                "Эфир вернулся после потери адаптера",
            ),
        ),
        Award::SuperSeed => (
            L("Super seed", "Суперсид"),
            L("Turn on super seeding", "Включить суперсидирование"),
        ),
        Award::Hush => (
            L("Still waters", "Тише воды"),
            L(
                "Turn on the quiet speed mode",
                "Включить тихий режим скорости",
            ),
        ),
        Award::Lightspeed => (
            L("Lightspeed", "Сверхсвет"),
            L("Reach 100 MB/s", "Разогнаться до 100 МБ/с"),
        ),
        Award::NewYear => (
            L("New Year's seed", "Новогодний"),
            L("Upload on the 1st of January", "Раздавать 1 января"),
        ),
    }
}

/// A secret one not earned yet shows only that it exists.
pub fn hidden(s: &AwardState) -> bool {
    s.secret() && !s.earned()
}

/// The name, or ??? for a hidden secret.
pub fn name(s: &AwardState) -> &'static str {
    if hidden(s) { "???" } else { text(s.award).0 }
}

/// How it is earned, or a hint for a hidden secret.
pub fn rule_text(s: &AwardState) -> &'static str {
    if hidden(s) {
        L(
            "A secret: it shows itself when earned",
            "Секрет: откроется, когда получите",
        )
    } else {
        text(s.award).1
    }
}

fn amount(unit: Unit, v: u64) -> String {
    match unit {
        Unit::Bytes => format::bytes(v),
        Unit::Speed => format::speed(v),
        Unit::Seconds => hours(v),
        Unit::Ratio => format::ratio(v as f64 / 100.),
        Unit::Copies => {
            let x = v as f64 / 100.;
            let s = if x < 10. {
                format!("{:.1}", (x * 10.).floor() / 10.)
            } else {
                format!("{}", x.floor())
            };
            match lang() {
                Lang::Ru => s.replace('.', ","),
                Lang::En => s,
            }
        }
        Unit::Count | Unit::Days | Unit::Steps | Unit::Flag => v.to_string(),
    }
}

/// "5 h", "3 d 4 h": whole hours, days past two of them.
fn hours(secs: u64) -> String {
    let h = secs / 3600;
    let (hh, dd) = (L("h", "ч"), L("d", "дн"));
    if h < 48 {
        format!("{h} {hh}")
    } else if h.is_multiple_of(24) {
        format!("{} {dd}", h / 24)
    } else {
        format!("{} {dd} {} {hh}", h / 24, h % 24)
    }
}

/// "412 GB of 1 TB", "23 of 30 days", "×1.4 of ×2"; None for what is simply done or not.
pub fn progress(s: &AwardState) -> Option<String> {
    // Done-or-not, and a first of something ("0 of 1"), read better as words.
    let first = s.unit == Unit::Count && s.target == 1;
    if s.unit == Unit::Flag || first || hidden(s) {
        return None;
    }
    let value = s.value.min(s.target);
    let of = L("of", "из");
    // Round amounts read without a decimal, the target and the value alike: "1 TB", "2×",
    // "0 of 10 copies" (not "0.0"), while "4.2 of 10 copies" keeps its tenth.
    let round = |a: String| {
        let a = a
            .replacen(".0\u{a0}", "\u{a0}", 1)
            .replacen(",0\u{a0}", "\u{a0}", 1)
            .replacen(".0×", "×", 1)
            .replacen(",0×", "×", 1);
        match a.strip_suffix(".0").or_else(|| a.strip_suffix(",0")) {
            Some(whole) => whole.to_owned(),
            None => a,
        }
    };
    let t = round(amount(s.unit, s.target));
    let v = round(amount(s.unit, value));
    Some(match s.unit {
        Unit::Days => {
            let days = plural(s.target, ["day", "days"], ["дня", "дней", "дней"]);
            format!("{v} {of} {t} {days}")
        }
        Unit::Copies => {
            let copies = match lang() {
                Lang::En => "copies",
                Lang::Ru => "копий",
            };
            format!("{v} {of} {t} {copies}")
        }
        _ => format!("{v} {of} {t}"),
    })
}

/// The month and year an award was earned: "Mar 2026" / "мар 2026".
pub fn earned_on(unix: u64) -> String {
    use chrono::Datelike as _;
    let d = format::local(unix).date_naive();
    format!("{} {} {}", d.day(), format::month_short(d), d.year())
}

/// "Earned 12 of 40".
pub fn counter(earned: usize, all: usize) -> String {
    match lang() {
        Lang::En => format!("Earned {earned} of {all}"),
        Lang::Ru => format!("Получено {earned} из {all}"),
    }
}

/// The summary toast of several unlocks.
pub fn summary(n: usize, past: bool) -> String {
    let what = plural(
        n as u64,
        ["award", "awards"],
        ["награда", "награды", "наград"],
    );
    match (lang(), past) {
        (Lang::En, true) => format!("From your history: {n} {what}"),
        (Lang::Ru, true) => format!("За прошлое: {n} {what}"),
        (Lang::En, false) => format!("{n} new {what}"),
        (Lang::Ru, false) => {
            let new = plural(n as u64, ["", ""], ["новая", "новые", "новых"]);
            format!("{n} {new} {what}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{TEST_LOCK, set_lang};

    fn state(award: Award, value: u64) -> AwardState {
        let r = award.rule();
        AwardState {
            award,
            group: r.group,
            tier: r.tier,
            unit: r.metric.unit(),
            value,
            target: r.target,
            earned_unix: None,
            past: false,
            seen: false,
        }
    }

    #[test]
    fn progress_reads_in_the_units_of_the_rule() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::Ru);
        assert_eq!(
            progress(&state(Award::Streak30, 23)).as_deref(),
            Some("23 из 30 дней")
        );
        assert_eq!(
            progress(&state(Award::Up1T, 412 << 30)).as_deref(),
            Some("412\u{a0}ГБ из 1\u{a0}ТБ")
        );
        assert_eq!(
            progress(&state(Award::Copies10, 420)).as_deref(),
            Some("4,2 из 10 копий")
        );
        // Nothing yet reads as a whole zero, as the gallery's whole counts do.
        assert_eq!(
            progress(&state(Award::Copies10, 0)).as_deref(),
            Some("0 из 10 копий")
        );
        assert_eq!(
            progress(&state(Award::Ratio2, 140)).as_deref(),
            Some("1,4× из 2×")
        );
        assert_eq!(
            progress(&state(Award::Ratio2, 0)).as_deref(),
            Some("0× из 2×")
        );
        assert_eq!(
            progress(&state(Award::AirWeek, 31 * 3600)).as_deref(),
            Some("31 ч из 7 дн")
        );
        assert_eq!(progress(&state(Award::Timetable, 0)), None);
        // A hidden secret tells nothing.
        assert_eq!(progress(&state(Award::Lightspeed, 50 << 20)), None);
        assert_eq!(name(&state(Award::Lightspeed, 0)), "???");
        set_lang(Lang::En);
        assert_eq!(
            progress(&state(Award::Downloads10, 12)).as_deref(),
            Some("10 of 10")
        );
        assert_eq!(summary(9, true), "From your history: 9 awards");
        set_lang(Lang::Ru);
        assert_eq!(summary(2, false), "2 новые награды");
        assert_eq!(summary(5, true), "За прошлое: 5 наград");
        assert_eq!(summary(21, true), "За прошлое: 21 награда");
    }
}
