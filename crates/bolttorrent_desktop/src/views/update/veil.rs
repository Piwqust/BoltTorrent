//! Over the window that stands until the next BoltTorrent's is there (`crate::handover`): it is a picture
//! by now, and nothing in it answers. A restart is over in a moment as a rule; one that takes longer says so,
//! in one line at the foot.

use gpui_kit::{
    AnyElement, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use crate::{
    i18n::L,
    model::AppModel,
    theme::{self, Palette, Words as _},
    views::session_ctl::Leaving,
};

pub fn veil(m: &AppModel, p: &Palette) -> Option<AnyElement> {
    if m.win.leaving != Leaving::Standing {
        return None;
    }
    // The news say it themselves, on their button.
    let says = m.win.stands_long && m.dialogs.news.is_none();
    let line = || {
        div()
            .debug_selector(|| "veil-line".into())
            .px(px(16.))
            .py(px(10.))
            .rounded(theme::r(10.))
            .border_1()
            .border_color(p.line_2)
            .bg(p.raise_2)
            .text(13., 18.)
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text)
            .child(L("Restarting BoltTorrent…", "Перезапускаем BoltTorrent…"))
    };
    let veil = div()
        .id("veil")
        .debug_selector(|| "veil".into())
        .absolute()
        .inset_0()
        .occlude()
        .cursor_default()
        .flex()
        .items_end()
        .justify_center()
        .pb(px(48.))
        .when(says, |d| d.child(line()));
    Some(veil.into_any_element())
}
