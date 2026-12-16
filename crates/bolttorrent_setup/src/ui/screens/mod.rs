//! One module per group of screens (flows.md codes in brackets). Each turns the state into a
//! `kit::Page` and wires its controls to `SetupView`'s actions; none knows the engine.

pub mod done;
pub mod maintenance;
pub mod problem;
pub mod progress;
pub mod uninstall;
pub mod welcome;

use super::{
    kit::{Page, Ui},
    state::{Screen, State},
};

pub fn page(s: &State, ui: &mut Ui) -> Page {
    match s.screen {
        Screen::Welcome => welcome::welcome(s, ui),
        Screen::Options => welcome::options(s, ui),
        Screen::Ask => progress::ask(s, ui),
        Screen::Progress => progress::progress(s, ui),
        Screen::Stop => progress::stop(s, ui),
        Screen::Done => done::done(s, ui),
        Screen::Removed => done::removed(s, ui),
        Screen::Maintenance => maintenance::page(s, ui),
        Screen::Uninstall => uninstall::page(s, ui),
        Screen::Problem => problem::page(s, ui),
    }
}
