//! RISC-V/MIPS/PowerPC lifter hook (TASK-04.02.003): no precise lifter
//! yet — every instruction is preserved as a visible `SideEffect` with an
//! explicit diagnostic, so coverage reports stay honest until real
//! lifters land (their normalised decoders already work).

use super::{block_instructions, block_shells, finish, side_effect, LiftInput};
use crate::IrFunction;
use shared_types::Confidence;

/// Preserve unsupported-architecture instructions as explicit IR side effects.
pub fn lift_generic(provider_id: &str, input: &LiftInput<'_>) -> IrFunction {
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
