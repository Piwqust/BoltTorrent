//! Who holds the memory: a tool for work on it (`--features heap-profile`), never in what people run.
//!
//! `BOLTTORRENT_HEAP=<file>,<from>,<to>` writes, `<to>` seconds after the start, one line per place that
//! asked for memory: the bytes and blocks it still holds, what it asked for since `<from>` seconds, and
//! the calls that led there, outermost first. `tools/heap.py` reads it.

use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::HashMap,
    ffi::c_void,
    hash::{BuildHasherDefault, Hasher},
    io::Write as _,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use parking_lot::Mutex;

/// How many calls of a place are kept. Trees of elements lie deep.
const DEPTH: usize = 62;
const SHARDS: usize = 64;

pub struct Tracking;

#[global_allocator]
static HEAP: Tracking = Tracking;

thread_local! {
    /// Set while the tool itself asks for memory.
    static OWN: Cell<bool> = const { Cell::new(false) };
}

static ON: AtomicBool = AtomicBool::new(true);

/// The keys are addresses and hashes already.
#[derive(Default)]
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, _: &[u8]) {
        unreachable!()
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (x >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }
}

type Map<V> = HashMap<u64, V, BuildHasherDefault<Mix>>;

struct Site {
    calls: Box<[usize]>,
    live: usize,
    blocks: usize,
    asked: usize,
    times: usize,
}

type Shard<V> = Mutex<Option<Map<V>>>;
static SITES: [Shard<Site>; SHARDS] = [const { Mutex::new(None) }; SHARDS];
static BLOCKS: [Shard<(u64, usize)>; SHARDS] = [const { Mutex::new(None) }; SHARDS];

fn shard(key: u64) -> usize {
    (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize
}

#[cfg(windows)]
fn here(calls: &mut [usize; DEPTH]) -> (usize, u64) {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlCaptureStackBackTrace(skip: u32, n: u32, out: *mut *mut c_void, hash: *mut u32) -> u16;
    }
    let mut hash = 0;
    let n = unsafe { RtlCaptureStackBackTrace(3, DEPTH as u32, calls.as_mut_ptr().cast(), &mut hash) } as usize;
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for c in &calls[..n] {
        h = (h ^ *c as u64).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(17);
    }
    (n, h)
}

#[cfg(not(windows))]
fn here(calls: &mut [usize; DEPTH]) -> (usize, u64) {
    let (mut n, mut h) = (0, 0xcbf2_9ce4_8422_2325_u64);
    // SAFETY: the callback does not panic, and the tool's own calls are marked by `OWN`.
    unsafe {
        backtrace::trace_unsynchronized(|f| {
            calls[n] = f.ip() as usize;
            h = (h ^ calls[n] as u64).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(17);
            n += 1;
            n < DEPTH
        });
    }
    let _: *const c_void = std::ptr::null();
    (n, h)
}

fn took(p: *mut u8, size: usize) {
    let mut calls = [0; DEPTH];
    let (n, site) = here(&mut calls);
    {
        let mut sites = SITES[shard(site)].lock();
        let s = sites.get_or_insert_default().entry(site).or_insert_with(|| Site {
            calls: calls[..n].into(),
            live: 0,
            blocks: 0,
            asked: 0,
            times: 0,
        });
        s.live += size;
        s.blocks += 1;
        s.asked += size;
        s.times += 1;
    }
    let key = p as u64;
    BLOCKS[shard(key)].lock().get_or_insert_default().insert(key, (site, size));
}

fn gave(p: *mut u8) {
    let key = p as u64;
    let was = BLOCKS[shard(key)].lock().as_mut().and_then(|m| m.remove(&key));
    if let Some((site, size)) = was
        && let Some(s) = SITES[shard(site)].lock().as_mut().and_then(|m| m.get_mut(&site))
    {
        s.live -= size;
        s.blocks -= 1;
    }
}

fn own(f: impl FnOnce()) {
    if ON.load(Ordering::Relaxed) && !OWN.replace(true) {
        f();
        OWN.set(false);
    }
}

// SAFETY: every call goes on to the system's allocator as it is.
unsafe impl GlobalAlloc for Tracking {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        own(|| took(p, l.size()));
        p
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        own(|| took(p, l.size()));
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        own(|| gave(p));
        unsafe { System.dealloc(p, l) }
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        own(|| gave(p));
        let q = unsafe { System.realloc(p, l, size) };
        own(|| took(q, size));
        q
    }
}

/// Reads `BOLTTORRENT_HEAP`; without it nothing is counted from here on.
pub fn start() {
    let Some((file, from, to)) = std::env::var("BOLTTORRENT_HEAP").ok().and_then(|v| {
        let mut it = v.rsplitn(3, ',');
        let to: f64 = it.next()?.parse().ok()?;
        let from: f64 = it.next()?.parse().ok()?;
        Some((it.next()?.to_owned(), from, to))
    }) else {
        ON.store(false, Ordering::Relaxed);
        return;
    };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs_f64(from));
        for s in SITES.iter().flat_map(|s| s.lock().as_mut().map(|m| m.len()).into_iter().map(move |_| s)) {
            for site in s.lock().iter_mut().flat_map(|m| m.values_mut()) {
                (site.asked, site.times) = (0, 0);
            }
        }
        std::thread::sleep(Duration::from_secs_f64((to - from).max(0.)));
        if let Err(e) = write(&file) {
            eprintln!("heap: {e}");
        }
    });
}

fn write(file: &str) -> std::io::Result<()> {
    OWN.set(true);
    let mut all = Vec::new();
    for s in &SITES {
        for site in s.lock().iter().flat_map(|m| m.values()) {
            if site.live > 0 || site.times > 0 {
                all.push((site.live, site.blocks, site.asked, site.times, site.calls.clone()));
            }
        }
    }
    let mut names: HashMap<usize, String> = HashMap::new();
    let mut out = std::io::BufWriter::new(std::fs::File::create(format!("{file}.part"))?);
    for (live, blocks, asked, times, calls) in all {
        write!(out, "{live}\t{blocks}\t{asked}\t{times}\t")?;
        for c in calls.iter().rev() {
            let name = names.entry(*c).or_insert_with(|| {
                let mut said = Vec::new();
                // A return address: the call itself lies a byte before it.
                backtrace::resolve((c - 1) as *mut c_void, |s| {
                    let name = s.name().map(|n| format!("{n:#}")).unwrap_or_default();
                    let at = s
                        .filename()
                        .map(|f| format!("{}:{}", f.display().to_string().replace('\\', "/"), s.lineno().unwrap_or(0)));
                    said.push(format!("{} @{}", name.replace(['\t', '\n', ';'], " "), at.unwrap_or_default()));
                });
                if said.is_empty() {
                    said.push(format!("? {c:#x} @"));
                }
                said.reverse();
                said.join(";")
            });
            write!(out, "{name};")?;
        }
        writeln!(out)?;
    }
    out.flush()?;
    drop(out);
    std::fs::rename(format!("{file}.part"), file)
}
