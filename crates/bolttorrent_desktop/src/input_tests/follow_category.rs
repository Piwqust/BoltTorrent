//! Issue #67: torrents from qBittorrent follow their category and Settings: the tick that takes its
//! share limits over, the way back for the ones with limits of their own, and the action in "Category,
//! tags, limits".

use super::*;
use crate::{
    api::{GlobalLimits, LimitChoice, PauseReason, SeedLimits, ShareAction, StateName, Torrent},
    model::SettingsSection,
};

fn globals(w: &mut Win) -> GlobalLimits {
    w.read(|m| m.engine_now().unwrap().share_globals())
}

/// Brings the demo's 87 torrents over; `press`: the tick is pressed first.
fn bring_over(w: &mut Win, press: bool) {
    w.update_model(|m, cx| m.open_settings(true, Some(SettingsSection::General), cx));
    w.settle();
    w.scroll_to("set-qb-limits");
    if press {
        w.click_at("set-qb-limits");
        w.frames(2);
    }
    w.scroll_to("set-qb-go");
    w.click_at("set-qb-go");
    let said = |m: &AppModel| m.toaster.toasts.iter().any(|t| t.text.contains("Brought over: 86"));
    w.tick_until("they are here", |w| w.read(said));
}

/// Settings nobody changed take qBittorrent's limits unless the tick is taken off; what was chosen
/// here stays unless it is put on.
#[gpui_kit::test]
fn the_limits_of_qbittorrent_come_over_by_a_tick(cx: &mut TestAppContext) {
    let installed = GlobalLimits::of(&bolttorrent_core::EngineSettings::default());
    let theirs = GlobalLimits { action: ShareAction::SuperSeed, ..GlobalLimits::default() };
    for (press, after) in [(false, theirs), (true, installed)] {
        let mut w = open(cx, Look::Tablo);
        assert_eq!(globals(&mut w), installed);
        bring_over(&mut w, press);
        assert_eq!(globals(&mut w), after, "pressed: {press}");
    }
    let chosen = GlobalLimits { ratio: Some(3.), ..installed };
    for (press, after) in [(false, chosen), (true, theirs)] {
        let mut w = open(cx, Look::Classic);
        w.update_model(|m, _| drop(m.backend().settings().set_default_ratio(Some(3.))));
        w.tick_until("a ratio of our own", |w| globals(w) == chosen);
        bring_over(&mut w, press);
        assert_eq!(globals(&mut w), after, "pressed: {press}");
    }
}

/// The downloads of the demo's first category, as they are now.
fn of_linux(w: &mut Win) -> Vec<Torrent> {
    w.read(|m| {
        let all = &m.snap.as_deref().unwrap().torrents;
        let linux = |t: &&Torrent| t.kind == Kind::Intake && t.category.as_deref() == Some("Linux");
        all.iter().filter(linux).cloned().collect()
    })
}

/// "3 torrents have limits of their own" in a category's options, the button under it, and «Undo».
#[gpui_kit::test]
fn the_torrents_of_a_category_follow_it_again(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = open(cx, look);
        let imported = SeedLimits {
            ratio: LimitChoice::Own(0.1),
            action: Some(ShareAction::Stop),
            ..SeedLimits::default()
        };
        let all = of_linux(&mut w);
        assert!(all.len() > 1, "the demo has some");
        for t in &all {
            w.update_model(|m, _| drop(m.backend().torrents().set_share_limits(&t.info_hash, SeedLimits::default())));
        }
        w.update_model(|m, cx| {
            m.opens.settings = Some("cat:Linux".into());
            m.open_settings(true, Some(SettingsSection::Downloads), cx)
        });
        w.tick_until("the options of Linux", |w| w.drawn("set-catrule-ratio-row"));
        assert!(!w.drawn("set-catrule-own-row"), "they all follow it");

        for t in &all {
            w.update_model(|m, _| drop(m.backend().torrents().set_share_limits(&t.info_hash, imported)));
        }
        w.tick_until("it says so", |w| w.drawn("set-catrule-own-row"));
        w.scroll_to("set-catrule-follow");
        w.click_at("set-catrule-follow");
        let follow = |w: &mut Win| of_linux(w).iter().all(|t| t.share == SeedLimits::default());
        w.tick_until("they follow it", follow);
        w.tick_until("nothing is left to say", |w| !w.drawn("set-catrule-own-row"));
        w.undo_until("each has its own again", |w| of_linux(w).iter().all(|t| t.share == imported));
    }
}

/// The action for several at once in "Category, tags, limits": one that stands at its limit seeds on.
#[gpui_kit::test]
fn the_action_is_set_for_several_torrents(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = open(cx, look);
        w.update_model(|m, cx| m.set_mode(Kind::Intake, cx));
        let all: Vec<String> = of_linux(&mut w).into_iter().map(|t| t.info_hash.clone()).collect();
        let edit = all.clone();
        w.update_model(|m, cx| m.ask_edit(Some(edit), cx));
        w.frames(3);
        w.click_at("ed-more");
        w.frames(2);
        w.scroll_to("ed-action-sel");
        w.click_at("ed-action-sel");
        w.frames(2);
        w.click_at("ed-action-opt-4");
        w.frames(2);
        w.click_at("ed-go");
        w.tick_until("all of them super seed", |w| {
            of_linux(w).iter().all(|t| t.share.action == Some(ShareAction::SuperSeed))
        });
        let stands = |t: &Torrent| t.state == StateName::Done || t.pause_reason == Some(PauseReason::Ratio);
        assert!(!of_linux(&mut w).iter().any(stands));
    }
}
