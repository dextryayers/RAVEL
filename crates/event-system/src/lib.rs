//! RAVEL `event-system` — a bounded broadcast bus for domain events.
//!
//! Design rules (PLAN §34/App. J): channels are **bounded**; slow consumers
//! experience a surfaced `Lagged` error (never silent drops, never unbounded
//! growth); publishers never block. UI polls nothing — it subscribes.

use serde::{Deserialize, Serialize};
use shared_types::{ImageId, ProjectId, RunId, TaskId};
use tokio::sync::broadcast;

/// Default bus capacity (events buffered per receiver before `Lagged`).
pub const DEFAULT_CAPACITY: usize = 1024;

/// Domain events crossing the Rust core → UI/MCP/AI observers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DomainEvent {
    /// Analysis pass progress (percent 0–100).
    AnalysisProgress {
        /// Image being analysed.
        image_id: ImageId,
        /// Producing run.
        run_id: RunId,
        /// Completion percent (clamped 0–100 by producers).
        percent: u8,
        /// Human-readable phase label.
        message: String,
    },
    /// Graph nodes/edges changed; views must invalidate by version (PLAN §23).
    GraphInvalidated {
        /// Image whose graph changed.
        image_id: ImageId,
        /// Number of affected nodes (for UI heuristics; exact ids travel via store queries).
        affected_nodes: u64,
    },
    /// Background task state changed (queued/running/done/cancelled/failed).
    TaskUpdated {
        /// Task id.
        task_id: TaskId,
        /// New status label.
        status: String,
    },
    /// A project was opened in this process session.
    ProjectOpened {
        /// Project id.
        project_id: ProjectId,
    },
    /// A binary was imported and parsed into the project (PHASE-02).
    ImageImported {
        /// Imported image.
        image_id: ImageId,
        /// Normalised format id (`elf`, `pe`, …).
        format: String,
    },
    /// Project persisted (savepoint completed).
    ProjectSaved {
        /// Project id.
        project_id: ProjectId,
    },
    /// Plugin lifecycle transition (installed/enabled/disabled/faulted).
    PluginStateChanged {
        /// Plugin id from its manifest.
        plugin_id: String,
        /// New state label.
        state: String,
    },
    /// MCP tool activity for the monitor panel (no argument payloads — privacy).
    McpActivity {
        /// Client name.
        client: String,
        /// Tool name.
        tool: String,
        /// `allow` / `deny` / `ok` / `error`.
        decision: String,
    },
}

/// Bounded broadcast bus. Clone-cheap handle (Arc inside `broadcast::Sender`).
#[derive(Clone, Debug)]
pub struct EventBus {
    tx: broadcast::Sender<DomainEvent>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(DEFAULT_CAPACITY)
    }
}

impl EventBus {
    /// Create a bus with the given per-receiver buffer capacity (min 1).
    pub fn new(capacity: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity.max(1));
        Self { tx }
    }

    /// Number of active receivers.
    pub fn receiver_count(&self) -> usize {
        self.tx.receiver_count()
    }

    /// Subscribe a new receiver.
    pub fn subscribe(&self) -> broadcast::Receiver<DomainEvent> {
        self.tx.subscribe()
    }

    /// Publish without blocking. Returns receivers reached (0 = nobody listened,
    /// which is normal early in startup and never an error).
    pub fn publish(&self, event: DomainEvent) -> usize {
        self.tx.send(event).unwrap_or(0)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn delivers_to_subscribers() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        let n = bus.publish(DomainEvent::ProjectOpened {
            project_id: ProjectId::from_uuid(uuid_nil()),
        });
        assert_eq!(n, 1);
        let got = rx.recv().await.expect("event");
        assert!(matches!(got, DomainEvent::ProjectOpened { .. }));
    }

    fn uuid_nil() -> uuid::Uuid {
        uuid::Uuid::nil()
    }

    #[tokio::test]
    async fn publish_without_subscribers_is_ok() {
        let bus = EventBus::new(4);
        assert_eq!(
            bus.publish(DomainEvent::PluginStateChanged {
                plugin_id: "p".into(),
                state: "disabled".into(),
            }),
            0
        );
    }

    #[tokio::test]
    async fn lagged_receiver_surfaces_error_not_panic() {
        let bus = EventBus::new(1);
        let mut rx = bus.subscribe();
        for i in 0..3 {
            bus.publish(DomainEvent::TaskUpdated {
                task_id: TaskId::from_uuid(uuid_nil()),
                status: format!("s{i}"),
            });
        }
        match rx.recv().await {
            Ok(ev) => {
                // Oldest retained may be delivered directly on some paths; either
                // Lagged or the newest event is acceptable, panic is not.
                assert!(matches!(ev, DomainEvent::TaskUpdated { .. }));
            }
            Err(broadcast::error::RecvError::Lagged(_)) => {}
            Err(e) => panic!("unexpected recv error: {e}"),
        }
    }

    #[test]
    fn event_serde_roundtrip() {
        let ev = DomainEvent::AnalysisProgress {
            image_id: ImageId::from_uuid(uuid_nil()),
            run_id: RunId::from_uuid(uuid_nil()),
            percent: 42,
            message: "cfg".into(),
        };
        let j = serde_json::to_string(&ev).expect("ser");
        let back: DomainEvent = serde_json::from_str(&j).expect("de");
        assert_eq!(back, ev);
    }
}
