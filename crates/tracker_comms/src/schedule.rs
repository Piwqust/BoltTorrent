//! When each tracker of each torrent is asked next, and who goes first.
//!
//! There is one schedule for a session. A tracker that waits for its time is a small record in it and
//! nothing else: no future, no timer, no channel. When its time comes it stands in the line of its
//! host, and its announce is made only when there is a place for it.
//!
//! What goes for every torrent at a host (its scheme, name and port) is known once, of the host:
//!
//! * One that has not answered yet is asked by one torrent, and the others wait for what comes of it.
//!   When that takes long a second one asks: the first may have lost a packet.
//! * One where nobody answers is left alone, twice as long each time. Whoever's turn comes meanwhile
//!   is told what is wrong and asks nobody. When the time is up one of them, any of them, tries.
//! * One that answers is asked by more and more at once; one that is slow about it, by a few while
//!   others wait for their hosts.
//!
//! Nothing here sends, waits or calls a torrent. `TrackerComms` does, by what [`Schedule::turn`]
//! says, and tells what came of it. The time is in milliseconds since the schedule began.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, VecDeque},
    net::SocketAddr,
    sync::Arc,
    time::Duration,
};

use librqbit_core::hash_id::Id20;
use tokio::task::JoinHandle;

use crate::{
    address::TrackerUrl,
    tracker_comms::{Torrent, TrackerOptions, UdpTrackerResolveResult},
};

pub(crate) type Ms = u64;

/// UDP announces at once. Each is two small packets and their answers; libtorrent does not count them.
const UDP_PLACES: usize = 100;
/// Places for what was asked for by hand alone, on top of the others.
const HAND_PLACES: usize = 10;
/// A host that takes longer than this to answer is a slow one.
const QUICK: Ms = 2_000;
/// So long after the first announce to a host a second one goes there, if nothing came of it yet.
/// (Windows takes two seconds to find a connection refused.)
const SECOND_TRY: Ms = 3_000;
/// So many announces in a row that nobody answered, and a host that did answer before counts as down.
/// One lost connection is not that yet.
const STRIKES: u8 = 3;
/// A host that is down is tried ahead of its time, if that is so long ago, for a torrent that just
/// started, and when another host is back (perhaps it was our own network that was away).
const LONG_AGO: Ms = 60_000;
/// While one tries a host that is down, it is looked at so often whether that one still does.
const LOOK: Ms = 10_000;
/// How long the addresses of a UDP tracker are taken for its own.
const ADDRESSES_KEEP: Ms = 60_000;
/// An address of a UDP tracker that does not answer while its other one does is left out so long.
const QUIET: Ms = 10 * 60_000;

/// The wait after an announce that failed `failures` times in a row: 10 s, doubling, up to
/// 10 minutes, with a little jitter.
fn retry_delay(failures: u32) -> Ms {
    let base = 10_000u64 << failures.saturating_sub(1).min(6);
    base.min(600_000) + rand::random_range(0..1000)
}

fn ms(d: Duration) -> Ms {
    u64::try_from(d.as_millis()).unwrap_or(Ms::MAX / 4)
}

/// One tracker of one torrent.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Key {
    pub torrent: u32,
    pub slot: u16,
}

/// What a tracker that was told "started" knows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Told {
    /// The torrent has every piece: it was so at the start, or "completed" was sent.
    pub completed: bool,
}

/// What a torrent asks for out of turn.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Call {
    /// Issue #53: more peers are wanted. A tracker that named a "min interval" is asked as soon as
    /// that is over; the others keep their interval.
    MorePeers,
    /// Announce now.
    Now,
}

/// Who goes first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Class {
    /// "Stopped": there is little time for it.
    Stopped,
    /// Asked for by hand, or the end of a download.
    Hand,
    /// It needs peers.
    Download,
    Seed,
}

const CLASSES: [Class; 4] = [Class::Stopped, Class::Hand, Class::Download, Class::Seed];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step {
    /// Until `due`.
    Rests,
    /// In the line of its host.
    InLine(Class),
    /// An announce is on its way.
    Asked,
    /// Nobody answers at its host: it is asked when somebody does.
    HostDown,
    /// The torrent ran before, and the "stopped" of then is still on its way.
    AwaitsStopped,
}

/// One tracker of a torrent that runs.
struct Slot {
    url: TrackerUrl,
    /// When it is asked next, while it rests.
    due: Ms,
    /// The tracker asked not to be announced to before, even by hand.
    allowed: Ms,
    host: u32,
    tier: u16,
    step: Step,
    failures: u8,
    told: Option<Told>,
    /// What was called for while the announce was on its way, and whether the torrent was
    /// downloaded by then.
    called: Option<(Call, bool)>,
    /// `allowed` is what the tracker said, so more peers may be asked for then.
    names_least: bool,
    /// The last announce was answered.
    ok: bool,
    /// It was asked for already, answered or not.
    asked_before: bool,
    /// By hand.
    by_hand: bool,
    /// In tiers: the one of its tier that is used.
    in_use: bool,
    /// It was asked for its numbers alone and did not give them: it is not asked again.
    no_scrape: bool,
}

impl Slot {
    fn rest_until(&mut self, due: Ms) {
        self.step = Step::Rests;
        self.due = due;
    }

    fn call(&mut self, call: Call, finished: bool, now: Ms) {
        match (call, self.step) {
            (Call::MorePeers, Step::Rests) => {
                if self.names_least {
                    self.due = self.due.min(self.allowed);
                }
            }
            (Call::Now, Step::Rests | Step::HostDown) => {
                // The end of the download is told at once, whatever the tracker allows.
                let owes = finished && self.told.is_some_and(|t| !t.completed);
                if self.allowed > now && !owes {
                    self.rest_until(self.due.min(self.allowed));
                } else {
                    self.by_hand = true;
                    self.rest_until(now);
                }
            }
            (Call::Now, Step::InLine(_) | Step::AwaitsStopped) => self.by_hand = true,
            (call, Step::Asked) => self.called = self.called.max(Some((call, finished))),
            (Call::MorePeers, _) => {}
        }
    }
}

struct Entry {
    torrent: Arc<Torrent>,
    /// By their tiers.
    slots: Box<[Slot]>,
    /// When it is looked at next; `Ms::MAX`: when something happens.
    wake: Ms,
    wants_peers: bool,
}

/// The way an announce goes; each has places of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Way {
    Http,
    Udp,
}

#[derive(Default)]
struct Places {
    all: usize,
    busy: usize,
    /// Of the busy ones: at hosts that are slow, or have not answered yet.
    slow: usize,
}

impl Places {
    /// For one host however quick it is, and for all the slow ones together. The rest is always there
    /// for somebody else.
    fn most(&self) -> usize {
        (self.all - self.all / 5).max(1)
    }
}

struct Down {
    /// What was wrong the last time.
    error: Arc<str>,
    failures: u32,
    /// When it was found out last that nobody answers.
    tried: Ms,
    /// When it is tried next.
    again: Ms,
}

struct Host {
    way: Way,
    /// Slots and "stopped" announces that name it. It is forgotten with the last of them.
    users: u32,
    line: [VecDeque<Who>; CLASSES.len()],
    /// Announces on their way.
    asked: usize,
    /// The most at once. One until somebody answers, then more with every answer.
    room: usize,
    /// How long it takes to answer, on average. None: it has not answered since it was down.
    takes: Option<Ms>,
    /// When the oldest announce on its way was sent, as long as nobody has answered.
    first_sent: Ms,
    strikes: u8,
    down: Option<Down>,
    /// The number of the last announce that went to it: hosts take turns.
    served: u64,
    udp: UdpAddresses,
}

impl Host {
    fn is_quick(&self) -> bool {
        self.takes.is_some_and(|t| t <= QUICK)
    }

    fn has_line(&self) -> bool {
        self.line.iter().any(|l| !l.is_empty())
    }

    /// When a second torrent asks before anything came of the first one's announce.
    fn second_try(&self) -> Option<Ms> {
        (self.down.is_none() && self.takes.is_none() && self.asked == 1)
            .then_some(self.first_sent + SECOND_TRY)
    }

    /// How many at once are fair to the other hosts: the longer it takes to answer, the fewer.
    fn share(&self, places: &Places) -> usize {
        let takes = usize::try_from(self.takes.unwrap_or(QUICK)).unwrap_or(usize::MAX);
        (places.all * 400 / takes.max(1)).clamp(2, places.most().max(2))
    }
}

/// Where a UDP tracker is.
#[derive(Default)]
pub(crate) struct UdpAddresses {
    /// As its name was looked up last, and when.
    found: Option<(UdpTrackerResolveResult, Ms)>,
    /// IPv4, IPv6: left out until then.
    quiet: [Ms; 2],
}

impl UdpAddresses {
    /// Those to ask now, if they were looked up a moment ago; `old`: whenever that was.
    pub fn get(&self, now: Ms, old: bool) -> Option<UdpTrackerResolveResult> {
        let (found, at) = self.found?;
        if !old && now >= at + ADDRESSES_KEEP {
            return None;
        }
        Some(match (found, self.quiet.map(|until| now < until)) {
            (UdpTrackerResolveResult::Two(_, v6), [true, false]) => UdpTrackerResolveResult::One(v6.into()),
            (UdpTrackerResolveResult::Two(v4, _), [false, true]) => UdpTrackerResolveResult::One(v4.into()),
            _ => found,
        })
    }

    pub fn set(&mut self, found: UdpTrackerResolveResult, now: Ms) {
        self.found = Some((found, now));
    }

    /// `addr` said nothing while the tracker's other address answered.
    pub fn leave_out(&mut self, addr: &SocketAddr, now: Ms) {
        self.quiet[usize::from(addr.is_ipv6())] = now + QUIET;
    }
}

/// Who stands in a line.
#[derive(Clone, Copy, Debug)]
enum Who {
    Tracker(Key),
    Stop(u32),
}

/// What `times` is about.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Wakes {
    Torrent(u32),
    Host(u32),
    Stop(u32),
}

/// An announce on its way: the place it has.
struct Flight {
    host: u32,
    slow: bool,
    by_hand: bool,
    sent: Ms,
    task: Option<JoinHandle<()>>,
}

/// A "stopped" for one tracker that knows of the torrent. A new announce of the same torrent to the
/// same tracker waits for it (a pause and resume, a changed list of trackers or web seeds, a magnet
/// that resolved: the old stream ends just before a new one starts), so the tracker never hears
/// "stopped" after the new "started".
pub(crate) struct Stop {
    pub torrent: Arc<Torrent>,
    pub url: TrackerUrl,
    pub told: Told,
    pub host: u32,
    /// It is given up then.
    pub until: Ms,
    /// An announce that was on its way when the torrent stopped: it must be gone first.
    pub after: Option<JoinHandle<()>>,
}

struct Stopping {
    host: u32,
    key: (Id20, TrackerUrl),
    /// Not sent yet.
    stop: Option<Stop>,
    flight: Option<Flight>,
    /// Trackers of the torrent as it runs now that wait for it.
    awaited_by: Vec<Key>,
}

/// An announce to make.
pub(crate) struct Ask {
    pub key: Key,
    pub torrent: Arc<Torrent>,
    pub url: TrackerUrl,
    pub host: u32,
    pub told: Option<Told>,
    pub no_scrape: bool,
}

/// Something to tell a torrent of one of its trackers.
pub(crate) enum News {
    /// Its turn has come.
    Due,
    /// It was not asked: nobody answers there.
    HostDown(Arc<str>),
}

/// What there is to do: first the news, then the announces.
#[derive(Default)]
pub(crate) struct Turn {
    pub news: Vec<(Arc<Torrent>, TrackerUrl, News)>,
    pub asks: Vec<Ask>,
    pub stops: Vec<(u32, Stop)>,
}

/// How an announce ended.
pub(crate) enum End {
    /// `at`: when. `next`: the interval. `least`: how soon the tracker allows it at the soonest.
    Answered { at: Ms, next: Duration, least: Duration, no_scrape: bool },
    /// The tracker is there and has something against this torrent.
    Refused,
    /// Nobody answered at its host.
    Nobody(Arc<str>),
}

pub(crate) struct Schedule {
    all_in_tier: bool,
    all_tiers: bool,
    torrents: HashMap<u32, Entry>,
    hosts: HashMap<u32, Host>,
    host_of: HashMap<Box<str>, u32>,
    stops: HashMap<u32, Stopping>,
    stop_of: HashMap<(Id20, TrackerUrl), u32>,
    flights: HashMap<Key, Flight>,
    http: Places,
    udp: Places,
    by_hand: usize,
    times: BinaryHeap<Reverse<(Ms, Wakes)>>,
    /// Torrents to look at in the next turn, in this order.
    look: Vec<u32>,
    /// Hosts that went down since the last turn: whoever stands in their lines is to be told.
    fell: Vec<u32>,
    /// Numbers for hosts and stops, and of the announces made.
    count: u64,
}

impl Schedule {
    pub fn new(options: &TrackerOptions, http_places: usize) -> Self {
        let places = |all| Places { all, ..Default::default() };
        Self {
            all_in_tier: options.all_in_tier,
            all_tiers: options.all_tiers,
            torrents: HashMap::new(),
            hosts: HashMap::new(),
            host_of: HashMap::new(),
            stops: HashMap::new(),
            stop_of: HashMap::new(),
            flights: HashMap::new(),
            http: places(http_places.max(1)),
            udp: places(UDP_PLACES),
            by_hand: 0,
            times: BinaryHeap::new(),
            look: Vec::new(),
            fell: Vec::new(),
            count: 0,
        }
    }

    fn number(&mut self) -> u32 {
        self.count += 1;
        self.count as u32
    }

    /// The host of a tracker, by whatever torrent it was named first. Counts one more user.
    fn host_for(&mut self, tracker: &TrackerUrl) -> u32 {
        let url = tracker.url();
        let port = url.port_or_known_default().unwrap_or(0);
        let name = format!("{}://{}:{port}", url.scheme(), tracker.host());
        let id = match self.host_of.get(name.as_str()) {
            Some(id) => *id,
            None => {
                let id = self.number();
                let way = if url.scheme() == "udp" { Way::Udp } else { Way::Http };
                self.host_of.insert(name.into(), id);
                self.hosts.insert(
                    id,
                    Host {
                        way,
                        users: 0,
                        line: Default::default(),
                        asked: 0,
                        room: 1,
                        takes: None,
                        first_sent: 0,
                        strikes: 0,
                        down: None,
                        served: 0,
                        udp: Default::default(),
                    },
                );
                id
            }
        };
        if let Some(host) = self.hosts.get_mut(&id) {
            host.users += 1;
        }
        id
    }

    fn host_loses_one(&mut self, id: u32) {
        let Some(host) = self.hosts.get_mut(&id) else { return };
        host.users -= 1;
        if host.users == 0 {
            self.hosts.remove(&id);
            self.host_of.retain(|_, h| *h != id);
        }
    }

    pub fn udp_addresses(&mut self, host: u32) -> Option<&mut UdpAddresses> {
        self.hosts.get_mut(&host).map(|h| &mut h.udp)
    }

    /// A torrent runs: its trackers are asked. `trackers`: with their tiers; one without comes after
    /// the others, in a tier of its own.
    pub fn join(
        &mut self,
        torrent: Arc<Torrent>,
        trackers: &[(TrackerUrl, Option<u32>)],
        wants_peers: bool,
        now: Ms,
    ) {
        let id = torrent.id;
        let mut order: Vec<(usize, usize)> = (trackers.iter().enumerate())
            .map(|(i, (_, tier))| (tier.map_or(usize::MAX / 2 + i, |t| t as usize), i))
            .collect();
        order.sort_unstable();
        let (mut tier, mut last) = (0, None);
        let mut slots = Vec::with_capacity(order.len());
        for (of, i) in order {
            if last.is_some_and(|last| last != of) {
                tier += 1;
            }
            last = Some(of);
            let url = trackers[i].0.clone();
            let host = self.host_for(&url);
            let stopping = self.stop_of.get(&(torrent.info_hash, url.clone()));
            let step = match stopping.and_then(|s| self.stops.get_mut(s)) {
                Some(stop) => {
                    stop.awaited_by.push(Key { torrent: id, slot: slots.len() as u16 });
                    Step::AwaitsStopped
                }
                None => Step::Rests,
            };
            slots.push(Slot {
                url,
                due: now,
                allowed: 0,
                host,
                tier,
                step,
                failures: 0,
                told: None,
                called: None,
                names_least: false,
                ok: false,
                asked_before: false,
                by_hand: false,
                in_use: false,
                no_scrape: false,
            });
        }
        let entry = Entry { torrent, slots: slots.into(), wake: Ms::MAX, wants_peers };
        self.torrents.insert(id, entry);
        self.look.push(id);
    }

    /// The torrent stopped. Its announces are called off, and the trackers that know of it are told
    /// within `tell_within` (zero: they are not). Gives those that were being asked or in line.
    pub fn leave(&mut self, id: u32, tell_within: Duration, now: Ms) -> Vec<TrackerUrl> {
        let Some(entry) = self.torrents.remove(&id) else { return Vec::new() };
        let mut let_go = Vec::new();
        for (slot, i) in entry.slots.into_iter().zip(0..) {
            let flight = self.flights.remove(&Key { torrent: id, slot: i });
            let after = flight.and_then(|mut f| {
                self.free(&f);
                f.task.take().inspect(JoinHandle::abort)
            });
            if matches!(slot.step, Step::InLine(_) | Step::Asked) {
                let_go.push(slot.url.clone());
                crate::one_waits_no_more();
            }
            let is_down = self.hosts.get(&slot.host).is_none_or(|h| h.down.is_some());
            match slot.told.filter(|_| !tell_within.is_zero() && !is_down) {
                Some(told) => {
                    let until = now + ms(tell_within);
                    let torrent = entry.torrent.clone();
                    let Slot { url, host, .. } = slot;
                    self.stop(Stop { torrent, url, told, host, until, after });
                }
                None => self.host_loses_one(slot.host),
            }
        }
        let_go
    }

    /// The user of the host that the slot was goes on as this one's.
    fn stop(&mut self, stop: Stop) {
        let id = self.number();
        if let Some(host) = self.hosts.get_mut(&stop.host) {
            host.line[Class::Stopped as usize].push_back(Who::Stop(id));
        }
        self.times.push(Reverse((stop.until, Wakes::Stop(id))));
        let key = (stop.torrent.info_hash, stop.url.clone());
        self.stop_of.insert(key.clone(), id);
        let host = stop.host;
        let stopping = Stopping { host, key, stop: Some(stop), flight: None, awaited_by: Vec::new() };
        self.stops.insert(id, stopping);
    }

    /// A "stopped" was told (`Ok`), found nobody there, or was given up (None).
    pub fn stopped(&mut self, id: u32, end: Option<Result<(), Arc<str>>>, now: Ms) {
        let Some(stop) = self.stops.remove(&id) else { return };
        if let Some(flight) = &stop.flight {
            self.free(flight);
            match end {
                Some(Ok(())) => self.host_answered(stop.host, flight.sent, now),
                // The others in the line need not try.
                Some(Err(error)) => {
                    self.host_failed(stop.host, &error, now);
                }
                None => {}
            }
        }
        // Another one may have come since.
        if self.stop_of.get(&stop.key) == Some(&id) {
            self.stop_of.remove(&stop.key);
        }
        for key in stop.awaited_by {
            if let Some(slot) = self.slot(key).filter(|s| s.step == Step::AwaitsStopped) {
                slot.rest_until(now);
                self.look.push(key.torrent);
            }
        }
        self.host_loses_one(stop.host);
        if self.stops.is_empty() {
            // Thousands of them at the end of a session.
            (self.stops, self.stop_of) = Default::default();
        }
    }

    pub fn all_stopped(&self) -> bool {
        self.stops.is_empty()
    }

    fn slot(&mut self, key: Key) -> Option<&mut Slot> {
        self.torrents.get_mut(&key.torrent)?.slots.get_mut(usize::from(key.slot))
    }

    /// The torrents that run with one of these hashes, downloads first.
    pub fn with_hashes(&self, is_one: impl Fn(&Id20) -> bool) -> Vec<Arc<Torrent>> {
        let mut found: Vec<&Entry> =
            self.torrents.values().filter(|e| is_one(&e.torrent.info_hash)).collect();
        found.sort_by_key(|e| (!e.wants_peers, e.torrent.id));
        found.into_iter().map(|e| e.torrent.clone()).collect()
    }

    /// `finished`: the torrent was downloaded since it runs.
    pub fn call(&mut self, id: u32, call: Call, finished: bool, wants_peers: bool, now: Ms) {
        let Some(entry) = self.torrents.get_mut(&id) else { return };
        entry.wants_peers = wants_peers;
        for slot in &mut entry.slots {
            slot.call(call, finished, now);
        }
        // Those in a line go to the front one.
        for i in 0..entry.slots.len() {
            let slot = &mut entry.slots[i];
            if slot.by_hand && matches!(slot.step, Step::InLine(c) if c != Class::Hand) {
                slot.step = Step::InLine(Class::Hand);
                if let Some(host) = self.hosts.get_mut(&slot.host) {
                    let key = Key { torrent: id, slot: i as u16 };
                    host.line[Class::Hand as usize].push_back(Who::Tracker(key));
                }
            }
        }
        self.look.push(id);
    }

    pub fn set_wants_peers(&mut self, id: u32, wants_peers: bool) {
        if let Some(entry) = self.torrents.get_mut(&id) {
            entry.wants_peers = wants_peers;
        }
    }

    pub fn set_told(&mut self, key: Key, told: Told) {
        if let Some(slot) = self.slot(key) {
            slot.told = Some(told);
        }
    }

    /// Somebody answered at the host, whatever they said. `sent`: when they were asked.
    pub fn host_answered(&mut self, id: u32, sent: Ms, now: Ms) {
        let Some(host) = self.hosts.get_mut(&id) else { return };
        let most = match host.way {
            Way::Http => self.http.most(),
            Way::Udp => self.udp.most(),
        };
        let took = now.saturating_sub(sent);
        host.strikes = 0;
        host.room = if host.takes.is_some() { host.room + 1 } else { 4 }.min(most);
        host.takes = Some(host.takes.map_or(took, |before| (before * 3 + took) / 4));
        if host.down.take().is_none() {
            return;
        }
        // Whoever waited for it is asked now, downloads first.
        let mut back: Vec<(bool, u32)> = Vec::new();
        for (torrent, entry) in &mut self.torrents {
            let mut waited = false;
            for slot in &mut entry.slots {
                if slot.host == id && slot.step == Step::HostDown {
                    slot.rest_until(now);
                    waited = true;
                }
            }
            if waited {
                back.push((!entry.wants_peers, *torrent));
            }
        }
        back.sort_unstable();
        self.look.extend(back.into_iter().map(|(_, torrent)| torrent));
        for (other, host) in &mut self.hosts {
            if let Some(down) = &mut host.down
                && down.tried + LONG_AGO <= now
                && down.again > now
            {
                down.again = now;
                self.times.push(Reverse((now, Wakes::Host(*other))));
            }
        }
    }

    /// Nobody answered there. Whether the host is down now.
    fn host_failed(&mut self, id: u32, error: &Arc<str>, now: Ms) -> bool {
        let Some(host) = self.hosts.get_mut(&id) else { return true };
        host.room = (host.room / 2).max(1);
        match &mut host.down {
            Some(down) => {
                down.error = error.clone();
                down.tried = now;
                // Before its time: somebody asked by hand, or it was sent when the host was up.
                if now < down.again {
                    self.fell.push(id);
                    return true;
                }
                down.failures += 1;
                down.again = now + retry_delay(down.failures);
            }
            None => {
                host.strikes += 1;
                if host.takes.is_some() && host.strikes < STRIKES {
                    return false;
                }
                host.takes = None;
                host.room = 1;
                host.down = Some(Down {
                    error: error.clone(),
                    failures: 1,
                    tried: now,
                    again: now + retry_delay(1),
                });
            }
        }
        let again = host.down.as_ref().map_or(now, |d| d.again);
        self.times.push(Reverse((again, Wakes::Host(id))));
        self.fell.push(id);
        true
    }

    /// The announce is over.
    pub fn finish(&mut self, key: Key, end: End, now: Ms) {
        // Called off meanwhile: the torrent stopped.
        let Some(flight) = self.flights.remove(&key) else { return };
        self.free(&flight);
        let is_down = match &end {
            End::Nobody(error) => self.host_failed(flight.host, error, now),
            _ => false,
        };
        let Some(entry) = self.torrents.get_mut(&key.torrent) else { return };
        let i = usize::from(key.slot);
        if matches!(end, End::Answered { .. }) {
            let tier = entry.slots[i].tier;
            for other in entry.slots.iter_mut().filter(|s| s.tier == tier) {
                other.in_use = false;
            }
        }
        crate::one_waits_no_more();
        let slot = &mut entry.slots[i];
        slot.ok = false;
        slot.allowed = 0;
        slot.names_least = false;
        match end {
            End::Answered { at, next, least, no_scrape } => {
                slot.ok = true;
                slot.in_use = true;
                slot.failures = 0;
                slot.no_scrape = no_scrape;
                slot.names_least = !least.is_zero();
                slot.allowed = at + ms(least.min(next));
                slot.rest_until(at + ms(next));
            }
            End::Nobody(_) if is_down => slot.step = Step::HostDown,
            End::Refused | End::Nobody(_) => {
                slot.failures = slot.failures.saturating_add(1);
                slot.rest_until(now + retry_delay(slot.failures.into()));
            }
        }
        if let Some((call, finished)) = slot.called.take() {
            slot.call(call, finished, now);
        }
        self.look.push(key.torrent);
    }

    fn free(&mut self, flight: &Flight) {
        let Some(host) = self.hosts.get_mut(&flight.host) else { return };
        host.asked -= 1;
        if flight.by_hand {
            self.by_hand -= 1;
            return;
        }
        let places = match host.way {
            Way::Http => &mut self.http,
            Way::Udp => &mut self.udp,
        };
        places.busy -= 1;
        places.slow -= usize::from(flight.slow);
    }

    /// Whether the announce that got a place is still wanted.
    pub fn is_asked(&self, key: Key) -> bool {
        self.flights.contains_key(&key)
    }

    pub fn flies(&mut self, key: Key, task: JoinHandle<()>) {
        if let Some(flight) = self.flights.get_mut(&key) {
            flight.task = Some(task);
        }
    }

    /// Everything that is to be done now.
    pub fn turn(&mut self, now: Ms) -> Turn {
        let mut out = Turn::default();
        while let Some(Reverse((at, who))) = self.times.peek().copied()
            && at <= now
        {
            self.times.pop();
            match who {
                Wakes::Torrent(id) => {
                    if let Some(entry) = self.torrents.get_mut(&id).filter(|e| e.wake == at) {
                        entry.wake = Ms::MAX;
                        self.look.push(id);
                    }
                }
                Wakes::Host(id) => self.try_host(id, now),
                // One that was sent sees to its time itself.
                Wakes::Stop(id) => {
                    if self.stops.get(&id).is_some_and(|s| s.stop.is_some()) {
                        self.stopped(id, None, now);
                    }
                }
            }
        }
        for host in std::mem::take(&mut self.fell) {
            self.tell_line(host, now, &mut out);
        }
        let mut queued = Vec::new();
        for id in std::mem::take(&mut self.look) {
            self.look_at(id, now, &mut queued, &mut out);
        }
        self.hand_out(now, &mut out);
        // Those that got a place at once are asked: there is no need to say that they wait for it.
        for key in queued {
            let Some(entry) = self.torrents.get(&key.torrent) else { continue };
            let slot = &entry.slots[usize::from(key.slot)];
            if matches!(slot.step, Step::InLine(_)) {
                out.news.push((entry.torrent.clone(), slot.url.clone(), News::Due));
            }
        }
        out
    }

    /// Every tracker waits for its time, and nothing is kept that only a start needs.
    #[cfg(test)]
    pub fn assert_rests(&self, torrents: usize) {
        assert_eq!(self.torrents.len(), torrents);
        assert!(self.flights.is_empty() && self.look.is_empty() && self.fell.is_empty());
        assert!(self.hosts.values().flat_map(|h| &h.line).all(|l| l.capacity() == 0));
        assert!(self.times.len() <= torrents + 2 * self.hosts.len(), "{}", self.times.len());
        assert!(size_of::<Slot>() <= 56, "{}", size_of::<Slot>());
    }

    /// When the next turn is due by itself.
    pub fn next(&mut self) -> Option<Ms> {
        while let Some(Reverse((at, who))) = self.times.peek() {
            let stands = match who {
                Wakes::Torrent(id) => self.torrents.get(id).is_some_and(|e| e.wake == *at),
                Wakes::Host(id) => self.hosts.get(id).is_some_and(|h| {
                    h.down.as_ref().is_some_and(|d| d.again <= *at) || h.second_try() == Some(*at)
                }),
                Wakes::Stop(id) => self.stops.get(id).is_some_and(|s| s.stop.is_some()),
            };
            if stands {
                return Some(*at);
            }
            self.times.pop();
        }
        None
    }

    /// The time to try a host again has come: one of the torrents that wait for it does, any of them.
    /// (Always the same one could be the one its tracker does not answer.)
    fn try_host(&mut self, id: u32, now: Ms) {
        let Some(host) = self.hosts.get(&id) else { return };
        if host.down.as_ref().is_none_or(|d| now < d.again) {
            return;
        }
        let look = Reverse((now + LOOK, Wakes::Host(id)));
        if host.asked > 0 || self.front(id).is_some() {
            // Somebody does already. Should its torrent stop, another one has to.
            self.times.push(look);
            return;
        }
        let mut chosen: Option<(bool, Key)> = None;
        let mut seen = 0u32;
        for (torrent, entry) in &self.torrents {
            for (slot, i) in entry.slots.iter().zip(0..) {
                if slot.host != id || slot.step != Step::HostDown {
                    continue;
                }
                let is_seed = !entry.wants_peers;
                match chosen {
                    // Those that need peers are asked first.
                    Some((false, _)) if is_seed => continue,
                    Some((seed, _)) if seed == is_seed => seen += 1,
                    _ => seen = 1,
                }
                if rand::random_range(0..seen) == 0 {
                    chosen = Some((is_seed, Key { torrent: *torrent, slot: i }));
                }
            }
        }
        if let Some((_, key)) = chosen
            && let Some(slot) = self.slot(key)
        {
            slot.rest_until(now);
            self.look.push(key.torrent);
            self.times.push(look);
        }
    }

    /// The host is down: whoever stands in its line need not stand there.
    fn tell_line(&mut self, id: u32, now: Ms, out: &mut Turn) {
        let Some(host) = self.hosts.get_mut(&id) else { return };
        let Some(error) = host.down.as_ref().map(|d| d.error.clone()) else { return };
        for who in std::mem::take(&mut host.line).into_iter().flatten() {
            match who {
                Who::Stop(stop) => self.stopped(stop, None, now),
                Who::Tracker(key) => {
                    let Some(entry) = self.torrents.get_mut(&key.torrent) else { continue };
                    let slot = &mut entry.slots[usize::from(key.slot)];
                    if !matches!(slot.step, Step::InLine(_)) {
                        continue;
                    }
                    crate::one_waits_no_more();
                    slot.step = Step::HostDown;
                    slot.by_hand = false;
                    let news = News::HostDown(error.clone());
                    out.news.push((entry.torrent.clone(), slot.url.clone(), news));
                    // In tiers the next one may be asked in its stead.
                    self.look.push(key.torrent);
                }
            }
        }
    }

    /// Puts the trackers of a torrent whose turn has come into their lines.
    fn look_at(&mut self, id: u32, now: Ms, queued: &mut Vec<Key>, out: &mut Turn) {
        loop {
            let Some(entry) = self.torrents.get_mut(&id) else { return };
            let (due, wake) = if self.all_in_tier && self.all_tiers {
                every_due(&entry.slots, now)
            } else {
                due_in_tiers(&mut entry.slots, self.all_in_tier, self.all_tiers, now)
            };
            if wake != entry.wake {
                entry.wake = wake;
                if wake != Ms::MAX {
                    self.times.push(Reverse((wake, Wakes::Torrent(id))));
                }
            }
            let mut told = false;
            for slot in due {
                told |= !self.queue(Key { torrent: id, slot }, now, queued, out);
            }
            if !told || (self.all_in_tier && self.all_tiers) {
                return;
            }
        }
    }

    /// The tracker is to be asked now. False: nobody answers there, and it was told so.
    fn queue(&mut self, key: Key, now: Ms, queued: &mut Vec<Key>, out: &mut Turn) -> bool {
        let Some(entry) = self.torrents.get_mut(&key.torrent) else { return true };
        let slot = &mut entry.slots[usize::from(key.slot)];
        let Some(host) = self.hosts.get_mut(&slot.host) else { return true };
        if let Some(down) = &host.down
            && now < down.again
            && !slot.by_hand
            && (slot.asked_before || now < down.tried + LONG_AGO)
        {
            slot.step = Step::HostDown;
            slot.ok = false;
            slot.allowed = 0;
            let news = News::HostDown(down.error.clone());
            out.news.push((entry.torrent.clone(), slot.url.clone(), news));
            return false;
        }
        // One that has never been asked, at a host that was not tried for a while, is as good a reason
        // to try as somebody's word.
        let is_down = host.down.as_ref().is_some_and(|d| now < d.again);
        let class = match (slot.by_hand || is_down, entry.wants_peers) {
            (true, _) => Class::Hand,
            (false, true) => Class::Download,
            (false, false) => Class::Seed,
        };
        crate::one_more_waits();
        slot.step = Step::InLine(class);
        host.line[class as usize].push_back(Who::Tracker(key));
        queued.push(key);
        true
    }

    /// Who is next in the host's line. Those that left it are taken out on the way.
    fn front(&mut self, id: u32) -> Option<Class> {
        let host = self.hosts.get_mut(&id)?;
        for class in CLASSES {
            let line = &mut host.line[class as usize];
            while let Some(who) = line.front() {
                let stands = match who {
                    Who::Stop(stop) => self.stops.get(stop).is_some_and(|s| s.stop.is_some()),
                    Who::Tracker(key) => self.torrents.get(&key.torrent).is_some_and(|e| {
                        e.slots[usize::from(key.slot)].step == Step::InLine(class)
                    }),
                };
                if stands {
                    return Some(class);
                }
                line.pop_front();
            }
            // Thousands stand here at a start, and nobody after it.
            *line = VecDeque::new();
        }
        None
    }

    /// Whether an announce of `class` may go to the host now, and whether by a place for those by hand.
    fn may_go(&self, id: u32, class: Class, now: Ms) -> Option<bool> {
        let host = self.hosts.get(&id)?;
        if class == Class::Hand && self.by_hand < HAND_PLACES {
            return Some(true);
        }
        let places = match host.way {
            Way::Http => &self.http,
            Way::Udp => &self.udp,
        };
        let room = match &host.down {
            Some(down) => usize::from(now >= down.again || class == Class::Hand),
            None => host.room + usize::from(host.second_try().is_some_and(|at| now >= at)),
        };
        (places.busy < places.all
            && host.asked < room
            && (host.is_quick() || places.slow < places.most()))
        .then_some(false)
    }

    /// Gives the free places to those who wait: first by what they want, then to the host that has
    /// the fewest, then to the one named first. A slow one gets more than its share only when nobody
    /// else wants the place.
    fn hand_out(&mut self, now: Ms, out: &mut Turn) {
        let mut lines: Vec<u32> =
            self.hosts.iter().filter(|(_, h)| h.has_line()).map(|(id, _)| *id).collect();
        while !lines.is_empty() {
            let mut best = None;
            lines.retain(|id| {
                let Some(class) = self.front(*id) else { return false };
                let Some(by_hand) = self.may_go(*id, class, now) else { return true };
                let Some(host) = self.hosts.get(id) else { return false };
                let places = match host.way {
                    Way::Http => &self.http,
                    Way::Udp => &self.udp,
                };
                let rank = (class, host.asked >= host.share(places), host.asked, host.served, *id);
                if best.is_none_or(|(least, _)| rank < least) {
                    best = Some((rank, by_hand));
                }
                true
            });
            let Some(((class, .., id), by_hand)) = best else { return };
            self.give_place(id, class, by_hand, now, out);
        }
    }

    fn give_place(&mut self, id: u32, class: Class, by_hand: bool, now: Ms, out: &mut Turn) {
        self.count += 1;
        let Some(host) = self.hosts.get_mut(&id) else { return };
        let Some(who) = host.line[class as usize].pop_front() else { return };
        host.asked += 1;
        host.served = self.count;
        if host.asked == 1 {
            host.first_sent = now;
            self.times.extend(host.second_try().map(|at| Reverse((at, Wakes::Host(id)))));
        }
        let slow = !host.is_quick();
        if by_hand {
            self.by_hand += 1;
        } else {
            let places = match host.way {
                Way::Http => &mut self.http,
                Way::Udp => &mut self.udp,
            };
            places.busy += 1;
            places.slow += usize::from(slow);
        }
        let flight = Flight { host: id, slow, by_hand, sent: now, task: None };
        match who {
            Who::Stop(stop) => {
                if let Some(stopping) = self.stops.get_mut(&stop) {
                    stopping.flight = Some(flight);
                    out.stops.extend(stopping.stop.take().map(|s| (stop, s)));
                }
            }
            Who::Tracker(key) => {
                if let Some(entry) = self.torrents.get_mut(&key.torrent) {
                    let slot = &mut entry.slots[usize::from(key.slot)];
                    slot.step = Step::Asked;
                    slot.by_hand = false;
                    slot.asked_before = true;
                    out.asks.push(Ask {
                        key,
                        torrent: entry.torrent.clone(),
                        url: slot.url.clone(),
                        host: id,
                        told: slot.told,
                        no_scrape: slot.no_scrape,
                    });
                }
                self.flights.insert(key, flight);
            }
        }
    }
}

/// The trackers whose time has come, and when the next one's does.
fn every_due(slots: &[Slot], now: Ms) -> (Vec<u16>, Ms) {
    let (mut due, mut wake) = (Vec::new(), Ms::MAX);
    for (slot, i) in slots.iter().zip(0..) {
        match slot.step {
            Step::Rests if slot.due <= now => due.push(i),
            Step::Rests => wake = wake.min(slot.due),
            _ => {}
        }
    }
    (due, wake)
}

/// The same in tiers as libtorrent has them when "announce to all trackers in a tier" or "to all
/// tiers" is off: within a tier the first tracker that answers is used until it fails, then the
/// next; without "all tiers", only the first tier with a working tracker.
///
/// Each tracker keeps its own schedule: the next announce comes after the interval it asked for, or
/// after its own back-off when it failed, never at another tracker's pace.
fn due_in_tiers(slots: &mut [Slot], all_in_tier: bool, all_tiers: bool, now: Ms) -> (Vec<u16>, Ms) {
    let (mut due, mut wake) = (Vec::new(), Ms::MAX);
    let mut is_over = false;
    let mut start = 0;
    for tier in slots.chunk_by_mut(|a, b| a.tier == b.tier) {
        let from = start;
        start += tier.len();
        let mut pending = tier
            .iter()
            .any(|s| matches!(s.step, Step::InLine(_) | Step::Asked | Step::AwaitsStopped));
        let mut serves = false;
        if is_over {
            serves = true;
        } else if all_in_tier {
            for (slot, i) in tier.iter().zip(from..) {
                if slot.step == Step::Rests && slot.due <= now {
                    due.push(i as u16);
                    pending = true;
                } else if slot.step == Step::Rests {
                    wake = wake.min(slot.due);
                }
            }
        } else if !pending {
            let first = tier.iter().position(|s| s.in_use).unwrap_or(0);
            for i in (first..tier.len()).chain(0..first) {
                let slot = &tier[i];
                if slot.step != Step::Rests {
                    continue;
                }
                if slot.due <= now {
                    due.push((from + i) as u16);
                    pending = true;
                    break;
                }
                wake = wake.min(slot.due);
                if slot.ok {
                    serves = true;
                    break;
                }
            }
        }
        if serves {
            // Nobody waits here for a host to come back: these are asked when they are needed.
            for slot in tier.iter_mut().filter(|s| s.step == Step::HostDown) {
                slot.rest_until(now);
            }
        }
        is_over |= !all_tiers && (pending || tier.iter().any(|s| s.ok));
    }
    (due, wake)
}
