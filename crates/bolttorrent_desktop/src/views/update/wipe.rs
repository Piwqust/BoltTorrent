//! The new version takes the place of the old one: a light rises from the foot of the window and wipes the old window
//! away (`light` paints it). After an update, and after a new build (`tools\deploy.ps1`).
//!
//! On Windows the old window still stands when the new one is ready (`crate::handover`). The new one takes a picture of
//! it, puts that over itself and lets the old one go, which nobody sees; then the light comes. Where there is no old window
//! any more (macOS, Linux, a version up to 2.8.2, a start in the tray) the bare ground stands over the new one until it has
//! something to show, or until somebody opens it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use gpui_kit::{
    Bounds, Context, Corners, Entity, IntoElement, ParentElement as _, Pixels, Render, RenderImage, Rgba, Size,
    Styled as _, Task, Window, canvas, div, point, relative, size,
};

use crate::{model::AppModel, motion, theme};

use super::light::{Glass, Light, Picture};

/// From the first glow to the last.
const LASTS: Duration = Duration::from_millis(1600);
/// How long a new window may take until it has something to show.
const LATEST: Duration = Duration::from_millis(1500);
/// The most pixels the light is painted in: it is soft, the video card draws it larger.
const SOFT: f32 = 520_000.;

/// How big the light is painted for a window of this size.
fn soft(w: f32, h: f32) -> (usize, usize) {
    let less = (w * h / SOFT).sqrt().max(2.);
    ((w / less) as usize, (h / less) as usize)
}

#[derive(Default)]
pub enum Wipe {
    /// Nothing of it is there.
    #[default]
    Over,
    /// The old window's picture, or the bare ground, stands over the new one.
    Covers {
        old: Option<Arc<Shot>>,
        new: Option<Arc<Shot>>,
        /// It goes on by itself, as soon as the window is seen and has something to show.
        alone: bool,
    },
    Rises { old: Option<Arc<Shot>>, new: Option<Arc<Shot>>, since: Instant },
}

/// A window as it looked, and as it looks through the light.
pub struct Shot {
    whole: Arc<RenderImage>,
    glass: Glass,
}

fn image(px: Vec<u8>, w: usize, h: usize) -> Option<Arc<RenderImage>> {
    let picture = image::RgbaImage::from_raw(w as u32, h as u32, px)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(picture)])))
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Shot {
    /// Takes a few hundredths of a second: not for the window's thread.
    pub fn of(p: Picture) -> Option<Self> {
        let (w, h) = soft(p.w as f32, p.h as f32);
        let glass = Glass::of(&p, w, h)?;
        Some(Self { glass, whole: image(p.px, p.w, p.h)? })
    }
}

impl AppModel {
    /// The old window stands over this one from now on; `wipe_rises` lets the light come.
    #[cfg(windows)]
    pub fn wipe_covers(&mut self, old: Shot, new: Option<Shot>, cx: &mut Context<Self>) {
        self.win.wipe = Wipe::Covers { old: Some(Arc::new(old)), new: new.map(Arc::new), alone: false };
        cx.notify();
    }

    /// There is no old window: the ground covers the new one, and the light comes when that is seen.
    pub fn wipe_alone(&mut self) {
        self.win.wipe = Wipe::Covers { old: None, new: None, alone: true };
    }

    pub fn wipe_rises(&mut self, cx: &mut Context<Self>) {
        if let Wipe::Covers { old, new, .. } = std::mem::take(&mut self.win.wipe) {
            self.win.wipe = Wipe::Rises { old, new, since: Instant::now() };
            cx.notify();
        }
    }
}

pub struct WipeView {
    model: Entity<AppModel>,
    /// What was drawn last: the video card holds it until it is told.
    last: Option<Arc<RenderImage>>,
    /// Waits for the window to have something to show.
    waits: Option<Task<()>>,
}

impl WipeView {
    pub fn new(model: Entity<AppModel>, cx: &mut Context<Self>) -> Self {
        cx.observe(&model, |this, model, cx| {
            if this.last.is_some() || !matches!(model.read(cx).win.wipe, Wipe::Over) {
                cx.notify();
            }
        })
        .detach();
        Self { model, last: None, waits: None }
    }

    fn wait(&mut self, cx: &mut Context<Self>) {
        const LOOK: Duration = Duration::from_millis(15);
        if self.waits.is_some() {
            return;
        }
        let model = self.model.clone();
        self.waits = Some(cx.spawn(async move |_, cx: &mut gpui_kit::AsyncApp| {
            let mut waited = Duration::ZERO;
            // Two frames at the least, so that what is behind the ground has been laid out.
            while waited < LOOK * 3 || (waited < LATEST && cx.update(|cx| model.read(cx).still_empty())) {
                cx.background_executor().timer(LOOK).await;
                waited += LOOK;
            }
            model.update(cx, |m, cx| m.wipe_rises(cx));
        }));
    }

    /// The light at `t` of its time, and down to where the old window stands under it.
    fn light(t: f32, [old, new]: [Option<&Shot>; 2], room: Size<Pixels>, ground: [u8; 3], night: bool) -> Option<(Arc<RenderImage>, f32)> {
        let (w, h) = (room.width.as_f32().max(1.), room.height.as_f32().max(1.));
        let (w, h) = soft(w, h);
        let light = Light::at(t, w as f32 / h.max(1) as f32);
        let px = light.paint(w, h, old.map(|s| &s.glass), new.map(|s| &s.glass), ground, night);
        Some((image(px, w, h)?, light.seam()))
    }

    fn forget(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(last) = self.last.take() {
            cx.drop_image(last, Some(window));
        }
    }
}

impl Render for WipeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let m = self.model.read(cx);
        let (old, new, since, waits) = match &m.win.wipe {
            Wipe::Over => {
                self.waits = None;
                self.forget(window, cx);
                return div();
            }
            Wipe::Covers { old, new, alone } => (old.clone(), new.clone(), None, *alone && m.shown),
            Wipe::Rises { old, new, since } => (old.clone(), new.clone(), Some(*since), false),
        };
        if waits {
            self.wait(cx);
        }
        let (p, room) = (theme::colors(cx), crate::chrome::room(window));
        let t = since.map_or(0., |s| s.elapsed().as_secs_f32() / motion::d(LASTS).as_secs_f32());
        if t >= 1. || motion::reduced() {
            // Its pictures go with it.
            self.forget(window, cx);
            for shot in [old, new].into_iter().flatten() {
                cx.drop_image(shot.whole.clone(), Some(window));
            }
            let model = self.model.clone();
            cx.defer(move |cx| {
                model.update(cx, |m, cx| {
                    m.win.wipe = Wipe::Over;
                    cx.notify();
                });
            });
            return div();
        }
        let ground = p.bg;
        let drawn = since.and_then(|_| {
            window.request_animation_frame();
            let c = Rgba::from(ground);
            let rgb = [c.r, c.g, c.b].map(|v| (v * 255.).round() as u8);
            Self::light(t, [old.as_deref(), new.as_deref()], room, rgb, p.dark)
        });
        let (light, stands) = drawn.map_or((None, 1.), |(light, seam)| (Some(light), seam));
        self.forget(window, cx);
        self.last.clone_from(&light);
        let whole = old.as_ref().map(|s| s.whole.clone());
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            // The old window, or the bare ground, where the light has not come yet.
            .children(whole.is_none().then(|| div().absolute().top_0().left_0().w_full().h(relative(stands)).bg(ground)))
            .child(
                canvas(
                    |_, _, _| (),
                    move |all: Bounds<Pixels>, _, window, _| {
                        let (w, h) = (all.size.width, all.size.height);
                        let mut lay = |seen: Bounds<Pixels>, whole: Bounds<Pixels>, picture: Arc<RenderImage>| {
                            if let Err(e) = window.paint_image(seen, whole, Corners::default(), picture, 0, false) {
                                tracing::debug!("The light could not be drawn: {e:#}");
                            }
                        };
                        if let Some(whole) = whole.filter(|_| stands > 0.) {
                            lay(Bounds { origin: all.origin, size: size(w, h * stands) }, all, whole);
                        }
                        if let Some(light) = light {
                            // A point more on each side: at its edge a picture is mixed with what lies beside it.
                            let of = light.size(0);
                            let (dx, dy) = (w / of.width.0 as f32, h / of.height.0 as f32);
                            let wide = Bounds {
                                origin: point(all.origin.x - dx, all.origin.y - dy),
                                size: size(w + dx * 2., h + dy * 2.),
                            };
                            lay(all, wide, light);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_of_any_size_is_painted_in_half_a_million_points() {
        assert_eq!(soft(1000., 600.), (500, 300), "never more than half of it");
        for (w, h) in [(2560., 1400.), (3840., 2160.), (900., 2400.)] {
            let (x, y) = soft(w, h);
            assert!((x * y) as f32 <= SOFT && (x * y) as f32 > SOFT * 0.9, "{x} {y}");
            assert!((x as f32 / y as f32 - w / h).abs() < 0.01);
        }
    }

    #[test]
    fn a_picture_that_is_none_is_not_taken() {
        assert!(Shot::of(Picture { px: Vec::new(), w: 0, h: 0 }).is_none());
        let shot = Shot::of(Picture { px: vec![7; 40 * 30 * 4], w: 40, h: 30 }).unwrap();
        assert_eq!(shot.whole.size(0), size(gpui_kit::DevicePixels(40), gpui_kit::DevicePixels(30)));
    }
}
