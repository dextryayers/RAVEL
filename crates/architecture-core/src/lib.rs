//! RAVEL `architecture-core` — the decoder seam (PLAN §8/§18, App. C).
//!
//! Providers (iced-x86, Capstone) translate vendor decoders into the
//! normalised `Instruction` model below; **no analysis code may depend on
//! vendor decoder types** (compile-checked by crate boundaries). Swapping
//! decoders must change nothing downstream — differential tests in the
//! provider crates prove it (TASK-03.02.004).

use serde::{Deserialize, Serialize};
use shared_types::{AddrRef, Confidence, RavelError, Rva};

/// Byte order of the target architecture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Endianness {
    /// Least-significant byte first.
    Little,
    /// Most-significant byte first.
    Big,
}

/// Decoder mode where an architecture has more than one (ARM vs Thumb).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArchMode {
    /// Architecture default state.
    #[default]
    Default,
    /// ARM Thumb state.
    Thumb,
}

/// Control-flow classification of a decoded instruction (PLAN §18).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FlowKind {
    /// Execution continues at the next instruction.
    Fallthrough,
    /// Direct jump; `conditional` distinguishes `jcc`/`b.cond`.
    Jump {
        /// True for conditional branches.
        conditional: bool,
    },
    /// Direct call; conditional calls are rare but representable.
    Call {
        /// True for conditional calls.
        conditional: bool,
    },
    /// Call through register/memory (target resolved by data-flow, P04).
    IndirectCall,
    /// Jump through register/memory (jump-table candidate, labelled).
    IndirectJump,
    /// Function return.
    Return,
    /// Trap/interrupt (int, svc, ud2-class).
    Trap,
    /// Unclassifiable without deeper analysis.
    Unknown,
}

/// Normalised operand (PLAN §18). Register/memory parts are RAVEL names,
/// never vendor register enums.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operand {
    /// Named register (normalised spelling, e.g. `rax`, `x29`, `t0`).
    Register {
        /// Register name.
        name: String,
    },
    /// Immediate integer (sign-extended where the encoding provides it).
    Immediate {
        /// Value.
        value: i128,
    },
    /// Memory access with decomposed addressing parts.
    Memory {
        /// Base register name, if any.
        base: Option<String>,
        /// Index register name, if any.
        index: Option<String>,
        /// Index scale (1/2/4/8…).
        scale: u32,
        /// Displacement.
        disp: i64,
        /// Segment register name, if the encoding has one.
        segment: Option<String>,
    },
    /// PC-relative branch/call target (RVA-normalised).
    RelativeBranch {
        /// Target RVA.
        target: Rva,
    },
    /// Indirect target expression (target unknown without data-flow).
    Indirect {
        /// Display expression (e.g. register name).
        expr: String,
    },
    /// Anything the provider could not decompose structurally; the raw
    /// presentation text is kept so nothing is silently lost.
    Other {
        /// Presentation text for this operand.
        raw: String,
    },
}

impl Operand {
    /// Manifestation text for tables/assembly views (presentation only).
    pub fn text(&self) -> String {
        match self {
            Operand::Register { name } => name.clone(),
            Operand::Immediate { value } => {
                if *value >= 0 {
                    format!("{value:#x}")
                } else {
                    format!("-0x{:x}", value.unsigned_abs())
                }
            }
            Operand::Memory {
                base,
                index,
                scale,
                disp,
                segment,
            } => {
                let mut s = String::from("[");
                if let Some(seg) = segment {
                    s.push_str(seg);
                    s.push(':');
                }
                let mut first = true;
                let term = |part: &str, s: &mut String, first: &mut bool| {
                    if !*first {
                        s.push('+');
                    }
                    s.push_str(part);
                    *first = false;
                };
                if let Some(b) = base {
                    term(b, &mut s, &mut first);
                }
                if let Some(i) = index {
                    if *scale == 1 {
                        term(i, &mut s, &mut first);
                    } else {
                        term(&format!("{i}*{scale}"), &mut s, &mut first);
                    }
                }
                if *disp != 0 || first {
                    if *disp >= 0 {
                        if !first {
                            s.push('+');
                        }
                        s.push_str(&format!("{disp:#x}"));
                    } else {
                        s.push_str(&format!("-0x{:x}", disp.unsigned_abs()));
                    }
                }
                s.push(']');
                s
            }
            Operand::RelativeBranch { target } => format!("{:#x}", target.as_u64()),
            Operand::Indirect { expr } => expr.clone(),
            Operand::Other { raw } => raw.clone(),
        }
    }
}

/// One normalised instruction (stable schema, PLAN §18).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instruction {
    /// Canonical address (image + space + RVA).
    pub address: AddrRef,
    /// Encoded length in bytes (> 0).
    pub size: u32,
    /// Lowercase mnemonic (presentation spelling normalised by providers).
    pub mnemonic: String,
    /// Decomposed operands.
    pub operands: Vec<Operand>,
    /// Control-flow classification.
    pub flow: FlowKind,
    /// Direct branch/call target RVA when statically known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch_target: Option<Rva>,
    /// Decode confidence (traversal may downgrade linear-only results).
    pub confidence: Confidence,
    /// Why this confidence (decoder name, resync note…).
    pub rationale: String,
}

impl Instruction {
    /// End RVA (exclusive).
    pub fn end_rva(&self) -> Rva {
        Rva(self.address.rva.as_u64().saturating_add(u64::from(self.size)))
    }

    /// All operand texts joined for table display.
    pub fn operands_text(&self) -> String {
        self.operands
            .iter()
            .map(Operand::text)
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Lowercase flow label (UI chip text; colour is never the only signal).
    pub fn flow_label(&self) -> &'static str {
        match self.flow {
            FlowKind::Fallthrough => "fallthrough",
            FlowKind::Jump { conditional: true } => "jump-cond",
            FlowKind::Jump { conditional: false } => "jump",
            FlowKind::Call { conditional: true } => "call-cond",
            FlowKind::Call { conditional: false } => "call",
            FlowKind::IndirectCall => "call-indirect",
            FlowKind::IndirectJump => "jump-indirect",
            FlowKind::Return => "return",
            FlowKind::Trap => "trap",
            FlowKind::Unknown => "unknown",
        }
    }
}

/// Calling-convention/ABI facts a provider supplies (consumed by later
/// signature inference — never hardcoded in analysis, PLAN §18).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AbiInfo {
    /// Provider/arch id this ABI belongs to.
    pub arch: String,
    /// Convention name (`sysv`, `msvc`, `aapcs64`, …) as documented.
    pub convention: String,
    /// Argument registers in order (integer/pointer args first).
    pub arg_registers: Vec<String>,
    /// Return-value register, if the convention defines one.
    pub return_register: Option<String>,
    /// Stack pointer register name.
    pub stack_pointer: String,
}

/// One architecture provider (decoder + semantics behind the seam).
pub trait ArchitectureProvider: Send + Sync {
    /// Stable provider id (`x86_64`, `aarch64`, `riscv64`, …).
    fn id(&self) -> &'static str;
    /// Address width in bits (16/32/64).
    fn address_width(&self) -> u32;
    /// Target endianness.
    fn endianness(&self) -> Endianness;
    /// ABI/calling-convention facts.
    fn abi(&self) -> AbiInfo;
    /// Decode exactly one instruction at `at` from `bytes` (the caller
    /// bounds `bytes` to one instruction window). Undecodable input is a
    /// typed `Parse` error — never a panic, never a fabricated decode.
    fn decode(
        &self,
        bytes: &[u8],
        at: &AddrRef,
        mode: ArchMode,
    ) -> Result<Instruction, RavelError>;
}

/// Architecture registry (providers keyed by normalised arch id).
#[derive(Default)]
pub struct ArchitectureRegistry {
    providers: Vec<Box<dyn ArchitectureProvider>>,
}

impl ArchitectureRegistry {
    /// Empty registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a provider.
    pub fn register(&mut self, provider: Box<dyn ArchitectureProvider>) {
        self.providers.push(provider);
    }

    /// Provider ids in registration order.
    pub fn ids(&self) -> Vec<&'static str> {
        self.providers.iter().map(|p| p.id()).collect()
    }

    /// Look up a provider by arch id.
    pub fn get(&self, id: &str) -> Option<&dyn ArchitectureProvider> {
        self.providers
            .iter()
            .find(|p| p.id() == id)
            .map(|p| p.as_ref())
    }
}

/// Map a stored normalised arch id to a provider id (aliases resolved
/// here, once — unknown archs are `None`, rendered unsupported upstream).
pub fn provider_id_for_arch(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("x86_64"),
        "x86" | "i386" => Some("x86"),
        "x86_16" => Some("x86_16"),
        "aarch64" | "arm64" => Some("aarch64"),
        "arm" => Some("arm"),
        "riscv64" => Some("riscv64"),
        "riscv32" => Some("riscv32"),
        "mips" => Some("mips"),
        "mips64" => Some("mips64"),
        "powerpc" => Some("powerpc"),
        "powerpc64" => Some("powerpc64"),
        _ => None,
    }
}

/// Shared decode-error constructor (bounded input, typed failure).
pub fn decode_error(provider: &str, at: &AddrRef, msg: impl Into<String>) -> RavelError {
    RavelError::Parse {
        kind: format!("decode:{provider}"),
        offset: Some(at.rva.as_u64()),
        msg: msg.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shared_types::{AddressSpaceId, ImageId};

    #[test]
    fn operand_text_and_flow_labels() {
        assert_eq!(
            Operand::Register { name: "rax".into() }.text(),
            "rax"
        );
        assert_eq!(
            Operand::Memory {
                base: Some("rbp".into()),
                index: None,
                scale: 1,
                disp: -4,
                segment: None,
            }
            .text(),
            "[rbp-0x4]"
        );
        assert_eq!(
            Operand::Memory {
                base: Some("rax".into()),
                index: Some("rcx".into()),
                scale: 8,
                disp: 16,
                segment: None,
            }
            .text(),
            "[rax+rcx*8+0x10]"
        );
        let insn = Instruction {
            address: AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(0x1000)),
            size: 2,
            mnemonic: "jne".into(),
            operands: vec![],
            flow: FlowKind::Jump { conditional: true },
            branch_target: Some(Rva(0x2000)),
            confidence: Confidence::High,
            rationale: "test".into(),
        };
        assert_eq!(insn.flow_label(), "jump-cond");
        assert_eq!(insn.end_rva(), Rva(0x1002));
    }

    #[test]
    fn provider_mapping_and_registry() {
        assert_eq!(provider_id_for_arch("x86_64"), Some("x86_64"));
        assert_eq!(provider_id_for_arch("i386"), Some("x86"));
        assert_eq!(provider_id_for_arch("aarch64"), Some("aarch64"));
        assert_eq!(provider_id_for_arch("sparc64"), None);
        let _ = (ImageId::new(), AddressSpaceId::new());
    }
}
