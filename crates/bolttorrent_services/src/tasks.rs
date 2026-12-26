//! The background jobs of one run of the services: each is counted, told to stop when BoltTorrent
//! closes, and waited for. Before this they ran on until the runtime was dropped under them, and
//! worked against an engine that had closed already.
//!
//! What a person or a program asked for once (a torrent to add, files to move) is no job of these:
//! the engine carries such a command to its end by itself.

use std::{future::Future, time::Duration};

use tokio::{runtime::Handle, task::JoinHandle};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

/// How long a job that is cut off may take to let go of what it holds.
const LETS_GO: Duration = Duration::from_millis(500);

pub struct Tasks {
    rt: Handle,
    all: TaskTracker,
    stopping: CancellationToken,
    /// Told to those that end by themselves and did not in the time they had.
    cut: CancellationToken,
}

impl Tasks {
    pub fn new(rt: Handle) -> Self {
        Self {
            rt,
            all: TaskTracker::new(),
            stopping: CancellationToken::new(),
            cut: CancellationToken::new(),
        }
    }

    /// Runs a job that may be cut off wherever it waits: it ends as soon as the services stop.
    pub fn spawn(&self, job: impl Future<Output = ()> + Send + 'static) -> JoinHandle<()> {
        self.until(self.stopping.clone(), job)
    }

    /// Runs a job that has pieces of work which belong together (a torrent is added, then its file
    /// is renamed). It looks by itself whether it is to stop (`rest`, `are_stopping`), and is cut
    /// off only if it does not in the time it has.
    pub fn spawn_careful(&self, job: impl Future<Output = ()> + Send + 'static) -> JoinHandle<()> {
        self.until(self.cut.clone(), job)
    }

    fn until(
        &self,
        end: CancellationToken,
        job: impl Future<Output = ()> + Send + 'static,
    ) -> JoinHandle<()> {
        // One that comes when everything stops does not begin.
        let end = if self.are_stopping() { self.stopping.clone() } else { end };
        let job = async move {
            end.run_until_cancelled_owned(job).await;
        };
        self.all.spawn_on(job, &self.rt)
    }

    pub fn are_stopping(&self) -> bool {
        self.stopping.is_cancelled()
    }

    /// Waits for `time`; false as soon as the services stop.
    pub async fn rest(&self, time: Duration) -> bool {
        self.stopping
            .run_until_cancelled(tokio::time::sleep(time))
            .await
            .is_some()
    }

    /// Comes back when the services stop.
    pub async fn stopped(&self) {
        self.stopping.cancelled().await;
    }

    /// Tells every job to stop and waits for them, `wait` at the longest. Called again it waits for
    /// what is left.
    pub async fn stop(&self, wait: Duration) {
        self.stopping.cancel();
        self.all.close();
        if tokio::time::timeout(wait, self.all.wait()).await.is_ok() {
            return;
        }
        tracing::debug!("{} background jobs are cut off", self.all.len());
        self.cut.cancel();
        if tokio::time::timeout(LETS_GO, self.all.wait()).await.is_err() {
            tracing::warn!("{} background jobs did not stop", self.all.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const SOON: Duration = Duration::from_secs(10);

    /// Notes its name when it is dropped, whichever way its job ends.
    struct Gone(&'static str, Arc<Mutex<Vec<&'static str>>>);

    impl Drop for Gone {
        fn drop(&mut self) {
            self.1.lock().unwrap().push(self.0);
        }
    }

    #[tokio::test]
    async fn every_job_is_over_when_stop_comes_back() {
        let tasks = Arc::new(Tasks::new(Handle::current()));
        let gone = Arc::new(Mutex::new(Vec::new()));
        let sleeper = Gone("sleeper", gone.clone());
        tasks.spawn(async move {
            let _sleeper = sleeper;
            std::future::pending::<()>().await;
        });
        // what it began is done, then it ends by itself
        let (careful, its) = (Gone("careful", gone.clone()), tasks.clone());
        let done = Arc::new(Mutex::new(false));
        let did = done.clone();
        tasks.spawn_careful(async move {
            let _careful = careful;
            its.stopped().await;
            tokio::time::sleep(Duration::from_millis(50)).await;
            *did.lock().unwrap() = true;
        });
        tokio::time::timeout(SOON, tasks.stop(SOON)).await.unwrap();
        assert!(*done.lock().unwrap());
        assert_eq!(*gone.lock().unwrap(), ["sleeper", "careful"]);
        assert!(!tasks.rest(SOON).await, "nobody rests any more");
    }

    #[tokio::test]
    async fn one_that_does_not_listen_is_cut_off() {
        let tasks = Tasks::new(Handle::current());
        let gone = Arc::new(Mutex::new(Vec::new()));
        let deaf = Gone("deaf", gone.clone());
        tasks.spawn_careful(async move {
            let _deaf = deaf;
            std::future::pending::<()>().await;
        });
        tokio::time::timeout(SOON, tasks.stop(Duration::from_millis(50))).await.unwrap();
        assert_eq!(*gone.lock().unwrap(), ["deaf"]);
    }

    #[tokio::test]
    async fn nothing_begins_after_the_end() {
        let tasks = Tasks::new(Handle::current());
        tasks.stop(SOON).await;
        let began = Arc::new(Mutex::new(false));
        for careful in [false, true] {
            let began = began.clone();
            let job = async move { *began.lock().unwrap() = true };
            let job = if careful { tasks.spawn_careful(job) } else { tasks.spawn(job) };
            job.await.unwrap();
        }
        assert!(!*began.lock().unwrap());
        tokio::time::timeout(SOON, tasks.stop(SOON)).await.unwrap();
    }
}
