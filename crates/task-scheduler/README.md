# task-scheduler

Bounded tokio-backed background scheduler: hard caps on concurrency **and** queue depth
(overflow → `RavelError::Limit`, i.e. backpressure), cooperative `CancellationToken` handed to
every task. No unbounded spawning anywhere in RAVEL (PLAN §34).

**Depends on:** shared-types, tokio. Requires an active tokio runtime at submit time.
