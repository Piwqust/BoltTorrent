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

use payload::Payload;
use sys::System;

/// Plans and runs `req`: the payload is checked against its checksum before anything changes.
pub fn perform(
    sys: &System,
    payload: Option<&Payload>,
    req: &Request,
    on: &mut dyn FnMut(Event),
) -> Result<Outcome, SetupError> {
    let installed = state::detect(sys);
    let plan = plan::make(sys, installed.as_ref(), payload, req)?;
    if matches!(req.action, Action::Install | Action::Repair) {
        let p = payload.ok_or(SetupError::NoPayload)?;
        p.verify(&mut |done, total| on(Event::Checking { done, total }))?;
    }
    run::execute(sys, &plan, payload, req, on)
}

/// The options to start from: what Windows has for an installed BoltTorrent, else the defaults of
/// a first install.
pub fn starting_options(sys: &System) -> Options {
    state::detect(sys)
        .map(|i| state::current_options(sys, &i))
        .unwrap_or_default()
}
