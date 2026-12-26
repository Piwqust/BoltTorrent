//! For tests: a disk that does not answer, for one file and as long as a test wants.
use parking_lot::{Condvar, Mutex};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

struct Gate {
    path: PathBuf,
    /// How many writes have come to it, and whether it lets them through.
    state: Mutex<(usize, bool)>,
    changed: Condvar,
}

static GATES: Mutex<Vec<Arc<Gate>>> = Mutex::new(Vec::new());

/// While it lives, whoever writes the file waits in the middle of that.
pub(crate) struct Stalled(Arc<Gate>);

impl Stalled {
    pub(crate) fn writes_of(path: &Path) -> Self {
        let gate = Arc::new(Gate {
            path: path.to_owned(),
            state: Mutex::default(),
            changed: Condvar::new(),
        });
        GATES.lock().push(gate.clone());
        Self(gate)
    }

    /// Blocks until somebody writes the file, and waits in it.
    pub(crate) fn wait_for_a_write(&self) {
        let mut state = self.0.state.lock();
        while state.0 == 0 {
            let waited = self.0.changed.wait_for(&mut state, Duration::from_secs(20));
            assert!(!waited.timed_out(), "nobody wrote {}", self.0.path.display());
        }
    }
}

impl Drop for Stalled {
    fn drop(&mut self) {
        GATES.lock().retain(|g| !Arc::ptr_eq(g, &self.0));
        self.0.state.lock().1 = true;
        self.0.changed.notify_all();
    }
}

/// Where `write_atomic` waits for the disk.
pub(super) fn pass(path: &Path) {
    let gate = GATES.lock().iter().find(|g| g.path == path).cloned();
    let Some(gate) = gate else { return };
    let mut state = gate.state.lock();
    state.0 += 1;
    gate.changed.notify_all();
    while !state.1 {
        gate.changed.wait(&mut state);
    }
}
