//! What the peer list adds to the engine's peers when asked to: the country of each peer
//! (qBittorrent's "Resolve peer countries"), whom its address belongs to (issue #225) and the host
//! name of Intake's peers ("Resolve peer host names"). All are off by default.
//!
//! Countries come from DB-IP's "IP to Country Lite" database, the owners of the networks from its
//! "IP to ASN Lite" (both CC BY 4.0, https://db-ip.com), each fetched once a month over Intake's
//! network (its adapter when bound, its proxy when set: the engine's `fetch_over_intake`, like the
//! tracker list), never through Air's adapter, and kept in `GeoIP\dbip-country-lite.mmdb` and
//! `GeoIP\dbip-asn-lite.mmdb` in the data folder. A file that is empty or does not read as a
//! database is ignored (and fetched again).
//!
//! The owner of a network says nothing about the peer: everybody behind a VPN or on a seedbox has
//! an address of a data centre. It is shown, and nothing is judged by it.
//!
//! Host names are looked up with the system resolver, so only for Intake's peers: a lookup of
//! an Air peer would leave the computer outside the adapter. Air's peers get no host name, and
//! Intake's get none while it uses a proxy, which such a lookup would go around.

use std::{
    collections::HashSet,
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use parking_lot::{Mutex, RwLock};
use bolttorrent_core::{Kind, PeerDetail, Snapshot};
use tracing::{debug, info, warn};

use crate::{recent::Recent, state::AppState};

/// The database is fetched again once it is this old.
const MAX_AGE: Duration = Duration::from_secs(30 * 24 * 3600);
/// A failed fetch is tried again after this long.
const RETRY: Duration = Duration::from_secs(6 * 3600);
/// Largest download taken for a database (each is about 5 MB packed).
const MAX_DOWNLOAD: usize = 64 * 1024 * 1024;

/// What was found out about peers in this run.
pub struct PeerInfo {
    countries: Arc<Database>,
    providers: Arc<Database>,
    /// By itself: a lookup may go on for long after the services are gone, and must not hold them.
    names: Arc<Rdns>,
}

impl Default for PeerInfo {
    fn default() -> Self {
        Self {
            countries: Arc::new(Database::of(COUNTRIES)),
            providers: Arc::new(Database::of(PROVIDERS)),
            names: Arc::default(),
        }
    }
}

/// Fills `country`, `provider` and `host` of the peers of torrent `hash` as the settings ask.
pub(crate) fn enrich(state: &Arc<AppState>, hash: &str, rows: &mut [PeerDetail]) {
    let (countries, providers, hosts, data_dir) = {
        let s = state.settings.lock();
        (
            s.resolve_peer_countries,
            s.resolve_peer_providers,
            s.resolve_peer_hosts,
            s.data_dir.clone(),
        )
    };
    if countries {
        state.peers.countries.refresh(state, Path::new(&data_dir));
        state.peers.countries.tell(rows, |r, db, ip| r.country = country_of(db, ip));
    }
    if providers {
        state.peers.providers.refresh(state, Path::new(&data_dir));
        state.peers.providers.tell(rows, |r, db, ip| r.provider = provider_of(db, ip));
    }
    if hosts && may_ask_dns(&state.engine.snapshot(), hash) {
        let names = &state.peers.names;
        for r in rows.iter_mut() {
            if let Some(ip) = ip_of(&r.addr) {
                r.host = names.name(state, ip);
            }
        }
    }
}

/// Whether the system's DNS may hear of this torrent's peers.
fn may_ask_dns(snap: &Snapshot, hash: &str) -> bool {
    let mut rows = snap.torrents.iter();
    snap.settings.intake_proxy.is_none()
        && rows.any(|t| t.info_hash == hash && t.kind == Kind::Intake)
}

fn ip_of(addr: &str) -> Option<IpAddr> {
    addr.parse::<SocketAddr>()
        .map(|a| a.ip())
        .or_else(|_| addr.parse::<IpAddr>())
        .ok()
        .map(|ip| match ip {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(ip, IpAddr::V4),
            v4 => v4,
        })
}

// ---- countries and providers ---------------------------------------------------------------

/// The names of DB-IP's free files.
const COUNTRIES: &str = "dbip-country-lite";
const PROVIDERS: &str = "dbip-asn-lite";

type Db = maxminddb::Reader<Vec<u8>>;

struct Database {
    file: &'static str,
    reader: RwLock<Option<Db>>,
    /// The file's time when it was read last, so a new one is read again.
    read_at: Mutex<Option<SystemTime>>,
    fetching: AtomicBool,
    last_try: Mutex<Option<Instant>>,
}

fn path_of(data_dir: &Path, file: &str) -> PathBuf {
    data_dir.join("GeoIP").join(format!("{file}.mmdb"))
}

#[cfg(test)]
pub(crate) fn db_path(data_dir: &Path) -> PathBuf {
    path_of(data_dir, COUNTRIES)
}

/// A database read from these bytes, or None for an empty or broken file.
pub(crate) fn open_db(bytes: Vec<u8>) -> Option<Db> {
    if bytes.is_empty() {
        return None;
    }
    let reader = maxminddb::Reader::from_source(bytes).ok()?;
    // A file can have its header and still be cut short: one lookup must answer.
    reader.lookup(IpAddr::from([1, 1, 1, 1])).ok()?;
    Some(reader)
}

/// The two-letter code of the country `ip` is in.
pub(crate) fn country_of(reader: &Db, ip: IpAddr) -> Option<String> {
    let found = reader.lookup(ip).ok()?;
    let code: Option<&str> = found
        .decode_path(&maxminddb::path!["country", "iso_code"])
        .ok()?;
    code.filter(|c| c.len() == 2).map(str::to_ascii_uppercase)
}

/// The name of whoever the network of `ip` belongs to, such as "Hetzner Online GmbH".
fn provider_of(reader: &Db, ip: IpAddr) -> Option<String> {
    let found = reader.lookup(ip).ok()?;
    let name: Option<&str> = found
        .decode_path(&maxminddb::path!["autonomous_system_organization"])
        .ok()?;
    name.map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned)
}

impl Database {
    fn of(file: &'static str) -> Self {
        Self {
            file,
            reader: RwLock::default(),
            read_at: Mutex::default(),
            fetching: AtomicBool::default(),
            last_try: Mutex::default(),
        }
    }

    /// Hands each row with an IP address to `say`; while there is no database, none.
    fn tell(&self, rows: &mut [PeerDetail], say: impl Fn(&mut PeerDetail, &Db, IpAddr)) {
        let db = self.reader.read();
        let Some(db) = db.as_ref() else {
            return;
        };
        for r in rows {
            if let Some(ip) = ip_of(&r.addr) {
                say(r, db, ip);
            }
        }
    }

    /// Reads the file when it is new, and fetches it when it is missing or old.
    fn refresh(self: &Arc<Self>, state: &Arc<AppState>, data_dir: &Path) {
        let path = path_of(data_dir, self.file);
        let meta = std::fs::metadata(&path).ok();
        let modified = meta.as_ref().and_then(|m| m.modified().ok());
        let usable = meta.as_ref().is_some_and(|m| m.len() > 0);
        if usable && *self.read_at.lock() != modified {
            *self.read_at.lock() = modified;
            match std::fs::read(&path).ok().and_then(open_db) {
                Some(r) => *self.reader.write() = Some(r),
                None => {
                    warn!("The database {} could not be read; it will be fetched again", self.file);
                    *self.reader.write() = None;
                }
            }
        }
        let old = modified
            .and_then(|m| SystemTime::now().duration_since(m).ok())
            .is_none_or(|age| age > MAX_AGE);
        let broken = !usable || self.reader.read().is_none();
        if !(old || broken) {
            return;
        }
        if self.last_try.lock().is_some_and(|t| t.elapsed() < RETRY) {
            return;
        }
        if self.fetching.swap(true, Ordering::SeqCst) {
            return;
        }
        *self.last_try.lock() = Some(Instant::now());
        let rt = state.rt.clone();
        let (state, this) = (state.clone(), self.clone());
        rt.spawn(async move {
            match fetch(&state, this.file, &path).await {
                Ok(()) => info!("The database {} is up to date", this.file),
                Err(e) => warn!("Could not fetch the database {}: {e:#}", this.file),
            }
            this.fetching.store(false, Ordering::SeqCst);
        });
    }
}

/// DB-IP's monthly file: this month's, else last month's (a new month's file comes out a few
/// days into it).
fn urls(file: &str, now: chrono::DateTime<chrono::Local>) -> [String; 2] {
    use chrono::Datelike as _;
    let (y, m) = (now.year(), now.month());
    let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    [
        format!("https://download.db-ip.com/free/{file}-{y}-{m:02}.mmdb.gz"),
        format!("https://download.db-ip.com/free/{file}-{py}-{pm:02}.mmdb.gz"),
    ]
}

/// Downloads, unpacks and checks the database, then puts it in place (the old file stays
/// until the new one is whole on disk).
async fn fetch(state: &AppState, file: &str, path: &Path) -> anyhow::Result<()> {
    // Intake's network, as Intake's own downloads go: never Air's adapter, and through
    // Intake's adapter and proxy when they are set.
    let mut last = anyhow::anyhow!("no address answered");
    for url in urls(file, chrono::Local::now()) {
        let gz = match state.engine.fetch_over_intake(&url, MAX_DOWNLOAD).await {
            Ok(gz) => gz,
            Err(e) => {
                debug!(%url, "database not fetched: {e:#}");
                last = e;
                continue;
            }
        };
        let path = path.to_path_buf();
        return tokio::task::spawn_blocking(move || store(&path, &gz)).await?;
    }
    Err(last)
}

/// Unpacks `gz`, checks that it reads as a database and writes it to `path` safely.
pub(crate) fn store(path: &Path, gz: &[u8]) -> anyhow::Result<()> {
    use std::io::{Read as _, Write as _};
    let mut bytes = Vec::new();
    flate2::read::GzDecoder::new(gz).read_to_end(&mut bytes)?;
    anyhow::ensure!(
        open_db(bytes.clone()).is_some(),
        "the file is not a database of addresses"
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let path = &bolttorrent_core::sync::behind_links(path)?;
    let tmp = path.with_extension("mmdb.tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&bytes)?;
        bolttorrent_core::sync::sync_all(&f)?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

// ---- host names --------------------------------------------------------------------------

/// Looked-up names, at most this many.
const MAX_NAMES: usize = 10_000;
/// Lookups running at once.
const MAX_LOOKUPS: usize = 8;

struct Rdns {
    /// None: the address has no name.
    names: Mutex<Recent<IpAddr, Option<String>>>,
    pending: Mutex<HashSet<IpAddr>>,
}

impl Default for Rdns {
    fn default() -> Self {
        Self { names: Mutex::new(Recent::new(MAX_NAMES)), pending: Mutex::default() }
    }
}

impl Rdns {
    /// The name when it is known; otherwise starts a lookup (the next call shows it).
    fn name(self: &Arc<Self>, state: &Arc<AppState>, ip: IpAddr) -> Option<String> {
        if let Some(known) = self.names.lock().get(&ip) {
            return known.clone();
        }
        {
            let mut pending = self.pending.lock();
            if pending.len() >= MAX_LOOKUPS || !pending.insert(ip) {
                return None;
            }
        }
        let this = self.clone();
        state.rt.spawn_blocking(move || {
            let name = reverse_lookup(ip);
            this.names.lock().put(ip, name);
            this.pending.lock().remove(&ip);
        });
        None
    }
}

/// The address's name from the system resolver (PTR); None when it has none.
#[cfg(windows)]
fn reverse_lookup(ip: IpAddr) -> Option<String> {
    use windows_sys::Win32::Networking::WinSock::{
        AF_INET, AF_INET6, GetNameInfoW, NI_NAMEREQD, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, WSADATA,
        WSAStartup,
    };
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        // Winsock counts its users by the process; this one stays for its whole life.
        let mut data: WSADATA = unsafe { std::mem::zeroed() };
        unsafe { WSAStartup(0x0202, &mut data) };
    });
    let mut host = [0u16; 1025];
    let rc = match ip {
        IpAddr::V4(v4) => {
            let mut sa: SOCKADDR_IN = unsafe { std::mem::zeroed() };
            sa.sin_family = AF_INET;
            sa.sin_addr.S_un.S_addr = u32::from_ne_bytes(v4.octets());
            unsafe {
                GetNameInfoW(
                    (&sa as *const SOCKADDR_IN).cast::<SOCKADDR>(),
                    std::mem::size_of::<SOCKADDR_IN>() as i32,
                    host.as_mut_ptr(),
                    host.len() as u32,
                    std::ptr::null_mut(),
                    0,
                    NI_NAMEREQD as i32,
                )
            }
        }
        IpAddr::V6(v6) => {
            let mut sa: SOCKADDR_IN6 = unsafe { std::mem::zeroed() };
            sa.sin6_family = AF_INET6;
            sa.sin6_addr.u.Byte = v6.octets();
            unsafe {
                GetNameInfoW(
                    (&sa as *const SOCKADDR_IN6).cast::<SOCKADDR>(),
                    std::mem::size_of::<SOCKADDR_IN6>() as i32,
                    host.as_mut_ptr(),
                    host.len() as u32,
                    std::ptr::null_mut(),
                    0,
                    NI_NAMEREQD as i32,
                )
            }
        }
    };
    if rc != 0 {
        return None;
    }
    let len = host.iter().position(|&c| c == 0).unwrap_or(host.len());
    let name = String::from_utf16_lossy(&host[..len]);
    (!name.is_empty() && name.parse::<IpAddr>().is_err()).then_some(name)
}

#[cfg(unix)]
fn reverse_lookup(ip: IpAddr) -> Option<String> {
    let address = socket2::SockAddr::from(std::net::SocketAddr::new(ip, 0));
    let mut host = [0u8; 1025];
    // SAFETY: the address is as long as it says, and so is the buffer.
    let rc = unsafe {
        libc::getnameinfo(
            address.as_ptr().cast(),
            address.len(),
            host.as_mut_ptr().cast(),
            host.len() as libc::socklen_t,
            std::ptr::null_mut(),
            0,
            libc::NI_NAMEREQD,
        )
    };
    if rc != 0 {
        return None;
    }
    let name = std::ffi::CStr::from_bytes_until_nul(&host).ok()?.to_str().ok()?;
    (!name.is_empty() && name.parse::<IpAddr>().is_err()).then(|| name.to_owned())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Writes a tiny MaxMind DB (IPv4 tree, 24-bit records) mapping each prefix to a country
    /// code, the way DB-IP's file stores it (`country.iso_code`).
    pub(crate) fn tiny_mmdb(entries: &[([u8; 4], u8, &str)]) -> Vec<u8> {
        tiny(COUNTRIES, entries)
    }

    /// The same for either file: the one of the networks has `autonomous_system_organization`.
    fn tiny(file: &str, entries: &[([u8; 4], u8, &str)]) -> Vec<u8> {
        // Data section: one map per country.
        fn str_(out: &mut Vec<u8>, s: &str) {
            // Type 2 (UTF-8 string); from 29 letters on the length has a byte of its own.
            match s.len() {
                n @ 0..29 => out.push(0x40 | n as u8),
                n => out.extend([0x40 | 29, u8::try_from(n - 29).unwrap()]),
            }
            out.extend_from_slice(s.as_bytes());
        }
        fn map(out: &mut Vec<u8>, n: u8) {
            out.push(0xE0 | n); // type 7 (map)
        }
        fn u16_(out: &mut Vec<u8>, v: u16) {
            out.push(0xA0 | 2); // type 5, two bytes
            out.extend_from_slice(&v.to_be_bytes());
        }
        fn u32_(out: &mut Vec<u8>, v: u32) {
            out.push(0xC0 | 4); // type 6, four bytes
            out.extend_from_slice(&v.to_be_bytes());
        }
        let mut data = Vec::new();
        let mut offsets = Vec::new();
        for (_, _, code) in entries {
            offsets.push(data.len() as u32);
            map(&mut data, 1);
            if file == COUNTRIES {
                str_(&mut data, "country");
                map(&mut data, 1);
                str_(&mut data, "iso_code");
            } else {
                str_(&mut data, "autonomous_system_organization");
            }
            str_(&mut data, code);
        }
        // The tree: records are a node, "empty" (= node count) or data (node count + 16 +
        // offset); filled after the nodes are known.
        #[derive(Clone, Copy)]
        enum Rec {
            Empty,
            Node(usize),
            Data(usize),
        }
        let mut nodes: Vec<[Rec; 2]> = vec![[Rec::Empty, Rec::Empty]];
        for (i, (ip, len, _)) in entries.iter().enumerate() {
            let bits = u32::from_be_bytes(*ip);
            let mut node = 0;
            for depth in 0..*len {
                let bit = ((bits >> (31 - depth)) & 1) as usize;
                if depth + 1 == *len {
                    nodes[node][bit] = Rec::Data(i);
                } else {
                    node = match nodes[node][bit] {
                        Rec::Node(n) => n,
                        _ => {
                            nodes.push([Rec::Empty, Rec::Empty]);
                            let n = nodes.len() - 1;
                            nodes[node][bit] = Rec::Node(n);
                            n
                        }
                    };
                }
            }
        }
        let count = nodes.len() as u32;
        let mut out = Vec::new();
        for n in &nodes {
            for r in n {
                let v = match *r {
                    Rec::Empty => count,
                    Rec::Node(n) => n as u32,
                    Rec::Data(i) => count + 16 + offsets[i],
                };
                out.extend_from_slice(&v.to_be_bytes()[1..]);
            }
        }
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(&data);
        out.extend_from_slice(b"\xAB\xCD\xEFMaxMind.com");
        map(&mut out, 9);
        str_(&mut out, "build_epoch");
        out.extend_from_slice(&[0x08, 0x02]); // extended type 9 (uint64), eight bytes
        out.extend_from_slice(&1_765_000_000u64.to_be_bytes());
        str_(&mut out, "description");
        map(&mut out, 0);
        str_(&mut out, "languages");
        out.extend_from_slice(&[0x00, 0x04]); // extended type 11 (array), empty
        str_(&mut out, "node_count");
        u32_(&mut out, count);
        str_(&mut out, "record_size");
        u16_(&mut out, 24);
        str_(&mut out, "ip_version");
        u16_(&mut out, 4);
        str_(&mut out, "database_type");
        str_(&mut out, "DBIP-Country-Lite");
        str_(&mut out, "binary_format_major_version");
        u16_(&mut out, 2);
        str_(&mut out, "binary_format_minor_version");
        u16_(&mut out, 0);
        out
    }

    #[test]
    fn countries_come_from_the_database() {
        let db = tiny_mmdb(&[([1, 1, 1, 0], 24, "au"), ([8, 8, 0, 0], 16, "US")]);
        let reader = open_db(db).expect("the tiny database reads");
        assert_eq!(
            country_of(&reader, "1.1.1.1".parse().unwrap()).as_deref(),
            Some("AU")
        );
        assert_eq!(
            country_of(&reader, "8.8.4.4".parse().unwrap()).as_deref(),
            Some("US")
        );
        assert_eq!(country_of(&reader, "9.9.9.9".parse().unwrap()), None);
    }

    /// Issue #225: each file is read for itself, and only what is switched on is told.
    #[tokio::test]
    async fn a_peer_has_the_provider_of_its_network_when_asked_for() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        let data = PathBuf::from(state.settings.lock().data_dir.clone());
        std::fs::create_dir_all(data.join("GeoIP")).unwrap();
        let long = "A provider with quite a long name, Inc.";
        let nets = tiny(PROVIDERS, &[([1, 1, 1, 0], 24, long), ([8, 8, 0, 0], 16, "Google LLC")]);
        std::fs::write(path_of(&data, PROVIDERS), nets).unwrap();
        std::fs::write(db_path(&data), tiny_mmdb(&[([1, 1, 1, 0], 24, "AU")])).unwrap();
        let told = || {
            let peer = |addr: &str| PeerDetail { addr: addr.into(), ..PeerDetail::default() };
            let mut rows = ["1.1.1.1:1", "[::ffff:8.8.4.4]:2", "9.9.9.9:3", "abc.b32.i2p"].map(peer);
            enrich(&state, "hash", &mut rows);
            rows.map(|r| (r.country, r.provider))
        };
        let of = |text: &str| Some(text.to_owned());
        assert_eq!(told(), [const { (None, None) }; 4], "both are off");
        state.settings.lock().resolve_peer_providers = true;
        assert_eq!(told(), [(None, of(long)), (None, of("Google LLC")), (None, None), (None, None)]);
        state.settings.lock().resolve_peer_countries = true;
        assert_eq!(told()[0], (of("AU"), of(long)));
    }

    #[tokio::test]
    async fn dns_never_hears_of_airs_peers_or_around_a_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let state = crate::testserver::offline_state(dir.path());
        let mut snap = (*state.engine.snapshot()).clone();
        let row = |hash: &str, kind| bolttorrent_core::TorrentRow {
            record: bolttorrent_core::TorrentRecord {
                info_hash: hash.into(),
                ..Default::default()
            }
            .into(),
            kind,
            ..Default::default()
        };
        snap.torrents = vec![row("aa", Kind::Intake), row("bb", Kind::Air)];
        assert!(may_ask_dns(&snap, "aa"));
        assert!(!may_ask_dns(&snap, "bb") && !may_ask_dns(&snap, "cc"));
        snap.settings.intake_proxy = Some("socks5://127.0.0.1:9050".into());
        assert!(!may_ask_dns(&snap, "aa"));
    }

    #[test]
    fn empty_or_broken_files_are_ignored() {
        assert!(open_db(Vec::new()).is_none());
        assert!(open_db(vec![0u8; 4096]).is_none());
        let mut cut = tiny_mmdb(&[([1, 1, 1, 0], 24, "AU")]);
        cut.truncate(10);
        assert!(open_db(cut).is_none());
    }

    #[test]
    fn a_fetched_file_is_checked_before_it_replaces_the_old_one() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let path = db_path(dir.path());
        let gz = |bytes: &[u8]| {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            e.write_all(bytes).unwrap();
            e.finish().unwrap()
        };
        store(&path, &gz(&tiny_mmdb(&[([1, 1, 1, 0], 24, "AU")]))).unwrap();
        let good = std::fs::read(&path).unwrap();
        assert!(store(&path, &gz(b"garbage")).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), good);
    }

    #[test]
    fn addresses_and_monthly_urls() {
        assert_eq!(ip_of("1.2.3.4:5"), Some(IpAddr::from([1, 2, 3, 4])));
        assert_eq!(
            ip_of("[::ffff:1.2.3.4]:5"),
            Some(IpAddr::from([1, 2, 3, 4]))
        );
        assert_eq!(ip_of("nonsense"), None);
        use chrono::TimeZone as _;
        let jan = chrono::Local
            .with_ymd_and_hms(2027, 1, 3, 12, 0, 0)
            .unwrap();
        let [a, b] = urls(COUNTRIES, jan);
        assert!(a.ends_with("/free/dbip-country-lite-2027-01.mmdb.gz"));
        assert!(b.ends_with("/free/dbip-country-lite-2026-12.mmdb.gz"));
        assert!(urls(PROVIDERS, jan)[0].ends_with("/free/dbip-asn-lite-2027-01.mmdb.gz"));
    }
}
