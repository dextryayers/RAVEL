//! RAVEL `architecture-x86` — iced-x86 provider (TASK-03.02.*, PLAN §8).
//!
//! 16/32/64-bit decode through one provider struct parameterised by bit
//! width; vendor types never leave this crate. Formatting (Intel/AT&T) is
//! presentation-only (TASK-03.02.002) — the normalised model stores
//! operands/flow, never formatted strings (except `Other.raw` fallbacks,
//! which carry the full presentation text so nothing is lost).

use architecture_core::{
    decode_error, AbiInfo, ArchMode, ArchitectureProvider, Endianness, FlowKind, Instruction,
    Operand,
};
use iced_x86::{Decoder, DecoderOptions, FlowControl, Formatter, OpKind, Register};
use shared_types::{AddrRef, Confidence, RavelError, Rva};

/// x86-family provider for one bit width (16, 32, or 64).
#[derive(Clone, Copy, Debug)]
pub struct X86Provider {
    bits: u32,
}

impl X86Provider {
    /// Provider for `bits`-bit x86 code (16/32/64).
    pub fn new(bits: u32) -> Self {
        Self { bits }
    }
    /// 64-bit provider (`x86_64`).
    pub fn x86_64() -> Self {
        Self::new(64)
    }
}

impl ArchitectureProvider for X86Provider {
    fn id(&self) -> &'static str {
        match self.bits {
            64 => "x86_64",
            32 => "x86",
            _ => "x86_16",
        }
    }

    fn address_width(&self) -> u32 {
        self.bits
    }

    fn endianness(&self) -> Endianness {
        Endianness::Little
    }

    fn abi(&self) -> AbiInfo {
        match self.bits {
            64 => AbiInfo {
                arch: self.id().into(),
                convention: "sysv-amd64 (default; MSVC variant is analysed per-callsite in PHASE-04)".into(),
                arg_registers: ["rdi", "rsi", "rdx", "rcx", "r8", "r9"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
                return_register: Some("rax".into()),
                stack_pointer: "rsp".into(),
            },
            32 => AbiInfo {
                arch: self.id().into(),
                convention: "cdecl (stack arguments)".into(),
                arg_registers: Vec::new(),
                return_register: Some("eax".into()),
                stack_pointer: "esp".into(),
            },
            _ => AbiInfo {
                arch: self.id().into(),
                convention: "real-mode (no standard convention)".into(),
                arg_registers: Vec::new(),
                return_register: Some("ax".into()),
                stack_pointer: "sp".into(),
            },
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
        // ip = RVA: iced computes absolute branch targets from ip, so
        // near_branch_target() comes back already RVA-normalised.
        let mut decoder = Decoder::with_ip(self.bits, bytes, at.rva.as_u64(), DecoderOptions::NONE);
        let insn = decoder.decode();
        if insn.is_invalid() {
            return Err(decode_error(
                self.id(),
                at,
                format!("invalid {}-bit encoding at {:#x}", self.bits, at.rva.as_u64()),
            ));
        }

        let full_text = format_intel(&insn);
        let mut operands: Vec<Operand> = Vec::with_capacity(insn.op_count() as usize);
        let mut branch_target: Option<Rva> = None;
        for i in 0..insn.op_count() {
            let operand = match insn.op_kind(i) {
                OpKind::Register => Operand::Register {
                    name: insn.op_register(i).to_string(),
                },
                OpKind::Immediate | OpKind::Immediate8to64 => Operand::Immediate {
                    value: i128::from(insn.immediate_i64(i)),
                },
                OpKind::Memory => Operand::Memory {
                    base: register_name(insn.memory_base()),
                    index: register_name(insn.memory_index()),
                    scale: insn.memory_scale(),
                    disp: insn.memory_displacement_i64(),
                    segment: register_name(insn.memory_segment()),
                },
                OpKind::NearBranch16 | OpKind::NearBranch32 | OpKind::NearBranch64 => {
                    let target = Rva(insn.near_branch_target());
                    branch_target = Some(target);
                    Operand::RelativeBranch { target }
                }
                OpKind::FarBranch16 | OpKind::FarBranch32 => Operand::Indirect {
                    expr: full_text.clone(),
                },
                _ => Operand::Other {
                    raw: full_text.clone(),
                },
            };
            operands.push(operand);
        }

        let flow = match insn.flow_control() {
            FlowControl::Next => FlowKind::Fallthrough,
            FlowControl::UnconditionalBranch => FlowKind::Jump { conditional: false },
            FlowControl::ConditionalBranch => FlowKind::Jump { conditional: true },
            FlowControl::Call => FlowKind::Call { conditional: false },
            FlowControl::IndirectCall => FlowKind::IndirectCall,
            FlowControl::IndirectBranch => FlowKind::IndirectJump,
            FlowControl::Return => FlowKind::Return,
            FlowControl::Interrupt => FlowKind::Trap,
            _ => FlowKind::Unknown,
        };

        Ok(Instruction {
            address: *at,
            size: insn.len(),
            mnemonic: insn.mnemonic().to_string().to_lowercase(),
            operands,
            flow,
            branch_target,
            confidence: Confidence::High,
            rationale: format!(
                "iced-x86 {}-bit decode (ip=RVA-normalised)",
                self.bits
            ),
        })
    }
}

fn register_name(reg: Register) -> Option<String> {
    if reg == Register::None {
        None
    } else {
        Some(reg.to_string())
    }
}

/// Presentation syntax for formatted views (never stored in the model).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// Intel syntax (`mov rax, qword [rbp-8]`).
    Intel,
    /// AT&T syntax (`movq -8(%rbp), %rax`).
    Att,
}

/// Format one decoded instruction for display (TASK-03.02.002).
pub fn format_instruction(insn: &iced_x86::Instruction, syntax: Syntax) -> String {
    match syntax {
        Syntax::Intel => {
            let mut formatter = iced_x86::IntelFormatter::new();
            let mut out = String::new();
            formatter.format(insn, &mut out);
            out
        }
        Syntax::Att => {
            let mut formatter = iced_x86::AttFormatter::new();
            let mut out = String::new();
            formatter.format(insn, &mut out);
            out
        }
    }
}

fn format_intel(insn: &iced_x86::Instruction) -> String {
    format_instruction(insn, Syntax::Intel)
}

/// Golden sample bytes from `fixtures/src/asm-x86_64.s` (.text, 26 bytes):
/// push rbp; mov rbp,rsp; sub rsp,0x10; mov [rbp-4],edi; lea rdi,[rip+0];
/// call +0; nop; leave; ret.
pub const SAMPLE_X86_64_TEXT: &[u8] = &[
    0x55, 0x48, 0x89, 0xe5, 0x48, 0x83, 0xec, 0x10, 0x89, 0x7d, 0xfc, 0x48, 0x8d, 0x3d, 0x00,
    0x00, 0x00, 0x00, 0xe8, 0x00, 0x00, 0x00, 0x00, 0x90, 0xc9, 0xc3,
];

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use architecture_core::ArchitectureProvider;
    use shared_types::{AddressSpaceId, ImageId};

    fn at(rva: u64) -> AddrRef {
        AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(rva))
    }

    fn decode_all(provider: &X86Provider, bytes: &[u8]) -> Vec<Instruction> {
        let mut out = Vec::new();
        let mut off = 0u64;
        while (off as usize) < bytes.len() {
            let insn = provider
                .decode(&bytes[off as usize..], &at(off), ArchMode::Default)
                .expect("decode");
            off += u64::from(insn.size);
            out.push(insn);
        }
        out
    }

    #[test]
    fn golden_decode_sample_fn() {
        let provider = X86Provider::x86_64();
        let insns = decode_all(&provider, SAMPLE_X86_64_TEXT);
        let mnemonics: Vec<&str> = insns.iter().map(|i| i.mnemonic.as_str()).collect();
        assert_eq!(
            mnemonics,
            vec!["push", "mov", "sub", "mov", "lea", "call", "nop", "leave", "ret"]
        );
        let total: u32 = insns.iter().map(|i| i.size).sum();
        assert_eq!(total, 26);
        // call at 0x12 -> target 0x17 (next instruction, rel32 = 0)
        let call = &insns[5];
        assert_eq!(call.mnemonic, "call");
        assert_eq!(call.branch_target, Some(Rva(0x17)));
        assert_eq!(call.flow, FlowKind::Call { conditional: false });
        assert_eq!(insns[8].flow, FlowKind::Return);
        // mov [rbp-4], edi decomposes structurally.
        let mov_mem = &insns[3];
        assert!(
            matches!(&mov_mem.operands[1], Operand::Memory { disp: -4, .. }),
            "operands: {:?}",
            mov_mem.operands
        );
        // rsp operand in sub is a register, first push operand is rbp.
        assert_eq!(insns[0].operands_text(), "rbp");
    }

    #[test]
    fn invalid_and_empty_windows_are_typed_errors() {
        let provider = X86Provider::x86_64();
        assert!(provider.decode(&[], &at(0), ArchMode::Default).is_err());
        // 0x0f 0xff is not a valid 64-bit instruction.
        let err = provider
            .decode(&[0x0f, 0xff], &at(0x100), ArchMode::Default)
            .expect_err("invalid encoding");
        assert_eq!(err.wire_code().as_str(), "PARSE");
    }

    #[test]
    fn differential_vs_capstone_x86() {
        use capstone::prelude::*;
        let cs = Capstone::new()
            .x86()
            .mode(Mode::Mode64)
            .detail(false)
            .build()
            .expect("capstone build");
        let theirs = cs
            .disasm_all(SAMPLE_X86_64_TEXT, 0)
            .expect("capstone disasm");
        let provider = X86Provider::x86_64();
        let ours = decode_all(&provider, SAMPLE_X86_64_TEXT);
        assert_eq!(theirs.len(), ours.len(), "instruction counts diverge");
        for (t, o) in theirs.iter().zip(&ours) {
            assert_eq!(t.len() as u32, o.size, "size @ {}", o.address.rva.as_u64());
            assert_eq!(
                t.mnemonic().unwrap_or_default().to_lowercase(),
                o.mnemonic,
                "mnemonic @ {:#x}",
                o.address.rva.as_u64()
            );
        }
    }

    #[test]
    fn formatter_variants_are_presentation_only() {
        let mut dec = Decoder::with_ip(64, SAMPLE_X86_64_TEXT, 0, DecoderOptions::NONE);
        let insn = dec.decode();
        let intel = format_instruction(&insn, Syntax::Intel);
        let att = format_instruction(&insn, Syntax::Att);
        assert!(intel.to_lowercase().contains("push"), "{intel}");
        assert!(att.to_lowercase().contains("push"), "{att}");
    }

    #[test]
    fn abi_tables() {
        let p64 = X86Provider::x86_64();
        assert_eq!(p64.abi().arg_registers.len(), 6);
        assert_eq!(p64.abi().return_register.as_deref(), Some("rax"));
        let p32 = X86Provider::new(32);
        assert_eq!(p32.id(), "x86");
        assert_eq!(p32.address_width(), 32);
    }
}
