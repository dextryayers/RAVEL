//! RAVEL `intermediate-representation` — architecture-independent IR
//! (PLAN §19, App. D.1 normative sketch; field shapes frozen here in
//! PHASE-04). Base form is non-SSA; SSA is a derived view in
//! `analysis-dataflow`. Every op carries its source `AddrRef` through
//! block starts (source-address mapping, TASK-04.01.003); unliftable
//! instructions become visible `SideEffect` ops — never dropped.

pub mod lift;

use serde::{Deserialize, Serialize};
use shared_types::{AddrRef, Confidence, FunctionId, Rva};

/// IR schema version (stored per image as `ir_schema`).
pub const IR_SCHEMA_VERSION: u32 = 1;

/// Basic-block identifier (dense index within one `IrFunction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BlockId(pub u32);

impl std::fmt::Display for BlockId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "b{}", self.0)
    }
}

/// Memory space tag for `VarNode::Mem`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Space {
    /// Ordinary loadable/storeable memory.
    Ram,
    /// Read-only / instruction-fetch space.
    Constant,
}

/// Typed storage slot (App. D.1). Widths are bits, always explicit;
/// sign-extension is a `Cast`, never implicit. Registers are slices of
/// their full architectural register (base name + bit offset + width).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VarNode {
    /// Register slice.
    Reg {
        /// Canonical register name (e.g. `rax` for eax/ax/al slices).
        reg: String,
        /// Bit offset within the register.
        off: u32,
        /// Slice width in bits.
        width: u32,
    },
    /// Stack slot (offset from frame base; sign is arch-defined).
    Stack {
        /// Offset from frame base (negative = below saved frame).
        off: i32,
        /// Width in bits.
        width: u32,
    },
    /// Absolute-addressed global cell.
    Global {
        /// Canonical address.
        addr: AddrRef,
        /// Width in bits.
        width: u32,
    },
    /// Computed memory cell.
    Mem {
        /// Address expression.
        base: Box<Value>,
        /// Width in bits.
        width: u32,
        /// Memory space.
        space: Space,
    },
    /// Integer constant (two's-complement low bits for signed values).
    Const {
        /// Value bits.
        value: u128,
        /// Width in bits.
        width: u32,
        /// Signed interpretation available.
        signed: bool,
    },
    /// Function parameter slot (index by ABI order).
    Param {
        /// Parameter index.
        index: u16,
        /// Width in bits.
        width: u32,
    },
    /// Return-value slot.
    Ret {
        /// Return index.
        index: u16,
        /// Width in bits.
        width: u32,
    },
    /// Lifter-local SSA temp.
    Unique {
        /// Temp id (lifter-local counter).
        id: u64,
        /// Width in bits.
        width: u32,
    },
}

impl VarNode {
    /// Width in bits.
    pub fn width(&self) -> u32 {
        match self {
            VarNode::Reg { width, .. }
            | VarNode::Stack { width, .. }
            | VarNode::Global { width, .. }
            | VarNode::Mem { width, .. }
            | VarNode::Const { width, .. }
            | VarNode::Param { width, .. }
            | VarNode::Ret { width, .. }
            | VarNode::Unique { width, .. } => *width,
        }
    }

    /// Def-use grouping key (same slice identity across widths).
    pub fn key(&self) -> String {
        match self {
            VarNode::Reg { reg, off, .. } => format!("reg:{reg}@{off}"),
            VarNode::Stack { off, .. } => format!("stack:{off}"),
            VarNode::Global { addr, .. } => {
                format!("global:{}:{:#x}", addr.image, addr.rva.as_u64())
            }
            VarNode::Mem { .. } => "mem".into(),
            VarNode::Const { .. } => "const".into(),
            VarNode::Param { index, .. } => format!("param:{index}"),
            VarNode::Ret { index, .. } => format!("ret:{index}"),
            VarNode::Unique { id, .. } => format!("unique:{id}"),
        }
    }
}

/// Binary operators (widths live on the varnodes, not here).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinOp {
    /// Addition (modular).
    Add,
    /// Subtraction.
    Sub,
    /// Signed multiplication (low bits).
    Mul,
    /// Signed division.
    SDiv,
    /// Unsigned division.
    UDiv,
    /// Bitwise AND.
    And,
    /// Bitwise OR.
    Or,
    /// Bitwise XOR.
    Xor,
    /// Logical shift left.
    Shl,
    /// Logical shift right.
    Shr,
    /// Arithmetic shift right.
    AShr,
    /// Equality test producing 0/1 concepts (views materialise).
    Eq,
    /// Inequality test.
    Ne,
    /// Unsigned less-than.
    Ult,
    /// Unsigned less-or-equal.
    Ule,
    /// Signed less-than.
    Slt,
    /// Signed less-or-equal.
    Sle,
}

/// Unary operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnaryOp {
    /// Two's-complement negation.
    Neg,
    /// Bitwise NOT.
    Not,
    /// 1 if operand == 0 else 0 (flag materialisation).
    IsZero,
    /// 1 if operand != 0 else 0.
    IsNotZero,
}

/// Cast kinds (explicit width change; never implicit).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CastKind {
    /// Sign-extend to target width.
    SignExtend,
    /// Zero-extend to target width.
    ZeroExtend,
    /// Truncate to target width.
    Truncate,
}

/// Scalar value expression (tree; SSA views may introduce `Phi` ops,
/// never new value forms).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Value {
    /// A varnode read.
    Var(VarNode),
    /// Binary operation.
    BinOp {
        /// Operator.
        op: BinOp,
        /// Left operand.
        lhs: Box<Value>,
        /// Right operand.
        rhs: Box<Value>,
    },
    /// Unary operation.
    UnaryOp {
        /// Operator.
        op: UnaryOp,
        /// Operand value.
        value: Box<Value>,
    },
    /// Explicit width cast.
    Cast {
        /// Cast kind.
        cast: CastKind,
        /// Target width in bits.
        to_width: u32,
        /// Source value.
        from: Box<Value>,
    },
}

impl Value {
    /// Variable read shorthand.
    pub fn var(v: VarNode) -> Self {
        Value::Var(v)
    }

    /// Unsigned constant shorthand (width explicit).
    pub fn const_u(value: u128, width: u32) -> Self {
        Value::Var(VarNode::Const {
            value,
            width,
            signed: false,
        })
    }
}

/// Call target classification.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CallTarget {
    /// Direct in-image call.
    Direct(AddrRef),
    /// Imported symbol (library + name when known).
    Import {
        /// Importing library, when recorded.
        lib: Option<String>,
        /// Imported name.
        name: String,
    },
    /// Computed/indirect target expression.
    Indirect(Value),
}

/// One IR operation. `Phi` appears only in SSA views (base IR has none).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IrOp {
    /// `dst = src` (pure copy / materialisation).
    Copy {
        /// Destination varnode.
        dst: VarNode,
        /// Source value.
        src: Value,
    },
    /// `dst = load(src address)`.
    Load {
        /// Destination varnode.
        dst: VarNode,
        /// Address value.
        src: Value,
    },
    /// `store(dst address, src)`.
    Store {
        /// Address value (Mem/Global/Stack varnode expected).
        dst: Value,
        /// Stored value.
        src: Value,
    },
    /// Function call (may be noreturn).
    Call {
        /// Target classification.
        target: CallTarget,
        /// Argument values (ABI order as lifted).
        args: Vec<Value>,
        /// Return varnodes written by the call.
        rets: Vec<VarNode>,
        /// True when the callee never returns.
        noreturn: bool,
    },
    /// Conditional/unconditional branch to a block.
    Branch {
        /// Condition value (`None` = unconditional).
        cond: Option<Value>,
        /// Target block.
        target: BlockId,
    },
    /// Return from function with optional values.
    Return {
        /// Returned values.
        values: Vec<Value>,
    },
    /// SSA phi (views only).
    Phi {
        /// Destination varnode (Unique in SSA views).
        dst: VarNode,
        /// (predecessor block, incoming value) pairs.
        ins: Vec<(BlockId, Value)>,
    },
    /// Unlifted instruction, kept visible with its presentation text.
    SideEffect {
        /// Presentation text (mnemonic + operands).
        raw: String,
        /// Source address.
        addr: AddrRef,
    },
}

/// One IR basic block.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrBlock {
    /// Block id (dense within the function).
    pub id: BlockId,
    /// Start RVA of the block's first instruction.
    pub start_rva: Rva,
    /// Operations in execution order.
    pub instrs: Vec<IrOp>,
    /// Successor block ids.
    pub succ: Vec<BlockId>,
    /// Predecessor block ids.
    pub pred: Vec<BlockId>,
}

/// One lifted function.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrFunction {
    /// Stable function id (matches `function_t` rows).
    pub id: FunctionId,
    /// Canonical entry address.
    pub entry: AddrRef,
    /// Blocks in start-RVA order.
    pub blocks: Vec<IrBlock>,
    /// Parameter varnodes (ABI hypothesis).
    pub params: Vec<VarNode>,
    /// Return varnode slots.
    pub returns: Vec<VarNode>,
    /// Confidence in params/returns modelling.
    pub var_confidence: Confidence,
    /// Lifter diagnostics (coverage gaps, hook notices).
    pub diagnostics: Vec<String>,
}

/// Lifting coverage report (SideEffect honesty, TASK-04.02.004).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiftCoverage {
    /// Total IR ops emitted.
    pub total_ops: usize,
    /// Ops that are visible `SideEffect` escape hatches.
    pub side_effects: usize,
}

impl LiftCoverage {
    /// Fraction lifted precisely (0.0–1.0).
    pub fn lifted_fraction(&self) -> f64 {
        if self.total_ops == 0 {
            0.0
        } else {
            (self.total_ops - self.side_effects) as f64 / self.total_ops as f64
        }
    }
}

impl IrFunction {
    /// Count SideEffect ops vs total (coverage gate evidence).
    pub fn coverage(&self) -> LiftCoverage {
        let mut cov = LiftCoverage::default();
        for block in &self.blocks {
            for op in &block.instrs {
                cov.total_ops += 1;
                if matches!(op, IrOp::SideEffect { .. }) {
                    cov.side_effects += 1;
                }
            }
        }
        cov
    }

    /// Block by id (linear scan; functions are slice-sized by design).
    pub fn block(&self, id: BlockId) -> Option<&IrBlock> {
        self.blocks.iter().find(|b| b.id == id)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::lift::{lift, LiftInput};
    use super::IrOp;
    use architecture_core::{ArchMode, ArchitectureProvider};
    use disassembler::{recursive_traversal, TraversalLimits};
    use shared_types::{AddressSpaceId, ImageId, Rva};

    fn template(rva: u64) -> shared_types::AddrRef {
        shared_types::AddrRef::new(ImageId::new(), AddressSpaceId::new(), Rva(rva))
    }

    fn lift_bytes(
        provider: &dyn ArchitectureProvider,
        bytes: &[u8],
        base: u64,
    ) -> super::IrFunction {
        let view = disassembler::ImageView {
            file_bytes: bytes,
            sections: vec![disassembler::SectionView {
                rva: Rva(base),
                vsize: bytes.len() as u64,
                file_off: 0,
                file_size: bytes.len() as u64,
                executable: true,
            }],
        };
        let result = recursive_traversal(
            &view,
            provider,
            &template(base),
            &[Rva(base)],
            ArchMode::Default,
            &TraversalLimits::default(),
        );
        let abi = provider.abi();
        lift(
            provider.id(),
            &LiftInput {
                instructions: &result.instructions,
                blocks: &result.blocks,
                entry: template(base),
                function_id: shared_types::FunctionId::new(),
                abi: Some(&abi),
            },
        )
    }

    #[test]
    fn d2_block_graph_isomorphism_x86_vs_aarch64() {
        // if (x == 0) return 1; return x;  (App. D.2 logic, both archs)
        let x86_bytes: &[u8] = &[
            0x85, 0xff, // test edi, edi
            0x74, 0x06, // je +6 -> mov eax,1
            0x89, 0xf8, // mov eax, edi
            0xc3, // ret
            0x90, 0x90, 0x90, // padding (unreached)
            0xb8, 0x01, 0x00, 0x00, 0x00, // mov eax, 1
            0xc3, // ret
        ];
        let arm_bytes: &[u8] = &[
            0x1f, 0x00, 0x00, 0x71, // cmp w0, #0
            0x60, 0x00, 0x00, 0x54, // b.eq +12 -> mov w0, #1
            0xe0, 0x03, 0x00, 0x2a, // mov w0, w0
            0xc0, 0x03, 0x5f, 0xd6, // ret
            0x20, 0x00, 0x80, 0x52, // mov w0, #1
            0xc0, 0x03, 0x5f, 0xd6, // ret
        ];
        let x86_fn = lift_bytes(&architecture_x86::X86Provider::x86_64(), x86_bytes, 0x1000);
        let arm_fn = lift_bytes(&architecture_arm::Arm64Provider, arm_bytes, 0x1000);

        for f in [&x86_fn, &arm_fn] {
            assert_eq!(f.blocks.len(), 3, "blocks: {:?}", f.blocks.iter().map(|b| b.start_rva).collect::<Vec<_>>());
            assert_eq!(f.coverage().side_effects, 0, "full coverage expected: {f:?}");
            let first = &f.blocks[0];
            assert!(first.succ.len() == 2, "entry block branches twice: {first:?}");
            assert!(
                first.instrs.iter().any(|o| matches!(o, IrOp::Branch { cond: Some(_), .. })),
                "conditional branch in entry: {:?}",
                first.instrs
            );
            assert!(
                f.blocks[1].instrs.iter().any(|o| matches!(o, IrOp::Return { .. })),
                "fallthrough block returns"
            );
            assert!(
                f.blocks[2].instrs.iter().any(|o| matches!(o, IrOp::Return { .. })),
                "target block returns"
            );
        }
    }

    #[test]
    fn sample_fn_lifts_without_side_effects() {
        let f = lift_bytes(
            &architecture_x86::X86Provider::x86_64(),
            architecture_x86::SAMPLE_X86_64_TEXT,
            0,
        );
        assert_eq!(f.coverage().side_effects, 0, "coverage: {f:?}");
        assert!(f.blocks.iter().any(|b| b
            .instrs
            .iter()
            .any(|o| matches!(o, IrOp::Call { .. }))));
    }

    #[test]
    fn riscv_empty_slice_has_no_hook_diagnostic() {
        let f = lift(
            "riscv64",
            &LiftInput {
                instructions: &[],
                blocks: &[],
                entry: template(0x1000),
                function_id: shared_types::FunctionId::new(),
                abi: None,
            },
        );
        assert!(!f
            .diagnostics
            .iter()
            .any(|d| d.contains("no IR lifter for riscv64")));
    }

    #[test]
    fn riscv_rv64i_subset_lifts_without_side_effects() {
        // addi a0,a0,1; add a0,a0,a1; lw a2,0(a0); sw a2,4(a0);
        // beq a0,zero,+8; addi a0,a0,2; ret
        let bytes: &[u8] = &[
            0x13, 0x05, 0x15, 0x00, 0x33, 0x05, 0xb5, 0x00, 0x03, 0x26, 0x05, 0x00, 0x23, 0x22,
            0xc5, 0x00, 0x63, 0x04, 0x05, 0x00, 0x13, 0x05, 0x25, 0x00, 0x67, 0x80, 0x00, 0x00,
        ];
        let f = lift_bytes(
            &architecture_riscv::RiscvProvider::new(64),
            bytes,
            0x1000,
        );
        assert_eq!(f.coverage().side_effects, 0, "coverage: {f:?}");
        let ops: Vec<&IrOp> = f.blocks.iter().flat_map(|block| &block.instrs).collect();
        assert!(ops.iter().any(|op| matches!(op, IrOp::Load { .. })));
        assert!(ops.iter().any(|op| matches!(op, IrOp::Store { .. })));
        assert!(ops
            .iter()
            .any(|op| matches!(op, IrOp::Branch { cond: Some(_), .. })));
        assert!(ops.iter().any(|op| matches!(op, IrOp::Return { .. })));
    }

    #[test]
    fn varnode_widths_and_keys() {
        let v = crate::VarNode::Reg {
            reg: "rax".into(),
            off: 8,
            width: 8,
        };
        assert_eq!(v.width(), 8);
        assert_eq!(v.key(), "reg:rax@8");
        let (base, off, width) = super::lift::reg_slice("ah", 64);
        assert_eq!((base.as_str(), off, width), ("rax", 8, 8));
        let (base, off, width) = super::lift::reg_slice("w29", 64);
        assert_eq!((base.as_str(), off, width), ("x29", 0, 32));
    }
}
