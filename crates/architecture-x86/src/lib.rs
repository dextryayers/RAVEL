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
                    name: reg_name(insn.op_register(i)),
                },
                OpKind::Immediate8
                | OpKind::Immediate16
                | OpKind::Immediate32
                | OpKind::Immediate64
                | OpKind::Immediate8to16
                | OpKind::Immediate8to32
                | OpKind::Immediate8to64
                | OpKind::Immediate32to64 => Operand::Immediate {
                    // iced stores immediates sign-extended in a u64.
                    value: i128::from(insn.immediate(i) as i64),
                },
                OpKind::Memory => Operand::Memory {
                    base: register_name(insn.memory_base()),
                    index: register_name(insn.memory_index()),
                    scale: insn.memory_index_scale(),
                    disp: insn.memory_displacement64() as i64,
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

        // iced 1.22 Mnemonic has no Display; the formatter's first token is
        // the canonical presentation mnemonic.
        let mnemonic = mnemonic_from_text(&full_text);
        let flow = match insn.flow_control() {
            FlowControl::Next => FlowKind::Fallthrough,
            FlowControl::UnconditionalBranch => FlowKind::Jump { conditional: false },
            FlowControl::ConditionalBranch => FlowKind::Jump { conditional: true },
            FlowControl::Call => FlowKind::Call { conditional: false },
            FlowControl::IndirectCall => FlowKind::IndirectCall,
            FlowControl::IndirectBranch => FlowKind::IndirectJump,
            FlowControl::Return => FlowKind::Return,
            FlowControl::Interrupt | FlowControl::Exception => FlowKind::Trap,
            FlowControl::XbeginXabortXend => {
                if mnemonic == "xbegin" {
                    FlowKind::Jump { conditional: true }
                } else if mnemonic == "xend" {
                    FlowKind::Fallthrough
                } else {
                    // XABORT transfers to the enclosing XBEGIN fallback, which
                    // is not encoded in this instruction.
                    FlowKind::Unknown
                }
            }
        };

        Ok(Instruction {
            address: *at,
            size: insn.len() as u32,
            mnemonic,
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
        Some(reg_name(reg))
    }
}

/// Normalised register spelling. iced 1.22 `Register` has no Display;
/// GPRs map through this table (stable enum variant names), vector/control
/// registers through `number()` families, anything else falls back to a
/// discriminant label (never empty, never wrong-family).
fn reg_name(reg: Register) -> String {
    use Register::*;
    let named = match reg {
        AL => "al",
        CL => "cl",
        DL => "dl",
        BL => "bl",
        AH => "ah",
        CH => "ch",
        DH => "dh",
        BH => "bh",
        SPL => "spl",
        BPL => "bpl",
        SIL => "sil",
        DIL => "dil",
        R8L => "r8l",
        R9L => "r9l",
        R10L => "r10l",
        R11L => "r11l",
        R12L => "r12l",
        R13L => "r13l",
        R14L => "r14l",
        R15L => "r15l",
        AX => "ax",
        CX => "cx",
        DX => "dx",
        BX => "bx",
        SP => "sp",
        BP => "bp",
        SI => "si",
        DI => "di",
        R8W => "r8w",
        R9W => "r9w",
        R10W => "r10w",
        R11W => "r11w",
        R12W => "r12w",
        R13W => "r13w",
        R14W => "r14w",
        R15W => "r15w",
        EAX => "eax",
        ECX => "ecx",
        EDX => "edx",
        EBX => "ebx",
        ESP => "esp",
        EBP => "ebp",
        ESI => "esi",
        EDI => "edi",
        R8D => "r8d",
        R9D => "r9d",
        R10D => "r10d",
        R11D => "r11d",
        R12D => "r12d",
        R13D => "r13d",
        R14D => "r14d",
        R15D => "r15d",
        RAX => "rax",
        RCX => "rcx",
        RDX => "rdx",
        RBX => "rbx",
        RSP => "rsp",
        RBP => "rbp",
        RSI => "rsi",
        RDI => "rdi",
        R8 => "r8",
        R9 => "r9",
        R10 => "r10",
        R11 => "r11",
        R12 => "r12",
        R13 => "r13",
        R14 => "r14",
        R15 => "r15",
        EIP => "eip",
        RIP => "rip",
        ES => "es",
        CS => "cs",
        SS => "ss",
        DS => "ds",
        FS => "fs",
        GS => "gs",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_string();
    }
    if reg.is_xmm() {
        return format!("xmm{}", reg.number());
    }
    if reg.is_ymm() {
        return format!("ymm{}", reg.number());
    }
    if reg.is_zmm() {
        return format!("zmm{}", reg.number());
    }
    if reg.is_k() {
        return format!("k{}", reg.number());
    }
    if reg.is_cr() {
        return format!("cr{}", reg.number());
    }
    if reg.is_dr() {
        return format!("dr{}", reg.number());
    }
    if reg.is_st() {
        return format!("st{}", reg.number());
    }
    if reg.is_mm() {
        return format!("mm{}", reg.number());
    }
    if reg.is_bnd() {
        return format!("bnd{}", reg.number());
    }
    if reg.is_tmm() {
        return format!("tmm{}", reg.number());
    }
    format!("reg{}", reg as u32)
}

fn mnemonic_from_text(formatted: &str) -> String {
    formatted
        .split_whitespace()
        .next()
        .unwrap_or("unknown")
        .to_lowercase()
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
            // iced 1.22 names the AT&T (GAS) formatter GasFormatter.
            let mut formatter = iced_x86::GasFormatter::new();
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
            matches!(&mov_mem.operands[0], Operand::Memory { disp: -4, .. }),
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
            .mode(capstone::arch::x86::ArchMode::Mode64)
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

    fn assert_elf_text_agreement(elf: &[u8]) {
        use capstone::prelude::*;
        // Minimal ELF64 section scan to locate .text (test-only parsing with
        // checked bounds; production parsing lives in the loader crates).
        let u16le = |off: usize| -> u16 {
            u16::from_le_bytes([elf[off], elf[off + 1]])
        };
        let u64le = |off: usize| -> u64 {
            u64::from_le_bytes(elf[off..off + 8].try_into().expect("u64le"))
        };
        assert_eq!(&elf[0..4], b"\x7fELF");
        assert_eq!(elf[4], 2, "fixture must be ELF64");
        let shoff = u64le(40) as usize;
        let shentsize = u16le(58) as usize;
        let shnum = u16le(60) as usize;
        let shstrndx = u16le(62) as usize;
        let u32le = |off: usize| -> u32 {
            u32::from_le_bytes(elf[off..off + 4].try_into().expect("u32le"))
        };
        let shdr = |index: usize| -> (u64, u64, u64) {
            // ELF64 section header: sh_name u32 @0, sh_offset u64 @24,
            // sh_size u64 @32. Returns (name offset, file offset, size).
            let base = shoff + index * shentsize;
            (u64::from(u32le(base)), u64le(base + 24), u64le(base + 32))
        };
        let (_, shstr_off, _) = shdr(shstrndx);
        let mut text: Option<&[u8]> = None;
        for index in 0..shnum {
            let (name_off, off, size) = shdr(index);
            let start = (shstr_off + name_off) as usize;
            let mut end = start;
            while elf[end] != 0 {
                end += 1;
            }
            if &elf[start..end] == b".text" {
                text = Some(&elf[off as usize..(off + size) as usize]);
                break;
            }
        }
        let text = text.expect(".text section in fixture");

        // iced sweep (ours), stopping at the first undecodable offset.
        let provider = X86Provider::x86_64();
        let mut ours: Vec<(u32, String)> = Vec::new();
        let mut off = 0u64;
        while (off as usize) < text.len() {
            match provider.decode(&text[off as usize..], &at(off), ArchMode::Default) {
                Ok(insn) => {
                    off += u64::from(insn.size);
                    ours.push((insn.size, insn.mnemonic.clone()));
                }
                Err(_) => break,
            }
        }
        let cs = Capstone::new()
            .x86()
            .mode(capstone::arch::x86::ArchMode::Mode64)
            .detail(false)
            .build()
            .expect("capstone build");
        let theirs = cs.disasm_all(text, 0).expect("capstone disasm");
        let compared = ours.len().min(theirs.len());
        assert!(compared >= 50, "fixture sweep too short: {compared}");
        let agreed = ours
            .iter()
            .zip(theirs.iter())
            .filter(|((size, mnemonic), t)| {
                *size as usize == t.len() && mnemonic.as_str() == t.mnemonic().unwrap_or_default()
            })
            .count();
        let rate = agreed as f64 / compared as f64;
        assert!(
            rate >= 0.90,
            "iced vs capstone prefix agreement {rate:.3} ({agreed}/{compared}) below floor"
        );
    }

    #[test]
    fn differential_vs_capstone_on_fixture_text() {
        assert_elf_text_agreement(include_bytes!("../../../fixtures/bin/hello-elf"));
    }

    #[test]
    fn differential_vs_capstone_on_stripped_fixture_text() {
        assert_elf_text_agreement(include_bytes!(
            "../../../fixtures/bin/hello-elf-stripped"
        ));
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
    fn exception_and_xbegin_flows_are_classified() {
        let provider = X86Provider::x86_64();
        let ud2 = provider
            .decode(&[0x0f, 0x0b], &at(0x100), ArchMode::Default)
            .expect("ud2 decode");
        assert_eq!(ud2.mnemonic, "ud2");
        assert_eq!(ud2.flow, FlowKind::Trap);

        let xbegin = provider
            .decode(&[0xc7, 0xf8, 0x05, 0x00, 0x00, 0x00], &at(0x100), ArchMode::Default)
            .expect("xbegin decode");
        assert_eq!(xbegin.mnemonic, "xbegin");
        assert_eq!(xbegin.flow, FlowKind::Jump { conditional: true });
        assert_eq!(xbegin.branch_target, Some(Rva(0x10b)));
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
