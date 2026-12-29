//! Def-use, reaching-definition, and SSA-view analysis (PHASE-04.04).
//!
//! The base IR remains non-SSA. This crate produces immutable analysis views
//! and never mutates persisted IR, which makes invalidation/re-run behaviour
//! straightforward and preserves source-address fidelity.

use analysis_controlflow::ControlFlowGraph;
use intermediate_representation::{BlockId, IrFunction, IrOp, Value, VarNode};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Stable identifier for one definition in a function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub struct DefinitionId(pub u32);

/// One variable definition site.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Definition {
    /// Stable id.
    pub id: DefinitionId,
    /// Defining block.
    pub block: BlockId,
    /// Operation index in that block.
    pub op_index: usize,
    /// Defined storage slot.
    pub var: VarNode,
}

/// One variable use site.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UseSite {
    /// Block containing the use.
    pub block: BlockId,
    /// Operation index containing the use.
    pub op_index: usize,
    /// Canonical variable grouping key.
    pub var_key: String,
}

/// A use plus the definitions that may reach it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReachingUse {
    /// Use site.
    pub use_site: UseSite,
    /// May-reach definition ids, sorted.
    pub reaching_defs: Vec<DefinitionId>,
}

/// Complete intraprocedural def-use result.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DataflowResult {
    /// Definitions in source order.
    pub definitions: Vec<Definition>,
    /// Uses and their reaching definitions.
    pub uses: Vec<ReachingUse>,
    /// Variables touched by the function.
    pub variables: Vec<String>,
}

/// Compute defs and conservative reaching definitions.
pub fn analyze(function: &IrFunction, cfg: &ControlFlowGraph) -> DataflowResult {
    let mut definitions = Vec::new();
    let mut defs_by_block: HashMap<BlockId, Vec<DefinitionId>> = HashMap::new();
    let mut variables = BTreeSet::new();
    for block in &function.blocks {
        for (op_index, op) in block.instrs.iter().enumerate() {
            for var in defined_vars(op) {
                variables.insert(var.key());
                let id = DefinitionId(definitions.len() as u32);
                definitions.push(Definition {
                    id,
                    block: block.id,
                    op_index,
                    var,
                });
                defs_by_block.entry(block.id).or_default().push(id);
            }
            for var in used_vars(op) {
                variables.insert(var.key());
            }
        }
    }
    let gen: HashMap<BlockId, HashSet<DefinitionId>> = function
        .blocks
        .iter()
        .map(|block| {
            (
                block.id,
                defs_by_block
                    .get(&block.id)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect(),
            )
        })
        .collect();
    let kill: HashMap<BlockId, HashSet<DefinitionId>> = function
        .blocks
        .iter()
        .map(|block| {
            let keys: HashSet<String> = defs_by_block
                .get(&block.id)
                .into_iter()
                .flatten()
                .filter_map(|id| definitions.get(id.0 as usize))
                .map(|d| d.var.key())
                .collect();
            let killed = definitions
                .iter()
                .filter(|d| keys.contains(&d.var.key()))
                .map(|d| d.id)
                .collect();
            (block.id, killed)
        })
        .collect();
    let mut in_sets: HashMap<BlockId, HashSet<DefinitionId>> =
        function.blocks.iter().map(|b| (b.id, HashSet::new())).collect();
    let mut out_sets = in_sets.clone();
    let mut changed = true;
    while changed {
        changed = false;
        for block in &cfg.blocks {
            let incoming: HashSet<DefinitionId> = block
                .pred
                .iter()
                .flat_map(|p| out_sets.get(p).into_iter().flatten().copied())
                .collect();
            let mut out = incoming.clone();
            if let Some(killed) = kill.get(&block.id) {
                out.retain(|id| !killed.contains(id));
            }
            if let Some(generated) = gen.get(&block.id) {
                out.extend(generated);
            }
            if in_sets.get(&block.id) != Some(&incoming) {
                in_sets.insert(block.id, incoming);
                changed = true;
            }
            if out_sets.get(&block.id) != Some(&out) {
                out_sets.insert(block.id, out);
                changed = true;
            }
        }
    }

    let mut uses = Vec::new();
    for block in &function.blocks {
        let mut reaching = in_sets.get(&block.id).cloned().unwrap_or_default();
        for (op_index, op) in block.instrs.iter().enumerate() {
            for var in used_vars(op) {
                let key = var.key();
                let mut ids: Vec<DefinitionId> = reaching
                    .iter()
                    .filter(|id| {
                        definitions
                            .get(id.0 as usize)
                            .is_some_and(|d| d.var.key() == key)
                    })
                    .copied()
                    .collect();
                ids.sort();
                uses.push(ReachingUse {
                    use_site: UseSite {
                        block: block.id,
                        op_index,
                        var_key: key,
                    },
                    reaching_defs: ids,
                });
            }
            if let Some(ids) = defs_by_block.get(&block.id) {
                for id in ids.iter().filter(|id| {
                    definitions
                        .get(id.0 as usize)
                        .is_some_and(|d| d.op_index == op_index)
                }) {
                    let key = definitions[id.0 as usize].var.key();
                    reaching.retain(|old| {
                        definitions
                            .get(old.0 as usize)
                            .is_none_or(|d| d.var.key() != key)
                    });
                    reaching.insert(*id);
                }
            }
        }
    }
    uses.sort_by_key(|u| (u.use_site.block, u.use_site.op_index, u.use_site.var_key.clone()));
    DataflowResult {
        definitions,
        uses,
        variables: variables.into_iter().collect(),
    }
}

/// SSA-view block. `Phi` operations are inserted at merge points while
/// original operations remain available in source order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SsaBlock {
    /// Block id.
    pub id: BlockId,
    /// SSA view operations.
    pub ops: Vec<IrOp>,
}

/// Derived SSA view and the source-to-SSA definition map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SsaFunction {
    /// SSA blocks in CFG order.
    pub blocks: Vec<SsaBlock>,
    /// Source variable key → generated version slots.
    pub versions: BTreeMap<String, Vec<VarNode>>,
}

/// Construct a conservative, deterministic SSA view.
pub fn construct_ssa(function: &IrFunction, cfg: &ControlFlowGraph) -> SsaFunction {
    let dataflow = analyze(function, cfg);
    let mut defs_by_key: BTreeMap<String, Vec<VarNode>> = BTreeMap::new();
    for definition in &dataflow.definitions {
        defs_by_key
            .entry(definition.var.key())
            .or_default()
            .push(VarNode::Unique {
                id: u64::from(definition.id.0),
                width: definition.var.width(),
            });
    }
    let mut blocks = Vec::new();
    for source in &function.blocks {
        let mut ops = Vec::new();
        let predecessor_count = cfg
            .blocks
            .iter()
            .find(|block| block.id == source.id)
            .map_or(0, |block| block.pred.len());
        if predecessor_count > 1 {
            let mut incoming: BTreeMap<String, Vec<(BlockId, Value)>> = BTreeMap::new();
            for use_site in &dataflow.uses {
                if use_site.use_site.block == source.id {
                    for definition_id in &use_site.reaching_defs {
                        if let Some(definition) = dataflow.definitions.get(definition_id.0 as usize) {
                            incoming
                                .entry(definition.var.key())
                                .or_default()
                                .push((definition.block, Value::var(definition.var.clone())));
                        }
                    }
                }
            }
            for (key, mut ins) in incoming {
                ins.sort_by_key(|(block, _)| *block);
                ins.dedup_by_key(|(block, _)| *block);
                if ins.len() > 1 {
                    if let Some(dst) = defs_by_key.get(&key).and_then(|v| v.last()).cloned() {
                        ops.push(IrOp::Phi { dst, ins });
                    }
                }
            }
        }
        ops.extend(source.instrs.clone());
        blocks.push(SsaBlock { id: source.id, ops });
    }
    SsaFunction {
        blocks,
        versions: defs_by_key,
    }
}

fn defined_vars(op: &IrOp) -> Vec<VarNode> {
    match op {
        IrOp::Copy { dst, .. } | IrOp::Load { dst, .. } | IrOp::Phi { dst, .. } => vec![dst.clone()],
        IrOp::Call { rets, .. } => rets.clone(),
        _ => Vec::new(),
    }
}

fn used_vars(op: &IrOp) -> Vec<VarNode> {
    let mut out = Vec::new();
    match op {
        IrOp::Copy { src, .. } | IrOp::Load { src, .. } => collect_value_vars(src, &mut out),
        IrOp::Store { dst, src } => {
            collect_value_vars(dst, &mut out);
            collect_value_vars(src, &mut out);
        }
        IrOp::Call { target, args, .. } => {
            if let intermediate_representation::CallTarget::Indirect(value) = target {
                collect_value_vars(value, &mut out);
            }
            for arg in args {
                collect_value_vars(arg, &mut out);
            }
        }
        IrOp::Branch { cond, .. } => {
            if let Some(value) = cond {
                collect_value_vars(value, &mut out);
            }
        }
        IrOp::Return { values } => {
            for value in values {
                collect_value_vars(value, &mut out);
            }
        }
        IrOp::Phi { ins, .. } => {
            for (_, value) in ins {
                collect_value_vars(value, &mut out);
            }
        }
        IrOp::SideEffect { .. } => {}
    }
    out
}

fn collect_value_vars(value: &Value, out: &mut Vec<VarNode>) {
    match value {
        Value::Var(var) => {
            if !matches!(var, VarNode::Const { .. }) {
                out.push(var.clone());
            }
        }
        Value::BinOp { lhs, rhs, .. } => {
            collect_value_vars(lhs, out);
            collect_value_vars(rhs, out);
        }
        Value::UnaryOp { value, .. } | Value::Cast { from: value, .. } => {
            collect_value_vars(value, out)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use analysis_controlflow::ControlFlowGraph;
    use intermediate_representation::{BinOp, IrBlock, IrFunction, IrOp, Value};
    use shared_types::{AddressSpaceId, Confidence, FunctionId, ImageId, Rva};

    fn function() -> IrFunction {
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let reg = VarNode::Reg { reg: "rax".into(), off: 0, width: 64 };
        IrFunction {
            id: FunctionId::new(),
            entry: shared_types::AddrRef::new(image, space, Rva(0x1000)),
            blocks: vec![
                IrBlock { id: BlockId(0), start_rva: Rva(0x1000), instrs: vec![IrOp::Copy { dst: reg.clone(), src: Value::const_u(1, 64) }], succ: vec![BlockId(1), BlockId(2)], pred: vec![] },
                IrBlock { id: BlockId(1), start_rva: Rva(0x1004), instrs: vec![IrOp::Copy { dst: reg.clone(), src: Value::BinOp { op: BinOp::Add, lhs: Box::new(Value::var(reg.clone())), rhs: Box::new(Value::const_u(1, 64)) } }], succ: vec![BlockId(2)], pred: vec![] },
                IrBlock { id: BlockId(2), start_rva: Rva(0x1008), instrs: vec![IrOp::Return { values: vec![Value::var(reg)] }], succ: vec![], pred: vec![] },
            ],
            params: vec![],
            returns: vec![],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        }
    }

    #[test]
    fn reaching_defs_and_phi_are_explicit() {
        let f = function();
        let cfg = ControlFlowGraph::from_function(&f);
        let result = analyze(&f, &cfg);
        assert!(result.definitions.len() >= 2);
        let ssa = construct_ssa(&f, &cfg);
        assert!(ssa.blocks[2].ops.iter().any(|op| matches!(op, IrOp::Phi { .. })));
    }
}
