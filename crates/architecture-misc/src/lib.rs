//! RAVEL `architecture-misc` — Capstone-backed MIPS (32/64) and
//! PowerPC (32/64) providers (TASK-03.05.002/003, capability-gated).
//!
//! Semantics notes (load-bearing for the PHASE-04 lifter):
//! - **MIPS delay slots are intrinsic**: a branch/call and its delay-slot
//!   instruction execute as a unit (branch transfers *after* the slot).
//!   The normalised model keeps them as separate sequential instructions
//!   with the branch's flow marked on the branch itself; lifters must
//!   consume `branch + following instruction` together. This module
//!   documents the contract instead of hiding it.
//! - Both families default to **big-endian** Capstone engines (the
//!   historic network/firmware default). Little-endian MIPS/PPC images
//!   need an explicit provider variant — a PHASE-03.05 gate item, tracked
//!   in `docs/architecture/architecture-support.md`, never guessed here.

use architecture_core::{
    decode_error, AbiInfo, ArchMode, ArchitectureProvider, Endianness, FlowKind, Instruction,
    Operand,
};
use capstone::arch::ArchOperand;
use capstone::prelude::*;
use shared_types::{AddrRef, Confidence, RavelError, Rva};

/// MIPS provider (32 or 64 bit, big-endian engine).
#[derive(Clone, Copy, Debug)]
pub struct MipsProvider {
    bits: u32,
}

impl MipsProvider {
    /// MIPS provider for `bits` (32/64).
    pub fn new(bits: u32) -> Self {
        Self { bits }
    }
}

/// PowerPC provider (32 or 64 bit, big-endian engine).
#[derive(Clone, Copy, Debug)]
pub struct PpcProvider {
    bits: u32,
}

impl PpcProvider {
    /// PowerPC provider for `bits` (32/64).
    pub fn new(bits: u32) -> Self {
        Self { bits }
    }
}

fn reg_name(cs: &Capstone, id: capstone::RegId) -> String {
    cs.reg_name(id).unwrap_or_else(|| format!("reg{}", id.0))
}

fn first_imm(operands: &[Operand]) -> Option<Rva> {
    operands.iter().find_map(|o| match o {
        Operand::Immediate { value } if *value >= 0 => Some(Rva(*value as u64)),
        _ => None,
    })
}

fn promote_target(operands: &mut [Operand], target: Rva) {
    for o in operands.iter_mut() {
        if let Operand::Immediate { value } = o {
            if *value >= 0 && *value as u64 == target.as_u64() {
                *o = Operand::RelativeBranch { target };
                return;
            }
        }
    }
}

impl ArchitectureProvider for MipsProvider {
    fn id(&self) -> &'static str {
        if self.bits == 64 {
            "mips64"
        } else {
            "mips"
        }
    }
    fn address_width(&self) -> u32 {
        self.bits
    }
    fn endianness(&self) -> Endianness {
        Endianness::Big
    }
    fn abi(&self) -> AbiInfo {
        AbiInfo {
            arch: self.id().into(),
            convention: "o32/n64 (stack+reg args)".into(),
            arg_registers: ["$a0", "$a1", "$a2", "$a3"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            return_register: Some("$v0".into()),
            stack_pointer: "$sp".into(),
        }
    }

    fn decode(
        &self,
        bytes: &[u8],
        at: &AddrRef,
        _mode: ArchMode,
    ) -> Result<Instruction, RavelError> {
        if bytes.is_empty() {
            return Err(decode_error(self.id(), at, "empty decode window"));
        }
        let cap_mode = if self.bits == 64 {
            capstone::arch::mips::ArchMode::Mips64
        } else {
            capstone::arch::mips::ArchMode::Mips32R6
        };
        let cs = Capstone::new()
            .mips()
            .mode(cap_mode)
            .endian(capstone::Endian::Big)
            .detail(true)
            .build()
            .map_err(|e| decode_error(self.id(), at, format!("capstone build: {e}")))?;
        let insns = cs
            .disasm_all(bytes, at.rva.as_u64())
            .map_err(|e| decode_error(self.id(), at, format!("capstone: {e}")))?;
        let Some(insn) = insns.iter().next() else {
            return Err(decode_error(self.id(), at, "no instruction decoded"));
        };
        let mnemonic = insn.mnemonic().unwrap_or_default().to_lowercase();
        let op_str = insn.op_str().unwrap_or_default().to_string();
        let flow = match mnemonic.as_str() {
            "jal" => FlowKind::Call { conditional: false },
            "jalr" => FlowKind::IndirectCall,
            "j" => FlowKind::Jump { conditional: false },
            "jr" if op_str.contains("$ra") || op_str.contains("$31") => FlowKind::Return,
            "jr" => FlowKind::IndirectJump,
            "syscall" | "break" => FlowKind::Trap,
            m if m.starts_with('b') => FlowKind::Jump { conditional: true },
            _ => FlowKind::Fallthrough,
        };
        let mut operands: Vec<Operand> = Vec::new();
        if let Ok(detail) = cs.insn_detail(insn) {
            for op in detail.arch_detail().operands() {
                operands.push(map_mips_operand(&cs, &op, &op_str));
            }
        }
        if operands.is_empty() && !op_str.is_empty() {
            operands = op_str
                .split(", ")
                .map(|s| Operand::Other { raw: s.trim().to_string() })
                .collect();
        }
        let mut branch_target = None;
        if matches!(flow, FlowKind::Jump { .. } | FlowKind::Call { .. }) {
            branch_target = first_imm(&operands);
            if let Some(t) = branch_target {
                promote_target(&mut operands, t);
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
            rationale: format!(
                "capstone mips{}(be) decode; delay slot follows branch/call (lifter contract)",
                self.bits
            ),
        })
    }
}

fn map_mips_operand(cs: &Capstone, op: &ArchOperand, op_str: &str) -> Operand {
    use capstone::arch::mips::MipsOperand;
    match op {
        ArchOperand::MipsOperand(o) => match o {
            MipsOperand::Reg(id) => Operand::Register {
                name: reg_name(cs, *id),
            },
            MipsOperand::Imm(v) => Operand::Immediate { value: i128::from(*v) },
            MipsOperand::Mem(mem) => Operand::Memory {
                base: (mem.base().0 != 0).then(|| reg_name(cs, mem.base())),
                index: None,
                scale: 1,
                disp: mem.disp(),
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

impl ArchitectureProvider for PpcProvider {
    fn id(&self) -> &'static str {
        if self.bits == 64 {
            "powerpc64"
        } else {
            "powerpc"
        }
    }
    fn address_width(&self) -> u32 {
        self.bits
    }
    fn endianness(&self) -> Endianness {
        Endianness::Big
    }
    fn abi(&self) -> AbiInfo {
        AbiInfo {
            arch: self.id().into(),
            convention: "ppc64 elfv1/v2 (reg args r3+)".into(),
            arg_registers: ["r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            return_register: Some("r3".into()),
            stack_pointer: "r1".into(),
        }
    }

    fn decode(
        &self,
        bytes: &[u8],
        at: &AddrRef,
        _mode: ArchMode,
    ) -> Result<Instruction, RavelError> {
        if bytes.is_empty() {
            return Err(decode_error(self.id(), at, "empty decode window"));
        }
        let cap_mode = if self.bits == 64 {
            capstone::arch::ppc::ArchMode::Mode64
        } else {
            capstone::arch::ppc::ArchMode::Mode32
        };
        let cs = Capstone::new()
            .ppc()
            .mode(cap_mode)
            .endian(capstone::Endian::Big)
            .detail(true)
            .build()
            .map_err(|e| decode_error(self.id(), at, format!("capstone build: {e}")))?;
        let insns = cs
            .disasm_all(bytes, at.rva.as_u64())
            .map_err(|e| decode_error(self.id(), at, format!("capstone: {e}")))?;
        let Some(insn) = insns.iter().next() else {
            return Err(decode_error(self.id(), at, "no instruction decoded"));
        };
        let mnemonic = insn.mnemonic().unwrap_or_default().to_lowercase();
        let op_str = insn.op_str().unwrap_or_default().to_string();
        let flow = match mnemonic.as_str() {
            "bl" | "bla" => FlowKind::Call { conditional: false },
            "b" | "ba" => FlowKind::Jump { conditional: false },
            "bc" | "bca" | "bcl" | "bcla" => FlowKind::Jump { conditional: true },
            "bclr" | "bclrl" | "blr" => FlowKind::Return,
            "bctr" | "bctar" => FlowKind::IndirectJump,
            "bctrl" => FlowKind::IndirectCall,
            "sc" => FlowKind::Trap,
            m if m.starts_with("bc") => FlowKind::Jump { conditional: true },
            m if m.starts_with('b') && m.len() <= 4 => FlowKind::Jump { conditional: true },
            _ => FlowKind::Fallthrough,
        };
        let mut operands: Vec<Operand> = Vec::new();
        if let Ok(detail) = cs.insn_detail(insn) {
            for op in detail.arch_detail().operands() {
                operands.push(map_ppc_operand(&cs, &op, &op_str));
            }
        }
        if operands.is_empty() && !op_str.is_empty() {
            operands = op_str
                .split(", ")
                .map(|s| Operand::Other { raw: s.trim().to_string() })
                .collect();
        }
        let mut branch_target = None;
        if matches!(flow, FlowKind::Jump { .. } | FlowKind::Call { .. }) {
            branch_target = first_imm(&operands);
            if let Some(t) = branch_target {
                promote_target(&mut operands, t);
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
            rationale: format!("capstone powerpc{}(be) decode", self.bits),
        })
    }
}

fn map_ppc_operand(cs: &Capstone, op: &ArchOperand, op_str: &str) -> Operand {
    use capstone::arch::ppc::PpcOperand;
    match op {
        ArchOperand::PpcOperand(o) => match o {
            PpcOperand::Reg(id) => Operand::Register {
                name: reg_name(cs, *id),
            },
            PpcOperand::Imm(v) => Operand::Immediate { value: i128::from(*v) },
            PpcOperand::Mem(mem) => Operand::Memory {
                base: (mem.base().0 != 0).then(|| reg_name(cs, mem.base())),
                index: None,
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use shared_types::{AddressSpaceId, ImageId};

    fn at(rva: u64) -> AddrRef {
        AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(rva))
    }

    #[test]
    fn golden_mips_be() {
        let p = MipsProvider::new(32);
        // addiu $t0, $t0, 1 (0x25080001 BE) ; jr $ra (0x03e00008 BE)
        let addiu = p
            .decode(&[0x25, 0x08, 0x00, 0x01], &at(0x1000), ArchMode::Default)
            .expect("addiu");
        assert_eq!(addiu.mnemonic, "addiu");
        assert_eq!(addiu.size, 4);
        let jr = p
            .decode(&[0x03, 0xe0, 0x00, 0x08], &at(0x1004), ArchMode::Default)
            .expect("jr");
        assert_eq!(jr.mnemonic, "jr");
        assert_eq!(jr.flow, FlowKind::Return);
        assert_eq!(MipsProvider::new(64).id(), "mips64");
    }

    #[test]
    fn golden_ppc64_be() {
        let p = PpcProvider::new(64);
        // nop = ori 0,0,0 (0x60000000 BE) ; b . (0x48000000 BE)
        let nop = p
            .decode(&[0x60, 0x00, 0x00, 0x00], &at(0x1000), ArchMode::Default)
            .expect("nop");
        assert!(nop.mnemonic == "nop" || nop.mnemonic == "ori", "{}", nop.mnemonic);
        let b = p
            .decode(&[0x48, 0x00, 0x00, 0x00], &at(0x1004), ArchMode::Default)
            .expect("b");
        assert_eq!(b.mnemonic, "b");
        assert_eq!(b.flow, FlowKind::Jump { conditional: false });
        assert_eq!(b.branch_target, Some(Rva(0x1004)));
        assert_eq!(PpcProvider::new(32).id(), "powerpc");
    }
}
