//! What the demo engine is started with (`--scenario`, `--awards`, …): the states of a list that a picture or
//! a test wants.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Scenario {
    #[default]
    Normal,
    /// The adapter is gone (for 95 s already).
    Lost,
    /// No torrents, no history.
    Empty,
    /// The engine is still looking for the adapter.
    Starting,
    /// The torrents of Normal, but the daily history is today's alone (the first day).
    FirstDay,
    /// The torrents of Normal with twelve days of history behind them.
    Young,
    /// A first start without an adapter: Empty, and config.toml's default adapter is not
    /// there («Адаптер не выбран», the hints of round 13).
    NoAdapter,
    /// The torrents of Normal with troubles of every kind (round 14, «Что починить»): Air's
    /// port moved and nobody connects, a dead tracker and a silent one, files gone, a full disk.
    Troubles,
    /// Nobody gets into Air since its port moved, and three downloads are in trouble
    /// (`demo/health.rs`).
    Unwell,
    /// As most people have it: downloads and seeds on the regular network, no VPN adapter and
    /// no Air.
    Plain,
    /// Plain with everything that Settings can help with: the port was busy and nobody gets in, the
    /// router keeps silent, the web interface answers only here and has no password, the download
    /// folder's drive is away.
    Unreached,
    /// Four seeds whose long names differ only at the end, and nothing else (round 25: how the
    /// owner's own list looks).
    Few,
    /// Two downloads at a time and five waiting for their turn (`demo/queue.rs`).
    Queue,
    /// Five thousand torrents (`demo/queue.rs`).
    Many,
    /// Torrents all along the road of copies, 0× to 34 000× (`demo/miles.rs`).
    Miles,
    /// Hardly any room left on D:, and many finished downloads on it (`demo/full.rs`).
    Full,
    /// The torrents of Normal while the download session takes a long list (issue #12): it is
    /// up, the first downloads seed, the rest wait for their turn to load.
    Loading,
    /// Downloads waiting for their check, checked in full and quickly, and paused midway in it,
    /// with long names (issues #9 and #10, `demo/checks.rs`).
    Checks,
    /// The torrents of Normal, one download of many files pointed by hand at a folder that holds
    /// a part of them: paused, with "Download the rest here" (issue #14).
    Found,
    /// The downloads of Plain while a long list starts (2.5.0's story): one comes into the session
    /// each second, those that can seed first, while the start counts the list in, then its checks.
    Waking,
    /// The torrents of Normal with every state of the tracker column (issue #36,
    /// `demo/tracker_states.rs`).
    Trackers,
    /// The torrents of Normal, one stopped by each cause there is (issue #39,
    /// `demo/stop_states.rs`).
    Stops,
    /// Downloads on the regular network, one held back by each cause «Почему медленно?» names
    /// (`demo/slow.rs`).
    Slow,
    /// Two downloads whose files get their room on a slow disk, before anything comes (issue #176,
    /// `demo/slow.rs`).
    Reserving,
    /// Everything the disk can be busy with, and everything that can wait for it (issue #181,
    /// `demo/disk_jobs.rs`).
    Jobs,
    /// A torrent moves to another drive and three wait for it (`demo/disk_jobs.rs`).
    Moves,
    /// The same, and nothing has moved for four minutes.
    MoveStands,
    /// Chosen files of a download checked, each with another result, and such a check under way
    /// (issue #42, `demo/check_files.rs`).
    Chosen,
    /// Normal, deleted files go to the bin, and a finished download has unticked files still on the
    /// disk (issues #109 and #111, `demo/drop_files.rs`).
    Unticked,
    /// Two finished downloads, one refused by its trackers every few minutes (`demo/again.rs`).
    Again,
    /// Some forty addresses are banned by hand (issue #95), there is a blocklist, and the peers' providers
    /// show (issue #225).
    Bans,
    /// Five thousand of them.
    BansLong,
    /// Files from http(s) links (issue #46, `demo/links.rs`).
    Links,
    /// Plain, and a season to be renamed (issue #170, `demo/season.rs`).
    Season,
    /// Plain, on a computer with VPNs to choose from (issue #75, `demo/vpn.rs`).
    Vpns,
    /// The same, and the torrents go through a WireGuard file.
    VpnOn,
    /// The same, and the VPN they went through is gone.
    VpnLost,
    /// The same, and it is in no list any more.
    VpnGone,
    /// The torrents go through a program's proxy, and a rule of the program lets them past its VPN.
    VpnPast,
    /// None is on, and one was until a while ago: the switch turns it on again.
    VpnUsed,
    /// The one that is chosen is still connecting.
    VpnWait,
    /// The VPN's other end has the usual address.
    VpnSame,
    /// Nobody can say which address others see behind it.
    VpnMute,
    /// None is chosen, and everything on this computer goes through one.
    VpnSystem,
    /// None is chosen, and the Privacy page has a proxy.
    VpnProxy,
    /// As the owner has it: what is seeded in Air goes through a VPN given to it by hand, the downloads go straight.
    VpnSeeds,
    /// The downloads go through one, and Air through another.
    VpnTwo,
}

/// What the demo address of the React window chose for the engine itself.
#[derive(Clone, Debug, Default)]
pub struct DemoOptions {
    pub scenario: Scenario,
    /// `reach=none`: Air's session has had no incoming connection.
    pub reach_none: bool,
    /// `--awards`: how far the awards have come, whatever the scenario.
    pub awards: Option<DemoAwards>,
    /// The app settings' theme (`theme=` of the address).
    pub theme: ThemePref,
    /// `--update`: how things stand with a new version (`update::STATES`).
    pub update: Option<&'static str>,
}

/// The states of the awards that no scenario comes to by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DemoAwards {
    None,
    /// The first one, and nothing else.
    One,
    /// Every award but the secrets.
    Secrets,
    All,
}

impl Scenario {
    pub fn parse(s: &str) -> Option<Scenario> {
        match s {
            "normal" => Some(Scenario::Normal),
            "lost" => Some(Scenario::Lost),
            "empty" => Some(Scenario::Empty),
            "starting" => Some(Scenario::Starting),
            "firstday" => Some(Scenario::FirstDay),
            "young" => Some(Scenario::Young),
            "noadapter" => Some(Scenario::NoAdapter),
            "troubles" => Some(Scenario::Troubles),
            "unwell" => Some(Scenario::Unwell),
            "plain" => Some(Scenario::Plain),
            "unreached" => Some(Scenario::Unreached),
            "few" => Some(Scenario::Few),
            "queue" => Some(Scenario::Queue),
            "many" => Some(Scenario::Many),
            "miles" => Some(Scenario::Miles),
            "full" => Some(Scenario::Full),
            "loading" => Some(Scenario::Loading),
            "checks" => Some(Scenario::Checks),
            "found" => Some(Scenario::Found),
            "waking" => Some(Scenario::Waking),
            "trackers" => Some(Scenario::Trackers),
            "stops" => Some(Scenario::Stops),
            "slow" => Some(Scenario::Slow),
            "reserving" => Some(Scenario::Reserving),
            "jobs" => Some(Scenario::Jobs),
            "moves" => Some(Scenario::Moves),
            "movestands" => Some(Scenario::MoveStands),
            "chosen" => Some(Scenario::Chosen),
            "unticked" => Some(Scenario::Unticked),
            "bans" => Some(Scenario::Bans),
            "bans-long" => Some(Scenario::BansLong),
            "links" => Some(Scenario::Links),
            "season" => Some(Scenario::Season),
            "again" => Some(Scenario::Again),
            "vpns" => Some(Scenario::Vpns),
            "vpnon" => Some(Scenario::VpnOn),
            "vpnlost" => Some(Scenario::VpnLost),
            "vpngone" => Some(Scenario::VpnGone),
            "vpnpast" => Some(Scenario::VpnPast),
            "vpnused" => Some(Scenario::VpnUsed),
            "vpnwait" => Some(Scenario::VpnWait),
            "vpnsame" => Some(Scenario::VpnSame),
            "vpnmute" => Some(Scenario::VpnMute),
            "vpnsystem" => Some(Scenario::VpnSystem),
            "vpnproxy" => Some(Scenario::VpnProxy),
            "vpnseeds" => Some(Scenario::VpnSeeds),
            "vpntwo" => Some(Scenario::VpnTwo),
            _ => None,
        }
    }

    /// What the disk does is what is to be seen (`demo/disk_jobs.rs`).
    pub(super) fn disk(self) -> bool {
        matches!(self, Scenario::Jobs | Scenario::Moves | Scenario::MoveStands)
    }

    /// As most people have it: the regular network, no Air.
    pub(super) fn plain(self) -> bool {
        matches!(self, Scenario::Plain | Scenario::Unreached | Scenario::Season) || self.vpns() && !self.vpns_air()
    }

    /// A computer with VPNs where one is Air's.
    pub(super) fn vpns_air(self) -> bool {
        matches!(self, Scenario::VpnSeeds | Scenario::VpnTwo)
    }

    /// A computer with VPNs (`api::demo::vpn`).
    pub(super) fn vpns(self) -> bool {
        use Scenario::{VpnGone, VpnLost, VpnMute, VpnOn, VpnPast, VpnProxy, VpnSame, VpnSystem, VpnUsed, VpnWait, Vpns};
        matches!(self, Vpns | VpnOn | VpnLost | VpnGone | VpnPast | VpnUsed | VpnWait | VpnSame | VpnMute | VpnSystem | VpnProxy)
            || self.vpns_air()
    }

    /// No torrents and no history yet.
    pub(super) fn empty(self) -> bool {
        matches!(self, Scenario::Empty | Scenario::NoAdapter)
    }
}

impl DemoAwards {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "none" => DemoAwards::None,
            "one" => DemoAwards::One,
            "secrets" => DemoAwards::Secrets,
            "all" => DemoAwards::All,
            _ => return None,
        })
    }

    pub(super) fn apply(self, list: &mut [AwardState], now: u64) {
        for (i, s) in list.iter_mut().enumerate() {
            let earned = match self {
                DemoAwards::None => false,
                DemoAwards::One => s.award == Award::FirstCopy,
                DemoAwards::Secrets => !s.secret(),
                DemoAwards::All => true,
            };
            if earned {
                let days = 3 + (i as u64 * 37) % 300;
                s.earned_unix = s.earned_unix.or(Some(now.saturating_sub(days * DAY)));
                s.value = s.value.max(s.target);
            } else {
                // Some of the way, each its own.
                let share = (i as u64 * 37) % 80;
                s.earned_unix = None;
                s.value = s.value.min(s.target / 100 * share + s.target % 100 * share / 100);
            }
            s.seen = true;
        }
    }
}
