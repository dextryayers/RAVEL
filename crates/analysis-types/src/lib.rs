//! Symbol, variable, and conservative type analysis (PHASE-04.05.001–003).

use app_domain::VarRecord;
use intermediate_representation::{IrFunction, IrOp, VarNode};
use serde::{Deserialize, Serialize};
use shared_types::{FactMeta, Provenance};
use std::collections::BTreeMap;

/// Scalar/pointer type hypothesis.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TypeHypothesis {
    /// Unsigned integer of the given width.
    Uint {
        /// Width in bits.
        width: u32,
    },
    /// Signed integer of the given width.
    Sint {
        /// Width in bits.
        width: u32,
    },
    /// Pointer-sized address.
    Pointer {
        /// Width in bits.
        width: u32,
    },
    /// Unknown storage.
    Unknown {
        /// Width in bits.
        width: u32,
    },
}

/// One type fact with provenance.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeFact {
    /// Variable grouping key.
    pub var_key: String,
    /// Inferred type.
    pub hypothesis: TypeHypothesis,
    /// Evidence rationale.
    pub rationale: String,
    /// Fact metadata.
    pub meta: FactMeta,
}

/// Function signature hypothesis from ABI slots and return operations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureHypothesis {
    /// Ordered argument types.
    pub args: Vec<TypeHypothesis>,
    /// Return type, when a return value is visible.
    pub ret: Option<TypeHypothesis>,
    /// Confidence label.
    pub confidence: shared_types::Confidence,
}

/// Infer types for all storage slots touched by the function.
pub fn infer_types(function: &IrFunction, pointer_width: u32, run_id: Option<shared_types::RunId>) -> Vec<TypeFact> {
    let mut widths: BTreeMap<String, u32> = BTreeMap::new();
    for block in &function.blocks {
        for op in &block.instrs {
            for var in defined_vars(op).into_iter().chain(used_vars(op)) {
                widths
                    .entry(var.key())
                    .and_modify(|width| *width = (*width).max(var.width()))
                    .or_insert(var.width());
            }
        }
    }
    widths
        .into_iter()
        .map(|(var_key, width)| {
            let hypothesis = if var_key.starts_with("global:") || var_key.starts_with("mem") {
                TypeHypothesis::Pointer { width: pointer_width }
            } else if width == pointer_width {
                TypeHypothesis::Uint { width }
            } else {
                TypeHypothesis::Unknown { width }
            };
            TypeFact {
                var_key,
                hypothesis,
                rationale: "width and storage-class inference; no unsound pointer claim".into(),
                meta: pass_meta(run_id),
            }
        })
        .collect()
}

/// Infer a signature hypothesis from the IR's ABI slots.
pub fn infer_signature(function: &IrFunction, pointer_width: u32) -> SignatureHypothesis {
    let args = function
        .params
        .iter()
        .map(|var| TypeHypothesis::Uint { width: var.width().min(pointer_width) })
        .collect();
    let ret = if function.returns.is_empty() {
        None
    } else {
        Some(TypeHypothesis::Uint {
            width: function.returns[0].width().min(pointer_width),
        })
    };
    SignatureHypothesis {
        args,
        ret,
        confidence: function.var_confidence,
    }
}

/// Recover stack/global/register variable records without inventing names.
pub fn recover_variables(
    function: &IrFunction,
    run_id: Option<shared_types::RunId>,
) -> Vec<VarRecord> {
    let mut out: BTreeMap<String, VarRecord> = BTreeMap::new();
    for block in &function.blocks {
        for op in &block.instrs {
            for var in defined_vars(op).into_iter().chain(used_vars(op)) {
                let (kind, offset) = match &var {
                    VarNode::Stack { off, .. } => ("stack", i64::from(*off)),
                    VarNode::Global { .. } => ("global", 0),
                    VarNode::Reg { .. } => ("register", 0),
                    _ => continue,
                };
                let key = var.key();
                let entry = out.entry(key).or_insert_with(|| VarRecord {
                    function_id: function.id,
                    kind: kind.into(),
                    name: None,
                    type_json: None,
                    offset,
                    width: var.width(),
                    provenance_json: String::new(),
                    confidence: "medium".into(),
                });
                entry.width = entry.width.max(var.width());
            }
        }
    }
    let provenance = serde_json::json!({
        "kind": "pass",
        "name": "analysis-types.variables",
        "version": 1,
        "run_id": run_id.map(|id| id.to_string()),
    })
    .to_string();
    for variable in out.values_mut() {
        variable.provenance_json = provenance.clone();
    }
    out.into_values().collect()
}

/// Best-effort, non-panicking demangling for common Itanium names.
pub fn demangle_symbol(name: &str) -> Option<String> {
    let encoded = name.strip_prefix("_Z")?;
    let mut rest = encoded;
    let mut parts = Vec::new();
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            break;
        }
        if digits >= rest.len() {
            return None;
        }
        let len: usize = rest[..digits].parse().ok()?;
        rest = &rest[digits..];
        if rest.len() < len {
            return None;
        }
        parts.push(rest[..len].to_string());
        rest = &rest[len..];
    }
    (!parts.is_empty()).then(|| parts.join("::"))
}

fn pass_meta(run_id: Option<shared_types::RunId>) -> FactMeta {
    FactMeta {
        provenance: Provenance::Pass {
            name: "analysis-types".into(),
            version: 1,
        },
        confidence: shared_types::Confidence::Medium,
        rationale: "conservative storage-width analysis".into(),
        run_id,
        created_at_ms: shared_types::now_ms(),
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
    let mut vars = Vec::new();
    match op {
        IrOp::Copy { src, .. } | IrOp::Load { src, .. } => collect(src, &mut vars),
        IrOp::Store { dst, src } => {
            collect(dst, &mut vars);
            collect(src, &mut vars);
        }
        IrOp::Call { args, .. } => args.iter().for_each(|v| collect(v, &mut vars)),
        IrOp::Branch { cond, .. } => cond.iter().for_each(|v| collect(v, &mut vars)),
        IrOp::Return { values } => values.iter().for_each(|v| collect(v, &mut vars)),
        IrOp::Phi { ins, .. } => ins.iter().for_each(|(_, v)| collect(v, &mut vars)),
        IrOp::SideEffect { .. } => {}
    }
    vars
}

fn collect(value: &intermediate_representation::Value, vars: &mut Vec<VarNode>) {
    match value {
        intermediate_representation::Value::Var(var) => {
            if !matches!(var, VarNode::Const { .. }) {
                vars.push(var.clone());
            }
        }
        intermediate_representation::Value::BinOp { lhs, rhs, .. } => {
            collect(lhs, vars);
            collect(rhs, vars);
        }
        intermediate_representation::Value::UnaryOp { value, .. }
        | intermediate_representation::Value::Cast { from: value, .. } => collect(value, vars),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use intermediate_representation::{IrBlock, IrFunction, IrOp, Value};
    use shared_types::{AddressSpaceId, Confidence, FunctionId, ImageId, Rva};

    #[test]
    fn demangling_and_variable_recovery_are_conservative() {
        assert_eq!(demangle_symbol("_Z3foov").as_deref(), Some("foo"));
        assert!(demangle_symbol("_Zbad").is_none());
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let stack = VarNode::Stack { off: -8, width: 32 };
        let function = IrFunction {
            id: FunctionId::new(),
            entry: shared_types::AddrRef::new(image, space, Rva(0)),
            blocks: vec![IrBlock {
                id: intermediate_representation::BlockId(0),
                start_rva: Rva(0),
                instrs: vec![IrOp::Copy { dst: stack, src: Value::const_u(1, 32) }],
                succ: vec![],
                pred: vec![],
            }],
            params: vec![],
            returns: vec![],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        };
        let vars = recover_variables(&function, None);
        assert_eq!(vars.len(), 1);
        assert_eq!(vars[0].kind, "stack");
    }
}
