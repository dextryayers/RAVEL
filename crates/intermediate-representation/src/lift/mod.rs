//! Lifters: normalised instructions → IR (TASK-04.02.*).
//!
//! Contract (PLAN §19.3): every input instruction becomes ≥1 IR op;
//! anything not modelled precisely becomes a visible `SideEffect` with
//! its presentation text — silently dropping semantics is a
//! release-blocking bug. Golden tests assert block-graph isomorphism
//! for paired x86/AArch64 snippets (App. D.2).

pub mod arm;
pub mod mips;
pub mod riscv;
pub mod x86;

use crate::{BlockId, IrBlock, IrFunction, IrOp, Space, Value, VarNode};
use architecture_core::{AbiInfo, Instruction, Operand};
use disassembler::BasicBlock;
use shared_types::{AddrRef, Confidence, FunctionId, Rva};
use std::collections::HashMap;

/// Inputs for lifting one function slice.
pub struct LiftInput<'a> {
    /// Decoded instructions (any order; sorted internally by RVA).
    pub instructions: &'a [Instruction],
    /// Basic blocks (from recursive traversal / linear builder).
    pub blocks: &'a [BasicBlock],
    /// Canonical entry address.
    pub entry: AddrRef,
    /// Stable function id.
    pub function_id: FunctionId,
    /// ABI facts for params/returns (None = no hypothesis).
    pub abi: Option<&'a AbiInfo>,
}

/// Dispatch by normalised provider/arch id.
pub fn lift(provider_id: &str, input: &LiftInput<'_>) -> IrFunction {
    match provider_id {
        "x86_64" | "x86" | "x86_16" => x86::lift(input),
        "aarch64" | "arm" => arm::lift(input),
        "mips" | "mips64" => mips::lift_mips(provider_id, input),
        _ => riscv::lift_generic(provider_id, input),
    }
}

/// Shared lifter context (unique temps, block map, ABI slots).
pub(crate) struct Ctx {
    pub next_unique: u64,
    pub block_by_start: HashMap<u64, BlockId>,
    pub abi: Option<AbiInfo>,
}

impl Ctx {
    pub fn new(input: &LiftInput<'_>) -> Self {
        // Ids follow start-RVA order (block_shells invariant).
        let mut starts: Vec<u64> = input.blocks.iter().map(|b| b.start_rva.as_u64()).collect();
        starts.sort_unstable();
        let block_by_start = starts
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, BlockId(i as u32)))
            .collect();
        Self {
            next_unique: 0,
            block_by_start,
            abi: input.abi.cloned(),
        }
    }

    pub fn fresh_unique(&mut self, width: u32) -> VarNode {
        let id = self.next_unique;
        self.next_unique += 1;
        VarNode::Unique { id, width }
    }

    pub fn block_id_for(&self, rva: u64) -> Option<BlockId> {
        self.block_by_start.get(&rva).copied()
    }

    pub fn stack_pointer(&self) -> String {
        self.abi
            .as_ref()
            .map(|a| a.stack_pointer.clone())
            .unwrap_or_else(|| "rsp".into())
    }

    pub fn return_register(&self) -> Option<String> {
        self.abi.as_ref().and_then(|a| a.return_register.clone())
    }

    pub fn arg_registers(&self) -> Vec<String> {
        self.abi
            .as_ref()
            .map(|a| a.arg_registers.clone())
            .unwrap_or_default()
    }
}

/// Empty IR block shells with successors/predecessors wired from the
/// disassembler blocks; lifters fill `instrs`.
pub(crate) fn block_shells(input: &LiftInput<'_>) -> Vec<IrBlock> {
    let sorted: Vec<&BasicBlock> = {
        let mut v: Vec<&BasicBlock> = input.blocks.iter().collect();
        v.sort_by_key(|b| b.start_rva);
        v
    };
    let id_of: HashMap<u64, BlockId> = sorted
        .iter()
        .enumerate()
        .map(|(i, b)| (b.start_rva.as_u64(), BlockId(i as u32)))
        .collect();
    let mut blocks: Vec<IrBlock> = sorted
        .iter()
        .enumerate()
        .map(|(i, b)| IrBlock {
            id: BlockId(i as u32),
            start_rva: b.start_rva,
            instrs: Vec::new(),
            succ: b
                .successors
                .iter()
                .filter_map(|s| id_of.get(&s.as_u64()).copied())
                .collect(),
            pred: Vec::new(),
        })
        .collect();
    let edges: Vec<(BlockId, BlockId)> = blocks
        .iter()
        .flat_map(|b| b.succ.iter().map(|s| (b.id, *s)))
        .collect();
    for (src, dst) in edges {
        if let Some(pred_block) = blocks.iter_mut().find(|b| b.id == dst) {
            if !pred_block.pred.contains(&src) {
                pred_block.pred.push(src);
            }
        }
    }
    blocks
}

/// Instructions belonging to one disassembler block, RVA-sorted.
pub(crate) fn block_instructions<'a>(
    all: &'a [Instruction],
    range: (u64, u64),
) -> Vec<&'a Instruction> {
    let mut v: Vec<&Instruction> = all
        .iter()
        .filter(|i| {
            let r = i.address.rva.as_u64();
            r >= range.0 && r < range.1
        })
        .collect();
    v.sort_by_key(|i| i.address.rva.as_u64());
    v
}

/// ABI params/returns as reg-slice varnodes (hypothesis, Medium).
pub(crate) fn abi_params_returns(
    abi: Option<&AbiInfo>,
    default_width: u32,
) -> (Vec<VarNode>, Vec<VarNode>, Confidence) {
    match abi {
        Some(abi) => {
            let params = abi
                .arg_registers
                .iter()
                .map(|r| reg_varnode(r, default_width))
                .collect();
            let returns = abi
                .return_register
                .as_ref()
                .map(|r| vec![reg_varnode(r, default_width)])
                .unwrap_or_default();
            (params, returns, Confidence::Medium)
        }
        None => (Vec::new(), Vec::new(), Confidence::Unknown),
    }
}

/// Canonical (base register, bit offset, width) for a register name.
pub fn reg_slice(name: &str, default_width: u32) -> (String, u32, u32) {
    // x86 GPR families (full-register canonicalisation).
    let x86: &[(&str, &str, u32, u32)] = &[
        ("rax", "rax", 0, 64), ("eax", "rax", 0, 32), ("ax", "rax", 0, 16), ("al", "rax", 0, 8),
        ("ah", "rax", 8, 8), ("rcx", "rcx", 0, 64), ("ecx", "rcx", 0, 32), ("cx", "rcx", 0, 16),
        ("cl", "rcx", 0, 8), ("ch", "rcx", 8, 8), ("rdx", "rdx", 0, 64), ("edx", "rdx", 0, 32),
        ("dx", "rdx", 0, 16), ("dl", "rdx", 0, 8), ("dh", "rdx", 8, 8), ("rbx", "rbx", 0, 64),
        ("ebx", "rbx", 0, 32), ("bx", "rbx", 0, 16), ("bl", "rbx", 0, 8), ("bh", "rbx", 8, 8),
        ("rsp", "rsp", 0, 64), ("esp", "rsp", 0, 32), ("sp", "rsp", 0, 16),
        ("spl", "rsp", 0, 8), ("rbp", "rbp", 0, 64), ("ebp", "rbp", 0, 32), ("bp", "rbp", 0, 16),
        ("bpl", "rbp", 0, 8), ("rsi", "rsi", 0, 64), ("esi", "rsi", 0, 32), ("si", "rsi", 0, 16),
        ("sil", "rsi", 0, 8), ("rdi", "rdi", 0, 64), ("edi", "rdi", 0, 32), ("di", "rdi", 0, 16),
        ("dil", "rdi", 0, 8),
    ];
    for (n, base, off, w) in x86 {
        if *n == name {
            return (base.to_string(), *off, *w);
        }
    }
    // r8-r15 families (r8d/r8w/r8b, r8).
    for n in 8..=15u32 {
        for (suffix, width) in [("", 64u32), ("d", 32), ("w", 16), ("b", 8)] {
            if name == format!("r{n}{suffix}") {
                return (format!("r{n}"), 0, width);
            }
        }
    }
    // AArch64: xN (64) / wN (32, slice of xN) / sp / pc.
    if let Some(rest) = name.strip_prefix('w') {
        if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) {
            return (format!("x{rest}"), 0, 32);
        }
    }
    if name == "sp" {
        return ("sp".into(), 0, default_width);
    }
    // Vector/other registers: keep the name, default width.
    (name.to_string(), 0, default_width)
}

/// Register varnode for a display name (arch default width fallback).
pub fn reg_varnode(name: &str, default_width: u32) -> VarNode {
    let (reg, off, width) = reg_slice(name, default_width);
    VarNode::Reg { reg, off, width }
}

/// True for frame/stack base registers across supported families.
pub fn is_stack_base(name: &str) -> bool {
    matches!(
        name,
        "rbp" | "ebp" | "bp" | "rsp" | "esp" | "sp" | "x29" | "fp" | "$sp" | "$fp"
    )
}

/// Address-expression value for a decomposed memory operand
/// (`base + index*scale + disp`, const-folded when trivial).
pub fn address_expr(
    base: &Option<String>,
    index: &Option<String>,
    scale: u32,
    disp: i64,
    default_width: u32,
) -> Value {
    use crate::{BinOp, Value as V};
    let mut expr: Option<Value> = None;
    let add = |term: Value, expr: &mut Option<Value>| {
        *expr = Some(match expr.take() {
            None => term,
            Some(acc) => V::BinOp {
                op: BinOp::Add,
                lhs: Box::new(acc),
                rhs: Box::new(term),
            },
        });
    };
    if let Some(b) = base {
        add(V::var(reg_varnode(b, default_width)), &mut expr);
    }
    if let Some(i) = index {
        let idx_val = V::var(reg_varnode(i, default_width));
        let term = if scale == 1 {
            idx_val
        } else {
            V::BinOp {
                op: BinOp::Mul,
                lhs: Box::new(idx_val),
                rhs: Box::new(Value::const_u(u128::from(scale), 64)),
            }
        };
        add(term, &mut expr);
    }
    if disp != 0 {
        add(
            V::Var(VarNode::Const {
                value: disp as u128,
                width: 64,
                signed: true,
            }),
            &mut expr,
        );
    }
    expr.unwrap_or_else(|| Value::const_u(0, 64))
}

/// Stack/global/computed destination varnode for a memory operand.
pub fn memory_varnode(
    mem_base: &Option<String>,
    mem_index: &Option<String>,
    scale: u32,
    disp: i64,
    insn_addr: AddrRef,
    width: u32,
    default_width: u32,
) -> VarNode {
    let is_stack = mem_base
        .as_ref()
        .is_some_and(|b| is_stack_base(b) && mem_index.is_none());
    if is_stack {
        return VarNode::Stack {
            off: disp.clamp(i32::MIN as i64, i32::MAX as i64) as i32,
            width,
        };
    }
    if mem_base.is_none() && mem_index.is_none() && disp >= 0 {
        return VarNode::Global {
            addr: AddrRef::new(insn_addr.image, insn_addr.space, Rva(disp as u64)),
            width,
        };
    }
    VarNode::Mem {
        base: Box::new(address_expr(
            mem_base,
            mem_index,
            scale,
            disp,
            default_width,
        )),
        width,
        space: Space::Ram,
    }
}

/// Value for an operand (loads handled by callers via `load_value`).
/// `None` for operands with no pure value form (indirect/other).
pub fn operand_value(op: &Operand, default_width: u32) -> Option<Value> {
    match op {
        Operand::Register { name } => Some(Value::var(reg_varnode(name, default_width))),
        Operand::Immediate { value } => Some(Value::Var(VarNode::Const {
            value: *value as u128,
            width: 64,
            signed: true,
        })),
        Operand::RelativeBranch { target } => Some(Value::const_u(target.as_u64() as u128, 64)),
        _ => None,
    }
}

/// If `op` is a memory operand, emit a Load into a fresh temp first and
/// return (pre_ops, value); otherwise return the pure value (or None).
pub(crate) fn load_value(
    op: &Operand,
    insn: &Instruction,
    ctx: &mut Ctx,
    value_width: u32,
    default_width: u32,
) -> Option<(Vec<IrOp>, Value)> {
    match op {
        Operand::Memory {
            base,
            index,
            scale,
            disp,
            segment: _,
        } => {
            let addr_node = memory_varnode(
                base,
                index,
                *scale,
                *disp,
                insn.address,
                value_width,
                default_width,
            );
            let temp = ctx.fresh_unique(value_width);
            Some((
                vec![IrOp::Load {
                    dst: temp.clone(),
                    src: Value::var(addr_node),
                }],
                Value::var(temp),
            ))
        }
        _ => operand_value(op, default_width).map(|v| (Vec::new(), v)),
    }
}

/// Visible SideEffect op for an unlifted instruction.
pub fn side_effect(insn: &Instruction) -> IrOp {
    let mut raw = insn.mnemonic.clone();
    let ops = insn.operands_text();
    if !ops.is_empty() {
        raw.push(' ');
        raw.push_str(&ops);
    }
    IrOp::SideEffect {
        raw,
        addr: insn.address,
    }
}

/// Finish a function from filled block shells.
pub(crate) fn finish(
    input: &LiftInput<'_>,
    mut blocks: Vec<IrBlock>,
    params: Vec<VarNode>,
    returns: Vec<VarNode>,
    var_confidence: Confidence,
    mut diagnostics: Vec<String>,
) -> IrFunction {
    blocks.sort_by_key(|b| b.start_rva);
    // Re-densify ids after sort (shells are already id==index in RVA order
    // because block_shells sorts; keep the invariant explicit).
    for (i, b) in blocks.iter_mut().enumerate() {
        b.id = BlockId(i as u32);
    }
    let cov_note = {
        let se = blocks
            .iter()
            .flat_map(|b| &b.instrs)
            .filter(|o| matches!(o, IrOp::SideEffect { .. }))
            .count();
        if se > 0 {
            Some(format!("{se} instruction(s) preserved as SideEffect (see coverage)"))
        } else {
            None
        }
    };
    if let Some(n) = cov_note {
        diagnostics.push(n);
    }
    IrFunction {
        id: input.function_id,
        entry: input.entry,
        blocks,
        params,
        returns,
        var_confidence,
        diagnostics,
    }
}
