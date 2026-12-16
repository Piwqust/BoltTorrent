//! The user's appearance beyond the look and light/dark: the theme preset of each look, the
//! accent, fonts, sizes and density. Saved in `window.json` under `"appearance"`; Settings →
//! «Оформление» changes it through `AppModel::set_appearance`, and `theme::apply` builds the
//! palette from it.
//!
//! Every field has a default, and a value that does not read (an unknown word, a number out of
//! range) falls back to its default alone, so an older or hand-edited file still loads. The
//! default is exactly the look the window had before this page existed.

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::prefs::Look;

/// How much room rows and lists take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Compact,
    #[default]
    Normal,
    Comfortable,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Compact, Density::Normal, Density::Comfortable];

    /// The factor row heights are multiplied by.
    pub fn factor(self) -> f32 {
        match self {
            Density::Compact => 0.85,
            Density::Normal => 1.0,
            Density::Comfortable => 1.15,
        }
    }
}

/// How round the corners of cards, buttons and fields are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Corners {
    #[default]
    Rounded,
    Soft,
    Square,
}

impl Corners {
    pub const ALL: [Corners; 3] = [Corners::Rounded, Corners::Soft, Corners::Square];

    /// The factor every corner radius is multiplied by.
    pub fn factor(self) -> f32 {
        match self {
            Corners::Rounded => 1.0,
            Corners::Soft => 0.55,
            Corners::Square => 0.2,
        }
    }
}

/// How much the window moves: as Windows' «Show animations» says, all of it, or the
/// reduced set (fades stay, movement goes).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionPref {
    #[default]
    System,
    Full,
    Reduced,
}

impl MotionPref {
    pub const ALL: [MotionPref; 3] = [MotionPref::System, MotionPref::Full, MotionPref::Reduced];
}

/// The text sizes the page offers, in per cent.
pub const TEXT_SIZES: [u32; 4] = [90, 100, 110, 125];
const TEXT_MIN: u32 = 90;
const TEXT_MAX: u32 = 125;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Appearance {
    /// The preset keys (`theme::PRESETS`) of each look, for dark and for light.
    pub tablo_dark: String,
    pub tablo_light: String,
    pub classic_dark: String,
    pub classic_light: String,
    /// The accent of each look as "#rrggbb"; none keeps the preset's own.
    pub tablo_accent: Option<String>,
    pub classic_accent: Option<String>,
    /// Font families; none keeps the bundled Inter (and the system's mono font).
    pub font_text: Option<String>,
    pub font_display: Option<String>,
    pub font_mono: Option<String>,
    /// Text size in per cent, 90–125.
    pub text_size: u32,
    pub density: Density,
    pub corners: Corners,
    /// The Mica backdrop of Windows 11 behind the window (where Windows has it).
    pub mica: bool,
    pub motion: MotionPref,
    /// The mouse wheel glides instead of jumping a notch at a time (`smooth.rs`).
    pub smooth_scroll: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Appearance {
            tablo_dark: "night".into(),
            tablo_light: "paper".into(),
            classic_dark: "classic-dark".into(),
            classic_light: "classic-light".into(),
            tablo_accent: None,
            classic_accent: None,
            font_text: None,
            font_display: None,
            font_mono: None,
            text_size: 100,
            density: Density::Normal,
            corners: Corners::Rounded,
            mica: true,
            motion: MotionPref::System,
            smooth_scroll: true,
        }
    }
}

/// The keys of the saved object.
const KEYS: [&str; 15] = [
    "tablo_dark",
    "tablo_light",
    "classic_dark",
    "classic_light",
    "tablo_accent",
    "classic_accent",
    "font_text",
    "font_display",
    "font_mono",
    "text_size",
    "density",
    "corners",
    "mica",
    "motion",
    "smooth_scroll",
];

/// Starts from the default and takes each key that reads: a missing or bad value leaves only
/// itself at its default.
impl<'de> Deserialize<'de> for Appearance {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        fn take<T: DeserializeOwned>(m: &Map<String, Value>, key: &str, into: &mut T) {
            if let Some(v) = m.get(key)
                && let Ok(v) = serde_json::from_value(v.clone())
            {
                *into = v;
            }
        }
        let mut a = Appearance::default();
        let Value::Object(m) = Value::deserialize(d)? else {
            return Ok(a);
        };
        take(&m, "tablo_dark", &mut a.tablo_dark);
        take(&m, "tablo_light", &mut a.tablo_light);
        take(&m, "classic_dark", &mut a.classic_dark);
        take(&m, "classic_light", &mut a.classic_light);
        take(&m, "tablo_accent", &mut a.tablo_accent);
        take(&m, "classic_accent", &mut a.classic_accent);
        take(&m, "font_text", &mut a.font_text);
        take(&m, "font_display", &mut a.font_display);
        take(&m, "font_mono", &mut a.font_mono);
        take(&m, "text_size", &mut a.text_size);
        take(&m, "density", &mut a.density);
        take(&m, "corners", &mut a.corners);
        take(&m, "mica", &mut a.mica);
        take(&m, "motion", &mut a.motion);
        take(&m, "smooth_scroll", &mut a.smooth_scroll);
        Ok(a)
    }
}

/// Font slots: the body text, big figures and headings, and the mono text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontSlot {
    Text,
    Display,
    Mono,
}

impl FontSlot {
    pub const ALL: [FontSlot; 3] = [FontSlot::Text, FontSlot::Display, FontSlot::Mono];

    pub fn key(self) -> &'static str {
        match self {
            FontSlot::Text => "text",
            FontSlot::Display => "display",
            FontSlot::Mono => "mono",
        }
    }
}

impl Appearance {
    /// The preset key chosen for a look in dark or light.
    pub fn preset_key(&self, look: Look, dark: bool) -> &str {
        match (look, dark) {
            (Look::Tablo, true) => &self.tablo_dark,
            (Look::Tablo, false) => &self.tablo_light,
            (Look::Classic, true) => &self.classic_dark,
            (Look::Classic, false) => &self.classic_light,
        }
    }

    pub fn set_preset(&mut self, look: Look, dark: bool, key: &str) {
        let slot = match (look, dark) {
            (Look::Tablo, true) => &mut self.tablo_dark,
            (Look::Tablo, false) => &mut self.tablo_light,
            (Look::Classic, true) => &mut self.classic_dark,
            (Look::Classic, false) => &mut self.classic_light,
        };
        *slot = key.to_owned();
    }

    /// The look's accent as 0xRRGGBB, when it has its own and it reads.
    pub fn accent(&self, look: Look) -> Option<u32> {
        self.accent_text(look).and_then(parse_hex)
    }

    pub fn accent_text(&self, look: Look) -> Option<&str> {
        match look {
            Look::Tablo => self.tablo_accent.as_deref(),
            Look::Classic => self.classic_accent.as_deref(),
        }
    }

    pub fn set_accent(&mut self, look: Look, rgb: Option<u32>) {
        let v = rgb.map(hex);
        match look {
            Look::Tablo => self.tablo_accent = v,
            Look::Classic => self.classic_accent = v,
        }
    }

    pub fn font(&self, slot: FontSlot) -> Option<&str> {
        match slot {
            FontSlot::Text => self.font_text.as_deref(),
            FontSlot::Display => self.font_display.as_deref(),
            FontSlot::Mono => self.font_mono.as_deref(),
        }
        .filter(|f| !f.trim().is_empty())
    }

    pub fn set_font(&mut self, slot: FontSlot, family: Option<String>) {
        let f = match slot {
            FontSlot::Text => &mut self.font_text,
            FontSlot::Display => &mut self.font_display,
            FontSlot::Mono => &mut self.font_mono,
        };
        *f = family;
    }

    /// The text size as a factor, kept within 90–125 %.
    pub fn text_scale(&self) -> f32 {
        self.text_size.clamp(TEXT_MIN, TEXT_MAX) as f32 / 100.
    }

    /// An appearance from `--appearance`: a .json file, or the JSON itself (single quotes may
    /// stand for double ones, so it passes through a command line). Missing keys are defaults.
    pub fn from_arg(arg: &str) -> Result<Appearance, String> {
        let text = if arg.trim_start().starts_with('{') {
            arg.replace('\'', "\"")
        } else {
            std::fs::read_to_string(arg).map_err(|e| format!("Could not read {arg}: {e}"))?
        };
        Appearance::from_json(&text)
    }

    /// An exported theme file, or the JSON of `--appearance`.
    pub fn from_json(text: &str) -> Result<Appearance, String> {
        match serde_json::from_str::<Value>(text) {
            // Some other program's settings share none of the keys.
            Ok(Value::Object(m))
                if !m.is_empty() && !m.keys().any(|k| KEYS.contains(&k.as_str())) =>
            {
                Err("Not an appearance: none of its keys are known".to_owned())
            }
            Ok(v @ Value::Object(_)) => {
                serde_json::from_value(v).map_err(|e| format!("Not an appearance: {e}"))
            }
            Ok(_) => Err("Not an appearance: a JSON object is expected".to_owned()),
            Err(e) => Err(format!("Not JSON: {e}")),
        }
    }
}

/// "#rgb", "#rrggbb" (the # may be left out) as 0xRRGGBB.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().trim_start_matches('#');
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => u32::from_str_radix(h, 16).ok(),
        3 => {
            let v = u32::from_str_radix(h, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 0xf, (v >> 4) & 0xf, v & 0xf);
            Some(((r * 0x11) << 16) | ((g * 0x11) << 8) | (b * 0x11))
        }
        _ => None,
    }
}

/// 0xRRGGBB as "#rrggbb".
pub fn hex(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0xff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junk_reads_as_the_default() {
        let a: Appearance = serde_json::from_str(r#"{"no_such_key": 1}"#).unwrap();
        assert_eq!(a, Appearance::default());
    }

    #[test]
    fn every_written_key_is_read_back() {
        let v = serde_json::to_value(Appearance::default()).unwrap();
        let mut written: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        let mut known = KEYS.to_vec();
        written.sort_unstable();
        known.sort_unstable();
        assert_eq!(written, known);
        assert!(Appearance::from_json(r#"{"download_dir":"D:\\"}"#).is_err());
        assert_eq!(Appearance::from_json("{}"), Ok(Appearance::default()));
    }

    #[test]
    fn a_bad_value_drops_only_itself() {
        let a: Appearance = serde_json::from_str(
            r#"{"density":"huge","text_size":"big","mica":false,"tablo_dark":"midnight"}"#,
        )
        .unwrap();
        assert_eq!(a.density, Density::Normal);
        assert_eq!(a.text_size, 100);
        assert!(!a.mica);
        assert_eq!(a.tablo_dark, "midnight");
    }

    #[test]
    fn reads_what_it_writes() {
        let mut a = Appearance::default();
        a.set_preset(Look::Classic, false, "parchment");
        a.set_accent(Look::Tablo, Some(0xff5d8f));
        a.set_font(FontSlot::Mono, Some("Consolas".into()));
        a.density = Density::Compact;
        a.corners = Corners::Square;
        a.text_size = 110;
        let back: Appearance = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert_eq!(back, a);
        assert_eq!(back.preset_key(Look::Classic, false), "parchment");
        assert_eq!(back.accent(Look::Tablo), Some(0xff5d8f));
        assert_eq!(back.accent(Look::Classic), None);
        assert_eq!(back.font(FontSlot::Mono), Some("Consolas"));
    }

    #[test]
    fn hex_colours_read_loosely_and_write_one_way() {
        assert_eq!(parse_hex("#E4F21A"), Some(0xe4f21a));
        assert_eq!(parse_hex("e4f21a"), Some(0xe4f21a));
        assert_eq!(parse_hex(" #abc "), Some(0xaabbcc));
        assert_eq!(parse_hex("#abcd"), None);
        assert_eq!(parse_hex("#ggg"), None);
        assert_eq!(parse_hex("#+12345"), None);
        assert_eq!(parse_hex(""), None);
        assert_eq!(hex(0x0a0b0c), "#0a0b0c");
    }

    #[test]
    fn text_size_stays_in_range() {
        let a = Appearance {
            text_size: 400,
            ..Appearance::default()
        };
        assert_eq!(a.text_scale(), 1.25);
        let a = Appearance {
            text_size: 10,
            ..Appearance::default()
        };
        assert_eq!(a.text_scale(), 0.9);
    }

    #[test]
    fn the_command_line_takes_json_with_single_quotes() {
        let a = Appearance::from_arg("{'density':'compact','tablo_accent':'#ff5d8f'}").unwrap();
        assert_eq!(a.density, Density::Compact);
        assert_eq!(a.accent(Look::Tablo), Some(0xff5d8f));
        assert!(Appearance::from_arg("{nope").is_err());
        assert!(Appearance::from_json("[1]").is_err());
        assert!(Appearance::from_arg("Z:\\no\\such\\file.json").is_err());
    }
}
