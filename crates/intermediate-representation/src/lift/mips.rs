//! MIPS lifter (PLAN-1 PHASE-07.02): ALU/load/store subset.
//!
//! Control transfers (`beq`/`j`/`jal`/`jr`/…) stay `SideEffect` for now:
//! MIPS delay slots execute after the branch instruction, and the
//! normalised block model must consume branch+delay-slot as a unit before
//! control flow can be lifted soundly (see architecture-misc contract).

use super::{
    abi_params_returns, block_instructions, block_shells, finish, load_value, memory_varnode,
    operand_value, reg_varnode, side_effect, Ctx, LiftInput,
};
use crate::{BinOp, CastKind, IrFunction, IrOp, UnaryOp, Value};
use architecture_core::{Instruction, Operand};

/// Lift MIPS instructions: integer ALU + loads/stores modelled precisely;
/// control transfers remain `SideEffect` until the delay-slot block model
/// lands (see module docs).
pub fn lift_mips(provider_id: &str, input: &LiftInput<'_>) -> IrFunction {
    let width = if provider_id == "mips64" { 64 } else { 32 };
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
            lift_insn(insn, &mut ctx, width, &mut ops);
        }
        block.instrs = ops;
    }
    let (params, returns, var_confidence) = abi_params_returns(input.abi, width);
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
        "move" | "li" => lift_copy(insn, ctx, width, ops),
        "nor" => lift_nor(insn, ctx, width, ops),
        "lb" | "lh" | "lw" | "ld" | "lbu" | "lhu" | "lwu" => lift_load(insn, ctx, width, ops),
        "sb" | "sh" | "sw" | "sd" => lift_store(insn, ctx, width, ops),
        _ => ops.push(side_effect(insn)),
    }
}

fn immediate_alu_op(mnemonic: &str) -> Option<BinOp> {
    Some(match mnemonic {
        "addi" | "addiu" => BinOp::Add,
        "andi" => BinOp::And,
        "ori" => BinOp::Or,
        "xori" => BinOp::Xor,
        "slti" => BinOp::Slt,
        "sltiu" => BinOp::Ult,
        "sll" => BinOp::Shl,
        "srl" => BinOp::Shr,
        "sra" => BinOp::AShr,
        _ => return None,
    })
}

fn register_alu_op(mnemonic: &str) -> Option<BinOp> {
    Some(match mnemonic {
        "add" | "addu" => BinOp::Add,
        "sub" | "subu" => BinOp::Sub,
        "and" => BinOp::And,
        "or" => BinOp::Or,
        "xor" => BinOp::Xor,
        "slt" => BinOp::Slt,
        "sltu" => BinOp::Ult,
        "sllv" => BinOp::Shl,
        "srlv" => BinOp::Shr,
        "srav" => BinOp::AShr,
        "mul" => BinOp::Mul,
        "div" => BinOp::SDiv,
        "divu" => BinOp::UDiv,
        _ => return None,
    })
}

fn is_zero_reg(name: &str) -> bool {
    matches!(name, "zero" | "x0" | "$zero")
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
    let Some(dst) = register_name(dst_op).map(ToOwned::to_owned) else {
        ops.push(side_effect(insn));
        return;
    };
    if !matches!(src_op, Operand::Register { .. } | Operand::Immediate { .. }) {
        ops.push(side_effect(insn));
        return;
    }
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

fn lift_nor(insn: &Instruction, ctx: &mut Ctx, width: u32, ops: &mut Vec<IrOp>) {
    if insn.operands.len() != 3 {
        ops.push(side_effect(insn));
        return;
    }
    let Some(dst) = register_name(&insn.operands[0]).map(ToOwned::to_owned) else {
        ops.push(side_effect(insn));
        return;
    };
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
        Value::UnaryOp {
            op: UnaryOp::Not,
            value: Box::new(Value::BinOp {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            }),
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
    // `operand_value` is used for symmetry with other lifters; the stored
    // value is the source register itself.
    let _ = operand_value(src_op, width);
    ops.push(IrOp::Store {
        dst: Value::var(addr_node),
        src: Value::var(reg_varnode(&src_name, width)),
    });
}

#[cfg(test)]
mod tests {
    use super::super::lift;
    use super::*;
    use architecture_core::{FlowKind, Instruction, Operand};
    use disassembler::BasicBlock;
    use crate::IrOp;
    use shared_types::{AddressSpaceId, AddrRef, Confidence, FunctionId, ImageId, Rva};

    fn reg(name: &str) -> Operand {
        Operand::Register {
            name: name.to_string(),
        }
    }

    fn imm(value: i128) -> Operand {
        Operand::Immediate { value }
    }

    fn mem(base: &str, disp: i64) -> Operand {
        Operand::Memory {
            base: Some(base.to_string()),
            index: None,
            scale: 1,
            disp,
            segment: None,
        }
    }

    fn insn(rva: u64, mnemonic: &str, operands: Vec<Operand>, flow: FlowKind) -> Instruction {
        Instruction {
            address: AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(rva)),
            size: 4,
            mnemonic: mnemonic.to_string(),
            operands,
            flow,
            branch_target: None,
            confidence: Confidence::High,
            rationale: "test".into(),
        }
    }

    fn lift_sample(instructions: Vec<Instruction>) -> IrFunction {
        let entry = instructions[0].address;
        let end = Rva(entry.rva.as_u64() + 4 * instructions.len() as u64);
        let blocks = vec![BasicBlock {
            start_rva: entry.rva,
            end_rva: end,
            successors: vec![],
        }];
        lift(
            "mips",
            &LiftInput {
                instructions: &instructions,
                blocks: &blocks,
                entry,
                function_id: FunctionId::new(),
                abi: None,
            },
        )
    }

    #[test]
    fn mips_alu_and_memory_subset_lifts_without_side_effects() {
        let f = lift_sample(vec![
            insn(0x1000, "addiu", vec![reg("$t0"), reg("$sp"), imm(-16)], FlowKind::Fallthrough),
            insn(0x1004, "addu", vec![reg("$v0"), reg("$t0"), reg("$a0")], FlowKind::Fallthrough),
            insn(0x1008, "lw", vec![reg("$t1"), mem("$v0", 0)], FlowKind::Fallthrough),
            insn(0x100c, "lbu", vec![reg("$t2"), mem("$v0", 1)], FlowKind::Fallthrough),
            insn(0x1010, "sw", vec![reg("$t1"), mem("$sp", 4)], FlowKind::Fallthrough),
        ]);
        assert_eq!(f.coverage().side_effects, 0, "coverage: {f:?}");
        let ops: Vec<&IrOp> = f.blocks.iter().flat_map(|block| &block.instrs).collect();
        assert!(ops.iter().any(|op| matches!(op, IrOp::Load { .. })));
        assert!(ops.iter().any(|op| matches!(op, IrOp::Store { .. })));
    }

    #[test]
    fn mips_branch_stays_visible_side_effect_until_delay_slot_model() {
        let mut branch = insn(
            0x1000,
            "beq",
            vec![reg("$v0"), reg("$zero"), Operand::RelativeBranch { target: Rva(0x1010) }],
            FlowKind::Jump { conditional: true },
        );
        branch.branch_target = Some(Rva(0x1010));
        let f = lift_sample(vec![branch]);
        assert_eq!(f.coverage().side_effects, 1, "coverage: {f:?}");
        assert!(f.blocks[0]
            .instrs
            .iter()
            .any(|op| matches!(op, IrOp::SideEffect { raw, .. } if raw.contains("beq"))));
    }
}
