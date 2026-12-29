//! RAVEL `architecture-riscv` — Capstone-backed RV32/RV64 provider
//! (TASK-03.05.001). Compressed instructions enabled (`RiscVC` extra
//! mode): variable-length decode is intrinsic to the ISA, and the engine
//! is built per decode call (Capstone engines are `!Send`; see
//! `architecture-arm` for the rationale).

use architecture_core::{
    decode_error, AbiInfo, ArchMode, ArchitectureProvider, Endianness, FlowKind, Instruction,
    Operand,
};
use capstone::arch::ArchOperand;
use capstone::prelude::*;
use shared_types::{AddrRef, Confidence, RavelError, Rva};

/// RISC-V provider for one XLEN (32 or 64).
#[derive(Clone, Copy, Debug)]
pub struct RiscvProvider {
    bits: u32,
}

impl RiscvProvider {
    /// Provider for `bits` (32 or 64).
    pub fn new(bits: u32) -> Self {
        Self { bits }
    }
}

impl ArchitectureProvider for RiscvProvider {
    fn id(&self) -> &'static str {
        if self.bits == 64 {
            "riscv64"
        } else {
            "riscv32"
        }
    }
    fn address_width(&self) -> u32 {
        self.bits
    }
    fn endianness(&self) -> Endianness {
        Endianness::Little
    }
    fn abi(&self) -> AbiInfo {
        AbiInfo {
            arch: self.id().into(),
            convention: "riscv psABI (LP64D/LP32D)".into(),
            arg_registers: ["a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            return_register: Some("a0".into()),
            stack_pointer: "sp".into(),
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
            capstone::arch::riscv::ArchMode::RiscV64
        } else {
            capstone::arch::riscv::ArchMode::RiscV32
        };
        let cs = Capstone::new()
            .riscv()
            .mode(cap_mode)
            .extra_mode([capstone::arch::riscv::ArchExtraMode::RiscVC].iter().copied())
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

        // Compressed forms arrive as `c.*`; classify on the base mnemonic.
        // Branch classification uses an explicit set: bitmanip mnemonics such
        // as `bext`/`bclr`/`bset` start with `b` but are not branches.
        let base = mnemonic.strip_prefix("c.").unwrap_or(mnemonic.as_str());
        let flow = match base {
            "jal" => FlowKind::Call { conditional: false },
            "j" => FlowKind::Jump { conditional: false },
            "ret" => FlowKind::Return,
            "jalr" => FlowKind::IndirectCall,
            "jr" => FlowKind::IndirectJump,
            "beq" | "bne" | "blt" | "bge" | "bltu" | "bgeu" | "beqz" | "bnez" | "bgt" | "ble"
            | "bgtu" | "bleu" => FlowKind::Jump { conditional: true },
            "ecall" | "ebreak" => FlowKind::Trap,
            _ => FlowKind::Fallthrough,
        };

        let mut operands: Vec<Operand> = Vec::new();
        let mut branch_target: Option<Rva> = None;
        if let Ok(detail) = cs.insn_detail(insn) {
            for op in detail.arch_detail().operands() {
                operands.push(map_riscv_operand(&cs, &op, &op_str));
            }
            if matches!(flow, FlowKind::Jump { .. } | FlowKind::Call { .. }) {
                // Capstone RISC-V branch immediates are PC-relative offsets
                // (unlike AArch64 absolutes) — absolutise against ip=RVA.
                if let Some(idx) = operands.iter().position(|o| {
                    matches!(o, Operand::Immediate { .. })
                }) {
                    if let Operand::Immediate { value } = operands[idx] {
                        if let Ok(abs) = u64::try_from(at.rva.as_u64() as i128 + value) {
                            let t = Rva(abs);
                            branch_target = Some(t);
                            operands[idx] = Operand::RelativeBranch { target: t };
                        }
                    }
                }
            }
        }
        if operands.is_empty() && !op_str.is_empty() {
            operands = op_str
                .split(", ")
                .map(|s| Operand::Other { raw: s.trim().to_string() })
                .collect();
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
                "capstone riscv{} decode (RiscVC enabled)",
                self.bits
            ),
        })
    }
}

fn reg_name(cs: &Capstone, id: capstone::RegId) -> String {
    cs.reg_name(id).unwrap_or_else(|| format!("reg{}", id.0))
}

fn map_riscv_operand(cs: &Capstone, op: &ArchOperand, op_str: &str) -> Operand {
    use capstone::arch::riscv::RiscVOperand;
    match op {
        ArchOperand::RiscVOperand(o) => match o {
            RiscVOperand::Reg(id) => Operand::Register {
                name: reg_name(cs, *id),
            },
            RiscVOperand::Imm(v) => Operand::Immediate { value: i128::from(*v) },
            RiscVOperand::Mem(mem) => Operand::Memory {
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use shared_types::{AddressSpaceId, ImageId};

    fn at(rva: u64) -> AddrRef {
        AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(rva))
    }

    #[test]
    fn golden_addi_and_jal() {
        let p = RiscvProvider::new(64);
        // addi a0, a0, 1  (0x00150513) ; jal ra, +0 (0x000000ef)
        let addi = p
            .decode(&[0x13, 0x05, 0x15, 0x00], &at(0x1000), ArchMode::Default)
            .expect("addi");
        assert_eq!(addi.mnemonic, "addi");
        assert_eq!(addi.size, 4);
        assert_eq!(addi.flow, FlowKind::Fallthrough);

        let jal = p
            .decode(&[0xef, 0x00, 0x00, 0x00], &at(0x1004), ArchMode::Default)
            .expect("jal");
        assert_eq!(jal.mnemonic, "jal");
        assert_eq!(jal.flow, FlowKind::Call { conditional: false });
        assert_eq!(jal.branch_target, Some(Rva(0x1004)));

        let p32 = RiscvProvider::new(32);
        assert_eq!(p32.id(), "riscv32");
        assert!(p32.decode(&[], &at(0), ArchMode::Default).is_err());
    }

    #[test]
    fn compressed_and_pseudo_jump_flows_are_classified() {
        let p = RiscvProvider::new(64);
        // c.jr a0 (0x8a02): compressed indirect jump through a0.
        let c_jr = p
            .decode(&[0x02, 0x8a], &at(0x2000), ArchMode::Default)
            .expect("c.jr decode");
        assert_eq!(c_jr.flow, FlowKind::IndirectJump, "mnemonic={}", c_jr.mnemonic);
        // c.jalr a0 (0x9a02): compressed indirect call through a0.
        let c_jalr = p
            .decode(&[0x02, 0x9a], &at(0x2002), ArchMode::Default)
            .expect("c.jalr decode");
        assert_eq!(
            c_jalr.flow,
            FlowKind::IndirectCall,
            "mnemonic={}",
            c_jalr.mnemonic
        );
        // jalr x0, 0(a0) (0x00050067): uncompressed `jr a0` pseudo-instruction.
        let jr = p
            .decode(&[0x67, 0x00, 0x05, 0x00], &at(0x2004), ArchMode::Default)
            .expect("jr decode");
        assert_eq!(jr.flow, FlowKind::IndirectJump, "mnemonic={}", jr.mnemonic);
    }
}
