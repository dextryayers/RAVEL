//! Deterministic control-flow analysis over RAVEL IR (PHASE-04.03).
//!
//! The implementation deliberately keeps graph state in compact sorted
//! vectors/sets. This makes persisted results stable across runs and avoids
//! exposing a graph-library type at the application boundary.

use intermediate_representation::{BlockId, CallTarget, IrFunction, IrOp};
use serde::{Deserialize, Serialize};
use shared_types::AddrRef;
use std::collections::{BTreeSet, HashMap, HashSet};

/// One CFG block and its directed edges.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CfgBlock {
    /// Block id in the source IR.
    pub id: BlockId,
    /// Successors in execution order.
    pub succ: Vec<BlockId>,
    /// Predecessors in ascending id order.
    pub pred: Vec<BlockId>,
}

/// A natural loop discovered from a dominator back-edge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NaturalLoop {
    /// Header block.
    pub header: BlockId,
    /// Latch block that jumps back to the header.
    pub latch: BlockId,
    /// Blocks belonging to the natural loop, sorted.
    pub body: Vec<BlockId>,
}

/// CFG with fixed-point dominator and loop facts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlFlowGraph {
    /// Blocks sorted by id.
    pub blocks: Vec<CfgBlock>,
    /// Entry block, when the function has blocks.
    pub entry: Option<BlockId>,
    /// Dominators for each reachable block.
    pub dominators: HashMap<BlockId, Vec<BlockId>>,
    /// Natural loops found from back-edges.
    pub loops: Vec<NaturalLoop>,
}

impl ControlFlowGraph {
    /// Build CFG facts from an IR function.
    pub fn from_function(function: &IrFunction) -> Self {
        let mut blocks: Vec<CfgBlock> = function
            .blocks
            .iter()
            .map(|b| CfgBlock {
                id: b.id,
                succ: b.succ.clone(),
                pred: Vec::new(),
            })
            .collect();
        blocks.sort_by_key(|b| b.id);
        let mut index = HashMap::new();
        for (i, block) in blocks.iter().enumerate() {
            index.insert(block.id, i);
        }
        let edges: Vec<(BlockId, BlockId)> = blocks
            .iter()
            .flat_map(|b| b.succ.iter().map(move |s| (b.id, *s)))
            .collect();
        for (src, dst) in edges {
            if let Some(block) = index.get(&dst).and_then(|i| blocks.get_mut(*i)) {
                if !block.pred.contains(&src) {
                    block.pred.push(src);
                    block.pred.sort();
                }
            }
        }
        let entry = function
            .blocks
            .iter()
            .find(|b| b.start_rva == function.entry.rva)
            .map(|b| b.id)
            .or_else(|| function.blocks.iter().min_by_key(|b| b.id).map(|b| b.id));
        let dominators = compute_dominators(&blocks, entry);
        let loops = find_loops(&blocks, &dominators);
        Self {
            blocks,
            entry,
            dominators,
            loops,
        }
    }

    /// Return whether `dominator` dominates `node`.
    pub fn dominates(&self, dominator: BlockId, node: BlockId) -> bool {
        self.dominators
            .get(&node)
            .is_some_and(|set| set.contains(&dominator))
    }

    /// Strongly connected groups of blocks (each group sorted by block
    /// id; groups ordered by their smallest member). Computed by the
    /// native Kosaraju kernel with a Rust fallback for oversized inputs.
    pub fn scc_groups(&self) -> Vec<Vec<BlockId>> {
        let index: HashMap<BlockId, usize> = self
            .blocks
            .iter()
            .enumerate()
            .map(|(i, block)| (block.id, i))
            .collect();
        let mut edges: Vec<(u32, u32)> = Vec::new();
        for block in &self.blocks {
            if let Some(&from) = index.get(&block.id) {
                for succ in &block.succ {
                    if let Some(&to) = index.get(succ) {
                        edges.push((from as u32, to as u32));
                    }
                }
            }
        }
        if let Ok((comp, _count)) =
            native_probe::probe_scc(&edges, self.blocks.len() as u32)
        {
            let mut groups: Vec<Vec<BlockId>> = Vec::new();
            let mut positions: HashMap<u32, usize> = HashMap::new();
            for (i, block) in self.blocks.iter().enumerate() {
                let id = comp.get(i).copied().unwrap_or(u32::MAX);
                let pos = *positions.entry(id).or_insert_with(|| {
                    groups.push(Vec::new());
                    groups.len() - 1
                });
                groups[pos].push(block.id);
            }
            groups.sort_by_key(|group| group.first().copied().unwrap_or(BlockId(0)));
            return groups;
        }
        scc_groups_rust(&self.blocks)
    }
}

fn scc_groups_rust(blocks: &[CfgBlock]) -> Vec<Vec<BlockId>> {
    let index: HashMap<BlockId, usize> = blocks
        .iter()
        .enumerate()
        .map(|(i, block)| (block.id, i))
        .collect();
    let n = blocks.len();
    let succ_of = |i: usize| -> Vec<usize> {
        blocks[i]
            .succ
            .iter()
            .filter_map(|s| index.get(s).copied())
            .collect()
    };
    let mut visited = vec![false; n];
    let mut order: Vec<usize> = Vec::with_capacity(n);
    for start in 0..n {
        if visited[start] {
            continue;
        }
        let mut stack: Vec<(usize, bool)> = vec![(start, false)];
        while let Some((node, exiting)) = stack.pop() {
            if exiting {
                order.push(node);
                continue;
            }
            if visited[node] {
                continue;
            }
            visited[node] = true;
            stack.push((node, true));
            for succ in succ_of(node) {
                stack.push((succ, false));
            }
        }
    }
    let mut rev: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (i, block) in blocks.iter().enumerate() {
        for succ in succ_of(i) {
            rev[succ].push(i);
        }
        let _ = block;
    }
    let mut comp = vec![usize::MAX; n];
    let mut groups: Vec<Vec<BlockId>> = Vec::new();
    for &root in order.iter().rev() {
        if comp[root] != usize::MAX {
            continue;
        }
        let id = groups.len();
        let mut members = Vec::new();
        let mut stack = vec![root];
        comp[root] = id;
        while let Some(node) = stack.pop() {
            members.push(blocks[node].id);
            for pred in &rev[node] {
                if comp[*pred] == usize::MAX {
                    comp[*pred] = id;
                    stack.push(*pred);
                }
            }
        }
        members.sort();
        groups.push(members);
    }
    groups.sort_by_key(|group| group.first().copied().unwrap_or(BlockId(0)));
    groups
}

fn compute_dominators(
    blocks: &[CfgBlock],
    entry: Option<BlockId>,
) -> HashMap<BlockId, Vec<BlockId>> {
    if let Some(entry_id) = entry {
        let index: HashMap<BlockId, usize> = blocks
            .iter()
            .enumerate()
            .map(|(i, block)| (block.id, i))
            .collect();
        if let Some(&entry_index) = index.get(&entry_id) {
            let mut edges: Vec<(u32, u32)> = Vec::new();
            for block in blocks {
                if let Some(&from) = index.get(&block.id) {
                    for succ in &block.succ {
                        if let Some(&to) = index.get(succ) {
                            edges.push((from as u32, to as u32));
                        }
                    }
                }
            }
            if let Ok(sets) =
                native_probe::probe_dominators(&edges, blocks.len() as u32, entry_index as u32)
            {
                let mut out: HashMap<BlockId, Vec<BlockId>> = HashMap::new();
                for (i, set) in sets.iter().enumerate() {
                    if set.is_empty() {
                        continue;
                    }
                    if let Some(block) = blocks.get(i) {
                        let ids: Vec<BlockId> = set
                            .iter()
                            .filter_map(|&idx| blocks.get(idx as usize))
                            .map(|b| b.id)
                            .collect();
                        out.insert(block.id, ids);
                    }
                }
                return out;
            }
        }
    }
    compute_dominators_rust(blocks, entry)
}

fn compute_dominators_rust(
    blocks: &[CfgBlock],
    entry: Option<BlockId>,
) -> HashMap<BlockId, Vec<BlockId>> {
    let all: BTreeSet<BlockId> = blocks.iter().map(|b| b.id).collect();
    let Some(entry) = entry else {
        return HashMap::new();
    };
    // Reachable set first: unreachable blocks have no defined dominators and
    // must not leak into the map (or spawn spurious loops via find_loops).
    let succ_of: HashMap<BlockId, &Vec<BlockId>> =
        blocks.iter().map(|b| (b.id, &b.succ)).collect();
    let mut reachable: BTreeSet<BlockId> = BTreeSet::new();
    let mut stack = vec![entry];
    while let Some(id) = stack.pop() {
        if reachable.insert(id) {
            if let Some(succ) = succ_of.get(&id) {
                stack.extend(succ.iter().copied());
            }
        }
    }
    let mut dom: HashMap<BlockId, BTreeSet<BlockId>> = reachable
        .iter()
        .map(|id| {
            (
                *id,
                if *id == entry {
                    BTreeSet::from([entry])
                } else {
                    all.clone()
                },
            )
        })
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        for block in blocks
            .iter()
            .filter(|b| b.id != entry && reachable.contains(&b.id))
        {
            let predecessor_sets: Vec<BTreeSet<BlockId>> = block
                .pred
                .iter()
                .filter_map(|p| dom.get(p).cloned())
                .collect();
            let mut next = if let Some(first) = predecessor_sets.first() {
                predecessor_sets
                    .iter()
                    .skip(1)
                    .fold(first.clone(), |acc, set| {
                        acc.intersection(set).copied().collect()
                    })
            } else {
                BTreeSet::new()
            };
            next.insert(block.id);
            if dom.get(&block.id) != Some(&next) {
                dom.insert(block.id, next);
                changed = true;
            }
        }
    }
    dom.into_iter().map(|(id, set)| (id, set.into_iter().collect())).collect()
}

fn find_loops_native(
    blocks: &[CfgBlock],
    dominators: &HashMap<BlockId, Vec<BlockId>>,
) -> Option<Vec<NaturalLoop>> {
    let index: HashMap<BlockId, usize> = blocks
        .iter()
        .enumerate()
        .map(|(i, block)| (block.id, i))
        .collect();
    // The entry is the unique block whose dominator set is itself alone.
    let mut entry_idx: Option<usize> = None;
    for (i, block) in blocks.iter().enumerate() {
        if dominators.get(&block.id) == Some(&vec![block.id]) {
            if entry_idx.is_some() {
                return None;
            }
            entry_idx = Some(i);
        }
    }
    let entry_idx = entry_idx?;
    let mut edges: Vec<(u32, u32)> = Vec::new();
    for block in blocks {
        let from = index.get(&block.id)?;
        for succ in &block.succ {
            if let Some(to) = index.get(succ) {
                edges.push((*from as u32, *to as u32));
            }
        }
    }
    let pairs = native_probe::probe_natural_loops(&edges, blocks.len() as u32, entry_idx as u32)
        .ok()?;
    // Group the kernel's (header, node) pairs (merged per header, sorted).
    let mut grouped: Vec<(usize, Vec<BlockId>)> = Vec::new();
    for (header, node) in pairs {
        let node_id = blocks.get(node as usize)?.id;
        match grouped.last_mut() {
            Some((existing, body)) if *existing == header as usize => body.push(node_id),
            _ => grouped.push((header as usize, vec![node_id])),
        }
    }
    let mut loops = Vec::new();
    for (header_idx, body) in grouped {
        let header = blocks[header_idx].id;
        let in_body: BTreeSet<BlockId> = body.iter().copied().collect();
        // One loop per latch (a block in the body with an edge to header),
        // preserving the historical per-back-edge shape of this API.
        for block in blocks {
            if in_body.contains(&block.id) && block.succ.contains(&header) {
                loops.push(NaturalLoop {
                    header,
                    latch: block.id,
                    body: body.clone(),
                });
            }
        }
    }
    loops.sort_by_key(|l| (l.header, l.latch));
    loops.dedup();
    Some(loops)
}

fn find_loops(blocks: &[CfgBlock], dominators: &HashMap<BlockId, Vec<BlockId>>) -> Vec<NaturalLoop> {
    if let Some(loops) = find_loops_native(blocks, dominators) {
        return loops;
    }
    let by_id: HashMap<BlockId, &CfgBlock> = blocks.iter().map(|b| (b.id, b)).collect();
    let mut loops = Vec::new();
    for latch in blocks {
        for header in &latch.succ {
            if !dominators
                .get(&latch.id)
                .is_some_and(|set| set.contains(header))
            {
                continue;
            }
            let mut body = BTreeSet::from([*header, latch.id]);
            let mut work = vec![latch.id];
            while let Some(node) = work.pop() {
                if let Some(block) = by_id.get(&node) {
                    for pred in &block.pred {
                        let inside = dominators
                            .get(pred)
                            .is_some_and(|set| set.contains(header));
                        if inside && body.insert(*pred) && *pred != *header {
                            work.push(*pred);
                        }
                    }
                }
            }
            loops.push(NaturalLoop {
                header: *header,
                latch: latch.id,
                body: body.into_iter().collect(),
            });
        }
    }
    loops.sort_by_key(|l| (l.header, l.latch));
    loops.dedup();
    loops
}

/// A resolved call-graph edge.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallEdge {
    /// Caller function id.
    pub caller: shared_types::FunctionId,
    /// Direct in-image callee address.
    pub callee: AddrRef,
    /// Source block containing the call.
    pub block: BlockId,
}

/// A call graph built from direct IR calls. Indirect calls are not invented.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallGraph {
    /// Direct call edges.
    pub edges: Vec<CallEdge>,
    /// Functions with at least one indirect call.
    pub indirect_callers: Vec<shared_types::FunctionId>,
}

/// Build direct and honest-indirect call facts for a function set.
pub fn build_call_graph(functions: &[IrFunction]) -> CallGraph {
    let mut graph = CallGraph::default();
    for function in functions {
        let mut has_indirect = false;
        for block in &function.blocks {
            for op in &block.instrs {
                let IrOp::Call { target, .. } = op else {
                    continue;
                };
                match target {
                    CallTarget::Direct(callee) => graph.edges.push(CallEdge {
                        caller: function.id,
                        callee: *callee,
                        block: block.id,
                    }),
                    CallTarget::Indirect(_) => has_indirect = true,
                    CallTarget::Import { .. } => {}
                }
            }
        }
        if has_indirect {
            graph.indirect_callers.push(function.id);
        }
    }
    graph.edges.sort_by_key(|e| (e.caller, e.callee.rva, e.block));
    graph.edges.dedup();
    graph.indirect_callers.sort();
    graph.indirect_callers.dedup();
    graph
}

/// Conservative reachability from the CFG entry.
pub fn reachable_blocks(cfg: &ControlFlowGraph) -> HashSet<BlockId> {
    let Some(entry) = cfg.entry else {
        return HashSet::new();
    };
    let mut seen = HashSet::new();
    let mut stack = vec![entry];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        if let Some(block) = cfg.blocks.iter().find(|b| b.id == id) {
            stack.extend(block.succ.iter().copied());
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use intermediate_representation::{IrBlock, IrFunction, IrOp};
    use shared_types::{AddressSpaceId, FunctionId, ImageId, Rva};

    fn addr(rva: u64) -> AddrRef {
        AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(rva))
    }

    fn sample() -> IrFunction {
        IrFunction {
            id: FunctionId::new(),
            entry: addr(0x1000),
            blocks: vec![
                IrBlock { id: BlockId(0), start_rva: Rva(0x1000), instrs: vec![], succ: vec![BlockId(1), BlockId(2)], pred: vec![] },
                IrBlock { id: BlockId(1), start_rva: Rva(0x1004), instrs: vec![], succ: vec![BlockId(1), BlockId(2)], pred: vec![] },
                IrBlock { id: BlockId(2), start_rva: Rva(0x1008), instrs: vec![IrOp::Return { values: vec![] }], succ: vec![], pred: vec![] },
            ],
            params: vec![],
            returns: vec![],
            var_confidence: shared_types::Confidence::Medium,
            diagnostics: vec![],
        }
    }

    #[test]
    fn unreachable_blocks_have_no_dominators_or_loops() {
        let mut function = sample();
        function.blocks = vec![
            IrBlock { id: BlockId(0), start_rva: Rva(0x1000), instrs: vec![], succ: vec![BlockId(1)], pred: vec![] },
            IrBlock { id: BlockId(1), start_rva: Rva(0x1004), instrs: vec![], succ: vec![BlockId(0)], pred: vec![] },
            // Unreachable self-loop: must not acquire dominator or loop facts.
            IrBlock { id: BlockId(2), start_rva: Rva(0x1008), instrs: vec![], succ: vec![BlockId(2)], pred: vec![] },
        ];
        let cfg = ControlFlowGraph::from_function(&function);
        assert!(!cfg.dominators.contains_key(&BlockId(2)), "unreachable block leaked into dominators: {:?}", cfg.dominators.keys().collect::<Vec<_>>());
        assert_eq!(cfg.loops.len(), 1, "loops: {:?}", cfg.loops);
        assert_eq!(cfg.loops[0].header, BlockId(0));
        assert_eq!(cfg.loops[0].body, vec![BlockId(0), BlockId(1)]);
        assert_eq!(reachable_blocks(&cfg), HashSet::from([BlockId(0), BlockId(1)]));
    }

    #[test]
    fn entry_is_the_block_at_the_function_entry_rva() {
        let mut function = sample();
        function.entry = addr(0x1000);
        function.blocks = vec![
            IrBlock { id: BlockId(0), start_rva: Rva(0x2000), instrs: vec![], succ: vec![], pred: vec![] },
            IrBlock { id: BlockId(1), start_rva: Rva(0x1000), instrs: vec![], succ: vec![BlockId(0)], pred: vec![] },
        ];
        let cfg = ControlFlowGraph::from_function(&function);
        assert_eq!(cfg.entry, Some(BlockId(1)));
        assert!(cfg.dominates(BlockId(1), BlockId(0)));
    }

    #[test]
    fn scc_groups_match_cycles() {
        // sample(): block 1 self-loops; all SCCs are singletons.
        let cfg = ControlFlowGraph::from_function(&sample());
        assert_eq!(
            cfg.scc_groups(),
            vec![
                vec![BlockId(0)],
                vec![BlockId(1)],
                vec![BlockId(2)]
            ]
        );
        // Two-node mutual cycle plus a tail.
        let mut function = sample();
        function.blocks = vec![
            IrBlock { id: BlockId(0), start_rva: Rva(0x1000), instrs: vec![], succ: vec![BlockId(1)], pred: vec![] },
            IrBlock { id: BlockId(1), start_rva: Rva(0x1004), instrs: vec![], succ: vec![BlockId(0), BlockId(2)], pred: vec![] },
            IrBlock { id: BlockId(2), start_rva: Rva(0x1008), instrs: vec![], succ: vec![], pred: vec![] },
        ];
        let cfg = ControlFlowGraph::from_function(&function);
        assert_eq!(
            cfg.scc_groups(),
            vec![vec![BlockId(0), BlockId(1)], vec![BlockId(2)]]
        );
        // Rust fallback produces the same grouping on the sample graph.
        assert_eq!(
            scc_groups_rust(&cfg.blocks),
            vec![vec![BlockId(0), BlockId(1)], vec![BlockId(2)]]
        );
    }

    #[test]
    fn dominators_and_natural_loop_are_stable() {
        let cfg = ControlFlowGraph::from_function(&sample());
        assert_eq!(cfg.dominators[&BlockId(0)], vec![BlockId(0)]);
        assert_eq!(cfg.dominators[&BlockId(1)], vec![BlockId(0), BlockId(1)]);
        assert_eq!(cfg.loops[0].body, vec![BlockId(1)]);
        assert!(cfg.dominates(BlockId(0), BlockId(2)));
    }
}
