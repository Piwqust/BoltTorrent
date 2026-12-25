//! The Dock of a Mac: the menu of its icon (the jump list of Windows), and over the icon the
//! progress of the downloads and a badge when a torrent is in trouble, as the taskbar button has.

use std::{cell::RefCell, sync::Arc};

use async_channel::Sender;
use gpui_kit::{App, Entity, Global, MenuItem, Window, actions};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{NSApplication, NSBezierPath, NSColor, NSImage, NSImageView};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use super::{
    Task,
    progress::{TaskbarState, taskbar_state},
    title,
};
use crate::{api::Snapshot, model::AppModel, tray::WindowAction};

actions!(
    bolttorrent_dock,
    [DockAdd, DockMagnet, DockCreate, DockSearch, DockRss, DockPauseAll, DockResumeAll]
);

/// The bundle says who the app is.
pub fn set_app_id() {}

/// A Mac ends the app through its quit callbacks every time (`app::run`).
pub fn session_ending() -> bool {
    false
}

struct Shell {
    last: Option<Arc<Snapshot>>,
    shown: Dock,
}

impl Global for Shell {}

/// What the icon shows now: the bar in hundredths, whether it is grey, the badge.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Dock {
    bar: Option<(u8, bool)>,
    trouble: bool,
}

impl Dock {
    fn of(state: TaskbarState) -> Self {
        let part = |done: u64, total: u64| {
            (u128::from(done) * 100 / u128::from(total.max(1))).min(100) as u8
        };
        match state {
            // There is no moving bar in the Dock: checking shows nothing.
            TaskbarState::None | TaskbarState::Checking => Self::default(),
            TaskbarState::Normal(d, t) => Self {
                bar: Some((part(d, t), false)),
                trouble: false,
            },
            TaskbarState::Paused(d, t) => Self {
                bar: Some((part(d, t), true)),
                trouble: false,
            },
            // All of it: nothing downloads, something is in trouble.
            TaskbarState::Error(1, 1) => Self {
                bar: None,
                trouble: true,
            },
            TaskbarState::Error(d, t) => Self {
                bar: Some((part(d, t), false)),
                trouble: true,
            },
        }
    }
}

/// The Dock's icon is there with the window and without it.
pub fn take_window(_: &Window, _: &mut App) {}
pub fn leave_window(_: &mut App) {}

pub fn install(cx: &mut App, model: &Entity<AppModel>, tx: Sender<WindowAction>) {
    macro_rules! ask {
        ($($action:ty => $task:expr),* $(,)?) => {$({
            let tx = tx.clone();
            cx.on_action(move |_: &$action, _| {
                let _ = tx.try_send(WindowAction::Do($task));
            });
        })*};
    }
    ask!(
        DockAdd => Task::Add,
        DockMagnet => Task::Magnet,
        DockCreate => Task::Create,
        DockSearch => Task::Search,
        DockRss => Task::Rss,
        DockPauseAll => Task::PauseAll,
        DockResumeAll => Task::ResumeAll,
    );
    cx.set_global(Shell {
        last: None,
        shown: Dock::default(),
    });
    write_menu(cx);
    cx.observe(model, |model, cx| {
        let Some(snap) = model.read(cx).snap.clone() else { return };
        let shell = cx.global_mut::<Shell>();
        if shell.last.as_ref().is_some_and(|l| Arc::ptr_eq(l, &snap)) {
            return;
        }
        let want = Dock::of(taskbar_state(&snap));
        shell.last = Some(snap);
        if shell.shown != want {
            shell.shown = want;
            draw(want);
        }
    })
    .detach();
}

/// The language changed: the Dock's menu says it anew.
pub fn sync_language(cx: &mut App) {
    if cx.has_global::<Shell>() {
        write_menu(cx);
    }
}

fn write_menu(cx: &App) {
    let items = Task::JUMP_LIST.into_iter().flat_map(|task| {
        let name = title(task);
        let item = match task {
            Task::Add => MenuItem::action(name, DockAdd),
            Task::Magnet => MenuItem::action(name, DockMagnet),
            Task::Create => MenuItem::action(name, DockCreate),
            Task::Search => MenuItem::action(name, DockSearch),
            Task::Rss => MenuItem::action(name, DockRss),
            Task::PauseAll => MenuItem::action(name, DockPauseAll),
            Task::ResumeAll => MenuItem::action(name, DockResumeAll),
            Task::Quit | Task::Quiet => return vec![],
        };
        if task == Task::PauseAll {
            vec![MenuItem::separator(), item]
        } else {
            vec![item]
        }
    });
    cx.set_dock_menu(items.collect());
}

fn draw(dock: Dock) {
    thread_local! {
        /// The app's own icon, before anything was drawn on it.
        static ICON: RefCell<Option<Retained<NSImage>>> = const { RefCell::new(None) };
    }
    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    let tile = app.dockTile();
    tile.setBadgeLabel(dock.trouble.then(|| NSString::from_str("!")).as_deref());
    let icon = ICON.with_borrow_mut(|i| {
        i.get_or_insert_with(|| {
            app.applicationIconImage()
                .unwrap_or_else(|| NSImage::initWithSize(mtm.alloc(), NSSize::new(128., 128.)))
        })
        .clone()
    });
    match dock.bar {
        None => tile.setContentView(None),
        Some((part, idle)) => {
            let image = with_bar(mtm, &icon, f64::from(part) / 100., idle);
            let view = NSImageView::initWithFrame(
                NSImageView::alloc(mtm),
                NSRect::new(NSPoint::ZERO, tile.size()),
            );
            view.setImage(Some(&image));
            tile.setContentView(Some(&view));
        }
    }
    tile.display();
}

/// The icon with a bar over its foot, `part` of it full.
#[allow(deprecated)] // lockFocus: one small picture, drawn at once
fn with_bar(mtm: MainThreadMarker, icon: &NSImage, part: f64, idle: bool) -> Retained<NSImage> {
    const SIDE: f64 = 256.;
    let full = NSRect::new(NSPoint::ZERO, NSSize::new(SIDE, SIDE));
    let image = NSImage::initWithSize(mtm.alloc(), full.size);
    image.lockFocus();
    icon.drawInRect(full);
    let (w, h) = (SIDE * 0.72, SIDE * 0.085);
    let at = NSPoint::new((SIDE - w) / 2., SIDE * 0.155);
    let pill = |x: f64, y: f64, w: f64, h: f64| {
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)),
            h / 2.,
            h / 2.,
        )
    };
    let color = |r: f64, g: f64, b: f64, a: f64| NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a);
    color(0.04, 0.04, 0.043, 0.92).setFill();
    pill(at.x, at.y, w, h).fill();
    let edge = 3.;
    let room = w - 2. * edge;
    let inner = h - 2. * edge;
    // Never thinner than its own round ends.
    let filled = (room * part).max(inner);
    if idle {
        color(0.62, 0.62, 0.64, 1.).setFill();
    } else {
        color(1., 1., 1., 1.).setFill();
    }
    pill(at.x + edge, at.y + edge, filled, inner).fill();
    image.unlockFocus();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_shows_the_downloads_and_the_trouble() {
        let bar = |s| Dock::of(s).bar;
        assert_eq!(Dock::of(TaskbarState::None), Dock::default());
        assert_eq!(bar(TaskbarState::Normal(130, 400)), Some((32, false)));
        assert_eq!(bar(TaskbarState::Paused(30, 100)), Some((30, true)));
        assert_eq!(bar(TaskbarState::Normal(0, 0)), Some((0, false)));
        let error = Dock::of(TaskbarState::Error(1, 1));
        assert!(error.trouble && error.bar.is_none());
        assert!(Dock::of(TaskbarState::Error(130, 400)).bar.is_some());
    }
}
