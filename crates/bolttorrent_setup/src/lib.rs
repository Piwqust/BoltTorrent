//! The engine of BoltTorrent's installer, with no window: install (first time or over an older
//! version), repair, change options, uninstall, each a plan of steps with progress events and a
//! rollback; the payload format; the setup's self-removal. Everything it does to the computer goes
//! through `sys` (real Windows, or the fakes and the `--root` sandbox), so the tests cover every
//! flow without touching the system.
//!
//! The registry parts the app itself owns (start with Windows, the `.torrent` / `magnet`
//! handlers, the notification sender) are `bolttorrent_winint`'s functions, the very ones the app's
//! Settings call: turning a handler off here hands it back exactly as the app's «off» does.

pub mod error;
pub mod i18n;
pub mod payload;
pub mod plan;
pub mod run;
pub mod selfremove;
pub mod state;
pub mod sys;
pub mod version;

#[cfg(test)]
mod tests;

pub use error::SetupError;
pub use plan::{Action, Request};
pub use run::{Event, Outcome};
pub use state::{Installed, Options};

use std::time::{Duration, Instant};

use payload::Payload;
use sys::System;

/// Plans and runs `req`: the payload is checked against its checksum before anything changes. One
/// setup at a time: two of them would write the same files.
pub fn perform(
    sys: &System,
    payload: Option<&Payload>,
    req: &Request,
    on: &mut dyn FnMut(Event),
) -> Result<Outcome, SetupError> {
    let Some(_turn) = sys::take_turn(&sys.paths.install, req.turn_wait) else {
        return Err(SetupError::Busy);
    };
    let installed = state::detect(sys);
    let plan = plan::make(sys, installed.as_ref(), payload, req)?;
    if matches!(req.action, Action::Install | Action::Repair) {
        let p = payload.ok_or(SetupError::NoPayload)?;
        p.verify(&mut |done, total| on(Event::Checking { done, total }))?;
    }
    run::execute(sys, &plan, payload, req, on)
}

/// The first half of an update, long before it (`--update --prepare`): the new files are unpacked and checked
/// beside the installed ones and wait there. The update finds them, compares each with its own list again, and
/// has only names to change while BoltTorrent is away. Nothing that is installed is touched.
pub fn prepare(
    sys: &System,
    payload: Option<&Payload>,
    req: &Request,
    on: &mut dyn FnMut(Event),
) -> Result<Outcome, SetupError> {
    let Some(_turn) = sys::take_turn(&sys.paths.install, req.turn_wait) else {
        return Err(SetupError::Busy);
    };
    let Some(installed) = state::detect(sys) else {
        return Err(SetupError::NotInstalled);
    };
    let plan = plan::make(sys, Some(&installed), payload, req)?;
    if plan.fresh {
        return Err(SetupError::NotInstalled);
    }
    let p = payload.ok_or(SetupError::NoPayload)?;
    p.verify(&mut |done, total| on(Event::Checking { done, total }))?;
    run::prepare(sys, &plan, payload, req, on)
}

/// How long an update waits for a BoltTorrent that takes its time to close: it finishes a file move
/// between two disks first, however long that takes.
const CLOSING_PATIENCE: Duration = Duration::from_secs(12 * 3600);

/// `perform` for an update the app started (`--update`). When the open BoltTorrent is still closing
/// after the usual wait, this waits on, holding nothing, and installs once it has ended.
pub fn perform_update(
    sys: &System,
    payload: Option<&Payload>,
    req: &Request,
    on: &mut dyn FnMut(Event),
) -> Result<Outcome, SetupError> {
    let until = Instant::now() + CLOSING_PATIENCE;
    loop {
        let r = perform(sys, payload, req, on);
        if !matches!(r, Err(SetupError::AppRunning { .. })) {
            return r;
        }
        let dir = state::install_dir(sys);
        for p in state::open_copies(sys, &dir) {
            let left = until.saturating_duration_since(Instant::now());
            if !sys.procs.wait_left(p.pid, left) {
                return r;
            }
        }
    }
}

/// The options to start from: what Windows has for an installed BoltTorrent, else the defaults of
/// a first install.
pub fn starting_options(sys: &System) -> Options {
    state::detect(sys)
        .map(|i| state::current_options(sys, &i))
        .unwrap_or_default()
}
