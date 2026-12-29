# event-system

Bounded `tokio::broadcast` bus for `DomainEvent`s (analysis progress, graph invalidation,
task updates, project/plugin/MCP activity). Publishers never block; lagging receivers get a
surfaced `Lagged` error — silent drops and unbounded queues are both forbidden (PLAN §34).

**Depends on:** shared-types, serde, tokio (sync only).
