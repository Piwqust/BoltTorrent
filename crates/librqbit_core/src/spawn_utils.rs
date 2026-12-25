use std::{
    borrow::Cow,
    fmt::Display,
    future::Future,
    pin::Pin,
    task::{Context, Poll, ready},
};

use pin_project_lite::pin_project;
use tokio_util::sync::{CancellationToken, WaitForCancellationFutureOwned};
use tracing::{debug, error, trace};

pin_project! {
    /// A task as the runtime polls it. BoltTorrent: one struct, not `async` blocks around the work. Such a block has
    /// two places for the future it waits for, so the three there were made each task eight times as large as its work.
    struct Task<F, H> {
        #[pin]
        work: F,
        #[pin]
        cancelled: Option<WaitForCancellationFutureOwned>,
        name: Cow<'static, str>,
        span: tracing::Span,
        // Dropped when the task is over.
        _held: H,
    }
}

impl<E: Display, F: Future<Output = Result<(), E>>, H> Future for Task<F, H> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        let this = self.project();
        let _entered = this.span.enter();
        if this.cancelled.as_pin_mut().is_some_and(|c| c.poll(cx).is_ready()) {
            debug!("task cancelled");
            return Poll::Ready(());
        }
        // BoltTorrent: a task that waits sleeps. Each used to wake every five seconds to trace that
        // it was still running: with thousands of torrents, thousands of times a second.
        match ready!(this.work.poll(cx)) {
            Ok(()) => trace!("finished"),
            Err(e) => error!("{} finished with error: {e:#}", this.name),
        }
        Poll::Ready(())
    }
}

/// Spawns a future with tracing instrumentation.
#[track_caller]
pub fn spawn<E: Display + Send + 'static>(
    span: tracing::Span,
    name: impl Into<Cow<'static, str>>,
    fut: impl Future<Output = Result<(), E>> + Send + 'static,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(Task { work: fut, cancelled: None, name: name.into(), span, _held: () })
}

#[track_caller]
pub fn spawn_with_cancel<E: Display + Send + 'static>(
    span: tracing::Span,
    name: impl Into<Cow<'static, str>>,
    cancellation_token: CancellationToken,
    fut: impl Future<Output = Result<(), E>> + Send + 'static,
) -> tokio::task::JoinHandle<()> {
    spawn_holding(span, name, cancellation_token, (), fut)
}

/// [`spawn_with_cancel`] that drops `held` when the task is over, however it ends.
#[track_caller]
pub fn spawn_holding<E: Display + Send + 'static>(
    span: tracing::Span,
    name: impl Into<Cow<'static, str>>,
    cancellation_token: CancellationToken,
    held: impl Send + 'static,
    fut: impl Future<Output = Result<(), E>> + Send + 'static,
) -> tokio::task::JoinHandle<()> {
    let cancelled = Some(cancellation_token.cancelled_owned());
    tokio::spawn(Task { work: fut, cancelled, name: name.into(), span, _held: held })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn a_cancelled_task_ends_and_gives_back_what_it_held() {
        let (token, held) = (CancellationToken::new(), Arc::new(()));
        let waits = std::future::pending::<Result<(), std::io::Error>>();
        let span = tracing::Span::none();
        let task = spawn_holding(span.clone(), "waits", token.clone(), held.clone(), waits);
        tokio::task::yield_now().await;
        assert!(!task.is_finished());
        token.cancel();
        task.await.unwrap();
        assert_eq!(Arc::strong_count(&held), 1);

        let done = async { Err(std::io::Error::other("said in the log")) };
        spawn_holding(span, "fails", CancellationToken::new(), held.clone(), done).await.unwrap();
        assert_eq!(Arc::strong_count(&held), 1);
    }

    #[test]
    fn a_task_is_hardly_larger_than_its_work() {
        let work = async {
            let much = [1u8; 4096];
            tokio::task::yield_now().await;
            if much[0] == 1 { Ok(()) } else { Err(std::io::Error::other("it was one")) }
        };
        let size = size_of_val(&work);
        let task = Task {
            work,
            cancelled: Some(CancellationToken::new().cancelled_owned()),
            name: "work".into(),
            span: tracing::Span::none(),
            _held: (),
        };
        assert!(size_of_val(&task) < size + 512, "{} for {size}", size_of_val(&task));
    }
}
