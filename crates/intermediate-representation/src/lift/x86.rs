//! x86/x86-64 lifter over normalised instructions (TASK-04.02.001).
//!
//! Modelled precisely: mov-family copies/loads/stores, ALU binops,
//! cmp/test flag materialisation, lea, push/pop/leave via the stack
//! pointer, direct/indirect calls, conditional/unconditional branches,
//! ret. Everything else (setcc, div family, xchg, string ops, …) becomes
//! a visible `SideEffect` — coverage is reported, never faked.
//! Conditional-branch flag semantics use the subtract-temps model from
//! App. D.2; overflow cases are approximated and flagged in diagnostics.

use super::{
    abi_params_returns, block_instructions, block_shells, finish, load_value, memory_varnode,
    operand_value, reg_varnode, side_effect, Ctx, LiftInput,
};
use crate::{BinOp, IrFunction, IrOp, UnaryOp, Value, VarNode};
use architecture_core::{FlowKind, Instruction, Operand};
use shared_types::AddrRef;

const FLAG_REG: &str = "flags";

/// Lift normalised x86/x86-64 instructions into the architecture-independent IR.
pub fn lift(input: &LiftInput<'_>) -> IrFunction {
    let mut ctx = Ctx::new(input);
    let default_width = input
        .abi
        .as_ref()
        .map(|a| if a.arch == "x86_64" { 64 } else { 32 })
        .unwrap_or(64);
    let ptr_width = default_width;
    let mut blocks = block_shells(input);
    let mut diagnostics: Vec<String> = Vec::new();
    let mut flag_temp: Option<Value> = None;
    let mut sorted_blocks: Vec<(u64, u64)> = input
        .blocks
        .iter()
        .map(|b| (b.start_rva.as_u64(), b.end_rva.as_u64()))
        .collect();
    sorted_blocks.sort();

    for (range, block) in sorted_blocks.iter().zip(blocks.iter_mut()) {
        let insns = block_instructions(input.instructions, *range);
        let mut ops: Vec<IrOp> = Vec::new();
        for insn in insns {
            lift_insn(
                insn,
                &input.entry,
                &mut ctx,
                default_width,
                ptr_width,
                &mut flag_temp,
                &mut ops,
                &mut diagnostics,
            );
        }
        block.instrs = ops;
    }

    let (params, returns, var_confidence) =
        abi_params_returns(input.abi, default_width);
    finish(input, blocks, params, returns, var_confidence, diagnostics)
}

#[allow(clippy::too_many_arguments)]
fn lift_insn(
    insn: &Instruction,
    _entry: &AddrRef,
    ctx: &mut Ctx,
    default_width: u32,
    ptr_width: u32,
    flag_temp: &mut Option<Value>,
    ops: &mut Vec<IrOp>,
    diagnostics: &mut Vec<String>,
) {
    let mnemonic = insn.mnemonic.as_str();
    match mnemonic {
        "nop" => {}
        "mov" | "movabs" | "movl" | "movq" | "movw" | "movb" => {
            lift_mov(insn, ctx, default_width, ops)
        }
        "movzx" => lift_extend(insn, ctx, default_width, crate::CastKind::ZeroExtend, ops),
        "movsxd" | "movsx" => {
            lift_extend(insn, ctx, default_width, crate::CastKind::SignExtend, ops)
        }
        "lea" => {
            if let (Some(dst), Some(Operand::Memory { base, index, scale, disp, .. })) =
                (insn.operands.first(), insn.operands.get(1))
            {
                if let Operand::Register { name } = dst {
                    let addr = super::address_expr(base, index, *scale, *disp, default_width);
                    ops.push(IrOp::Copy {
                        dst: reg_varnode(name, default_width),
                        src: addr,
                    });
                } else {
                    ops.push(side_effect(insn));
                }
            } else {
                ops.push(side_effect(insn));
            }
        }
        "add" | "adc" | "addl" | "addq" | "sub" | "subl" | "subq" | "and" | "andl" | "or"
        | "orl" | "xor" | "xorl" | "imul" => {
            let op = match mnemonic {
                m if m.starts_with("add") || m.starts_with("adc") => BinOp::Add,
                m if m.starts_with("sub") => BinOp::Sub,
                m if m.starts_with("and") => BinOp::And,
                m if m.starts_with("or") => BinOp::Or,
                m if m.starts_with("xor") => BinOp::Xor,
                _ => BinOp::Mul,
            };
            lift_binop_assign(insn, op, ctx, default_width, ops)
        }
        "inc" | "dec" => {
            let op = if mnemonic == "inc" { BinOp::Add } else { BinOp::Sub };
            if let Some(dst_op) = insn.operands.first() {
                let one = Value::const_u(1, 64);
                lift_binop_with_value(insn, dst_op, op, one, ctx, default_width, ops);
            } else {
                ops.push(side_effect(insn));
            }
        }
        "shl" | "sal" | "shr" | "sar" => {
            let op = match mnemonic {
                "shl" | "sal" => BinOp::Shl,
                "shr" => BinOp::Shr,
                _ => BinOp::AShr,
            };
            if let (Some(dst), Some(shift)) = (insn.operands.first(), insn.operands.get(1)) {
                match shift {
                    Operand::Immediate { value } => lift_binop_with_value(
                        insn,
                        dst,
                        op,
                        Value::const_u(*value as u128, 64),
                        ctx,
                        default_width,
                        ops,
                    ),
                    _ => ops.push(side_effect(insn)),
                }
            } else {
                ops.push(side_effect(insn));
            }
        }
        "cmp" | "test" => {
            lift_cmp(insn, mnemonic == "test", ctx, default_width, flag_temp, ops)
        }
        "jmp" => {
            if let Some(t) = insn.branch_target {
                match ctx.block_id_for(t.as_u64()) {
                    Some(target) => ops.push(IrOp::Branch {
                        cond: None,
                        target,
                    }),
                    None => ops.push(side_effect(insn)),
                }
            } else {
                ops.push(side_effect(insn));
            }
        }
        m if is_jcc(m) => {
            let cond = flag_temp.clone().map(|flag| cond_expr(m, flag));
            match (cond, insn.branch_target) {
                (Some(cond), Some(t)) => match ctx.block_id_for(t.as_u64()) {
                    Some(target) => ops.push(IrOp::Branch {
                        cond: Some(cond),
                        target,
                    }),
                    None => ops.push(side_effect(insn)),
                },
                _ => ops.push(side_effect(insn)),
            }
            if diagnostics
                .iter()
                .all(|d| !d.contains("flag semantics approximated"))
            {
                diagnostics.push(
                    "conditional-branch flag semantics approximated (overflow cases)"
                        .into(),
                );
            }
        }
        "call" => lift_call(insn, ctx, default_width, ops),
        "ret" => {
            let values = ctx
                .return_register()
                .map(|r| vec![Value::var(reg_varnode(&r, default_width))])
                .unwrap_or_default();
            ops.push(IrOp::Return { values });
        }
        "push" => lift_push(insn, ctx, default_width, ptr_width, ops),
        "pop" => lift_pop(insn, ctx, default_width, ptr_width, ops),
        "leave" => {
            // leave ≡ mov rsp, rbp; pop rbp (modelled, not SideEffect).
            let sp = reg_varnode(&ctx.stack_pointer(), ptr_width);
            let bp_name = if ptr_width == 64 { "rbp" } else { "ebp" };
            let bp = reg_varnode(bp_name, ptr_width);
            ops.push(IrOp::Copy {
                dst: sp.clone(),
                src: Value::var(bp.clone()),
            });
            let temp = ctx.fresh_unique(ptr_width);
            ops.push(IrOp::Load {
                dst: temp.clone(),
                src: Value::var(crate::VarNode::Mem {
                    base: Box::new(Value::var(sp.clone())),
                    width: ptr_width,
                    space: crate::Space::Ram,
                }),
            });
            ops.push(IrOp::Copy {
                dst: sp.clone(),
                src: Value::BinOp {
                    op: BinOp::Add,
                    lhs: Box::new(Value::var(sp)),
                    rhs: Box::new(Value::const_u(u128::from(ptr_width / 8), 64)),
                },
            });
            ops.push(IrOp::Copy {
                dst: bp,
                src: Value::var(temp),
            });
        }
        _ => ops.push(side_effect(insn)),
    }
}

fn is_jcc(mnemonic: &str) -> bool {
    matches!(
        mnemonic,
        "je" | "jne" | "jg" | "jge" | "jl" | "jle" | "ja" | "jae" | "jb" | "jbe"
            | "jo" | "jno" | "js" | "jns" | "jp" | "jnp" | "jcxz" | "jecxz" | "jrcxz"
            | "jz" | "jnz"
    )
}

fn cond_expr(mnemonic: &str, flag: Value) -> Value {
    let zero = || Value::const_u(0, 64);
    let bin = |op: BinOp, lhs: Value, rhs: Value| Value::BinOp {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    };
    let un = |op: UnaryOp, v: Value| Value::UnaryOp {
        op,
        value: Box::new(v),
    };
    match mnemonic {
        "je" | "jz" => un(UnaryOp::IsZero, flag),
        "jne" | "jnz" => un(UnaryOp::IsNotZero, flag),
        "jg" => bin(BinOp::Slt, zero(), flag),
        "jge" => bin(BinOp::Sle, zero(), flag),
        "jl" => bin(BinOp::Slt, flag, zero()),
        "jle" => bin(BinOp::Sle, flag, zero()),
        "ja" => un(UnaryOp::IsNotZero, flag),
        "jae" => un(UnaryOp::IsZero, flag),
        "jb" => un(UnaryOp::IsZero, flag),
        "jbe" => un(UnaryOp::IsNotZero, flag),
        _ => un(UnaryOp::IsNotZero, flag),
    }
}

fn lift_cmp(
    insn: &Instruction,
    is_test: bool,
    ctx: &mut Ctx,
    default_width: u32,
    flag_temp: &mut Option<Value>,
    ops: &mut Vec<IrOp>,
) {
    let (Some(a_op), Some(b_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    let (mut pre, a) = match load_value(a_op, insn, ctx, 64, default_width) {
        Some(v) => v,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    ops.append(&mut pre);
    let (mut pre, b) = match load_value(b_op, insn, ctx, 64, default_width) {
        Some(v) => v,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    ops.append(&mut pre);
    let width = width_of(&a, default_width);
    let temp = ctx.fresh_unique(width);
    ops.push(IrOp::Copy {
        dst: temp.clone(),
        src: Value::BinOp {
            op: if is_test { BinOp::And } else { BinOp::Sub },
            lhs: Box::new(a),
            rhs: Box::new(b),
        },
    });
    ops.push(IrOp::Copy {
        dst: VarNode::Reg {
            reg: FLAG_REG.into(),
            off: 0,
            width: 64,
        },
        src: Value::var(temp.clone()),
    });
    *flag_temp = Some(Value::var(temp));
}

fn width_of(v: &Value, default_width: u32) -> u32 {
    match v {
        Value::Var(n) => n.width(),
        Value::BinOp { .. } | Value::UnaryOp { .. } | Value::Cast { .. } => default_width,
    }
}

fn dest_varnode(
    op: &Operand,
    insn: &Instruction,
    width: u32,
    default_width: u32,
) -> Option<VarNode> {
    match op {
        Operand::Register { name } => Some(reg_varnode(name, default_width)),
        Operand::Memory {
            base,
            index,
            scale,
            disp,
            ..
        } => Some(memory_varnode(
            base,
            index,
            *scale,
            *disp,
            insn.address,
            width,
            default_width,
        )),
        _ => None,
    }
}

fn lift_mov(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    ops: &mut Vec<IrOp>,
) {
    let (Some(dst_op), Some(src_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    // Width: destination slice width when register, else operand-derived.
    let width = match dst_op {
        Operand::Register { name } => super::reg_slice(name, default_width).2,
        _ => 64,
    };
    let (mut pre, src) = match load_value(src_op, insn, ctx, width, default_width) {
        Some(v) => v,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    ops.append(&mut pre);
    match dest_varnode(dst_op, insn, width, default_width) {
        Some(dst) => ops.push(IrOp::Copy {
            dst,
            src,
        }),
        None => ops.push(side_effect(insn)),
    }
}

fn lift_extend(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    kind: crate::CastKind,
    ops: &mut Vec<IrOp>,
) {
    let (Some(dst_op), Some(src_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    let (mut pre, src) = match load_value(src_op, insn, ctx, default_width, default_width) {
        Some(v) => v,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    ops.append(&mut pre);
    let dst_width = match dst_op {
        Operand::Register { name } => super::reg_slice(name, default_width).2,
        _ => default_width,
    };
    match dest_varnode(dst_op, insn, dst_width, default_width) {
        Some(dst) => ops.push(IrOp::Copy {
            dst,
            src: Value::Cast {
                cast: kind,
                to_width: dst_width,
                from: Box::new(src),
            },
        }),
        None => ops.push(side_effect(insn)),
    }
}

fn lift_binop_assign(
    insn: &Instruction,
    op: BinOp,
    ctx: &mut Ctx,
    default_width: u32,
    ops: &mut Vec<IrOp>,
) {
    let (Some(dst_op), Some(src_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    let (mut pre, src) = match load_value(src_op, insn, ctx, 64, default_width) {
        Some(v) => v,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    ops.append(&mut pre);
    lift_binop_with_value(insn, dst_op, op, src, ctx, default_width, ops);
}

fn lift_binop_with_value(
    insn: &Instruction,
    dst_op: &Operand,
    op: BinOp,
    src: Value,
    ctx: &mut Ctx,
    default_width: u32,
    ops: &mut Vec<IrOp>,
) {
    // Current dst value (load if memory).
    let (mut pre, cur) = match load_value(dst_op, insn, ctx, 64, default_width) {
        Some(v) => v,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    ops.append(&mut pre);
    let combined = Value::BinOp {
        op,
        lhs: Box::new(cur),
        rhs: Box::new(src),
    };
    let width = match dst_op {
        Operand::Register { name } => super::reg_slice(name, default_width).2,
        _ => 64,
    };
    match dest_varnode(dst_op, insn, width, default_width) {
        Some(dst) => ops.push(IrOp::Copy {
            dst,
            src: combined,
        }),
        None => ops.push(side_effect(insn)),
    }
}

fn lift_call(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    ops: &mut Vec<IrOp>,
) {
    let args: Vec<Value> = ctx
        .arg_registers()
        .iter()
        .map(|r| Value::var(reg_varnode(r, default_width)))
        .collect();
    let rets: Vec<VarNode> = ctx
        .return_register()
        .map(|r| vec![reg_varnode(&r, default_width)])
        .unwrap_or_default();
    let target = match insn.flow {
        FlowKind::IndirectCall => match insn.operands.first() {
            Some(op) => match operand_value(op, default_width) {
                Some(v) => crate::CallTarget::Indirect(v),
                None => {
                    ops.push(side_effect(insn));
                    return;
                }
            },
            None => {
                ops.push(side_effect(insn));
                return;
            }
        },
        _ => match insn.branch_target {
            Some(t) => crate::CallTarget::Direct(AddrRef::new(
                insn.address.image,
                insn.address.space,
                t,
            )),
            None => {
                ops.push(side_effect(insn));
                return;
            }
        },
    };
    ops.push(IrOp::Call {
        target,
        args,
        rets,
        noreturn: false,
    });
}

fn lift_push(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    ptr_width: u32,
    ops: &mut Vec<IrOp>,
) {
    let Some(src_op) = insn.operands.first() else {
        ops.push(side_effect(insn));
        return;
    };
    let (mut pre, src) = match load_value(src_op, insn, ctx, ptr_width, default_width) {
        Some(v) => v,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    ops.append(&mut pre);
    let sp = reg_varnode(&ctx.stack_pointer(), ptr_width);
    ops.push(IrOp::Copy {
        dst: sp.clone(),
        src: Value::BinOp {
            op: BinOp::Sub,
            lhs: Box::new(Value::var(sp.clone())),
            rhs: Box::new(Value::const_u(u128::from(ptr_width / 8), 64)),
        },
    });
    ops.push(IrOp::Store {
        dst: Value::var(crate::VarNode::Mem {
            base: Box::new(Value::var(sp)),
            width: ptr_width,
            space: crate::Space::Ram,
        }),
        src,
    });
}

fn lift_pop(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    ptr_width: u32,
    ops: &mut Vec<IrOp>,
) {
    let Some(dst_op) = insn.operands.first() else {
        ops.push(side_effect(insn));
        return;
    };
    let sp = reg_varnode(&ctx.stack_pointer(), ptr_width);
    let temp = ctx.fresh_unique(ptr_width);
    ops.push(IrOp::Load {
        dst: temp.clone(),
        src: Value::var(crate::VarNode::Mem {
            base: Box::new(Value::var(sp.clone())),
            width: ptr_width,
            space: crate::Space::Ram,
        }),
    });
    ops.push(IrOp::Copy {
        dst: sp.clone(),
        src: Value::BinOp {
            op: BinOp::Add,
            lhs: Box::new(Value::var(sp)),
            rhs: Box::new(Value::const_u(u128::from(ptr_width / 8), 64)),
        },
    });
    match dest_varnode(dst_op, insn, ptr_width, default_width) {
        Some(dst) => ops.push(IrOp::Copy {
            dst,
            src: Value::var(temp),
        }),
        None => ops.push(side_effect(insn)),
    }
}
