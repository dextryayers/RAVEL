//! Provenance-aware program graph publication and invalidation (PHASE-04.05.005).

use app_domain::{FunctionRecord, GraphEdgeRecord, GraphNodeRecord, XrefRecord};
use intermediate_representation::IrFunction;
use serde::{Deserialize, Serialize};
use shared_types::{Confidence, FactMeta, ImageId, ProjectId, Provenance, RunId, Rva};
use std::collections::{BTreeMap, BTreeSet};

/// In-memory graph snapshot. Persistence adapters can write these records
/// transactionally without depending on the graph implementation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramGraph {
    /// Nodes keyed by stable node id.
    pub nodes: BTreeMap<String, GraphNodeRecord>,
    /// Edges keyed by `(src, kind, dst)`.
    pub edges: BTreeMap<(String, String, String), GraphEdgeRecord>,
    /// Monotonic graph generation.
    pub generation: u64,
}

/// Graph invalidation event emitted after a publication or analyst rename.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphInvalidation {
    /// New graph generation.
    pub generation: u64,
    /// Affected node ids.
    pub node_ids: Vec<String>,
    /// Reason for invalidation.
    pub reason: String,
}

/// Publish function and xref facts atomically into a new graph snapshot.
pub fn publish_analysis(
    graph: &mut ProgramGraph,
    project_id: ProjectId,
    functions: &[IrFunction],
    records: &[FunctionRecord],
    xrefs: &[XrefRecord],
    run_id: Option<RunId>,
) -> GraphInvalidation {
    let mut changed = BTreeSet::new();
    let provenance = fact_json(run_id);
    for function in functions {
        let id = function_node_id(function.entry.image, function.entry.rva);
        let new_node = GraphNodeRecord {
            id: id.clone(),
            project_id,
            kind: "Function".into(),
            image_id: Some(function.entry.image),
            ref_rva: Some(function.entry.rva),
            provenance_json: provenance.clone(),
            run_id,
            version: 1,
        };
        match graph.nodes.entry(id.clone()) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(new_node);
                changed.insert(id);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                let existing = entry.get();
                if is_analyst_owned(existing) {
                    // Analyst facts shadow every automatic source (ADR-0002):
                    // re-publication must preserve the analyst node untouched.
                    continue;
                }
                let identical = existing.kind == new_node.kind
                    && existing.image_id == new_node.image_id
                    && existing.ref_rva == new_node.ref_rva
                    && existing.run_id == new_node.run_id;
                if identical {
                    continue;
                }
                let mut updated = new_node;
                updated.version = existing.version.saturating_add(1);
                entry.insert(updated);
                changed.insert(id);
            }
        }
    }
    for record in records {
        let id = function_node_id(record.image_id, record.entry_rva);
        graph.nodes.entry(id.clone()).or_insert_with(|| GraphNodeRecord {
            id: id.clone(),
            project_id,
            kind: "Function".into(),
            image_id: Some(record.image_id),
            ref_rva: Some(record.entry_rva),
            provenance_json: provenance.clone(),
            run_id: record.run_id.or(run_id),
            version: 1,
        });
        changed.insert(id);
    }
    for xref in xrefs {
        let src = address_node_id(xref.image_id, xref.from_rva);
        let dst = xref
            .to_rva
            .map(|rva| address_node_id(xref.image_id, rva))
            .unwrap_or_else(|| format!("indirect:{}:{:#x}", xref.image_id, xref.from_rva.as_u64()));
        graph.nodes.entry(src.clone()).or_insert_with(|| address_node(
            project_id,
            xref.image_id,
            xref.from_rva,
            &provenance,
            run_id,
        ));
        graph.nodes.entry(dst.clone()).or_insert_with(|| {
            xref.to_rva.map_or_else(
                || GraphNodeRecord {
                    id: dst.clone(),
                    project_id,
                    kind: "UnresolvedTarget".into(),
                    image_id: Some(xref.image_id),
                    ref_rva: None,
                    provenance_json: provenance.clone(),
                    run_id,
                    version: 1,
                },
                |rva| address_node(project_id, xref.image_id, rva, &provenance, run_id),
            )
        });
        graph.edges.insert(
            (src.clone(), xref.kind.clone(), dst.clone()),
            GraphEdgeRecord {
                src: src.clone(),
                dst: dst.clone(),
                kind: xref.kind.clone(),
                provenance_json: serde_json::to_string(&xref.meta).unwrap_or_else(|_| "{}".into()),
                confidence: format!("{:?}", xref.meta.confidence).to_lowercase(),
                run_id: xref.meta.run_id.or(run_id),
            },
        );
        changed.insert(src);
        changed.insert(dst);
    }
    graph.generation = graph.generation.saturating_add(1);
    GraphInvalidation {
        generation: graph.generation,
        node_ids: changed.into_iter().collect(),
        reason: "analysis publication".into(),
    }
}

/// Invalidate all facts produced by a run.
pub fn invalidate_run(graph: &mut ProgramGraph, run_id: RunId) -> GraphInvalidation {
    let node_ids: BTreeSet<String> = graph
        .nodes
        .values()
        .filter(|node| node.run_id == Some(run_id))
        .map(|node| node.id.clone())
        .collect();
    graph.nodes.retain(|_, node| node.run_id != Some(run_id));
    graph.edges.retain(|_, edge| edge.run_id != Some(run_id));
    graph.generation = graph.generation.saturating_add(1);
    GraphInvalidation {
        generation: graph.generation,
        node_ids: node_ids.into_iter().collect(),
        reason: format!("invalidate analysis run {run_id}"),
    }
}

/// Stable function node id.
pub fn function_node_id(image: ImageId, rva: Rva) -> String {
    format!("function:{image}:{:#x}", rva.as_u64())
}

fn address_node_id(image: ImageId, rva: Rva) -> String {
    format!("address:{image}:{:#x}", rva.as_u64())
}

fn address_node(
    project_id: ProjectId,
    image: ImageId,
    rva: Rva,
    provenance_json: &str,
    run_id: Option<RunId>,
) -> GraphNodeRecord {
    GraphNodeRecord {
        id: address_node_id(image, rva),
        project_id,
        kind: "Address".into(),
        image_id: Some(image),
        ref_rva: Some(rva),
        provenance_json: provenance_json.into(),
        run_id,
        version: 1,
    }
}

/// Whether a node carries analyst provenance (ADR-0002 precedence).
fn is_analyst_owned(node: &GraphNodeRecord) -> bool {
    if let Ok(meta) = serde_json::from_str::<FactMeta>(&node.provenance_json) {
        return matches!(meta.provenance, Provenance::Analyst { .. });
    }
    node.provenance_json.contains("\"kind\":\"analyst\"")
        || node.provenance_json.contains("\"kind\": \"analyst\"")
}

fn fact_json(run_id: Option<RunId>) -> String {
    serde_json::to_string(&FactMeta {
        provenance: Provenance::Pass {
            name: "program-graph.publish".into(),
            version: 1,
        },
        confidence: Confidence::High,
        rationale: "deterministic graph publication".into(),
        run_id,
        created_at_ms: shared_types::now_ms(),
    })
    .unwrap_or_else(|_| "{}".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use intermediate_representation::IrFunction;
    use shared_types::{AddressSpaceId, FunctionId};

    #[test]
    fn analyst_owned_function_node_survives_republication() {
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let function = IrFunction {
            id: FunctionId::new(),
            entry: shared_types::AddrRef::new(image, space, Rva(0x1000)),
            blocks: vec![],
            params: vec![],
            returns: vec![],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        };
        let project = ProjectId::new();
        let analyst_meta = serde_json::to_string(&FactMeta {
            provenance: Provenance::Analyst {
                user: "analyst".into(),
            },
            confidence: Confidence::High,
            rationale: "manual rename".into(),
            run_id: None,
            created_at_ms: 1,
        })
        .expect("analyst meta json");
        let node_id = function_node_id(image, Rva(0x1000));
        let mut graph = ProgramGraph::default();
        graph.nodes.insert(
            node_id.clone(),
            GraphNodeRecord {
                id: node_id.clone(),
                project_id: project,
                kind: "Function".into(),
                image_id: Some(image),
                ref_rva: Some(Rva(0x1000)),
                provenance_json: analyst_meta.clone(),
                run_id: None,
                version: 3,
            },
        );

        publish_analysis(
            &mut graph,
            project,
            std::slice::from_ref(&function),
            &[],
            &[],
            Some(RunId::new()),
        );

        let preserved = graph.nodes.get(&node_id).expect("analyst node preserved");
        assert_eq!(preserved.provenance_json, analyst_meta);
        assert_eq!(preserved.version, 3);
        assert_eq!(preserved.run_id, None);
    }

    #[test]
    fn republication_with_new_run_bumps_node_version() {
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let function = IrFunction {
            id: FunctionId::new(),
            entry: shared_types::AddrRef::new(image, space, Rva(0x2000)),
            blocks: vec![],
            params: vec![],
            returns: vec![],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        };
        let project = ProjectId::new();
        let mut graph = ProgramGraph::default();
        publish_analysis(
            &mut graph,
            project,
            std::slice::from_ref(&function),
            &[],
            &[],
            Some(RunId::new()),
        );
        let node_id = function_node_id(image, Rva(0x2000));
        assert_eq!(graph.nodes[&node_id].version, 1);
        publish_analysis(
            &mut graph,
            project,
            std::slice::from_ref(&function),
            &[],
            &[],
            Some(RunId::new()),
        );
        assert_eq!(graph.nodes[&node_id].version, 2);
    }

    #[test]
    fn publication_is_idempotent_and_invalidation_is_scoped() {
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let function = IrFunction {
            id: FunctionId::new(),
            entry: shared_types::AddrRef::new(image, space, Rva(0x1000)),
            blocks: vec![],
            params: vec![],
            returns: vec![],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        };
        let mut graph = ProgramGraph::default();
        let project = ProjectId::new();
        let run = RunId::new();
        let first = publish_analysis(&mut graph, project, &[function.clone()], &[], &[], Some(run));
        let count = graph.nodes.len();
        let second = publish_analysis(&mut graph, project, &[function], &[], &[], Some(run));
        assert_eq!(graph.nodes.len(), count);
        assert!(second.generation > first.generation);
        assert!(!invalidate_run(&mut graph, run).node_ids.is_empty());
        assert!(graph.nodes.is_empty());
    }
}
