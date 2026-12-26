//! The VPN the torrents go through (issue #75), for people who know theirs by its name and not by its
//! protocol. Three kinds of ways out, one list:
//!
//! * the adapter of a VPN program that is on now;
//! * the SOCKS5 proxy that a program opens on this computer ([`find`]), or one typed in;
//! * a WireGuard or AmneziaWG file, connected by BoltTorrent itself (`bolttorrent_vpn`).
//!
//! The last two are kept in `vpn.json` (keys and passwords sealed for this user, `dpapi`), run only while
//! something goes through them, and are adapters to the engine: it is bound to `vpn:<id>` as to any other,
//! waits while it is down and goes nowhere else. So nothing here can send a torrent past the VPN; the
//! most that can happen is that they wait.

mod carry;
mod find;
#[cfg(test)]
mod tests;
mod week;

use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail, ensure};
use bolttorrent_core::{AdapterRow, Config, Engine, Kind, adapter::is_of_ours};
use bolttorrent_vpn::{
    Conf,
    socks::{self, Address, Proxy},
    wg::{Health, Tunnel},
};
use librqbit_dualstack_sockets::{BindDevice, Registration, VIRTUAL, VirtualNet, register};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::{dpapi::Safe, state::AppState};
pub(crate) use carry::{CarriedVpn, VpnKeys, VpnsCarried};
use find::Found;
pub use week::{Had, VpnSpan, WEEK_SECS};
use week::{Look as Seen, Week};

const FILE: &str = "vpn.json";
/// The identifier of a way that config.toml names. It is not in `vpn.json`.
const OF_CONFIG: &str = "config";
/// A proxy that was found and is not kept yet: its port follows.
const FOUND: &str = "found:";
/// How long a way that was asked for may take to answer.
const PATIENCE: Duration = Duration::from_secs(if cfg!(test) { 10 } else { 15 });
/// How long one that nothing goes through any more goes on: a change of mind costs no new connection.
const IDLE: Duration = Duration::from_secs(5);
/// How long the address that others see is taken for the same.
const SEEN: Duration = Duration::from_secs(60);
/// The same of the usual address while nobody looks at the page: it is asked again after that.
const USUAL: Duration = Duration::from_secs(600);
/// How many peers have to see the usual address before it is believed: one can say anything.
const WITNESSES: usize = 2;
/// How long the last change can be taken back. The window offers it for a few seconds.
const BACK: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WayKind {
    /// An adapter of the system's: a VPN program made it.
    Adapter,
    /// A SOCKS5 proxy, of a program on this computer or anywhere.
    Proxy,
    WireGuard,
    /// WireGuard in a disguise.
    AmneziaWg,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WayState {
    /// Its program is off.
    Off,
    /// A file that waits to be used.
    Ready,
    On,
    Connecting,
    /// Something goes through it, and it does not answer. Why, in English; empty: not known.
    Lost(String),
    /// Something is to go through it, and it is in no list any more: it has no name and no key.
    Gone,
}

/// What others see behind a way, beside the usual address of this computer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Hides {
    /// One of the two addresses is not known, or everything on this computer goes through a VPN.
    #[default]
    Unknown,
    Yes,
    /// The other end has the very same address.
    No,
    /// The VPN has another address, and still peers see the usual one: its program has a rule that lets
    /// torrents past it.
    Past,
}

/// One way out, as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VpnWay {
    /// What it is chosen by: the adapter's name, `vpn:<id>` or `found:<port>`.
    pub id: String,
    pub name: String,
    pub kind: WayKind,
    /// The adapter and its address, or the server or the proxy with its port.
    pub place: String,
    pub state: WayState,
    /// Downloads, and what is seeded in Air, go through it.
    pub downloads: bool,
    pub air: bool,
    /// Kept in the list by us: it can be given another name and removed.
    pub kept: bool,
    pub round_trip_ms: Option<u32>,
    /// Whether datagrams go through too (DHT, uTP). None: not known.
    pub udp: Option<bool>,
    /// The port that the VPN opened for us.
    pub port: Option<u16>,
    /// The address others see behind it.
    pub seen: Option<IpAddr>,
    /// It was asked for: without `seen`, nobody could say it.
    pub asked: bool,
    pub hides: Hides,
}

impl VpnWay {
    pub fn used(&self) -> bool {
        self.downloads || self.air
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VpnView {
    /// Those in use first, then the ones that can be used now.
    pub ways: Vec<VpnWay>,
    /// Nothing is chosen for the downloads, and everything on this computer goes through this VPN.
    pub system: Option<String>,
    /// The downloads are bound to this adapter, which is no VPN: Wi-Fi beside a VPN that takes the rest.
    pub plain: Option<String>,
    /// The address others see when no VPN is chosen for the downloads.
    pub direct: Option<IpAddr>,
    /// The programs of this computer were looked through at least once.
    pub looked: bool,
    /// It can be turned off here. Not where Air alone has an adapter that was given to it by hand: its
    /// torrents would have nowhere to go.
    pub can_leave: bool,
    /// Turned off, the downloads go straight at once, and others see the usual address.
    pub exposes: bool,
    /// The one that was used last, or is in use, and what went through it. It can be one that is not in `ways`: its
    /// program is off. For the window's switch; the Web UI has none.
    #[serde(skip)]
    pub last: Option<(String, VpnScope)>,
    /// The last seven days, oldest first (`week.rs`).
    #[serde(skip)]
    pub week: Vec<VpnSpan>,
}

/// What is to go through the VPN.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VpnScope {
    All,
    /// All that the window speaks of while Air is off there: Air's adapter stays as it is.
    Downloads,
    /// Air only: the downloads go as everything else on this computer.
    Seeding,
}

/// What is chosen in the engine: for the downloads, and for Air. None: no choice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Chosen {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    downloads: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    air: Option<String>,
}

impl Chosen {
    fn now(engine: &Engine) -> Self {
        let snap = engine.snapshot();
        Self { downloads: snap.settings.intake_adapter.clone(), air: snap.settings.air_adapter.clone() }
    }

    async fn put(&self, engine: &Engine) -> Result<()> {
        engine.set_intake_adapter(self.downloads.clone()).await?;
        engine.set_air_adapter(self.air.clone()).await
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    ways: Vec<Kept>,
    /// What was chosen before a VPN was turned on here, and what it was turned on with: turning it off
    /// gives the first back, unless somebody chose something else since.
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<(Chosen, Chosen)>,
    /// The way that was used last, and what went through it.
    #[serde(skip_serializing_if = "Option::is_none")]
    last: Option<(String, VpnScope)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum KeptKind {
    #[default]
    WireGuard,
    Proxy,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    id: String,
    name: String,
    kind: KeptKind,
    /// What can be shown without opening the secret: the server or the proxy, with the port.
    place: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    disguised: bool,
    /// `Safe::protect` of the file, or of a proxy's name and password as JSON. Empty: a proxy without one.
    sealed: String,
}

/// What the last change can be taken back to. Never written anywhere: it can hold the key of a VPN that was removed.
enum Was {
    Chosen { chosen: Chosen, before: Option<(Chosen, Chosen)>, now: Chosen },
    /// Where it stood in the list.
    Removed(usize, Kept),
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({:?}, {})", self.name, self.kind, self.place)
    }
}

/// "127.0.0.1:1080", "[::1]:1080" -> host and port.
fn host_port(place: &str) -> Option<(String, u16)> {
    let (host, port) = place.trim().rsplit_once(':')?;
    let host = host.trim().trim_start_matches('[').trim_end_matches(']');
    Some((host.to_owned(), port.trim().parse().ok().filter(|p| *p != 0)?)).filter(|(h, _)| !h.is_empty())
}

fn place(host: &str, port: u16) -> String {
    if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") }
}

/// What somebody typed or pasted for a proxy: `127.0.0.1:1080`, `name:password@host:1080`, the same with
/// `socks5://` before it.
fn proxy_of(text: &str) -> Result<Address> {
    const SHAPE: &str = "Type the proxy's address and port, such as 127.0.0.1:1080";
    let (scheme, rest) = text.trim().split_once("://").unwrap_or(("socks5", text.trim()));
    match scheme.to_ascii_lowercase().as_str() {
        "socks5" | "socks5h" | "socks" => {}
        "http" | "https" => bail!("This is an HTTP proxy, and torrents need SOCKS5. Look for the SOCKS port in your program"),
        "vless" | "vmess" | "trojan" | "ss" | "ssr" | "hysteria" | "hysteria2" | "hy2" | "tuic" | "vpn" | "wireguard" | "awg" => {
            bail!("This is a key for a VPN program. Add it to Hiddify, v2rayN or another one and turn the VPN on, and BoltTorrent will find it")
        }
        _ => bail!(SHAPE),
    }
    let (login, place) = match rest.rsplit_once('@') {
        Some((login, place)) => (Some(login), place),
        None => (None, rest),
    };
    let (host, port) = host_port(place.split(['/', '?', '#']).next().unwrap_or_default()).context(SHAPE)?;
    let login = login.map(|l| l.split_once(':').unwrap_or((l, ""))).map(|(name, word)| (name.to_owned(), word.to_owned()));
    Ok(Address { host, port, login })
}

impl Kept {
    fn system_name(&self) -> String {
        format!("{VIRTUAL}{}", self.id)
    }

    fn way(&self, safe: &Safe) -> Result<Way> {
        let secret = if self.sealed.is_empty() {
            String::new()
        } else {
            safe.unprotect(&self.sealed).context("The saved key of this VPN cannot be read: add it again")?
        };
        Ok(match self.kind {
            KeptKind::WireGuard => Way::Tunnel(Tunnel::start(&self.id, &self.name, Conf::parse(&secret)?)),
            KeptKind::Proxy => Way::Proxy(Proxy::start(&self.id, &self.name, self.address(&secret)?)),
        })
    }

    fn address(&self, secret: &str) -> Result<Address> {
        let (host, port) = host_port(&self.place).context("The address of this proxy is damaged: add it again")?;
        let login = if secret.is_empty() { None } else { Some(serde_json::from_str(secret)?) };
        Ok(Address { host, port, login })
    }
}

enum Way {
    Tunnel(Arc<Tunnel>),
    Proxy(Arc<Proxy>),
}

impl Way {
    fn net(&self) -> Arc<dyn VirtualNet> {
        match self {
            Self::Tunnel(t) => t.clone(),
            Self::Proxy(p) => p.clone(),
        }
    }

    fn health(&self) -> Health {
        match self {
            Self::Tunnel(t) => t.health(),
            Self::Proxy(p) => p.health(),
        }
    }

    fn rename(&self, name: &str) {
        match self {
            Self::Tunnel(t) => t.rename(name),
            Self::Proxy(p) => p.rename(name),
        }
    }

    fn udp(&self) -> Option<bool> {
        match self {
            Self::Tunnel(_) => Some(true),
            Self::Proxy(p) => p.udp_goes(),
        }
    }
}

struct Running {
    way: Way,
    /// The port it had when it was made known: with another one the sessions begin anew.
    port: Option<u16>,
    _known: Registration,
    /// Since when nothing goes through it.
    idle: Option<Instant>,
}

impl Running {
    fn start(way: Way) -> Self {
        let net = way.net();
        Self { port: net.state().port, _known: register(net), way, idle: None }
    }
}

#[derive(Default)]
struct Live {
    running: HashMap<String, Running>,
    /// Those that could not even be started, and why.
    broken: HashMap<String, String>,
    /// The one that is being tried: nothing goes through it yet.
    tried: Option<String>,
}

/// Lets go of it when the try ends, or is given up.
struct Tried<'a>(&'a Mutex<Live>);

impl<'a> Tried<'a> {
    fn new(live: &'a Mutex<Live>, id: &str) -> Self {
        live.lock().tried = Some(id.to_owned());
        Self(live)
    }
}

impl Drop for Tried<'_> {
    fn drop(&mut self) {
        self.0.lock().tried = None;
    }
}

#[derive(Default)]
struct Look {
    found: Vec<Found>,
    /// Kept proxies that answer.
    there: HashSet<String>,
    /// By the way (empty: the system's own), when it was asked, and what was seen.
    seen: HashMap<String, (Instant, Option<IpAddr>)>,
    /// The adapter that everything on this computer went through when its address was asked.
    route: Option<String>,
    looked: bool,
}

pub struct Vpns {
    file: PathBuf,
    safe: Safe,
    week: Mutex<Week>,
    /// The system's adapter that the downloads were last seen bound to, and whether it is a VPN's.
    bound: Mutex<Option<(String, bool)>>,
    saved: Mutex<Saved>,
    /// What config.toml names.
    of_config: Option<(Kept, Result<Conf, String>)>,
    live: Mutex<Live>,
    look: Mutex<Look>,
    /// One change at a time.
    turn: tokio::sync::Mutex<()>,
    last: Mutex<Option<(Instant, Was)>>,
    /// The program of the VPN in use lets the downloads past it (`Hides::Past`).
    past: AtomicBool,
    looking: AtomicBool,
}

/// Names of those that join computers into a network of their own, and of the system's own business: they
/// lead to no Internet. Whoever needs one all the same finds it among the adapters.
const NO_WAY_OUT: [&str; 14] = [
    "tailscale", "zerotier", "radmin", "hamachi", "netbird", "wan miniport", "teredo", "isatap", "6to4", "hyper-v", "vethernet",
    "virtualbox", "vmware", "docker",
];

/// Part of an adapter's name or of its driver's description, and the program people know.
const PRODUCTS: [(&str, &str); 19] = [
    ("proton", "Proton VPN"),
    ("nordlynx", "NordVPN"),
    ("nordvpn", "NordVPN"),
    ("mullvad", "Mullvad VPN"),
    ("surfshark", "Surfshark"),
    ("windscribe", "Windscribe"),
    ("expressvpn", "ExpressVPN"),
    ("lightway", "ExpressVPN"),
    ("cyberghost", "CyberGhost"),
    ("private internet access", "Private Internet Access"),
    ("airvpn", "AirVPN"),
    ("cloudflare", "Cloudflare WARP"),
    ("amnezia", "AmneziaVPN"),
    ("hiddify", "Hiddify"),
    ("happ", "Happ"),
    ("nekoray", "NekoRay"),
    ("throne", "Throne"),
    ("clash", "Clash"),
    ("outline", "Outline"),
];

/// What people call the VPN behind an adapter: its program's name where one is known, else the adapter's.
fn product(a: &AdapterRow) -> String {
    let text = format!("{}\n{}", a.name, a.description).to_ascii_lowercase();
    PRODUCTS.iter().find(|(part, _)| text.contains(part)).map_or_else(|| a.name.clone(), |(_, name)| (*name).to_owned())
}

fn no_way_out(a: &AdapterRow) -> bool {
    let text = format!("{}\n{}", a.name, a.description).to_ascii_lowercase();
    NO_WAY_OUT.iter().any(|part| text.contains(part)) || is_tailscale(a)
}

/// On a Mac a tunnel has no name. Tailscale's is told by the IPv6 network that is always its own; the
/// IPv4 one (100.64.0.0/10) it has in common with some VPNs.
fn is_tailscale(a: &AdapterRow) -> bool {
    let shared = a.ipv4.is_some_and(|ip| matches!(ip.octets(), [100, 64..128, ..]));
    shared
        && bolttorrent_core::adapter::adapter_addresses(&a.name).is_some_and(|all| all.addresses.iter().any(tailscales))
}

fn tailscales(ip: &IpAddr) -> bool {
    matches!(ip, IpAddr::V6(ip) if ip.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0])
}

/// "nl-ams" of "C:\Downloads\nl-ams.conf", shortened to what a line can hold.
fn name_of_file(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let name: String = stem.trim().chars().filter(|c| !c.is_control()).take(40).collect();
    if name.is_empty() { "WireGuard".to_owned() } else { name }
}

fn ms(d: Duration) -> u32 {
    u32::try_from(d.as_millis()).unwrap_or(u32::MAX).max(1)
}

impl Vpns {
    pub fn load(data_dir: &Path, config: &Config, safe: &Safe) -> Self {
        let file = data_dir.join(FILE);
        let mut saved: Saved = crate::files::load(&file);
        saved.ways.retain(|w| !w.id.is_empty() && w.id != OF_CONFIG);
        Self {
            file,
            safe: safe.clone(),
            week: Mutex::new(Week::load(data_dir)),
            bound: Mutex::default(),
            saved: Mutex::new(saved),
            of_config: config.vpn.as_deref().map(of_config),
            live: Mutex::default(),
            look: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
            last: Mutex::default(),
            past: AtomicBool::default(),
            looking: AtomicBool::default(),
        }
    }

    /// Changes the list and writes it; one that cannot be written stays as it was. No second copy is kept
    /// (`files::save` would keep one): it would hold the key of what was just removed.
    fn change<T>(&self, f: impl FnOnce(&mut Saved) -> T) -> Result<T> {
        let mut saved = self.saved.lock();
        let mut next = saved.clone();
        let r = f(&mut next);
        if next != *saved {
            crate::files::writable(&self.file).and_then(|()| bolttorrent_core::store::save_json(&self.file, &next))?;
            *saved = next;
        }
        Ok(r)
    }

    /// Every way that is an adapter of ours, config.toml's among them.
    fn all(&self) -> Vec<Kept> {
        let of_config = self.of_config.iter().map(|(k, _)| k.clone());
        of_config.chain(self.saved.lock().ways.iter().cloned()).collect()
    }

    fn open(&self, kept: &Kept) -> Result<Way> {
        match &self.of_config {
            Some((k, conf)) if k.id == kept.id => {
                let conf = conf.clone().map_err(anyhow::Error::msg)?;
                Ok(Way::Tunnel(Tunnel::start(&k.id, &k.name, conf)))
            }
            _ => kept.way(&self.safe),
        }
    }

    /// The name people know, for one the engine is bound to. None: an adapter's, or nobody's any more.
    pub fn name_of(&self, adapter: &str) -> Option<String> {
        let id = adapter.trim().strip_prefix(VIRTUAL)?;
        self.all().into_iter().find(|k| k.id == id).map(|k| k.name)
    }

    /// Whether the downloads' adapter is a VPN's. One that is not there is what it was before; when nobody
    /// ever saw it, a VPN: those take their adapters away, a card stays.
    fn is_vpn(&self, name: &str, adapters: &[AdapterRow]) -> bool {
        let mut bound = self.bound.lock();
        let is = match adapters.iter().find(|a| a.name.eq_ignore_ascii_case(name.trim())) {
            Some(a) => a.vpn,
            None => bound.as_ref().is_none_or(|(was, vpn)| was != name || *vpn),
        };
        *bound = Some((name.to_owned(), is));
        is
    }

    /// The VPN the downloads go through, by the name people know. None: they go straight, bound to an
    /// ordinary adapter or to none.
    pub fn through(&self, adapter: &str) -> Option<String> {
        if is_of_ours(adapter) {
            return self.name_of(adapter);
        }
        let bound = self.bound.lock();
        bound.as_ref().filter(|(name, vpn)| name == adapter && *vpn).map(|(name, _)| name.clone())
    }

    /// Those that can be chosen as an adapter: the name people know, and the engine's.
    pub fn adapters(&self) -> Vec<(String, String)> {
        self.all().into_iter().map(|k| (k.name.clone(), k.system_name())).collect()
    }

    /// Peers see the usual address of this computer though the downloads go through a VPN.
    pub fn lets_past(&self) -> bool {
        self.past.load(Ordering::Relaxed)
    }

    /// Starts what is chosen in the engine and does not run, ends what nobody has gone through for a
    /// while, and makes a way known anew when its port is another. On a runtime.
    fn keep(&self, engine: &Engine) {
        let chosen = Chosen::now(engine);
        self.last.lock().take_if(|(at, _)| at.elapsed() > BACK);
        if let Some(name) = chosen.downloads.as_deref().filter(|n| !is_of_ours(n)) {
            self.is_vpn(name, &engine.adapters().unwrap_or_default());
        }
        let wanted = |kept: &Kept, tried: &Option<String>| {
            let name = Some(kept.system_name());
            chosen.downloads == name || chosen.air == name || *tried == Some(kept.id.clone())
        };
        let all = self.all();
        let mut live = self.live.lock();
        let live = &mut *live;
        live.broken.retain(|id, _| all.iter().any(|k| k.id == *id && wanted(k, &live.tried)));
        for kept in all.iter().filter(|k| wanted(k, &live.tried)) {
            if live.running.contains_key(&kept.id) || live.broken.contains_key(&kept.id) {
                continue;
            }
            match self.open(kept) {
                Ok(way) => {
                    live.running.insert(kept.id.clone(), Running::start(way));
                }
                Err(e) => {
                    tracing::warn!("The VPN {} cannot be started: {e:#}", kept.name);
                    live.broken.insert(kept.id.clone(), e.to_string());
                }
            }
        }
        live.running.retain(|id, r| {
            if all.iter().any(|k| k.id == *id && wanted(k, &live.tried)) {
                r.idle = None;
                return true;
            }
            r.idle.get_or_insert_with(Instant::now).elapsed() < IDLE
        });
        for r in live.running.values_mut() {
            let state = r.way.net().state();
            // While it is down nobody knows its port.
            if state.up && state.port != r.port {
                *r = Running { idle: r.idle, ..Running::start(match &r.way {
                    Way::Tunnel(t) => Way::Tunnel(t.clone()),
                    Way::Proxy(p) => Way::Proxy(p.clone()),
                }) };
            }
        }
    }

    /// The list, from what is known already: nobody is asked but the system for its adapters.
    pub fn view(&self, engine: &Engine) -> VpnView {
        let snap = engine.snapshot();
        let adapters = engine.adapters().unwrap_or_default();
        let bound = snap.settings.intake_adapter.clone();
        // An ordinary adapter is no way through a VPN, whoever chose it.
        let (downloads, plain) = match bound {
            Some(name) if !is_of_ours(&name) && !self.is_vpn(&name, &adapters) => (None, Some(name)),
            bound => (bound, None),
        };
        // The name config.toml has when nobody ever wrote another is no choice, unless something went out through it:
        // then it is Air's also while it is gone, and its torrents wait for it.
        let air = snap.settings.air_adapter.clone().or_else(|| {
            let name = engine.air_adapter();
            let gave = || snap.torrents.iter().any(|t| t.kind == Kind::Air && t.uploaded_bytes > 0);
            let chosen = name != Config::default().interface || adapters.iter().any(|a| a.air) || gave();
            (chosen && !name.trim().is_empty()).then_some(name)
        });
        // The same of Air: the Network page warns of such an adapter, and this one does not call it a VPN.
        let ordinary = |name: &String| adapters.iter().any(|a| !a.vpn && a.name.eq_ignore_ascii_case(name.trim()));
        let air = air.filter(|name| !ordinary(name));
        let is = |chosen: &Option<String>, name: &str| chosen.as_deref().is_some_and(|c| c.trim().eq_ignore_ascii_case(name));
        let look = self.look.lock();
        let seen = |id: &str| look.seen.get(id).and_then(|(_, ip)| *ip);
        let system = adapters.iter().find(|a| a.default_route && a.vpn && !no_way_out(a));
        let usual = match &plain {
            Some(name) => seen(name),
            None => seen("").filter(|_| system.is_none()),
        };
        let hides = |id: &str, d: bool, a: bool| {
            let Some(usual) = usual.filter(|_| d || a) else { return Hides::Unknown };
            let told = |kind| engine.peers_that_see(kind, usual) >= WITNESSES;
            match seen(id) {
                Some(ip) if ip == usual => Hides::No,
                _ if d && told(Kind::Intake) || a && told(Kind::Air) => Hides::Past,
                Some(ip) if ip.is_ipv4() == usual.is_ipv4() => Hides::Yes,
                _ => Hides::Unknown,
            }
        };

        let mut ways = Vec::new();
        {
            let live = self.live.lock();
            for kept in self.all() {
                let id = kept.system_name();
                let (d, a) = (is(&downloads, &id), is(&air, &id));
                // One that is on its way out is what it was before.
                let running = live.running.get(&kept.id).filter(|_| d || a || live.tried.as_ref() == Some(&kept.id));
                let health = running.map(|r| r.way.health());
                let state = match (&health, live.broken.get(&kept.id)) {
                    (_, Some(why)) => WayState::Lost(why.clone()),
                    (Some(h), _) if h.up => WayState::On,
                    (Some(Health { trouble: Some(why), .. }), _) => WayState::Lost(why.clone()),
                    (Some(_), _) => WayState::Connecting,
                    (None, _) if d || a => WayState::Connecting,
                    (None, _) if kept.kind == KeptKind::WireGuard => WayState::Ready,
                    (None, _) if look.there.contains(&kept.id) => WayState::On,
                    (None, _) => WayState::Off,
                };
                ways.push(VpnWay {
                    seen: seen(&id),
                    asked: look.seen.contains_key(&id),
                    hides: hides(&id, d, a),
                    id,
                    kind: match kept.kind {
                        KeptKind::Proxy => WayKind::Proxy,
                        KeptKind::WireGuard if kept.disguised => WayKind::AmneziaWg,
                        KeptKind::WireGuard => WayKind::WireGuard,
                    },
                    kept: kept.id != OF_CONFIG,
                    name: kept.name,
                    place: kept.place,
                    round_trip_ms: health.filter(|h| h.up).and_then(|h| h.round_trip).map(ms),
                    udp: running.and_then(|r| r.way.udp()),
                    port: running.and_then(|r| r.port),
                    state,
                    downloads: d,
                    air: a,
                });
            }
        }
        let adapter = |a: &AdapterRow, d: bool, on_air: bool| VpnWay {
            id: a.name.clone(),
            name: product(a),
            kind: WayKind::Adapter,
            place: match a.ipv4 {
                Some(ip) if a.up && !a.name.contains(&ip.to_string()) => format!("{}, {ip}", a.name),
                _ => a.name.clone(),
            },
            state: match a.up && a.ipv4.is_some() {
                true => WayState::On,
                false if d || on_air => WayState::Lost(String::new()),
                false => WayState::Off,
            },
            downloads: d,
            air: on_air,
            kept: false,
            round_trip_ms: None,
            udp: Some(true),
            port: None,
            seen: seen(&a.name),
            asked: look.seen.contains_key(&a.name),
            hides: hides(&a.name, d, on_air),
        };
        for a in &adapters {
            let (d, on_air) = (is(&downloads, &a.name), is(&air, &a.name) || air.is_some() && a.air);
            if d || on_air || a.vpn && !no_way_out(a) {
                ways.push(adapter(a, d, on_air));
            }
        }
        // Chosen and not there: its program is off, or it is gone for good.
        let mut gone: Vec<(&String, bool, bool)> = Vec::new();
        if let Some(name) = &downloads {
            gone.push((name, true, air.as_ref() == Some(name)));
        }
        if let Some(name) = air.as_ref().filter(|a| downloads.as_ref() != Some(a)) {
            gone.push((name, false, true));
        }
        for (name, d, on_air) in gone {
            if ways.iter().any(|w| (w.downloads, w.air) == (d, on_air) || d && w.downloads || on_air && w.air) {
                continue;
            }
            let ours = is_of_ours(name);
            let row = AdapterRow {
                name: name.clone(),
                description: String::new(),
                ipv4: None,
                up: false,
                default_route: false,
                vpn: true,
                air: on_air,
            };
            let mut way = adapter(&row, d, on_air);
            if ours {
                (way.name, way.place) = (String::new(), String::new());
                way.state = WayState::Gone;
            }
            ways.push(way);
        }
        for f in &look.found {
            let place = place("127.0.0.1", f.port);
            // The same program can be there with its adapter, which carries everything.
            if !ways.iter().any(|w| w.place == place || w.name == f.name && w.state == WayState::On) {
                ways.push(VpnWay {
                    id: format!("{FOUND}{}", f.port),
                    name: f.name.clone(),
                    kind: WayKind::Proxy,
                    place,
                    state: WayState::On,
                    downloads: false,
                    air: false,
                    kept: false,
                    round_trip_ms: None,
                    udp: None,
                    port: None,
                    seen: None,
                    asked: false,
                    hides: Hides::Unknown,
                });
            }
        }
        ways.sort_by_key(|w| (!w.used(), w.state == WayState::Off));
        let now = Chosen::now(engine);
        let (ours, last) = {
            let saved = self.saved.lock();
            (matches!(&saved.before, Some((_, with)) if *with == now), saved.last.clone())
        };
        let straight = match self.without(&now).downloads {
            None => system.is_none(),
            Some(name) => ordinary(&name),
        };
        VpnView {
            can_leave: downloads.is_some() || ours,
            exposes: straight && downloads.is_some() && snap.settings.intake_proxy.is_none(),
            system: system.filter(|_| downloads.is_none() && plain.is_none()).map(product),
            direct: seen(plain.as_deref().unwrap_or("")).filter(|_| downloads.is_none()),
            plain,
            looked: look.looked,
            last,
            week: self.week.lock().spans(crate::files::now_unix()),
            ways,
        }
    }

    /// Remembers how it is now, for the last seven days (`week.rs`).
    fn note(&self, engine: &Engine) {
        let ways = self.view(engine).ways;
        let look = |goes: fn(&VpnWay) -> bool| {
            let Some(way) = ways.iter().find(|w| goes(w)) else { return Seen::Is(Had::None) };
            Seen::Is(match (&way.state, way.hides) {
                (WayState::Connecting, _) => return Seen::Connects,
                (WayState::On, Hides::No | Hides::Past) => Had::Open,
                (WayState::On | WayState::Ready, _) => Had::On,
                (WayState::Off | WayState::Lost(_) | WayState::Gone, _) => Had::Gone,
            })
        };
        self.week.lock().note(crate::files::now_unix(), look(|w| w.downloads), look(|w| w.air));
    }

    /// Writes down what is new of the last seven days, if it is time. `closes`: BoltTorrent ends.
    pub fn save_week(&self, closes: bool) {
        if let Some(dir) = self.file.parent() {
            week::write(&self.week, dir, closes);
        }
    }

    /// [`Self::look`], unless one is on its way: the Web UI asks for the list every few seconds.
    pub async fn look_once(&self, engine: &Engine) {
        if !self.looking.swap(true, Ordering::Relaxed) {
            self.look(engine).await;
            self.looking.store(false, Ordering::Relaxed);
        }
    }

    /// Looks which programs are there, and what address others see. Slow: somebody is asked.
    pub async fn look(&self, engine: &Engine) {
        let kept: Vec<Kept> = self.all().into_iter().filter(|k| k.kind == KeptKind::Proxy).collect();
        let there = kept.iter().map(|k| async move {
            let there = match host_port(&k.place) {
                Some((host, port)) => socks::speaks(&host, port).await,
                None => false,
            };
            there.then(|| k.id.clone())
        });
        let (found, there) = tokio::join!(find::look(), futures::future::join_all(there));
        {
            let mut look = self.look.lock();
            look.found = found;
            look.there = there.into_iter().flatten().collect();
            look.looked = true;
        }
        let VpnView { ways, plain, .. } = self.view(engine);
        let mut ask: Vec<String> =
            ways.iter().filter(|w| w.used() && w.state == WayState::On).map(|w| w.id.clone()).collect();
        // The usual address too: what a VPN shows is compared with it.
        ask.push(plain.unwrap_or_default());
        self.ask(engine, ask, SEEN).await;
    }

    /// Asks what address others see behind each of `ways` (empty: as everything on this computer goes), unless it
    /// was asked less than `fresh` ago. The others are forgotten.
    async fn ask(&self, engine: &Engine, mut ways: Vec<String>, fresh: Duration) {
        let route = engine.adapters().ok().and_then(|all| all.into_iter().find(|a| a.default_route)).map(|a| a.name);
        {
            // One that was off can have come back as another.
            let mut look = self.look.lock();
            if look.route != route {
                look.seen.remove("");
                look.route = route;
            }
            look.seen.retain(|id, _| ways.contains(id));
            // Nobody said it: asked again sooner.
            let old = |(at, ip): &(Instant, Option<IpAddr>)| at.elapsed() > if ip.is_some() { fresh } else { fresh / 10 };
            ways.retain(|id| look.seen.get(id).is_none_or(old));
        }
        let asked = ways.into_iter().map(|id| async move {
            let device = if id.is_empty() { None } else { Some(BindDevice::new_from_name(&id).ok()?) };
            Some((id, bolttorrent_vpn::seen_address(device.as_ref()).await))
        });
        let seen = futures::future::join_all(asked).await;
        let mut look = self.look.lock();
        for (id, ip) in seen.into_iter().flatten() {
            look.seen.insert(id, (Instant::now(), ip));
        }
        drop(look);
        self.note_past(engine);
    }

    fn note_past(&self, engine: &Engine) {
        let past = self.view(engine).ways.iter().any(|w| w.downloads && w.hides == Hides::Past);
        if !self.past.swap(past, Ordering::Relaxed) && past {
            tracing::warn!("Peers see this computer's usual address: the VPN's program lets torrents past the VPN");
        }
    }

    /// While the torrents go through a program's proxy, also with nobody looking at the page: its program can have a
    /// rule for torrents that lets them past the VPN, and only peers tell that.
    async fn watch(&self, engine: &Engine) {
        let now = Chosen::now(engine);
        let proxy = |way: &Option<String>| {
            let id = way.as_deref().and_then(|w| w.strip_prefix(VIRTUAL));
            id.is_some_and(|id| self.saved.lock().ways.iter().any(|k| k.id == id && k.kind == KeptKind::Proxy))
        };
        if !proxy(&now.downloads) && !proxy(&now.air) {
            self.past.store(false, Ordering::Relaxed);
            return;
        }
        let VpnView { ways, plain, .. } = self.view(engine);
        let mut ask: Vec<String> = ways.into_iter().filter(|w| w.used()).map(|w| w.id).collect();
        ask.push(plain.unwrap_or_default());
        self.ask(engine, ask, USUAL).await;
    }

    /// A name nobody in the list has.
    fn free_name(saved: &Saved, name: &str) -> String {
        let taken = |n: &str| saved.ways.iter().any(|w| w.name.eq_ignore_ascii_case(n));
        if !taken(name) {
            return name.to_owned();
        }
        (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).expect("numbers do not end")
    }

    /// Keeps a WireGuard or AmneziaWG file: what is in it, not where it lies. The way's id; the one
    /// there is already for the same key and server.
    pub fn add_file(&self, path: &Path) -> Result<String> {
        const MOST: u64 = 256 * 1024;
        let size = std::fs::metadata(path).with_context(|| format!("Could not read {}", path.display()))?.len();
        ensure!(size <= MOST, "This is not a WireGuard file: it is too big");
        let bytes = std::fs::read(path).with_context(|| format!("Could not read {}", path.display()))?;
        self.add_text(&name_of_file(path), &String::from_utf8_lossy(&bytes))
    }

    pub fn add_text(&self, name: &str, text: &str) -> Result<String> {
        let conf = Conf::parse(text)?;
        let same = self.saved.lock().ways.iter().find(|w| {
            w.kind == KeptKind::WireGuard
                && w.place == conf.peer.endpoint
                && self.safe.unprotect(&w.sealed)
                    .ok()
                    .and_then(|t| Conf::parse(&t).ok())
                    .is_some_and(|c| c.private_key == conf.private_key && c.peer.public_key == conf.peer.public_key)
        }).map(|w| w.id.clone());
        let sealed = self.safe.protect(text).context("The key of this VPN could not be saved")?;
        let id = same.unwrap_or_else(|| crate::files::new_id(name));
        self.change(|s| {
            let disguised = conf.disguise.is_some();
            if let Some(w) = s.ways.iter_mut().find(|w| w.id == id) {
                (w.sealed, w.disguised) = (sealed, disguised);
            } else {
                let name = Self::free_name(s, name.trim());
                let place = conf.peer.endpoint.clone();
                s.ways.push(Kept { id: id.clone(), name, kind: KeptKind::WireGuard, place, disguised, sealed });
            }
        })?;
        Ok(format!("{VIRTUAL}{id}"))
    }

    /// Keeps a proxy that somebody typed in, if one answers there.
    pub async fn add_proxy(&self, typed: &str) -> Result<String> {
        let at = proxy_of(typed)?;
        socks::check(&at).await?;
        self.keep_proxy("", &at)
    }

    fn keep_proxy(&self, name: &str, at: &Address) -> Result<String> {
        let place = place(at.host.trim(), at.port);
        let sealed = match &at.login {
            Some(login) => self.safe.protect(&serde_json::to_string(login)?).context("The password could not be saved")?,
            None => String::new(),
        };
        let id = self.change(|s| {
            if let Some(w) = s.ways.iter_mut().find(|w| w.kind == KeptKind::Proxy && w.place == place) {
                w.sealed = sealed;
                return w.id.clone();
            }
            let id = crate::files::new_id(&place);
            let name = Self::free_name(s, if name.trim().is_empty() { &place } else { name.trim() });
            s.ways.push(Kept { id: id.clone(), name, kind: KeptKind::Proxy, place, disguised: false, sealed });
            id
        })?;
        Ok(format!("{VIRTUAL}{id}"))
    }

    pub fn rename(&self, way: &str, name: &str) -> Result<()> {
        let id = way.strip_prefix(VIRTUAL).unwrap_or_default();
        let name = name.trim();
        ensure!(!name.is_empty(), "The name is empty");
        let there = self.change(|s| s.ways.iter_mut().find(|w| w.id == id).map(|w| name.clone_into(&mut w.name)))?;
        ensure!(there.is_some(), "This VPN was removed");
        if let Some(r) = self.live.lock().running.get(id) {
            r.way.rename(name);
        }
        Ok(())
    }

    /// Forgets a way with its key. Not one that something goes through.
    pub fn remove(&self, engine: &Engine, way: &str) -> Result<()> {
        let chosen = Chosen::now(engine);
        ensure!(
            ![&chosen.downloads, &chosen.air].into_iter().flatten().any(|c| c == way),
            "Torrents go through this VPN: turn it off first"
        );
        if let Some(was) = self.forget(way)? {
            *self.last.lock() = Some((Instant::now(), was));
        }
        Ok(())
    }

    fn forget(&self, way: &str) -> Result<Option<Was>> {
        let id = way.strip_prefix(VIRTUAL).unwrap_or_default();
        let was = self.change(|s| {
            let at = s.ways.iter().position(|w| w.id == id)?;
            Some(Was::Removed(at, s.ways.remove(at)))
        })?;
        self.live.lock().running.remove(id);
        Ok(was)
    }

    /// Takes the last change back, whichever it was: another VPN, another choice of what goes through it, the VPN
    /// turned off, one removed. All is as it was a moment before, not as it was before there was any VPN; and
    /// nobody has to answer first, for the torrents wait for the one they had.
    pub async fn undo(&self, engine: &Engine) -> Result<()> {
        let _turn = self.turn.lock().await;
        let last = self.last.lock().take().filter(|(at, _)| at.elapsed() < BACK);
        match last.context("There is nothing to take back any more")?.1 {
            Was::Removed(at, kept) => self.change(|s| {
                if !s.ways.iter().any(|w| w.id == kept.id) {
                    s.ways.insert(at.min(s.ways.len()), kept);
                }
            }),
            Was::Chosen { chosen, before, now } => {
                ensure!(Chosen::now(engine) == now, "Something else was chosen since");
                self.put(engine, &chosen, before).await
            }
        }
    }

    /// Chooses in the engine, all or nothing.
    async fn put(&self, engine: &Engine, next: &Chosen, before: Option<(Chosen, Chosen)>) -> Result<()> {
        let now = Chosen::now(engine);
        if let Err(e) = next.put(engine).await {
            let _ = now.put(engine).await;
            return Err(e);
        }
        self.past.store(false, Ordering::Relaxed);
        self.keep(engine);
        self.note(engine);
        self.change(|s| s.before = before)
    }

    /// Gives up the way that is being tried: `take` fails, and everything is as it was.
    pub fn give_up(&self) {
        self.live.lock().tried = None;
    }

    /// Lets the torrents through a way: first it has to answer. If it does not, everything stays as it was.
    pub async fn take(&self, engine: &Engine, way: &str, scope: VpnScope) -> Result<()> {
        let _turn = self.turn.lock().await;
        let Some(port) = way.strip_prefix(FOUND) else {
            return self.enter(engine, way, scope).await;
        };
        let found = self.look.lock().found.iter().find(|f| f.port.to_string() == port).cloned();
        let found = found.context("This program does not answer any more")?;
        let at = Address { host: "127.0.0.1".to_owned(), port: found.port, login: None };
        let way = self.keep_proxy(&found.name, &at)?;
        let r = self.enter(engine, &way, scope).await;
        if r.is_err() {
            // It was not kept before: nobody asked for a line that does not work.
            let _ = self.forget(&way);
        }
        r
    }

    async fn enter(&self, engine: &Engine, way: &str, scope: VpnScope) -> Result<()> {
        if let Some(id) = way.strip_prefix(VIRTUAL) {
            let _tried = Tried::new(&self.live, id);
            self.wait_up(engine, id).await?;
        } else {
            let there = engine.adapters()?.into_iter().any(|a| a.name == way && a.up && a.ipv4.is_some());
            ensure!(there, "This VPN is off: turn it on in its program first");
        }
        let now = Chosen::now(engine);
        let had = self.saved.lock().before.clone();
        let before = match &had {
            Some((before, with)) if *with == now => before.clone(),
            _ => now.clone(),
        };
        let next = Chosen {
            downloads: match scope {
                VpnScope::All | VpnScope::Downloads => Some(way.to_owned()),
                // Back to what they had, which can be an adapter of their own.
                VpnScope::Seeding => before.downloads.clone().filter(|d| d != way),
            },
            air: match scope {
                VpnScope::Downloads => now.air.clone(),
                VpnScope::All | VpnScope::Seeding => Some(way.to_owned()),
            },
        };
        self.put(engine, &next, had.clone()).await?;
        // What the engine calls it: config.toml's own adapter is kept as no choice.
        let next = Chosen::now(engine);
        // Air that goes through it already goes on doing so.
        let scope = if scope == VpnScope::Downloads && now.air.as_deref() == Some(way) { VpnScope::All } else { scope };
        *self.last.lock() = Some((Instant::now(), Was::Chosen { chosen: now, before: had, now: next.clone() }));
        self.change(|s| {
            s.before = Some((before, next));
            s.last = Some((way.to_owned(), scope));
        })
    }

    async fn wait_up(&self, engine: &Engine, id: &str) -> Result<()> {
        ensure!(self.all().iter().any(|k| k.id == id), "This VPN was removed");
        self.live.lock().broken.remove(id);
        let end = Instant::now() + PATIENCE;
        loop {
            self.keep(engine);
            {
                let live = self.live.lock();
                ensure!(live.tried.as_deref() == Some(id), "Connecting was cancelled");
                if let Some(why) = live.broken.get(id) {
                    bail!("{why}");
                }
                let r = live.running.get(id).context("This VPN was removed")?;
                let health = r.way.health();
                if health.up {
                    return Ok(());
                }
                // A proxy says at once what is wrong. A server that is only slow says nothing.
                if let Some(why) = health.trouble
                    && (matches!(r.way, Way::Proxy(_)) || Instant::now() > end)
                {
                    bail!("{why}");
                }
            }
            ensure!(Instant::now() < end, "The VPN server does not answer");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// Back to what was chosen before a VPN was. Without that, the downloads go as everything on this
    /// computer does, and Air, which goes nowhere without an adapter, waits.
    pub async fn leave(&self, engine: &Engine) -> Result<()> {
        let _turn = self.turn.lock().await;
        let (now, had) = (Chosen::now(engine), self.saved.lock().before.clone());
        // It can have been chosen elsewhere: on the Network page, or before this was kept.
        let ways = self.view(engine).ways;
        let used = ways.iter().find(|w| w.downloads).or_else(|| ways.iter().find(|w| w.air));
        let used = used.filter(|w| w.state != WayState::Gone).map(|w| {
            let scope = match (w.downloads, w.air) {
                (true, true) => VpnScope::All,
                (true, false) => VpnScope::Downloads,
                _ => VpnScope::Seeding,
            };
            (w.id.clone(), scope)
        });
        self.put(engine, &self.without(&now), None).await?;
        self.change(|s| s.last = used.or(s.last.take()))?;
        let was = Was::Chosen { chosen: now, before: had, now: Chosen::now(engine) };
        *self.last.lock() = Some((Instant::now(), was));
        Ok(())
    }

    /// What is chosen once the VPN is turned off.
    fn without(&self, now: &Chosen) -> Chosen {
        match self.saved.lock().before.clone() {
            Some((before, with)) if with == *now => before,
            _ => Chosen { downloads: None, air: now.air.clone().filter(|a| now.downloads.as_ref().is_some_and(|d| d != a)) },
        }
    }
}

/// The file that config.toml names: read at each start, never kept.
fn of_config(path: &Path) -> (Kept, Result<Conf, String>) {
    let text = std::fs::read_to_string(path).with_context(|| format!("Could not read {}", path.display()));
    let conf = text.and_then(|t| Conf::parse(&t)).map_err(|e| format!("{e:#}"));
    if let Err(e) = &conf {
        tracing::error!("The VPN of config.toml cannot be used, the torrents wait: {e}");
    }
    let kept = Kept {
        id: OF_CONFIG.to_owned(),
        name: name_of_file(path),
        kind: KeptKind::WireGuard,
        place: conf.as_ref().map(|c| c.peer.endpoint.clone()).unwrap_or_default(),
        disguised: conf.as_ref().is_ok_and(|c| c.disguise.is_some()),
        sealed: String::new(),
    };
    (kept, conf)
}

/// Keeps the ways in step with what is chosen, as long as the program runs.
pub fn start(state: &Arc<AppState>) {
    if state.engine.is_offline() {
        return;
    }
    let st = state.clone();
    state.tasks.spawn(async move {
        loop {
            st.vpns.keep(&st.engine);
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    let st = state.clone();
    state.tasks.spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            st.vpns.watch(&st.engine).await;
            st.vpns.note(&st.engine);
            st.vpns.save_week(false);
        }
    });
}
