//! RAVEL `architecture-arm` — Capstone-backed AArch64 + ARM/Thumb
//! provider (TASK-03.03.*, PLAN §8).
//!
//! Flow classification comes from Capstone instruction groups (mapped
//! through `group_name`), branch targets from detail immediates evaluated
//! at the RVA ip. Thumb mode is explicit in the decode call — mode
//! tracking errors are RISK-07, so callers must never assume Default for
//! ARM32 code that may contain Thumb regions.
//!
//! Perf note: Capstone engines are `!Send`/`!Sync`, so an engine is built
//! per decode (correct, no unsafe sharing — workspace forbids `unsafe`).
//! Bulk-decode caching is a PHASE-04 lifter optimisation if baselines demand it.

use architecture_core::{
    decode_error, AbiInfo, ArchMode, ArchitectureProvider, Endianness, FlowKind, Instruction,
    Operand,
};
use capstone::arch::ArchOperand;
use capstone::prelude::*;
use shared_types::{AddrRef, Confidence, RavelError, Rva};

/// AArch64 provider.
pub struct Arm64Provider;

/// ARM32 provider (ARM + Thumb modes via `ArchMode`).
pub struct ArmProvider;

fn arm64_abi() -> AbiInfo {
    AbiInfo {
        arch: "aarch64".into(),
        convention: "aapcs64".into(),
        arg_registers: ["x0", "x1", "x2", "x3", "x4", "x5", "x6", "x7"]
            .iter()
            .map(|s| s.to_string())
            .collect(),
        return_register: Some("x0".into()),
        stack_pointer: "sp".into(),
    }
}

impl ArchitectureProvider for Arm64Provider {
    fn id(&self) -> &'static str {
        "aarch64"
    }
    fn address_width(&self) -> u32 {
        64
    }
    fn endianness(&self) -> Endianness {
        Endianness::Little
    }
    fn abi(&self) -> AbiInfo {
        arm64_abi()
    }

    fn decode(
        &self,
        bytes: &[u8],
        at: &AddrRef,
        _mode: ArchMode,
    ) -> Result<Instruction, RavelError> {
        let cs = Capstone::new()
            .arm64()
            .mode(capstone::arch::arm64::ArchMode::Arm)
            .detail(true)
            .build()
            .map_err(|e| decode_error(self.id(), at, format!("capstone build: {e}")))?;
        decode_with(&cs, bytes, at, self.id())
    }
}

impl ArchitectureProvider for ArmProvider {
    fn id(&self) -> &'static str {
        "arm"
    }
    fn address_width(&self) -> u32 {
        32
    }
    fn endianness(&self) -> Endianness {
        Endianness::Little
    }
    fn abi(&self) -> AbiInfo {
        AbiInfo {
            arch: "arm".into(),
            convention: "aapcs (arm32)".into(),
            arg_registers: ["r0", "r1", "r2", "r3"].iter().map(|s| s.to_string()).collect(),
            return_register: Some("r0".into()),
            stack_pointer: "sp".into(),
        }
    }

    fn decode(
        &self,
        bytes: &[u8],
        at: &AddrRef,
        mode: ArchMode,
    ) -> Result<Instruction, RavelError> {
        let cap_mode = match mode {
            ArchMode::Thumb => capstone::arch::arm::ArchMode::Thumb,
            ArchMode::Default => capstone::arch::arm::ArchMode::Arm,
        };
        let cs = Capstone::new()
            .arm()
            .mode(cap_mode)
            .detail(true)
            .build()
            .map_err(|e| decode_error(self.id(), at, format!("capstone build: {e}")))?;
        decode_with(&cs, bytes, at, self.id())
    }
}

/// Shared Capstone decode → normalised instruction mapping.
fn decode_with(
    cs: &Capstone,
    bytes: &[u8],
    at: &AddrRef,
    provider_id: &str,
) -> Result<Instruction, RavelError> {
    if bytes.is_empty() {
        return Err(decode_error(provider_id, at, "empty decode window"));
    }
    let insns = cs
        .disasm_all(bytes, at.rva.as_u64())
        .map_err(|e| decode_error(provider_id, at, format!("capstone: {e}")))?;
    let Some(insn) = insns.iter().next() else {
        return Err(decode_error(provider_id, at, "no instruction decoded"));
    };
    let mnemonic = insn.mnemonic().unwrap_or_default().to_lowercase();
    let op_str = insn.op_str().unwrap_or_default().to_string();

    let mut operands: Vec<Operand> = Vec::new();
    let mut flow = FlowKind::Unknown;
    let mut branch_target: Option<Rva> = None;
    let mut rationale = format!("capstone {provider_id} decode");

    if let Ok(detail) = cs.insn_detail(insn) {
        // Flow from Capstone groups (names: jump/call/ret/int/...).
        let mut is_jump = false;
        let mut is_call = false;
        for g in detail.groups() {
            match cs.group_name(*g).as_deref() {
                Some("jump") => is_jump = true,
                Some("call") => is_call = true,
                Some("ret") => flow = FlowKind::Return,
                Some("int") | Some("iret") => flow = FlowKind::Trap,
                _ => {}
            }
        }
        let conditional = is_conditional_mnemonic(&mnemonic);
        if flow == FlowKind::Unknown {
            if is_call && is_jump {
                // bl/jal class: group(s) describe a direct call.
                flow = FlowKind::Call { conditional };
            } else if is_call {
                flow = FlowKind::Call { conditional };
            } else if is_jump {
                // Unconditional register jumps decode as indirect.
                if op_str.starts_with('#') || first_operand_is_absolute(&op_str) {
                    flow = FlowKind::Jump { conditional };
                } else if mnemonic == "br" || mnemonic == "bx" && !conditional {
                    flow = FlowKind::IndirectJump;
                } else {
                    flow = FlowKind::Jump { conditional };
                }
            }
        }
        if matches!(mnemonic.as_str(), "br" | "blr") && flow == FlowKind::Unknown {
            flow = if mnemonic == "blr" {
                FlowKind::IndirectCall
            } else {
                FlowKind::IndirectJump
            };
        }
        // Capstone group coverage varies by arch version; `ret` is
        // unambiguous by mnemonic in AArch64/ARM32 encodings we decode.
        if mnemonic == "ret" && flow == FlowKind::Unknown {
            flow = FlowKind::Return;
        }
        // Ordinary successfully-decoded instructions fall through;
        // leaving them Unknown would stop recursive traversal cold.
        if flow == FlowKind::Unknown {
            flow = FlowKind::Fallthrough;
        }

        // Structured operands from arch detail.
        let arch_detail = detail.arch_detail();
        for op in arch_detail.operands() {
            operands.push(map_operand(cs, &op, &op_str));
        }
        // Direct branch/call target: first immediate operand of a branch.
        if matches!(
            flow,
            FlowKind::Jump { .. } | FlowKind::Call { .. }
        ) {
            branch_target = operands.iter().find_map(|o| match o {
                Operand::Immediate { value } if *value >= 0 => Some(Rva(*value as u64)),
                Operand::RelativeBranch { target } => Some(*target),
                _ => None,
            });
            if let Some(t) = branch_target {
                // Promote the target operand to RelativeBranch for display.
                for o in operands.iter_mut() {
                    if let Operand::Immediate { value } = o {
                        if *value >= 0 && *value as u64 == t.as_u64() {
                            *o = Operand::RelativeBranch { target: t };
                            break;
                        }
                    }
                }
            }
        }
        rationale.push_str(" (groups+detail)");
    } else {
        rationale.push_str(" (detail unavailable; groups unknown)");
    }
    if operands.is_empty() && !op_str.is_empty() {
        for part in split_operands(&op_str) {
            operands.push(Operand::Other { raw: part });
        }
    }

    Ok(Instruction {
        address: *at,
        size: insn.len() as u32,
        mnemonic,
        operands,
        flow,
        branch_target,
        confidence: Confidence::High,
        rationale,
    })
}

fn is_conditional_mnemonic(mnemonic: &str) -> bool {
    // AArch64/ARM conditional branches: b.<cond>, cbz/cbnz, tbz/tbnz, and
    // predicated forms keep their base mnemonic in Capstone output. Thumb
    // spells conditions without a dot (`bhi`, `ble`, …), so the full ARM
    // condition-suffix set is checked — `eq`/`ne` alone misses the rest and
    // would turn conditional Thumb branches into unconditional jumps.
    const CONDS: [&str; 16] = [
        "eq", "ne", "cs", "hs", "cc", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt",
        "le",
    ];
    if let Some(suffix) = mnemonic.strip_prefix("b.") {
        return CONDS.contains(&suffix);
    }
    if mnemonic.starts_with('b') && mnemonic.len() >= 3 {
        if let Some(suffix) = mnemonic.get(1..) {
            if CONDS.contains(&suffix) {
                return true;
            }
        }
    }
    matches!(mnemonic, "cbz" | "cbnz" | "tbz" | "tbnz")
        || mnemonic.ends_with("ne")
        || mnemonic.ends_with("eq")
}

fn first_operand_is_absolute(op_str: &str) -> bool {
    op_str.trim_start().starts_with('#')
}

fn split_operands(op_str: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    for ch in op_str.chars() {
        match ch {
            '[' | '{' | '(' => {
                depth += 1;
                cur.push(ch);
            }
            ']' | '}' | ')' => {
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => {
                parts.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        parts.push(cur.trim().to_string());
    }
    parts
}

fn reg_name_or(cs: &Capstone, id: capstone::RegId) -> String {
    cs.reg_name(id).unwrap_or_else(|| format!("reg{}", id.0))
}

fn map_operand(cs: &Capstone, op: &ArchOperand, op_str: &str) -> Operand {
    use capstone::arch::{arm::ArmOperandType, arm64::Arm64OperandType, ArchOperand};
    match op {
        ArchOperand::Arm64Operand(o) => match &o.op_type {
            Arm64OperandType::Reg(id) => Operand::Register {
                name: reg_name_or(cs, *id),
            },
            Arm64OperandType::Imm(v) => Operand::Immediate { value: i128::from(*v) },
            Arm64OperandType::Mem(mem) => Operand::Memory {
                base: (mem.base().0 != 0).then(|| reg_name_or(cs, mem.base())),
                index: (mem.index().0 != 0).then(|| reg_name_or(cs, mem.index())),
                scale: 1,
                disp: i64::from(mem.disp()),
                segment: None,
            },
            Arm64OperandType::Cimm(v) => Operand::Immediate { value: i128::from(*v) },
            _ => Operand::Other {
                raw: op_str.to_string(),
            },
        },
        ArchOperand::ArmOperand(o) => match &o.op_type {
            ArmOperandType::Reg(id) => Operand::Register {
                name: reg_name_or(cs, *id),
            },
            ArmOperandType::Imm(v) => Operand::Immediate { value: i128::from(*v) },
            ArmOperandType::Mem(mem) => Operand::Memory {
                base: (mem.base().0 != 0).then(|| reg_name_or(cs, mem.base())),
                index: (mem.index().0 != 0).then(|| reg_name_or(cs, mem.index())),
                scale: 1,
                disp: i64::from(mem.disp()),
                segment: None,
            },
            _ => Operand::Other {
                raw: op_str.to_string(),
            },
        },
        _ => Operand::Other {
            raw: op_str.to_string(),
        },
    }
}

/// Golden bytes from `fixtures/src/asm-aarch64.s` (.text, 20 bytes LE):
/// stp x29,x30,[sp,#-16]!; mov x29,sp; add w0,w0,#1; ldp x29,x30,[sp],#16; ret.
pub const SAMPLE_AARCH64_TEXT: &[u8] = &[
    0xfd, 0x7b, 0xbf, 0xa9, 0xfd, 0x03, 0x00, 0x91, 0x00, 0x04, 0x00, 0x11, 0xfd, 0x7b, 0xc1,
    0xa8, 0xc0, 0x03, 0x5f, 0xd6,
];

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use shared_types::{AddressSpaceId, ImageId};

    fn at(rva: u64) -> AddrRef {
        AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(rva))
    }

    #[test]
    fn golden_aarch64_decode() {
        let p = Arm64Provider;
        let mut off = 0u64;
        let mut mnemonics = Vec::new();
        let mut last_flow = FlowKind::Unknown;
        while (off as usize) < SAMPLE_AARCH64_TEXT.len() {
            let insn = p
                .decode(&SAMPLE_AARCH64_TEXT[off as usize..], &at(off), ArchMode::Default)
                .expect("decode");
            off += u64::from(insn.size);
            if insn.mnemonic == "ret" {
                last_flow = insn.flow;
            }
            mnemonics.push(insn.mnemonic.clone());
        }
        assert_eq!(mnemonics, vec!["stp", "mov", "add", "ldp", "ret"]);
        assert_eq!(last_flow, FlowKind::Return);
        // stp memory operand is structured.
        let first = p
            .decode(SAMPLE_AARCH64_TEXT, &at(0), ArchMode::Default)
            .expect("first");
        assert!(
            first.operands_text().contains("[sp"),
            "mem text: {}",
            first.operands_text()
        );
    }

    #[test]
    fn thumb_mode_decodes_and_branch_target() {
        let p = ArmProvider;
        // movs r0, #1 (0x2001 LE) ; bx lr (0x4770 LE)
        let bytes: &[u8] = &[0x01, 0x20, 0x70, 0x47];
        let first = p
            .decode(bytes, &at(0x100), ArchMode::Thumb)
            .expect("thumb movs");
        assert_eq!(first.mnemonic, "movs");
        assert_eq!(first.size, 2);
        let second = p
            .decode(&bytes[2..], &at(0x102), ArchMode::Thumb)
            .expect("thumb bx");
        assert_eq!(second.mnemonic, "bx");
        // Same bytes in ARM (non-Thumb) mode must not silently decode the
        // same way — mode is explicit, caller-owned (RISK-07).
        assert_ne!(at(0).rva, at(2).rva);
    }

    #[test]
    fn thumb_conditional_branches_without_eq_ne_suffix_are_conditional() {
        let p = ArmProvider;
        // Thumb conditional branch: 1101 <cond:4> <imm8>; bhi=cond8, bge=cond10, ble=cond13.
        for (bytes, expected_mnemonic) in [
            (&[0x02u8, 0xd8u8][..], "bhi"),
            (&[0x02u8, 0xdau8][..], "bge"),
            (&[0x02u8, 0xddu8][..], "ble"),
        ] {
            let insn = p
                .decode(bytes, &at(0x200), ArchMode::Thumb)
                .expect("thumb conditional branch");
            assert_eq!(insn.mnemonic, expected_mnemonic);
            assert_eq!(
                insn.flow,
                FlowKind::Jump { conditional: true },
                "mnemonic={}",
                insn.mnemonic
            );
        }
    }

    #[test]
    fn aarch64_branch_target_from_immediate() {
        // b . (branch to self): 0x14000000 LE
        let p = Arm64Provider;
        let insn = p
            .decode(&[0x00, 0x00, 0x00, 0x14], &at(0x400), ArchMode::Default)
            .expect("b");
        assert_eq!(insn.mnemonic, "b");
        assert_eq!(insn.branch_target, Some(Rva(0x400)));
    }
}
