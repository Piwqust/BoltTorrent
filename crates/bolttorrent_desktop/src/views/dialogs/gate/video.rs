//! The video of a page (issue #227) in the add dialog: the way from a page to its video, and in which quality it comes.
//! All of it is there only when the person has a yt-dlp.

use std::rc::Rc;

use bolttorrent_core::{VideoLink, VideoLook, VideoPick};
use gpui_kit::{App, Context, Div, InteractiveElement as _, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px};

use super::{GateView, one::One};
use crate::{
    api::{Kind, Preview, Source},
    format::bytes,
    i18n::{L, Lf},
    theme::{self, Palette},
    views::dialogs::{Btn, Size, btn, note, select},
};

/// «1080p · 412 MB»; the first is the best there is.
fn words(pick: &VideoPick, first: bool) -> String {
    let what = match pick.height {
        _ if pick.sound => L("Only the sound", "Только звук").to_owned(),
        Some(h) if first => Lf!("Best, {h}p", "Лучшее, {h}p"),
        Some(h) => format!("{h}p"),
        None => L("Best", "Лучшее").to_owned(),
    };
    match pick.bytes {
        Some(n) if pick.about => Lf!("{what} · about {size}", "{what} · около {size}", size = bytes(n)),
        Some(n) => format!("{what} · {}", bytes(n)),
        None => what,
    }
}

impl One {
    fn video(&self) -> Option<&VideoLook> {
        self.preview.as_ref()?.direct.as_ref()?.video.as_ref()
    }

    fn picks(&self) -> &[VideoPick] {
        self.video().map_or(&[], |v| v.picks.as_slice())
    }

    /// Its source as the engine is asked to add it: with the quality that was chosen.
    pub(super) fn chosen_source(&self) -> Option<Source> {
        match self.source.clone()? {
            Source::Video(link) => {
                let title = self.video().map(|v| v.title.clone()).unwrap_or_default();
                Some(Source::Video(VideoLink { title, pick: self.picks().get(self.pick).cloned(), ..link }))
            }
            other => Some(other),
        }
    }
}

impl GateView {
    fn has_ytdlp(&self, cx: &App) -> bool {
        self.model.read(cx).backend().settings().video_tools().ytdlp.works()
    }

    /// The address on the dialog's page is one of a web page that can be looked at for a video.
    pub(super) fn page_with_video(&self, cx: &App) -> Option<String> {
        match &self.one.source {
            Some(Source::Url(link)) if self.one.page && self.kind == Kind::Intake && self.has_ytdlp(cx) => Some(link.clone()),
            _ => None,
        }
    }

    pub(super) fn look_for_video(&mut self, link: String, cx: &mut Context<Self>) {
        let video = Source::Video(VideoLink { url: link, title: String::new(), pick: None });
        self.replace_source(video, cx);
    }

    /// Nobody waits for the videos that are still looked for.
    pub(super) fn stop_videos(&mut self, cx: &mut Context<Self>) {
        let sought = |one: &One| match &one.source {
            Some(Source::Video(link)) if one.loading => Some((one.id, link.url.clone())),
            _ => None,
        };
        let all: Vec<_> = self.ones().filter_map(sought).collect();
        for (id, url) in all {
            self.model.read(cx).backend().torrents().stop_looking_for_video(&url);
            if let Some(one) = self.one_mut(id) {
                one.loading = false;
            }
        }
    }

    fn pick_quality(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(pick) = self.one.picks().get(i).cloned() else { return };
        let Some(was) = self.one.preview.clone() else { return };
        self.one.pick = i;
        let snap = self.model.read(cx).snap.clone();
        self.one.take(with_pick(&was, &pick), Kind::Intake, snap.as_deref(), None);
        cx.notify();
    }

    /// In which quality it comes.
    pub(super) fn render_quality(&self, p: &Palette, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let picks = self.one.picks();
        if picks.is_empty() {
            return None;
        }
        let names: Vec<String> = picks.iter().enumerate().map(|(i, v)| words(v, i == 0)).collect();
        let choice = select(
            "g-quality",
            &names,
            self.one.pick.min(names.len() - 1),
            30.,
            p,
            window,
            cx,
            |this: &mut Self| &mut this.menus,
            Rc::new(|this: &mut Self, i, _, cx| this.pick_quality(i, cx)),
            self.menus.open == Some("g-quality"),
        );
        let wants = self.one.video().is_some_and(|v| v.wants_ffmpeg);
        let more = wants.then(|| {
            div().debug_selector(|| "g-wants-ffmpeg".into()).mt(px(6.)).text_size(theme::fs(12.)).line_height(theme::fs(16.)).text_color(p.text_3).child(L(
                "This page has a better quality, but joining its picture and sound needs ffmpeg. Choose it in Settings → Downloads → Video pages.",
                "На странице есть качество получше, но чтобы соединить картинку со\u{a0}звуком, нужен ffmpeg. Выберите его в\u{a0}«Настройки → Загрузки → Страницы с\u{a0}видео».",
            ))
        });
        let line = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(theme::fs(13.))
            .text_color(p.text_2)
            .child(div().flex_shrink_0().child(L("Quality", "Качество")))
            .child(choice);
        Some(div().mb(px(8.)).debug_selector(|| "g-quality-row".into()).child(line).children(more))
    }

    /// The link gives a list of the parts of a video (.m3u8, .mpd), which is a file, but not what anybody wants.
    pub(super) fn render_list_of_parts(&self, p: &Palette, cx: &mut Context<Self>) -> Option<Div> {
        let Some(Source::Url(link)) = &self.one.source else { return None };
        let known = self.one.preview.as_ref().filter(|v| v.direct.is_some() && v.already.is_none())?;
        let name = known.name.to_ascii_lowercase();
        if !(name.ends_with(".m3u8") || name.ends_with(".mpd")) || !self.has_ytdlp(cx) {
            return None;
        }
        let link = link.clone();
        let go = btn("g-video", Btn::Ghost, Size::Sm, None, L("Get the video", "Взять само видео"), false, p)
            .debug_selector(|| "g-video".into())
            .on_click(cx.listener(move |this, _, _, cx| this.look_for_video(link.clone(), cx)));
        let said = L(
            "This is only a list of the parts of a video.",
            "Это только список частей видео.",
        );
        Some(note(true, said, p).debug_selector(|| "g-parts-list".into()).child(div().flex_shrink_0().child(go)))
    }
}

/// The preview as it is with this way to have the video: its size and the ending of its name.
fn with_pick(was: &Preview, pick: &VideoPick) -> Preview {
    let mut p = was.clone();
    let stem = p.name.rsplit_once('.').map_or(p.name.as_str(), |(stem, _)| stem);
    p.name = format!("{stem}.{}", pick.ending);
    p.total_bytes = pick.bytes.unwrap_or(0);
    for f in &mut p.files {
        (f.path, f.length) = (vec![p.name.clone()], p.total_bytes);
    }
    if let Some(d) = &mut p.direct {
        d.size_known = pick.bytes.is_some();
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, own_lang, set_lang};

    #[test]
    fn each_way_says_what_it_is() {
        let _g = own_lang();
        set_lang(Lang::En);
        let pick = |height, sound, bytes, about| VideoPick { height, sound, bytes, about, ..VideoPick::default() };
        assert_eq!(words(&pick(Some(1080), false, Some(2_000_000_000), true), true), format!("Best, 1080p · about {}", bytes(2_000_000_000)));
        assert_eq!(words(&pick(Some(720), false, None, false), false), "720p");
        assert_eq!(words(&pick(None, true, Some(5_000_000), false), false), format!("Only the sound · {}", bytes(5_000_000)));
        assert_eq!(words(&pick(None, false, None, false), true), "Best");
    }
}
