//! RISC-V lifter over normalised instructions (TASK-04.02.003 advanced).
//!
//! Modelled subset: RV32I/RV64I integer ALU (register and immediate),
//! loads with explicit sign/zero extension, stores, conditional branches
//! (including `beqz`/`bnez` pseudos), `jal`/`jalr` calls, `j`, and `ret`.
//! Word-suffix RV64 forms (`addw`, `sllw`, …), compressed-specific
//! semantics beyond the normalised mnemonics, FP/atomic/CSR/system
//! instructions, and multiply-divide remainders remain visible
//! `SideEffect`s instead of being silently approximated.

use super::{
    abi_params_returns, address_expr, block_instructions, block_shells, finish, load_value,
    memory_varnode, operand_value, reg_varnode, side_effect, Ctx, LiftInput,
};
use crate::{BinOp, CallTarget, CastKind, IrFunction, IrOp, UnaryOp, Value};
use architecture_core::{Instruction, Operand};
use shared_types::Confidence;

/// Dispatch: real RISC-V lifter for riscv32/riscv64, generic SideEffect
/// preservation for other hook architectures (MIPS/PowerPC).
pub fn lift_generic(provider_id: &str, input: &LiftInput<'_>) -> IrFunction {
    if matches!(provider_id, "riscv32" | "riscv64") {
        return lift_riscv(provider_id, input);
    }
    let mut blocks = block_shells(input);
    let mut sorted_blocks: Vec<(u64, u64)> = input
        .blocks
        .iter()
        .map(|b| (b.start_rva.as_u64(), b.end_rva.as_u64()))
        .collect();
    sorted_blocks.sort();
    for (range, block) in sorted_blocks.iter().zip(blocks.iter_mut()) {
        block.instrs = block_instructions(input.instructions, *range)
            .iter()
            .map(|i| side_effect(i))
            .collect();
    }
    finish(
        input,
        blocks,
        Vec::new(),
        Vec::new(),
        Confidence::Unknown,
        vec![format!(
            "no IR lifter for {provider_id} yet (PHASE-04 hook); instructions preserved as SideEffect"
        )],
    )
}

fn lift_riscv(provider_id: &str, input: &LiftInput<'_>) -> IrFunction {
    let default_width = if provider_id == "riscv32" { 32 } else { 64 };
    let mut ctx = Ctx::new(input);
    let mut blocks = block_shells(input);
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
            lift_insn(insn, &mut ctx, default_width, &mut ops);
        }
        block.instrs = ops;
    }
    let (params, returns, var_confidence) = abi_params_returns(input.abi, default_width);
    finish(input, blocks, params, returns, var_confidence, Vec::new())
}

fn lift_insn(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    let mnemonic = insn.mnemonic.as_str();
    if let Some(op) = immediate_alu_op(mnemonic) {
        lift_alu3(insn, op, ctx, width, ops);
        return;
    }
    if let Some(op) = register_alu_op(mnemonic) {
        lift_alu3(insn, op, ctx, width, ops);
        return;
    }
    match mnemonic {
        "nop" => {}
        "mv" | "li" => lift_copy(insn, ctx, width, ops),
        "lb" | "lh" | "lw" | "ld" | "lbu" | "lhu" | "lwu" => lift_load(insn, ctx, width, ops),
        "sb" | "sh" | "sw" | "sd" => lift_store(insn, ctx, width, ops),
        "beq" | "bne" | "blt" | "bge" | "bltu" | "bgeu" | "bgt" | "ble" | "bgtu" | "bleu" => {
            lift_branch3(insn, ctx, width, ops)
        }
        "beqz" | "bnez" => lift_branch_zero(insn, ctx, width, ops),
        "jal" => lift_jal(insn, ctx, width, ops),
        "jalr" => lift_jalr(insn, ctx, width, ops),
        "j" => lift_jump(insn, ctx, ops),
        "ret" => {
            let reg = ctx.return_register().unwrap_or_else(|| "a0".into());
            ops.push(IrOp::Return {
                values: vec![Value::var(reg_varnode(&reg, width))],
            });
        }
        _ => ops.push(side_effect(insn)),
    }
}

fn immediate_alu_op(mnemonic: &str) -> Option<BinOp> {
    Some(match mnemonic {
        "addi" => BinOp::Add,
        "xori" => BinOp::Xor,
        "ori" => BinOp::Or,
        "andi" => BinOp::And,
        "slli" => BinOp::Shl,
        "srli" => BinOp::Shr,
        "srai" => BinOp::AShr,
        "slti" => BinOp::Slt,
        "sltiu" => BinOp::Ult,
        _ => return None,
    })
}

fn register_alu_op(mnemonic: &str) -> Option<BinOp> {
    Some(match mnemonic {
        "add" => BinOp::Add,
        "sub" => BinOp::Sub,
        "and" => BinOp::And,
        "or" => BinOp::Or,
        "xor" => BinOp::Xor,
        "sll" => BinOp::Shl,
        "srl" => BinOp::Shr,
        "sra" => BinOp::AShr,
        "slt" => BinOp::Slt,
        "sltu" => BinOp::Ult,
        "mul" => BinOp::Mul,
        "div" => BinOp::SDiv,
        "divu" => BinOp::UDiv,
        _ => return None,
    })
}

fn is_zero_reg(name: &str) -> bool {
    matches!(name, "zero" | "x0")
}

fn register_name(op: &Operand) -> Option<&str> {
    match op {
        Operand::Register { name } => Some(name),
        _ => None,
    }
}

fn value_operand(
    op: &Operand,
    insn: &Instruction,
    ctx: &mut Ctx,
    width: u32,
    ops: &mut Vec<IrOp>,
) -> Option<Value> {
    let (mut pre, value) = load_value(op, insn, ctx, width, width)?;
    ops.append(&mut pre);
    Some(value)
}

fn push_copy_reg(ops: &mut Vec<IrOp>, dst: &str, src: Value, width: u32) {
    if !is_zero_reg(dst) {
        ops.push(IrOp::Copy {
            dst: reg_varnode(dst, width),
            src,
        });
    }
}

fn lift_copy(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    let (Some(dst_op), Some(src_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    let Some(dst) = register_name(dst_op) else {
        ops.push(side_effect(insn));
        return;
    };
    if !matches!(src_op, Operand::Register { .. } | Operand::Immediate { .. }) {
        ops.push(side_effect(insn));
        return;
    }
    let dst = dst.to_owned();
    match value_operand(src_op, insn, ctx, width, ops) {
        Some(src) => push_copy_reg(ops, &dst, src, width),
        None => ops.push(side_effect(insn)),
    }
}

fn lift_alu3(insn: &Instruction, op: BinOp, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    if insn.operands.len() != 3 {
        ops.push(side_effect(insn));
        return;
    }
    let Some(dst) = register_name(&insn.operands[0]).map(ToOwned::to_owned) else {
        ops.push(side_effect(insn));
        return;
    };
    if !insn.operands[1..]
        .iter()
        .all(|operand| matches!(operand, Operand::Register { .. } | Operand::Immediate { .. }))
    {
        ops.push(side_effect(insn));
        return;
    }
    let (Some(lhs), Some(rhs)) = (
        value_operand(&insn.operands[1], insn, ctx, width, ops),
        value_operand(&insn.operands[2], insn, ctx, width, ops),
    ) else {
        ops.push(side_effect(insn));
        return;
    };
    push_copy_reg(
        ops,
        &dst,
        Value::BinOp {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        },
        width,
    );
}

fn load_shape(mnemonic: &str) -> Option<(u32, bool)> {
    Some(match mnemonic {
        "lb" => (8, true),
        "lh" => (16, true),
        "lw" => (32, true),
        "ld" => (64, true),
        "lbu" => (8, false),
        "lhu" => (16, false),
        "lwu" => (32, false),
        _ => return None,
    })
}

fn store_width(mnemonic: &str) -> Option<u32> {
    Some(match mnemonic {
        "sb" => 8,
        "sh" => 16,
        "sw" => 32,
        "sd" => 64,
        _ => return None,
    })
}

fn lift_load(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    let (Some(dst_op), Some(mem_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    let (Some(dst), Some((bits, signed))) = (
        register_name(dst_op).map(ToOwned::to_owned),
        load_shape(&insn.mnemonic),
    ) else {
        ops.push(side_effect(insn));
        return;
    };
    if !matches!(mem_op, Operand::Memory { .. }) {
        ops.push(side_effect(insn));
        return;
    }
    let Some((mut pre, addr)) = load_value(mem_op, insn, ctx, bits, width) else {
        ops.push(side_effect(insn));
        return;
    };
    ops.append(&mut pre);
    if is_zero_reg(&dst) {
        return;
    }
    let src = if bits < width {
        Value::Cast {
            cast: if signed {
                CastKind::SignExtend
            } else {
                CastKind::ZeroExtend
            },
            to_width: width,
            from: Box::new(addr),
        }
    } else {
        addr
    };
    push_copy_reg(ops, &dst, src, width);
}

fn lift_store(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    let (Some(src_op), Some(mem_op)) = (insn.operands.first(), insn.operands.get(1)) else {
        ops.push(side_effect(insn));
        return;
    };
    let (Some(src_name), Some(bits)) = (
        register_name(src_op).map(ToOwned::to_owned),
        store_width(&insn.mnemonic),
    ) else {
        ops.push(side_effect(insn));
        return;
    };
    let _ = ctx;
    let Operand::Memory {
        base,
        index,
        scale,
        disp,
        ..
    } = mem_op
    else {
        ops.push(side_effect(insn));
        return;
    };
    let addr_node = memory_varnode(base, index, *scale, *disp, insn.address, bits, width);
    ops.push(IrOp::Store {
        dst: Value::var(addr_node),
        src: Value::var(reg_varnode(&src_name, width)),
    });
}

fn branch_condition(mnemonic: &str, lhs: Value, rhs: Value) -> Value {
    let bin = |op: BinOp, left: Value, right: Value| Value::BinOp {
        op,
        lhs: Box::new(left),
        rhs: Box::new(right),
    };
    match mnemonic {
        "beq" => bin(BinOp::Eq, lhs, rhs),
        "bne" => bin(BinOp::Ne, lhs, rhs),
        "blt" => bin(BinOp::Slt, lhs, rhs),
        "bge" => bin(BinOp::Sle, rhs, lhs),
        "bltu" => bin(BinOp::Ult, lhs, rhs),
        "bgeu" => bin(BinOp::Ule, rhs, lhs),
        "bgt" => bin(BinOp::Slt, rhs, lhs),
        "ble" => bin(BinOp::Sle, lhs, rhs),
        "bgtu" => bin(BinOp::Ult, rhs, lhs),
        _ => bin(BinOp::Ule, lhs, rhs),
    }
}

fn lift_branch3(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    if insn.operands.len() != 3 {
        ops.push(side_effect(insn));
        return;
    }
    let Some(target_rva) = insn.branch_target else {
        ops.push(side_effect(insn));
        return;
    };
    let (Some(lhs), Some(rhs)) = (
        value_operand(&insn.operands[0], insn, ctx, width, ops),
        value_operand(&insn.operands[1], insn, ctx, width, ops),
    ) else {
        ops.push(side_effect(insn));
        return;
    };
    match ctx.block_id_for(target_rva.as_u64()) {
        Some(target) => ops.push(IrOp::Branch {
            cond: Some(branch_condition(&insn.mnemonic, lhs, rhs)),
            target,
        }),
        None => ops.push(side_effect(insn)),
    }
}

fn lift_branch_zero(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    let (Some(src_op), Some(target_rva)) = (insn.operands.first(), insn.branch_target) else {
        ops.push(side_effect(insn));
        return;
    };
    let Some(src) = operand_value(src_op, width) else {
        ops.push(side_effect(insn));
        return;
    };
    match ctx.block_id_for(target_rva.as_u64()) {
        Some(target) => ops.push(IrOp::Branch {
            cond: Some(Value::UnaryOp {
                op: if insn.mnemonic == "beqz" {
                    UnaryOp::IsZero
                } else {
                    UnaryOp::IsNotZero
                },
                value: Box::new(src),
            }),
            target,
        }),
        None => ops.push(side_effect(insn)),
    }
}

fn lift_jump(insn: &Instruction, ctx: &Ctx, ops: &mut Vec<IrOp>) {
    let Some(target_rva) = insn.branch_target else {
        ops.push(side_effect(insn));
        return;
    };
    match ctx.block_id_for(target_rva.as_u64()) {
        Some(target) => ops.push(IrOp::Branch {
            cond: None,
            target,
        }),
        None => ops.push(side_effect(insn)),
    }
}

fn call_args(ctx: &Ctx, width: u32) -> Vec<Value> {
    ctx.arg_registers()
        .iter()
        .map(|reg| Value::var(reg_varnode(reg, width)))
        .collect()
}

fn lift_jal(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    let Some(target_rva) = insn.branch_target else {
        ops.push(side_effect(insn));
        return;
    };
    let rets = insn
        .operands
        .first()
        .and_then(register_name)
        .filter(|name| !is_zero_reg(name))
        .map(|name| reg_varnode(name, width))
        .into_iter()
        .collect();
    ops.push(IrOp::Call {
        target: CallTarget::Direct(shared_types::AddrRef::new(
            insn.address.image,
            insn.address.space,
            target_rva,
        )),
        args: call_args(ctx, width),
        rets,
        noreturn: false,
    });
}

fn lift_jalr(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    let (link, target) = match insn.operands.as_slice() {
        [Operand::Register { name: rd }, Operand::Register { name: rs1 }, Operand::Immediate { value }] => {
            let base = Value::var(reg_varnode(rs1, width));
            let target = if *value == 0 {
                base
            } else {
                let disp = operand_value(
                    &Operand::Immediate { value: *value },
                    width,
                )
                .unwrap_or_else(|| Value::const_u(0, width));
                Value::BinOp {
                    op: BinOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(disp),
                }
            };
            (rd.clone(), target)
        }
        [Operand::Register { name: rd }, Operand::Memory { base, index, scale, disp, .. }] => (
            rd.clone(),
            address_expr(base, index, *scale, *disp, width),
        ),
        [Operand::Register { name: rs1 }, Operand::Immediate { value }] => {
            let base = Value::var(reg_varnode(rs1, width));
            let disp = operand_value(&Operand::Immediate { value: *value }, width)
                .unwrap_or_else(|| Value::const_u(0, width));
            let target = if *value == 0 {
                base
            } else {
                Value::BinOp {
                    op: BinOp::Add,
                    lhs: Box::new(base),
                    rhs: Box::new(disp),
                }
            };
            ("ra".to_owned(), target)
        }
        _ => {
            ops.push(side_effect(insn));
            return;
        }
    };
    let rets = if is_zero_reg(&link) {
        Vec::new()
    } else {
        vec![reg_varnode(&link, width)]
    };
    ops.push(IrOp::Call {
        target: CallTarget::Indirect(target),
        args: call_args(ctx, width),
        rets,
        noreturn: false,
    });
}
