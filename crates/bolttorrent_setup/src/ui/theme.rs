//! The setup window's look, «Табло» as the owner picked it (round 12): «Ночь» (dark) and
//! «Бумага» (light) from the app's theme.rs, one lime accent, Inter and Inter Display.
//!
//! Copied, not shared: the app's theme.rs is large and tied to its appearance settings; the
//! installer needs a dozen colours. The font files are the app's (crates/bolttorrent_desktop/assets/
//! fonts), included from there, not copied.

use std::{borrow::Cow, sync::Arc};

use gpui_kit::component::{Theme, ThemeRegistry};
use gpui_kit::{App, FontFeatures, Hsla, Pixels, px, rgba};

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg: Hsla,
    pub raise: Hsla,
    pub raise_2: Hsla,
    pub raise_3: Hsla,
    pub line: Hsla,
    pub line_2: Hsla,
    pub text: Hsla,
    pub text_2: Hsla,
    pub text_3: Hsla,
    /// Tablo's one accent: lime on «Ночь», a black pill with lime ink on «Бумага».
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_ink: Hsla,
    /// A tick or a spinner that says «done» / «working»: lime on dark, ink on paper (lime on
    /// paper cannot be read).
    pub ok: Hsla,
    pub red: Hsla,
    pub red_hover: Hsla,
    pub red_ink: Hsla,
    pub amber: Hsla,
    pub tint_red: Hsla,
    pub tint_warn: Hsla,
    /// The caption's close button under the pointer (Windows' own red).
    pub close_hover: Hsla,
}

fn c(v: u32) -> Hsla {
    rgba(v).into()
}

impl Palette {
    pub fn new(dark: bool) -> Palette {
        if dark {
            Palette {

                bg: c(0x0a0a0bff),
                raise: c(0xffffff08),
                raise_2: c(0xffffff10),
                raise_3: c(0xffffff1c),
                line: c(0xffffff12),
                line_2: c(0xffffff1f),
                text: c(0xf2f2f3ff),
                text_2: c(0x9a9aa1ff),
                text_3: c(0x74747cff),
                accent: c(0xe4f21aff),
                accent_hover: c(0xeef55aff),
                accent_ink: c(0x151600ff),
                ok: c(0xe4f21aff),
                red: c(0xff6159ff),
                red_hover: c(0xff7a73ff),
                red_ink: c(0x1d0503ff),
                amber: c(0xffb224ff),
                tint_red: c(0xff61591f),
                tint_warn: c(0xffb2241f),
                close_hover: c(0xc42b1cff),
            }
        } else {
            Palette {

                bg: c(0xeeede8ff),
                raise: c(0xfbfaf7ff),
                raise_2: c(0x1a170f0d),
                raise_3: c(0x1a170f17),
                line: c(0x1a170f17),
                line_2: c(0x1a170f2b),
                text: c(0x141414ff),
                text_2: c(0x5e5d58ff),
                text_3: c(0x7a7870ff),
                accent: c(0x141414ff),
                accent_hover: c(0x2a2a2aff),
                accent_ink: c(0xe8f53aff),
                ok: c(0x141414ff),
                red: c(0xc8372dff),
                red_hover: c(0xb02f26ff),
                red_ink: c(0xffffffff),
                amber: c(0x9a5300ff),
                tint_red: c(0xc8372d1a),
                tint_warn: c(0x9a53001a),
                close_hover: c(0xc42b1cff),
            }
        }
    }
}

/// `a` → `b` by `t` (0..1): a hover fading in.
pub fn mix(a: Hsla, b: Hsla, t: f32) -> Hsla {
    if t <= 0. {
        return a;
    }
    if t >= 1. {
        return b;
    }
    let (ra, rb) = (gpui_kit::Rgba::from(a), gpui_kit::Rgba::from(b));
    gpui_kit::Rgba {
        r: ra.r + (rb.r - ra.r) * t,
        g: ra.g + (rb.g - ra.g) * t,
        b: ra.b + (rb.b - ra.b) * t,
        a: ra.a + (rb.a - ra.a) * t,
    }
    .into()
}

const FONTS: [&[u8]; 4] = [
    include_bytes!("../../../bolttorrent_desktop/assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../bolttorrent_desktop/assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../../../bolttorrent_desktop/assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../bolttorrent_desktop/assets/fonts/InterDisplay-SemiBold.ttf"),
];

/// `gpui_kit::init` without the Kit's search for its mono font, which costs seconds on a PC with
/// many fonts (the app's `theme::init_kit` says why); `mono` is ours.
pub fn init_kit(cx: &mut App) {
    let mut theme = Theme::default();
    theme.mono_font_family = ".SystemUIFont".into();
    cx.set_global(theme);
    gpui_kit::init(cx);
    let kit = ThemeRegistry::global(cx);
    let light = kit.default_light_theme().clone();
    let dark = kit.default_dark_theme().clone();
    let theme = Theme::global_mut(cx);
    theme.light_theme = light;
    theme.dark_theme = dark;
}

pub fn load_fonts(cx: &App) {
    let fonts = FONTS.iter().map(|f| Cow::Borrowed(*f)).collect();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        eprintln!("Could not load the bundled fonts: {e:#}");
    }
}

pub const INTER: &str = "Inter";
pub const INTER_DISPLAY: &str = "Inter Display";
/// Paths and registry keys, as in the concept: Cascadia Mono (Windows 11), else Consolas.
pub fn mono() -> &'static str {
    static F: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        let fonts = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from("C:\\Windows"))
            .join("Fonts");
        if fonts.join("CascadiaMono.ttf").exists() {
            "Cascadia Mono"
        } else {
            "Consolas"
        }
    })
}

/// Figures that do not jump while they change (the percent).
pub fn tnum() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// A text size of the design. The setup has no text-size setting of its own: Windows' scaling
/// applies through the DPI.
pub fn fs(size: f32) -> Pixels {
    px(size)
}

/// A corner radius of the design.
pub fn r(radius: f32) -> Pixels {
    px(radius)
}
