//! Experimental native decompiler milestones M1–M5 (PHASE-05.04/13.03).
//!
//! M1 recovers explicit regions from CFG facts, M2 simplifies safe constant
//! expressions and emits readable expressions, M3 publishes variable
//! hypotheses, M4 publishes conservative scalar/pointer type hypotheses, and
//! M5 publishes an ABI signature hypothesis. Every result is marked
//! experimental and carries diagnostics instead of hiding unsupported cases.

use analysis_controlflow::{ControlFlowGraph, NaturalLoop};
use analysis_types::{infer_signature, infer_types, recover_variables};
use decompiler_core::{backend_meta, Pseudocode, SourceMapEntry};
use intermediate_representation::{BinOp, IrFunction, IrOp, Value, VarNode};
use serde::{Deserialize, Serialize};
use shared_types::{AddrRef, RavelError};
use std::fmt::Write;

pub mod convert;
pub use convert::{convert_pseudocode, TargetLanguage};

/// M1 structured-flow region.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Region {
    /// Straight-line blocks.
    Sequence(Vec<intermediate_representation::BlockId>),
    /// A conditional branch with then/else entries.
    If {
        /// Condition block.
        header: intermediate_representation::BlockId,
        /// Branch target.
        then_block: intermediate_representation::BlockId,
        /// Fallthrough target, when known.
        else_block: Option<intermediate_representation::BlockId>,
    },
    /// Natural loop.
    Loop(NaturalLoop),
}

/// Native quality/coverage report. This is not a parity metric.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NativeQualityReport {
    /// M1 structured regions emitted.
    pub regions: usize,
    /// M2 expressions simplified.
    pub simplified_expressions: usize,
    /// M3 variable hypotheses emitted.
    pub recovered_variables: usize,
    /// M4 type hypotheses emitted (excluding the signature record itself).
    pub type_hypotheses: usize,
    /// M5 inferred signature argument count.
    pub signature_args: usize,
    /// M5 whether a return type was inferred.
    pub signature_has_return: bool,
    /// IR ops preserved as visible SideEffects.
    pub side_effects: usize,
    /// Unsupported/ambiguous cases kept visible.
    pub diagnostics: Vec<String>,
}

/// Build deterministic M1 regions from CFG structure.
pub fn structure_regions(function: &IrFunction, cfg: &ControlFlowGraph) -> Vec<Region> {
    let mut regions = Vec::new();
    for loop_info in &cfg.loops {
        regions.push(Region::Loop(loop_info.clone()));
    }
    for block in &function.blocks {
        if block.succ.len() > 1 {
            regions.push(Region::If {
                header: block.id,
                then_block: block.succ[0],
                else_block: block.succ.get(1).copied(),
            });
        }
    }
    let represented: std::collections::HashSet<_> = regions
        .iter()
        .flat_map(|region| match region {
            Region::Sequence(ids) => ids.clone(),
            Region::If { header, .. } => vec![*header],
            Region::Loop(loop_info) => loop_info.body.clone(),
        })
        .collect();
    let sequence: Vec<_> = function
        .blocks
        .iter()
        .map(|block| block.id)
        .filter(|id| !represented.contains(id))
        .collect();
    if !sequence.is_empty() {
        regions.push(Region::Sequence(sequence));
    }
    regions
}

/// Safely fold integer arithmetic; non-constant expressions remain unchanged.
pub fn simplify_value(value: Value) -> (Value, bool) {
    match value {
        Value::BinOp { op, lhs, rhs } => {
            let (lhs, lhs_changed) = simplify_value(*lhs);
            let (rhs, rhs_changed) = simplify_value(*rhs);
            if let (
                Value::Var(VarNode::Const { value: left, width, signed }),
                Value::Var(VarNode::Const { value: right, .. }),
            ) = (&lhs, &rhs)
            {
                // Fold modulo the operand width: a 32-bit add must wrap at
                // 32 bits, never produce a wider phantom value.
                let mask = |value: u128| -> u128 {
                    if *width >= 128 {
                        value
                    } else if *width == 0 {
                        0
                    } else {
                        value & ((1u128 << *width) - 1)
                    }
                };
                let (left, right) = (mask(*left), mask(*right));
                let folded = match op {
                    BinOp::Add => Some(mask(left.wrapping_add(right))),
                    BinOp::Sub => Some(mask(left.wrapping_sub(right))),
                    BinOp::Mul => Some(mask(left.wrapping_mul(right))),
                    BinOp::And => Some(mask(left & right)),
                    BinOp::Or => Some(mask(left | right)),
                    BinOp::Xor => Some(mask(left ^ right)),
                    BinOp::Shl if right < 128 => Some(mask(left << right)),
                    BinOp::Shr if right < 128 => Some(mask(left >> right)),
                    BinOp::Shr => Some(0),
                    _ => None,
                };
                if let Some(value) = folded {
                    return (
                        Value::Var(VarNode::Const {
                            value,
                            width: *width,
                            signed: *signed,
                        }),
                        true,
                    );
                }
            }
            (
                Value::BinOp {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                lhs_changed || rhs_changed,
            )
        }
        Value::UnaryOp { op, value } => {
            let (inner, changed) = simplify_value(*value);
            if let Value::Var(VarNode::Const { value: bits, width, signed }) = &inner {
                let mask = |v: u128| -> u128 {
                    if *width >= 128 {
                        v
                    } else if *width == 0 {
                        0
                    } else {
                        v & ((1u128 << *width) - 1)
                    }
                };
                let folded = match op {
                    intermediate_representation::UnaryOp::Not => Some(mask(!bits)),
                    intermediate_representation::UnaryOp::Neg => {
                        Some(mask(0u128.wrapping_sub(*bits)))
                    }
                    intermediate_representation::UnaryOp::IsZero => {
                        Some(u128::from(*bits == 0))
                    }
                    intermediate_representation::UnaryOp::IsNotZero => {
                        Some(u128::from(*bits != 0))
                    }
                };
                if let Some(value) = folded {
                    return (
                        Value::Var(VarNode::Const {
                            value,
                            width: *width,
                            signed: *signed,
                        }),
                        true,
                    );
                }
            }
            (Value::UnaryOp { op, value: Box::new(inner) }, changed)
        }
        Value::Cast { cast, to_width, from } => {
            let (from, changed) = simplify_value(*from);
            (Value::Cast { cast, to_width, from: Box::new(from) }, changed)
        }
        value => (value, false),
    }
}

/// Decompile one function through the experimental native path.
pub fn decompile_native(
    function: &IrFunction,
    run_id: Option<shared_types::RunId>,
) -> Result<(Pseudocode, NativeQualityReport), RavelError> {
    let cfg = ControlFlowGraph::from_function(function);
    let regions = structure_regions(function, &cfg);
    let mut text = String::new();
    let mut source_map = Vec::new();
    let mut simplified = 0;
    writeln!(text, "/* RAVEL native decompiler: experimental M1-M5 */").map_err(internal)?;
    writeln!(text, "function sub_{:x}() {{", function.entry.rva.as_u64()).map_err(internal)?;
    let mut region_markers: std::collections::HashMap<intermediate_representation::BlockId, String> =
        std::collections::HashMap::new();
    for region in &regions {
        match region {
            Region::Loop(loop_info) => {
                region_markers
                    .entry(loop_info.header)
                    .or_insert_with(|| {
                        format!(
                            "// loop header (latch block {}, {} blocks)",
                            loop_info.latch,
                            loop_info.body.len()
                        )
                    });
            }
            Region::If {
                header,
                then_block,
                else_block,
            } => {
                region_markers.entry(*header).or_insert_with(|| match else_block {
                    Some(else_block) => format!(
                        "// conditional branch (then block {then_block}, else block {else_block})"
                    ),
                    None => format!("// conditional branch (then block {then_block})"),
                });
            }
            Region::Sequence(_) => {}
        }
    }
    for block in &function.blocks {
        if let Some(marker) = region_markers.get(&block.id) {
            writeln!(text, "  {marker}").map_err(internal)?;
        }
        let line = text.lines().count() as u32 + 1;
        source_map.push(SourceMapEntry {
            line,
            end_line: None,
            address: function_address(function, block.start_rva),
        });
        writeln!(text, "  // block {}", block.id).map_err(internal)?;
        for op in &block.instrs {
            let rendered = render_op(op, &mut simplified);
            writeln!(text, "  {rendered}").map_err(internal)?;
        }
    }
    writeln!(text, "}}").map_err(internal)?;
    let variables = recover_variables(function, run_id);
    let type_facts = infer_types(function, 64, run_id);
    let type_hypotheses = type_facts.len();
    let types = type_facts
        .into_iter()
        .map(|fact| serde_json::to_value(fact).map_err(|e| RavelError::Internal { bug: e.to_string() }))
        .collect::<Result<Vec<_>, _>>()?;
    let signature_hypothesis = infer_signature(function, 64);
    let signature_args = signature_hypothesis.args.len();
    let signature_has_return = signature_hypothesis.ret.is_some();
    let signature = serde_json::to_value(signature_hypothesis)
        .map_err(|e| RavelError::Internal { bug: e.to_string() })?;
    let side_effects = function.coverage().side_effects;
    let mut diagnostics = vec![
        "native output is experimental and not a backend parity claim".into(),
        "M4/M5 type and signature hypotheses are conservative storage-width inferences".into(),
    ];
    diagnostics.extend(function.diagnostics.clone());
    let variable_count = variables.len();
    let mut pseudocode = Pseudocode {
        function: function.entry,
        text,
        tokens: Vec::new(),
        source_map,
        variables: variables
            .into_iter()
            .map(|var| serde_json::to_value(var).map_err(|e| RavelError::Internal { bug: e.to_string() }))
            .collect::<Result<Vec<_>, _>>()?,
        types: {
            let mut values = types;
            values.push(signature);
            values
        },
        provenance: backend_meta("ravel-native", "m1-m5", run_id),
        experimental: true,
    };
    let request = decompiler_core::DecompileRequest {
        binary: std::path::PathBuf::from("<ir>"),
        function: function.entry,
        policy: decompiler_core::ResourcePolicy::default(),
    };
    pseudocode.validate(&request)?;
    Ok((
        pseudocode,
        NativeQualityReport {
            regions: regions.len(),
            simplified_expressions: simplified,
            recovered_variables: variable_count,
            type_hypotheses,
            signature_args,
            signature_has_return,
            side_effects,
            diagnostics,
        },
    ))
}

fn function_address(function: &IrFunction, rva: shared_types::Rva) -> AddrRef {
    AddrRef::new(function.entry.image, function.entry.space, rva)
}

fn render_op(op: &IrOp, simplified: &mut usize) -> String {
    match op {
        IrOp::Copy { dst, src } => format!("{} = {};", var_name(dst), render_value(src, simplified)),
        IrOp::Load { dst, src } => format!("{} = *{};", var_name(dst), render_value(src, simplified)),
        IrOp::Store { dst, src } => format!("*{} = {};", render_value(dst, simplified), render_value(src, simplified)),
        IrOp::Call { target, args, rets, .. } => {
            let callee = match target {
                intermediate_representation::CallTarget::Direct(addr) => {
                    format!("sub_{:x}", addr.rva.as_u64())
                }
                intermediate_representation::CallTarget::Import { name, .. } => name.clone(),
                intermediate_representation::CallTarget::Indirect(value) => {
                    render_value(value, simplified)
                }
            };
            let arg_text = args
                .iter()
                .map(|arg| render_value(arg, simplified))
                .collect::<Vec<_>>()
                .join(", ");
            let call_text = format!("{callee}({arg_text})");
            match rets.first() {
                Some(dst) => format!("{} = call {};", var_name(dst), call_text),
                None => format!("call {};", call_text),
            }
        }
        IrOp::Branch { cond, target } => match cond {
            Some(cond) => format!("if ({}) goto {};", render_value(cond, simplified), target),
            None => format!("goto {};", target),
        },
        IrOp::Return { values } => {
            if let Some(value) = values.first() {
                format!("return {};", render_value(value, simplified))
            } else {
                "return;".into()
            }
        }
        IrOp::Phi { dst, .. } => format!("{} = phi(...);", var_name(dst)),
        IrOp::SideEffect { raw, .. } => format!("/* side effect: {raw} */"),
    }
}

fn binop_symbol(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::SDiv | BinOp::UDiv => "/",
        BinOp::And => "&",
        BinOp::Or => "|",
        BinOp::Xor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr | BinOp::AShr => ">>",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Ult | BinOp::Slt => "<",
        BinOp::Ule | BinOp::Sle => "<=",
    }
}

fn render_value(value: &Value, simplified: &mut usize) -> String {
    let (value, changed) = simplify_value(value.clone());
    if changed {
        *simplified += 1;
    }
    match value {
        Value::Var(var) => var_name(&var),
        Value::BinOp { op, lhs, rhs } => format!("({} {} {})", render_value(&lhs, simplified), binop_symbol(op), render_value(&rhs, simplified)),
        Value::UnaryOp { op, value } => {
            let inner = render_value(&value, simplified);
            match op {
                intermediate_representation::UnaryOp::Not => format!("~{inner}"),
                intermediate_representation::UnaryOp::Neg => format!("-{inner}"),
                intermediate_representation::UnaryOp::IsZero => format!("({inner} == 0)"),
                intermediate_representation::UnaryOp::IsNotZero => format!("({inner} != 0)"),
            }
        }
        Value::Cast { to_width, from, .. } => format!("cast{to_width}({})", render_value(&from, simplified)),
    }
}

fn var_name(var: &VarNode) -> String {
    match var {
        VarNode::Reg { reg, .. } => reg.clone(),
        VarNode::Stack { off, .. } => format!("stack_{off:+}"),
        VarNode::Global { addr, .. } => format!("global_{:#x}", addr.rva.as_u64()),
        VarNode::Mem { .. } => "memory".into(),
        VarNode::Const { value, .. } => format!("{value:#x}"),
        VarNode::Param { index, .. } => format!("arg{index}"),
        VarNode::Ret { index, .. } => format!("ret{index}"),
        VarNode::Unique { id, .. } => format!("tmp{id}"),
    }
}

fn internal(error: std::fmt::Error) -> RavelError {
    RavelError::Internal { bug: error.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use intermediate_representation::{BlockId, IrBlock};
    use shared_types::{AddressSpaceId, Confidence, FunctionId, ImageId, Rva};

    #[test]
    fn native_report_counts_type_and_signature_hypotheses() {
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let param = VarNode::Param { index: 0, width: 64 };
        let function = IrFunction {
            id: FunctionId::new(),
            entry: AddrRef::new(image, space, Rva(0x1000)),
            blocks: vec![IrBlock {
                id: BlockId(0),
                start_rva: Rva(0x1000),
                instrs: vec![
                    IrOp::Copy {
                        dst: param.clone(),
                        src: Value::const_u(1, 64),
                    },
                    IrOp::Return {
                        values: vec![Value::var(param.clone())],
                    },
                ],
                succ: vec![],
                pred: vec![],
            }],
            params: vec![param.clone()],
            returns: vec![VarNode::Ret { index: 0, width: 64 }],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        };

        let (pseudo, report) = decompile_native(&function, None).expect("native");
        assert!(report.type_hypotheses >= 1, "{report:?}");
        assert_eq!(report.signature_args, 1);
        assert!(report.signature_has_return);
        assert_eq!(report.side_effects, 0);
        assert_eq!(pseudo.types.len(), report.type_hypotheses + 1);
        assert!(pseudo.text.contains("M1-M5"), "{}", pseudo.text);
        assert!(matches!(
            &pseudo.provenance.provenance,
            shared_types::Provenance::Backend { version, .. } if version == "m1-m5"
        ));
    }

    fn entry_function(blocks: Vec<IrBlock>) -> IrFunction {
        IrFunction {
            id: FunctionId::new(),
            entry: AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(0x1000)),
            blocks,
            params: vec![],
            returns: vec![],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        }
    }

    #[test]
    fn conditional_branch_and_call_render_semantically() {
        use intermediate_representation::{BinOp, CallTarget, Value as IrValue, VarNode as Vn};
        let param = Vn::Param { index: 0, width: 64 };
        let function = entry_function(vec![
            IrBlock {
                id: BlockId(0),
                start_rva: Rva(0x1000),
                instrs: vec![
                    IrOp::Call {
                        target: CallTarget::Direct(AddrRef::new(
                            ImageId::new(),
                            AddressSpaceId::new(),
                            Rva(0x2000),
                        )),
                        args: vec![IrValue::var(param.clone())],
                        rets: vec![],
                        noreturn: false,
                    },
                    IrOp::Branch {
                        cond: Some(IrValue::BinOp {
                            op: BinOp::Eq,
                            lhs: Box::new(IrValue::var(param)),
                            rhs: Box::new(IrValue::const_u(0, 64)),
                        }),
                        target: BlockId(1),
                    },
                ],
                succ: vec![BlockId(1)],
                pred: vec![],
            },
            IrBlock {
                id: BlockId(1),
                start_rva: Rva(0x1010),
                instrs: vec![IrOp::Return { values: vec![] }],
                succ: vec![],
                pred: vec![],
            },
        ]);
        let (pseudo, _report) = decompile_native(&function, None).expect("native");
        assert!(pseudo.text.contains("if ("), "conditional branch must render its condition:\n{}", pseudo.text);
        assert!(pseudo.text.contains("sub_2000(arg0)"), "call must render target+args:\n{}", pseudo.text);
        assert!(!pseudo.text.contains("Direct("), "debug enum leak:\n{}", pseudo.text);
    }

    #[test]
    fn simplify_masks_to_width_and_folds_more_ops() {
        use intermediate_representation::{BinOp as B, UnaryOp as U, Value as V};
        let c = |value: u128, width: u32| V::Var(VarNode::Const { value, width, signed: false });
        let bin = |op: B, lhs: Value, rhs: Value| Value::BinOp {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        };
        // 32-bit wraparound: 0xFFFF_FFFF + 1 == 0 (not a 33-bit value).
        let (value, changed) = simplify_value(bin(B::Add, c(0xFFFF_FFFF, 32), c(1, 32)));
        assert!(changed);
        assert_eq!(value, c(0, 32));
        let (value, _) = simplify_value(bin(B::Mul, c(6, 64), c(7, 64)));
        assert_eq!(value, c(42, 64));
        let (value, _) = simplify_value(bin(B::Shl, c(1, 64), c(4, 64)));
        assert_eq!(value, c(16, 64));
        let (value, _) = simplify_value(Value::UnaryOp {
            op: U::Not,
            value: Box::new(c(0, 8)),
        });
        assert_eq!(value, c(0xFF, 8));
        let (value, _) = simplify_value(Value::UnaryOp {
            op: U::Neg,
            value: Box::new(c(1, 8)),
        });
        assert_eq!(value, c(0xFF, 8));
    }

    #[test]
    fn native_path_is_experimental_and_emits_quality_report() {
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let function = IrFunction {
            id: FunctionId::new(),
            entry: AddrRef::new(image, space, Rva(0x1000)),
            blocks: vec![IrBlock {
                id: BlockId(0),
                start_rva: Rva(0x1000),
                instrs: vec![IrOp::Return { values: vec![] }],
                succ: vec![],
                pred: vec![],
            }],
            params: vec![],
            returns: vec![],
            var_confidence: Confidence::Medium,
            diagnostics: vec![],
        };
        let (pseudo, report) = decompile_native(&function, None).expect("native");
        assert!(pseudo.experimental);
        assert!(pseudo.text.contains("return"));
        assert_eq!(report.regions, 1);
    }
}
