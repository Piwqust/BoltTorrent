//! Round 44: the speed menu as sliders. A limit holds once the slider is let go, the wheel and the
//! keys go by a notch, the number can be typed, and there is a way back; the list is one press away
//! and is remembered.

use gpui_kit::{Modifiers, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, point, px};

use super::{Win, open};
use crate::{api::SpeedMode, model::SpeedAsk, prefs::Look, views::speed_slider::LETS_GO};

fn limits(w: &mut Win) -> (SpeedMode, Option<u32>, Option<u32>) {
    w.read(|m| {
        let s = m.engine_now().unwrap();
        (s.speed_mode, s.download_limit_kib, s.upload_limit_kib)
    })
}

/// The middle of a slider's line, `part` of the way along it.
fn along(w: &mut Win, name: &str, part: f32) -> Point<Pixels> {
    let b = w.area_named(name);
    // The words are under it.
    let air = px(crate::views::speed_slider::SpeedSlider::AIR);
    point(b.left() + air + (b.size.width - air * 2.) * part, b.top() + px(14.))
}

fn rest(w: &mut Win) {
    w.cx.executor().advance_clock(LETS_GO + std::time::Duration::from_millis(20));
    w.frames(2);
}

/// Each look with its button.
fn looks(cx: &mut TestAppContext, run: impl Fn(&mut Win, &'static str)) {
    for (look, button) in [(Look::Tablo, "tb-speed"), (Look::Classic, "cl-limits")] {
        let mut w = open(cx, look);
        w.click_at(button);
        w.frames(2);
        assert!(w.drawn("speed-panel"), "{look:?}: sliders are what one gets at first");
        run(&mut w, button);
    }
}

#[gpui_kit::test]
fn a_limit_holds_once_the_slider_is_let_go(cx: &mut TestAppContext) {
    looks(cx, |w, _| {
        // 1, 2, 5, 10, 20 MB/s and no limit: six notches.
        let (end, five) = (along(w, "speed-down", 1.), along(w, "speed-down", 0.5));
        w.cx.simulate_mouse_down(end, MouseButton::Left, Modifiers::none());
        w.cx.simulate_mouse_move(point(end.x - px(60.), end.y), MouseButton::Left, Modifiers::none());
        // Far off the line the drag goes on.
        w.cx.simulate_mouse_move(point(five.x + px(4.), five.y + px(200.)), MouseButton::Left, Modifiers::none());
        w.frames(1);
        assert_eq!(limits(w), (SpeedMode::Full, None, None), "nothing holds under the hand");
        w.cx.simulate_mouse_up(five, MouseButton::Left, Modifiers::none());
        w.frames(2);
        assert_eq!(limits(w), (SpeedMode::Full, Some(5 * 1024), None));
        assert!(w.drawn("speed-panel") && w.drawn("speed-down-back"));
        // Another press, and back to what there was at first.
        let two = along(w, "speed-down", 2. / 6.);
        w.cx.simulate_click(two, Modifiers::none());
        w.frames(1);
        assert_eq!(limits(w).1, Some(2 * 1024));
        w.click_at("speed-down-back");
        w.frames(2);
        assert_eq!(limits(w), (SpeedMode::Full, None, None));
        assert!(!w.drawn("speed-down-back"));
    });
}

#[gpui_kit::test]
fn the_wheel_and_the_keys_go_by_a_notch(cx: &mut TestAppContext) {
    looks(cx, |w, button| {
        let at = along(w, "speed-up", 0.5);
        for _ in 0..2 {
            w.cx.simulate_event(ScrollEvent {
                position: at,
                delta: ScrollDelta::Lines(point(0., -3.)),
                ..Default::default()
            });
        }
        w.frames(1);
        assert_eq!(limits(w).2, None, "it holds once the wheel rests");
        rest(w);
        assert_eq!(limits(w).2, Some(2 * 1024));
        // The keys: Quiet mode, the download, by two notches down from no limit.
        w.keys("down down left left");
        assert_eq!(limits(w).1, None);
        rest(w);
        assert_eq!(limits(w).1, Some(10 * 1024));
        w.keys("home");
        // Esc takes back what does not hold yet, then the panel goes.
        w.keys("escape");
        assert!(w.drawn("speed-panel"));
        rest(w);
        assert_eq!(limits(w).1, Some(10 * 1024));
        // Closed before the keys rested: it was meant.
        w.keys("left");
        w.click_at(button);
        w.frames(3);
        assert!(!w.drawn("speed-panel"));
        assert_eq!(limits(w).1, Some(5 * 1024));
    });
}

#[gpui_kit::test]
fn the_number_can_be_typed(cx: &mut TestAppContext) {
    looks(cx, |w, _| {
        w.click_at("speed-down-number");
        w.frames(2);
        w.type_text("7 MB/s");
        w.keys("enter");
        w.frames(2);
        assert_eq!(limits(w).1, Some(7 * 1024));
        // On a slider a digit begins it; what is no speed stays with the reason.
        w.keys("3 enter");
        w.frames(2);
        assert_eq!(limits(w).1, Some(7 * 1024));
        w.type_text(" MB/s");
        w.keys("enter");
        w.frames(2);
        assert_eq!(limits(w).1, Some(3 * 1024));
        // Emptied it is no limit; Esc leaves it as it was.
        w.keys("enter");
        w.type_text("9 MB/s");
        w.keys("escape");
        w.frames(2);
        assert!(w.drawn("speed-panel"));
        assert_eq!(limits(w).1, Some(3 * 1024));
        w.keys("enter backspace enter");
        w.frames(2);
        assert_eq!(limits(w).1, None);
    });
}

#[gpui_kit::test]
fn quiet_mode_is_a_switch_and_the_way_back_brings_it_again(cx: &mut TestAppContext) {
    looks(cx, |w, _| {
        w.keys("down space");
        w.wait(|m| m.snap.as_ref().unwrap().settings.speed_mode == SpeedMode::Quiet);
        w.frames(2);
        assert!(w.drawn("speed-panel"), "it stays open");
        // A limit of one's own ends it; the way back says so.
        let one = along(w, "speed-up", 0.5);
        w.cx.simulate_click(one, Modifiers::none());
        w.frames(2);
        assert_eq!((limits(w).0, limits(w).2), (SpeedMode::Full, Some(1024)));
        w.keys("ctrl-z");
        w.frames(2);
        assert_eq!((limits(w).0, limits(w).2), (SpeedMode::Quiet, None));
    });
}

#[gpui_kit::test]
fn the_list_is_a_press_away_and_is_remembered(cx: &mut TestAppContext) {
    looks(cx, |w, button| {
        w.click_at("speed-as-list");
        w.frames(3);
        assert!(w.drawn("speed-menu") && !w.drawn("speed-panel"), "the list stands in its place");
        assert!(w.read(|m| m.prefs.speed_list));
        w.keys("escape");
        w.frames(3);
        assert!(!w.drawn("speed-menu"));
        w.click_at(button);
        w.frames(2);
        assert!(w.drawn("speed-menu") && !w.drawn("speed-panel"));
        // Its third line from the end leads back.
        w.keys("up up up enter");
        w.frames(3);
        assert!(w.drawn("speed-panel") && w.read(|m| !m.prefs.speed_list));
        w.click_at("speed-edit");
        w.frames(3);
        assert!(!w.drawn("speed-panel") && w.read(|m| matches!(m.dialogs.speeds, Some(SpeedAsk::Lists(_)))));
    });
}
