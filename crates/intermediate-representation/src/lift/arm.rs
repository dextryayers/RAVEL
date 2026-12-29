//! ARM/AArch64 lifter over normalised instructions (TASK-04.02.002).
//!
//! Modelled: mov/add/sub (imm+reg), cmp flag materialisation (nzcv
//! analogue — here the compare temp itself), b/bl/b.cond/cbz/cbnz,
//! ret/ereturn, ldr/str/ldp/stp, adr/adrp. Thumb mnemonics share the
//! same normalised spellings (`movs`→`mov` etc. via suffix stripping).
//! Everything else is a visible `SideEffect`.

use super::{
    abi_params_returns, block_instructions, block_shells, finish, load_value, memory_varnode,
    operand_value, reg_varnode, side_effect, Ctx, LiftInput,
};
use crate::{BinOp, IrFunction, IrOp, UnaryOp, Value, VarNode};
use architecture_core::{FlowKind, Instruction, Operand};

/// Lift normalised ARM/Thumb/AArch64 instructions into the architecture-independent IR.
pub fn lift(input: &LiftInput<'_>) -> IrFunction {
    let mut ctx = Ctx::new(input);
    let default_width = 64;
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
            lift_insn(insn, &mut ctx, default_width, &mut flag_temp, &mut ops);
        }
        block.instrs = ops;
    }
    let _ = &mut diagnostics;
    let (params, returns, var_confidence) = abi_params_returns(input.abi, default_width);
    finish(input, blocks, params, returns, var_confidence, diagnostics)
}

fn base_mnemonic(mnemonic: &str) -> &str {
    // Thumb flag-setting forms share base semantics (movs/adds/subs...).
    for base in ["mov", "add", "sub", "and", "orr", "eor", "cmp", "cmn"] {
        if mnemonic == format!("{base}s") {
            return base;
        }
    }
    mnemonic
}

fn lift_insn(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    flag_temp: &mut Option<Value>,
    ops: &mut Vec<IrOp>,
) {
    let mnemonic = base_mnemonic(&insn.mnemonic);
    match mnemonic {
        "nop" => {}
        "mov" => lift_mov_like(insn, ctx, default_width, ops),
        "add" | "sub" | "and" | "orr" | "eor" => {
            let op = match mnemonic {
                "add" => BinOp::Add,
                "sub" => BinOp::Sub,
                "and" => BinOp::And,
                "orr" => BinOp::Or,
                _ => BinOp::Xor,
            };
            lift_alu3(insn, op, ctx, default_width, ops)
        }
        "cmp" | "cmn" => {
            // cmp a,b → temp = a-b ; cmn → a+b. Branch cond reads temp.
            let (Some(a_op), Some(b_op)) =
                (insn.operands.first(), insn.operands.get(1))
            else {
                ops.push(side_effect(insn));
                return;
            };
            let (mut p1, a) = match load_value(a_op, insn, ctx, 64, default_width) {
                Some(v) => v,
                None => {
                    ops.push(side_effect(insn));
                    return;
                }
            };
            ops.append(&mut p1);
            let (mut p2, b) = match load_value(b_op, insn, ctx, 64, default_width) {
                Some(v) => v,
                None => {
                    ops.push(side_effect(insn));
                    return;
                }
            };
            ops.append(&mut p2);
            let temp = ctx.fresh_unique(64);
            ops.push(IrOp::Copy {
                dst: temp.clone(),
                src: Value::BinOp {
                    op: if mnemonic == "cmn" { BinOp::Add } else { BinOp::Sub },
                    lhs: Box::new(a),
                    rhs: Box::new(b),
                },
            });
            *flag_temp = Some(Value::var(temp));
        }
        "b" => {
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
        "bl" => lift_call(insn, ctx, default_width, ops),
        "bx" => {
            // bx lr = return; bx reg = indirect jump.
            let is_lr = insn.operands_text().contains("lr");
            if is_lr {
                ops.push(IrOp::Return {
                    values: vec![Value::var(reg_varnode("lr", 32))],
                });
            } else {
                ops.push(side_effect(insn));
            }
        }
        "blr" => lift_call(insn, ctx, default_width, ops),
        "br" => ops.push(side_effect(insn)),
        "ret" => {
            let values = ctx
                .return_register()
                .map(|r| vec![Value::var(reg_varnode(&r, default_width))])
                .unwrap_or_default();
            ops.push(IrOp::Return { values });
        }
        "cbz" | "cbnz" => {
            let (Some(src_op), Some(_target)) =
                (insn.operands.first(), insn.branch_target)
            else {
                ops.push(side_effect(insn));
                return;
            };
            let Some(v) = operand_value(src_op, default_width) else {
                ops.push(side_effect(insn));
                return;
            };
            match ctx.block_id_for(_target.as_u64()) {
                Some(target) => ops.push(IrOp::Branch {
                    cond: Some(Value::UnaryOp {
                        op: if mnemonic == "cbz" {
                            UnaryOp::IsZero
                        } else {
                            UnaryOp::IsNotZero
                        },
                        value: Box::new(v),
                    }),
                    target,
                }),
                None => ops.push(side_effect(insn)),
            }
        }
        "ldr" | "str" => lift_ldst(insn, ctx, default_width, ops),
        "ldp" | "stp" => lift_ldst_pair(insn, ctx, default_width, ops),
        "adr" | "adrp" => {
            // Copy-immediate of the (already evaluated) imm operand.
            if let (Some(dst_op), Some(src_op)) =
                (insn.operands.first(), insn.operands.get(1))
            {
                match (dst_op, operand_value(src_op, default_width)) {
                    (Operand::Register { name }, Some(v)) => ops.push(IrOp::Copy {
                        dst: reg_varnode(name, default_width),
                        src: v,
                    }),
                    _ => ops.push(side_effect(insn)),
                }
            } else {
                ops.push(side_effect(insn));
            }
        }
        m if m.starts_with("b.") => {
            // Conditional branch on last cmp temp (App. D.2 shape).
            match (flag_temp.clone(), insn.branch_target) {
                (Some(flag), Some(t)) => match ctx.block_id_for(t.as_u64()) {
                    Some(target) => ops.push(IrOp::Branch {
                        cond: Some(cond_suffix(&m[2..], flag)),
                        target,
                    }),
                    None => ops.push(side_effect(insn)),
                },
                _ => ops.push(side_effect(insn)),
            }
        }
        _ => ops.push(side_effect(insn)),
    }
}

fn cond_suffix(suffix: &str, flag: Value) -> Value {
    let zero = || Value::const_u(0, 64);
    let un = |op: UnaryOp, v: Value| Value::UnaryOp {
        op,
        value: Box::new(v),
    };
    let bin = |op: BinOp, lhs: Value, rhs: Value| Value::BinOp {
        op,
        lhs: Box::new(lhs),
        rhs: Box::new(rhs),
    };
    match suffix {
        "eq" => un(UnaryOp::IsZero, flag),
        "ne" => un(UnaryOp::IsNotZero, flag),
        "gt" => bin(BinOp::Slt, zero(), flag),
        "ge" => bin(BinOp::Sle, zero(), flag),
        "lt" => bin(BinOp::Slt, flag, zero()),
        "le" => bin(BinOp::Sle, flag, zero()),
        "hi" => un(UnaryOp::IsNotZero, flag),
        "ls" => un(UnaryOp::IsZero, flag),
        "hs" | "cs" => un(UnaryOp::IsNotZero, flag),
        "lo" | "cc" => un(UnaryOp::IsZero, flag),
        _ => un(UnaryOp::IsNotZero, flag),
    }
}

fn dst_varnode(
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

fn lift_mov_like(
    insn: &Instruction,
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
    match dst_varnode(dst_op, insn, 64, default_width) {
        Some(dst) => ops.push(IrOp::Copy { dst, src }),
        None => ops.push(side_effect(insn)),
    }
}

/// Three-operand ALU forms (add x0, x1, #1 / add x0, x1, x2).
/// Two-operand Thumb forms (adds r0, #1) fold to dst = dst op src.
fn lift_alu3(
    insn: &Instruction,
    op: BinOp,
    ctx: &mut Ctx,
    default_width: u32,
    ops: &mut Vec<IrOp>,
) {
    match insn.operands.len() {
        3 => {
            let (dst_op, a_op, b_op) = (
                &insn.operands[0],
                &insn.operands[1],
                &insn.operands[2],
            );
            let (mut p1, a) = match load_value(a_op, insn, ctx, 64, default_width) {
                Some(v) => v,
                None => {
                    ops.push(side_effect(insn));
                    return;
                }
            };
            ops.append(&mut p1);
            let (mut p2, b) = match load_value(b_op, insn, ctx, 64, default_width) {
                Some(v) => v,
                None => {
                    ops.push(side_effect(insn));
                    return;
                }
            };
            ops.append(&mut p2);
            match dst_varnode(dst_op, insn, 64, default_width) {
                Some(dst) => ops.push(IrOp::Copy {
                    dst,
                    src: Value::BinOp {
                        op,
                        lhs: Box::new(a),
                        rhs: Box::new(b),
                    },
                }),
                None => ops.push(side_effect(insn)),
            }
        }
        2 => {
            let (dst_op, b_op) = (&insn.operands[0], &insn.operands[1]);
            let (mut p1, cur) = match load_value(dst_op, insn, ctx, 64, default_width) {
                Some(v) => v,
                None => {
                    ops.push(side_effect(insn));
                    return;
                }
            };
            ops.append(&mut p1);
            let (mut p2, b) = match load_value(b_op, insn, ctx, 64, default_width) {
                Some(v) => v,
                None => {
                    ops.push(side_effect(insn));
                    return;
                }
            };
            ops.append(&mut p2);
            match dst_varnode(dst_op, insn, 64, default_width) {
                Some(dst) => ops.push(IrOp::Copy {
                    dst,
                    src: Value::BinOp {
                        op,
                        lhs: Box::new(cur),
                        rhs: Box::new(b),
                    },
                }),
                None => ops.push(side_effect(insn)),
            }
        }
        _ => ops.push(side_effect(insn)),
    }
}

fn lift_ldst(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    ops: &mut Vec<IrOp>,
) {
    let (Some(reg_op), Some(mem_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    let Operand::Register { name } = reg_op else {
        ops.push(side_effect(insn));
        return;
    };
    let width = super::reg_slice(name, default_width).2;
    let dst = reg_varnode(name, default_width);
    if insn.mnemonic.starts_with("ldr") || insn.mnemonic.starts_with("ldur") {
        let (mut pre, addr) = match load_value(mem_op, insn, ctx, width, default_width) {
            Some(v) => v,
            None => {
                ops.push(side_effect(insn));
                return;
            }
        };
        // load_value on Memory already emitted Load into temp; but for
        // ldr we want the register itself as destination. When mem_op is
        // Memory, load_value returned a temp Load — replace dst.
        ops.append(&mut pre);
        if let Some(last) = ops.last_mut() {
            if let IrOp::Load { dst: temp, .. } = last {
                *temp = dst.clone();
                return;
            }
        }
        ops.push(IrOp::Load {
            dst,
            src: addr,
        });
    } else {
        // str reg, [mem]
        let src = Value::var(dst);
        match dst_varnode(mem_op, insn, width, default_width) {
            Some(addr_node) => ops.push(IrOp::Store {
                dst: Value::var(addr_node),
                src,
            }),
            None => ops.push(side_effect(insn)),
        }
    }
}

fn lift_ldst_pair(
    insn: &Instruction,
    ctx: &mut Ctx,
    default_width: u32,
    ops: &mut Vec<IrOp>,
) {
    // stp/ldp rA, rB, [mem] (optionally with writeback — noted).
    if insn.operands.len() < 3 {
        ops.push(side_effect(insn));
        return;
    }
    let is_load = insn.mnemonic.starts_with("ldp");
    let mem_op = &insn.operands[2];
    let width = 64;
    let addr_node = match dst_varnode(mem_op, insn, width, default_width) {
        Some(n) => n,
        None => {
            ops.push(side_effect(insn));
            return;
        }
    };
    for reg_op in &insn.operands[..2] {
        let Operand::Register { name } = reg_op else {
            ops.push(side_effect(insn));
            return;
        };
        let reg = reg_varnode(name, default_width);
        if is_load {
            ops.push(IrOp::Load {
                dst: reg,
                src: Value::var(addr_node.clone()),
            });
        } else {
            ops.push(IrOp::Store {
                dst: Value::var(addr_node.clone()),
                src: Value::var(reg),
            });
        }
    }
    let _ = ctx;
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
    let target = if matches!(insn.flow, FlowKind::IndirectCall) {
        match insn.operands.first() {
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
        }
    } else {
        match insn.branch_target {
            Some(t) => crate::CallTarget::Direct(shared_types::AddrRef::new(
                insn.address.image,
                insn.address.space,
                t,
            )),
            None => {
                ops.push(side_effect(insn));
                return;
            }
        }
    };
    ops.push(IrOp::Call {
        target,
        args,
        rets,
        noreturn: false,
    });
}
