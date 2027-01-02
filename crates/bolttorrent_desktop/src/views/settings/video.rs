//! «Страницы с видео» (Video pages, issue #227) of Settings → Downloads: which yt-dlp and ffmpeg of the person's bring
//! the video of a web page. This is the one place that speaks of it while there is no yt-dlp.

use gpui_kit::{Context, ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px};

use super::{SettingsView, ui};
use crate::{
    api::{AppSettings, VideoTool, VideoToolTrouble},
    i18n::{L, Lf},
    theme::Palette,
    views::after::After as _,
};

/// One of the two in the settings of the window.
type Chosen = fn(&mut AppSettings) -> &mut Option<String>;

impl SettingsView {
    /// None in Flatpak: programs outside of its sandbox cannot be started from it.
    pub(super) fn video_pages(&mut self, app: &AppSettings, p: &Palette, cx: &mut Context<Self>) -> Option<ui::Group> {
        #[cfg(target_os = "linux")]
        if bolttorrent_core::flatpak::id().is_some() {
            return None;
        }
        self.look_for_video_tools(app, cx);
        let found = self.dl_page.video.clone();
        let tool = |of: fn(&crate::api::VideoToolsView) -> &VideoTool| found.as_ref().map(|v| of(v).clone());
        let ytdlp = tool(|v| &v.ytdlp);
        let ffmpeg = tool(|v| &v.ffmpeg);
        let none = L(
            "Not found. Install yt-dlp and it is found here by itself, or choose it. Then the add dialog can look for a video on a web page.",
            "Не найден. Установите yt-dlp, и\u{a0}он найдётся сам, или выберите его. Тогда в\u{a0}окне добавления можно будет найти видео на странице.",
        );
        let first = self
            .video_tool_row(["set-video-ytdlp", "set-video-ytdlp-pick", "set-video-ytdlp-back"], "yt-dlp", ytdlp, none, |a| &mut a.ytdlp, app, p, cx)
            .keywords("yt-dlp ytdlp video page web site stream m3u8 mpd hls dash видео страница сайт ролик поток скачать");
        let none = L(
            "Not found. Without it only videos that come as one file can be downloaded, and those are often of a lower quality.",
            "Не найден. Без него скачиваются только видео, которые отдаются одним файлом, а\u{a0}их качество часто ниже.",
        );
        let second = self
            .video_tool_row(["set-video-ffmpeg", "set-video-ffmpeg-pick", "set-video-ffmpeg-back"], "ffmpeg", ffmpeg, none, |a| &mut a.ffmpeg, app, p, cx)
            .keywords("ffmpeg join merge sound picture quality mp4 mkv соединить склеить звук картинка качество");
        Some(
            ui::Group::new(L("Video pages", "Страницы с видео"))
                .intake(self.air_on(cx))
                .icon("film")
                .about(L(
                    "The video of a web page, downloaded with programs you install yourself. BoltTorrent does not bring or update them. Not possible while downloads go only through a chosen adapter",
                    "Видео с веб-страниц, которое скачивают программы, установленные вами. BoltTorrent их не приносит и\u{a0}не обновляет. Не работает, пока загрузки идут только через выбранный адаптер",
                ))
                .row(first)
                .row(second),
        )
    }

    /// Looks for them when the page opens, and when another one was chosen and that is saved.
    fn look_for_video_tools(&mut self, app: &AppSettings, cx: &mut Context<Self>) {
        let now = (app.ytdlp.clone(), app.ffmpeg.clone());
        if self.dl_page.video_of.as_ref() == Some(&now) || self.model.read(cx).app_settings_change() {
            return;
        }
        self.dl_page.video_of = Some(now.clone());
        let call = self.model.read(cx).backend().settings().look_for_video_tools();
        cx.after_ok(call, move |this, view, cx| {
            if this.dl_page.video_of.as_ref() == Some(&now) {
                this.dl_page.video = Some(view);
                cx.notify();
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn video_tool_row(
        &mut self,
        [id, pick, back]: [&'static str; 3],
        name: &'static str,
        tool: Option<VideoTool>,
        none: &'static str,
        of: Chosen,
        app: &AppSettings,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> ui::Row {
        let chosen = of(&mut app.clone()).is_some();
        let (hint, trouble) = match tool {
            None => (L("Looking for it…", "Ищем…").to_owned(), None),
            Some(VideoTool { path: None, .. }) => (none.to_owned(), None),
            Some(VideoTool { path: Some(path), version, trouble }) => {
                let hint = match version {
                    Some(version) => Lf!("Version {version}, {path}", "Версия {version}, {path}"),
                    None => path,
                };
                (hint, trouble)
            }
        };
        let trouble = trouble.map(|t| match t {
            VideoToolTrouble::NotIt => Lf!("This is not {name}, or it does not start.", "Это не {name}, или он не запускается"),
            VideoToolTrouble::Among => L(
                "Downloads go into its folder, and it runs programs that lie beside it. Move it to a folder of its own.",
                "В\u{a0}его папку попадают загрузки, а\u{a0}он запускает программы, которые лежат рядом. Перенесите его в\u{a0}отдельную папку",
            )
            .to_owned(),
            VideoToolTrouble::TooOld => Lf!("This {name} is too old. Update it.", "Этот {name} слишком старый. Обновите его"),
        });
        let choose = ui::button(pick, None, L("Choose a program…", "Выбрать программу…"), p).on_click(cx.listener(move |this, _, _, cx| {
            this.pick_path(false, cx, move |this, path, cx| match bolttorrent_services::check_player(&path) {
                Ok(()) => this.edit_app(cx, |a| *of(a) = Some(path)),
                Err(why) => this.toast_info(&why, cx),
            });
        }));
        let give_back = move |this: &mut Self, cx: &mut Context<Self>| this.edit_app(cx, |a| *of(a) = None);
        let by_itself = chosen.then(|| {
            ui::button(back, None, L("Find it by itself", "Найти автоматически"), p).on_click(cx.listener(move |this, _, _, cx| give_back(this, cx)))
        });
        ui::Row::new(id, name)
            .hint(hint)
            .warn(trouble)
            .control(div().flex().flex_wrap().justify_end().gap(px(6.)).children(by_itself).child(choose))
            .changed(chosen, cx.listener(move |this, _, _, cx| give_back(this, cx)))
    }
}
