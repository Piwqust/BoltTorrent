//! English and Russian, `L("English", "Русский")` as in the app. The language follows Windows'
//! display language unless `--lang` says otherwise.

use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Ru,
}

impl Lang {
    pub fn parse(s: &str) -> Option<Lang> {
        match s {
            "en" => Some(Lang::En),
            "ru" => Some(Lang::Ru),
            _ => None,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn lang() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::Ru,
        _ => Lang::En,
    }
}

pub fn set_lang(l: Lang) {
    CURRENT.store(l as u8, Ordering::Relaxed);
}

/// The text in the current language.
#[allow(non_snake_case)]
pub fn L<'a>(en: &'a str, ru: &'a str) -> &'a str {
    match lang() {
        Lang::En => en,
        Lang::Ru => ru,
    }
}

/// Russian when Windows shows its menus in Russian (or in another language of the former USSR
/// whose users mostly read Russian: Belarusian, Kazakh, Kyrgyz, Ukrainian are not counted, they
/// get English), else English.
pub fn system_lang() -> Lang {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;
        // LANG_RUSSIAN is 0x19; the primary language is the low 10 bits of a LANGID
        let id = unsafe { GetUserDefaultUILanguage() };
        if id & 0x3ff == 0x19 {
            return Lang::Ru;
        }
    }
    Lang::En
}

/// "12.3 MB" / "12,3 МБ".
pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / (1024. * 1024.);
    let (n, unit) = if mb >= 1024. {
        (mb / 1024., L("GB", "ГБ"))
    } else {
        (mb, L("MB", "МБ"))
    };
    let text = format!("{n:.1}");
    let text = if lang() == Lang::Ru {
        text.replace('.', ",")
    } else {
        text
    };
    format!("{text} {unit}")
}
