mod address;
mod announce;
mod net;
mod schedule;
mod scrape;
#[cfg(test)]
mod tests;
mod tracker_comms;
mod tracker_comms_http;
mod tracker_comms_udp;

pub use address::{TrackerUrl, TrackerUrls};
pub use net::{BadAnswer, HttpResponse, SystemTrackerNet, TrackerNet};
pub use scrape::{MAX_SCRAPE, Scraped, scrape, scrape_url};
pub use tracker_comms::*;
pub use tracker_comms_udp::UdpTrackerClient;

use std::sync::atomic::{AtomicU32, Ordering};

/// Announces that are due and not answered yet, across every session of the process.
static ANNOUNCES_WAITING: AtomicU32 = AtomicU32::new(0);

fn one_more_waits() {
    ANNOUNCES_WAITING.fetch_add(1, Ordering::Relaxed);
}

fn one_waits_no_more() {
    ANNOUNCES_WAITING.fetch_sub(1, Ordering::Relaxed);
}

/// How many tracker announces wait for their answer now, or for a place to be sent (the statistics'
/// queued announces).
pub fn announces_in_flight() -> u32 {
    ANNOUNCES_WAITING.load(Ordering::Relaxed)
}
