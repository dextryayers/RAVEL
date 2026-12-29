//! RAVEL `task-scheduler` — bounded, cancellable background work.
//!
//! Non-negotiables (PLAN §16/§34): concurrency AND queue depth are hard-capped;
//! overflow is a typed `Limit` error (backpressure), never silent spawning.
//! Every task receives a [`CancellationToken`]; long passes must poll/await it.

use shared_types::{RavelError, TaskId};
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::sync::{Notify, Semaphore};

/// Cooperative cancellation token (clone-cheap, `Send + Sync`).
#[derive(Clone, Debug)]
pub struct CancellationToken {
    flag: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancellationToken {
    /// Fresh, un-cancelled token.
    pub fn new() -> Self {
        Self {
            flag: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(Notify::new()),
        }
    }
    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::SeqCst)
    }
    /// Request cancellation (idempotent; wakes all waiters).
    pub fn cancel(&self) {
        self.flag.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }
    /// Fallible check for pass loops: `Err(Cancelled)` when cancelled.
    pub fn check(&self) -> Result<(), RavelError> {
        if self.is_cancelled() {
            Err(RavelError::Cancelled)
        } else {
            Ok(())
        }
    }
    /// Await cancellation (returns immediately if already cancelled).
    pub async fn cancelled(&self) {
        loop {
            if self.is_cancelled() {
                return;
            }
            self.notify.notified().await;
        }
    }
}

/// Point-in-time scheduler counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SchedulerStats {
    /// Max concurrently running tasks.
    pub max_concurrent: usize,
    /// Max accepted-but-not-finished tasks (running + queued).
    pub max_accepted: usize,
    /// Currently accepted (running + queued) tasks.
    pub accepted: usize,
}

/// Handle to a submitted task.
pub struct TaskHandle<O> {
    id: TaskId,
    name: String,
    token: CancellationToken,
    join: Option<tokio::task::JoinHandle<Result<O, RavelError>>>,
}

impl<O> TaskHandle<O> {
    /// Task id.
    pub fn id(&self) -> TaskId {
        self.id
    }
    /// Task name given at submission.
    pub fn name(&self) -> &str {
        &self.name
    }
    /// Shared cancellation token.
    pub fn token(&self) -> CancellationToken {
        self.token.clone()
    }
    /// Request cancellation (cooperative; the task observes via its token).
    pub fn cancel(&self) {
        self.token.cancel();
    }
    /// Await completion. Join failures map to `Internal`.
    pub async fn await_result(mut self) -> Result<O, RavelError> {
        let join = self.join.take().ok_or(RavelError::Internal {
            bug: "task handle already awaited".into(),
        })?;
        match join.await {
            Ok(r) => r,
            Err(e) => Err(RavelError::Internal {
                bug: format!("task {} panicked/failed to join: {e}", self.name),
            }),
        }
    }
}

/// Bounded scheduler. Requires an active tokio runtime at `submit` time.
#[derive(Clone, Debug)]
pub struct Scheduler {
    sem: Arc<Semaphore>,
    max_concurrent: usize,
    max_accepted: usize,
    accepted: Arc<AtomicUsize>,
}

impl Scheduler {
    /// Create with explicit caps. Both must be > 0 (zero = deadlock by design, rejected).
    pub fn new(max_concurrent: usize, max_queued: usize) -> Result<Self, RavelError> {
        if max_concurrent == 0 || max_queued == 0 {
            return Err(RavelError::Internal {
                bug: "scheduler caps must be > 0 (concurrency and queue)".into(),
            });
        }
        Ok(Self {
            sem: Arc::new(Semaphore::new(max_concurrent)),
            max_concurrent,
            max_accepted: max_concurrent + max_queued,
            accepted: Arc::new(AtomicUsize::new(0)),
        })
    }

    /// Current counters.
    pub fn stats(&self) -> SchedulerStats {
        SchedulerStats {
            max_concurrent: self.max_concurrent,
            max_accepted: self.max_accepted,
            accepted: self.accepted.load(Ordering::SeqCst),
        }
    }

    /// Submit `f`, which receives the task's cancellation token.
    /// Returns `Limit` immediately when at capacity (backpressure).
    pub fn submit<F, Fut, O>(
        &self,
        name: impl Into<String>,
        f: F,
    ) -> Result<TaskHandle<O>, RavelError>
    where
        F: FnOnce(CancellationToken) -> Fut + Send + 'static,
        Fut: Future<Output = Result<O, RavelError>> + Send + 'static,
        O: Send + 'static,
    {
        let handle = tokio::runtime::Handle::try_current().map_err(|_| RavelError::Internal {
            bug: "task-scheduler requires an active tokio runtime".into(),
        })?;
        // Reserve synchronously so backpressure is deterministic, not racy.
        let mut cur = self.accepted.load(Ordering::SeqCst);
        loop {
            if cur >= self.max_accepted {
                return Err(RavelError::Limit {
                    resource: "task-scheduler",
                    limit: self.max_accepted as u64,
                    observed: cur as u64,
                });
            }
            match self.accepted.compare_exchange_weak(
                cur,
                cur + 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => break,
                Err(actual) => cur = actual,
            }
        }
        let name = name.into();
        let token = CancellationToken::new();
        let sem = self.sem.clone();
        let accepted = self.accepted.clone();
        let task_token = token.clone();
        let join = handle.spawn(async move {
            let permit = sem.acquire().await;
            let result = match permit {
                Ok(_permit) => f(task_token).await,
                Err(_) => Err(RavelError::Internal {
                    bug: "scheduler semaphore closed".into(),
                }),
            };
            accepted.fetch_sub(1, Ordering::SeqCst);
            result
        });
        Ok(TaskHandle {
            id: TaskId::new(),
            name,
            token,
            join: Some(join),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn concurrency_is_capped() {
        let sched = Scheduler::new(2, 16).expect("scheduler");
        let current = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..8 {
            let (c, p) = (current.clone(), peak.clone());
            handles.push(
                sched
                    .submit("probe", move |_tok| async move {
                        let n = c.fetch_add(1, Ordering::SeqCst) + 1;
                        p.fetch_max(n, Ordering::SeqCst);
                        tokio::time::sleep(Duration::from_millis(30)).await;
                        c.fetch_sub(1, Ordering::SeqCst);
                        Ok(())
                    })
                    .expect("submit"),
            );
        }
        for h in handles {
            h.await_result().await.expect("task ok");
        }
        assert!(peak.load(Ordering::SeqCst) <= 2, "peak={}", peak.load(Ordering::SeqCst));
        assert_eq!(sched.stats().accepted, 0);
    }

    #[tokio::test]
    async fn queue_full_is_limit_error() {
        let sched = Scheduler::new(1, 0 + 1).expect("scheduler"); // 1 running + 1 queued
        let gate = Arc::new(Notify::new());
        let g = gate.clone();
        let h1 = sched
            .submit("blocker", move |_t| async move {
                g.notified().await;
                Ok::<(), RavelError>(())
            })
            .expect("first");
        h1.cancel(); // cooperative token flip does not unblock; gate still holds it
        let h2 = sched
            .submit("queued", |_t| async move { Ok::<(), RavelError>(()) })
            .expect("second (queued)");
        let third = sched.submit("overflow", |_t| async move { Ok::<(), RavelError>(()) });
        match third {
            Err(RavelError::Limit { .. }) => {}
            Err(e) => panic!("expected Limit, got {e:?}"),
            Ok(_) => panic!("expected Limit, got a handle"),
        }
        // notify_one stores a permit when no waiter is registered yet, so
        // the blocker always wakes (notify_waiters would race and hang).
        gate.notify_one();
        h1.await_result().await.expect("h1");
        h2.await_result().await.expect("h2");
    }

    #[tokio::test]
    async fn cancellation_is_observed() {
        let sched = Scheduler::new(1, 4).expect("scheduler");
        let h = sched
            .submit::<_, _, ()>("loop", |tok| async move {
                loop {
                    tok.check()?;
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .expect("submit");
        tokio::time::sleep(Duration::from_millis(20)).await;
        h.cancel();
        match h.await_result().await {
            Err(RavelError::Cancelled) => {}
            other => panic!("expected Cancelled, got {other:?}"),
        }
    }
}
