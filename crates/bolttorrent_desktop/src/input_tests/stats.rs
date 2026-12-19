//! Round 25: Statistics of one direction alone. The switch beside the period (and the palette)
//! governs the whole page, in both looks, and every state of the page can be drawn.

use gpui_kit::TestAppContext;

use super::{Win, open, open_with};
use crate::{
    api::demo::Scenario,
    model::StartOptions,
    prefs::{Flow, Look, Prefs},
};

fn flow(w: &mut Win) -> Flow {
    w.read(|m| m.prefs.stats.flow)
}

#[gpui_kit::test]
fn one_direction_governs_the_whole_page(cx: &mut TestAppContext) {
    for look in [Look::Tablo, Look::Classic] {
        let mut w = open(cx, look);
        w.update_model(|m, cx| m.open_stats(cx));
        w.frames(2);
        assert_eq!(flow(&mut w), Flow::All);
        for id in ["stats-upload", "stats-download", "stats-ratio", "stats-peak"] {
            assert!(w.drawn(id), "{look:?}: {id} is of everything");
        }
        assert!(w.drawn("stats-ratio-line") && !w.drawn("stats-pace"));

        for (at, want) in [("stats-flow-1", Flow::Up), ("stats-flow-2", Flow::Down)] {
            w.click_at(at);
            w.frames(2);
            assert_eq!(flow(&mut w), want, "{look:?}");
            for id in ["stats-total", "stats-average", "stats-best-day", "stats-best-hour"] {
                assert!(w.drawn(id), "{look:?} {want:?}: {id}");
            }
            // Nothing of the two together, nor a switch of its own in a panel, is left.
            for id in [
                "stats-upload",
                "stats-download",
                "stats-ratio",
                "stats-peak",
                "stats-ratio-line",
                "stats-hours-0",
            ] {
                assert!(!w.drawn(id), "{look:?} {want:?}: {id}");
            }
            assert!(w.drawn("stats-pace"));
            // What was received ranks one way: there is no switch to contradict the page's.
            assert_eq!(w.drawn("stats-rank-0"), want == Flow::Up);
        }

        // Today has an hour's average and a usual day to stand beside.
        w.click_at("stats-period-0");
        w.frames(2);
        assert_eq!(w.read(|m| m.prefs.stats.period.clone()).as_deref(), Some("1d"));
        assert!(w.drawn("stats-usual") && !w.drawn("stats-best-day"));
        assert_eq!(flow(&mut w), Flow::Down, "the period leaves the direction");
        w.click_at("stats-flow-0");
        w.frames(2);
        assert!(w.drawn("stats-ratio-line") && w.drawn("stats-upload"));
    }
}

#[gpui_kit::test]
fn the_palette_opens_statistics_of_one_direction(cx: &mut TestAppContext) {
    let mut w = open(cx, Look::Tablo);
    for (words, want) in [
        ("statistics sent upload only", Flow::Up),
        ("statistics received download only", Flow::Down),
        ("statistics all both", Flow::All),
    ] {
        w.update_model(|m, cx| m.close_stats(cx));
        w.keys("ctrl-p");
        w.type_text(words);
        w.keys("enter");
        assert!(w.read(|m| m.stats_open && !m.palette_open), "{words}");
        assert_eq!(flow(&mut w), want);
    }
}

/// A year of history, twelve days, the first day, none at all, and a window without Air: each
/// period and direction of them is drawn.
#[gpui_kit::test]
fn every_state_of_the_page_is_drawn(cx: &mut TestAppContext) {
    for scenario in [
        Scenario::Normal,
        Scenario::Young,
        Scenario::FirstDay,
        Scenario::Empty,
        Scenario::Plain,
    ] {
        let mut w = open_with(
            cx,
            Look::Tablo,
            scenario,
            Prefs::default(),
            StartOptions::default(),
        );
        w.update_model(|m, cx| m.open_stats(cx));
        for flow in Flow::ALL {
            for period in ["1d", "7d", "30d", "12m", "all"] {
                w.update_model(|m, cx| {
                    m.edit_stats(
                        |s| {
                            s.flow = flow;
                            s.period = Some(period.into());
                        },
                        cx,
                    )
                });
                w.frames(2);
                let first = if flow == Flow::All {
                    "stats-upload"
                } else {
                    "stats-total"
                };
                assert!(w.drawn(first), "{flow:?} {period}");
                // Under the chart there is something to show once there is a history.
                assert_eq!(w.drawn("stats-records"), scenario != Scenario::Empty);
            }
        }
    }
}
