//! Tablo's own parts, shared by its views: the numbers ([`figure`]), the solid bars and columns
//! ([`meters`]), the motion its views share ([`anim`]) and the state icons.

pub mod anim;
pub mod figure;
pub mod meters;

use gpui_kit::{FontWeight, Hsla, Pixels, SharedString, TextRun, Window, font};

use crate::{api::StateName, theme};

/// How wide `text` is drawn in the text font at `size` and `weight`: to tell whether a name is
/// cut short, and which parts of a row of controls still fit before it is laid out.
pub fn text_width(window: &mut Window, text: &str, size: Pixels, weight: FontWeight) -> f32 {
    let mut f = font(theme::font_text());
    f.weight = weight;
    let run = TextRun {
        len: text.len(),
        font: f,
        color: gpui_kit::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line =
        window
            .text_system()
            .shape_line(SharedString::from(text.to_owned()), size, &[run], None);
    f32::from(line.width)
}

/// The icon of a torrent's state (the rows, the drawer's header).
pub fn state_svg(state: StateName) -> &'static str {
    match state {
        StateName::Error => "triangle-alert",
        StateName::Checking => "scan-search",
        StateName::Moving => "folder-input",
        StateName::Paused => "circle-pause",
        StateName::Queued => "clock",
        StateName::WaitingAdapter => "unplug",
        StateName::WaitingNetwork => "wifi-off",
        StateName::Downloading => "circle-arrow-down",
        StateName::Seeding => "circle-arrow-up",
        StateName::Done => "circle-check",
    }
}

/// Whether the state's icon is the solid one: the torrent is at work, or has an error to look at.
/// One that stands (paused, queued, waiting, done) keeps the line.
pub fn state_solid(state: StateName) -> bool {
    matches!(
        state,
        StateName::Downloading
            | StateName::Seeding
            | StateName::Checking
            | StateName::Moving
            | StateName::Error
    )
}

/// A torrent's state icon, `size` px, in `color`.
pub fn state_icon(state: StateName, size: f32, color: Hsla) -> gpui_kit::Div {
    theme::svg_icon_as(state_svg(state), size, color, state_solid(state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_icon_is_bundled() {
        use StateName::*;
        for s in [
            Error,
            Checking,
            Moving,
            Paused,
            Queued,
            WaitingAdapter,
            WaitingNetwork,
            Downloading,
            Seeding,
            Done,
        ] {
            let path = format!("icons/{}.svg", state_svg(s));
            assert!(crate::icons::find(&path).is_some(), "the icon set has no {path}");
        }
    }
}
