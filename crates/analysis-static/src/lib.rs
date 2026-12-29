//! Static xref scanning and indirect-reference honesty rules (PHASE-04.04.003).

use app_domain::{StringRecord, SymbolRecord, XrefRecord};
use architecture_core::{FlowKind, Instruction, Operand};
use shared_types::{FactMeta, ImageId, Provenance, Rva};
use std::collections::HashSet;

/// Scan normalised instructions for direct code/data/string/symbol references.
///
/// A missing direct target is emitted as `indirect-site` with `to_rva = None`;
/// no guessed address is ever written.
pub fn scan_xrefs(
    image_id: ImageId,
    instructions: &[Instruction],
    strings: &[StringRecord],
    symbols: &[SymbolRecord],
    run_id: Option<shared_types::RunId>,
) -> Vec<XrefRecord> {
    let string_rvas: HashSet<Rva> = strings.iter().map(|s| s.rva).collect();
    let symbol_rvas: HashSet<Rva> = symbols.iter().filter_map(|s| s.rva).collect();
    let mut out = Vec::new();
    for insn in instructions {
        let from_rva = insn.address.rva;
        let kind = match insn.flow {
            FlowKind::Call { .. } => "call",
            FlowKind::Jump { .. } => "jump",
            FlowKind::IndirectCall | FlowKind::IndirectJump => {
                out.push(XrefRecord {
                    image_id,
                    from_rva,
                    to_rva: None,
                    kind: "indirect-site".into(),
                    meta: meta(run_id, shared_types::Confidence::Unknown, "indirect target unresolved"),
                });
                continue;
            }
            _ => "data",
        };
        if let Some(target) = insn.branch_target {
            out.push(XrefRecord {
                image_id,
                from_rva,
                to_rva: Some(target),
                kind: if symbol_rvas.contains(&target) {
                    "symbol".into()
                } else if string_rvas.contains(&target) {
                    "string".into()
                } else {
                    kind.into()
                },
                meta: meta(run_id, insn.confidence, "direct target from normalised instruction"),
            });
        }
        for operand in &insn.operands {
            let Operand::Immediate { value } = operand else {
                continue;
            };
            if *value < 0 {
                continue;
            }
            let target = Rva(*value as u64);
            if string_rvas.contains(&target) || symbol_rvas.contains(&target) {
                out.push(XrefRecord {
                    image_id,
                    from_rva,
                    to_rva: Some(target),
                    kind: if string_rvas.contains(&target) {
                        "string".into()
                    } else {
                        "symbol".into()
                    },
                    meta: meta(run_id, insn.confidence, "absolute operand matches indexed fact"),
                });
            }
        }
    }
    out.sort_by_key(|xref| (xref.from_rva, xref.to_rva, xref.kind.clone()));
    out.dedup_by(|a, b| a.from_rva == b.from_rva && a.to_rva == b.to_rva && a.kind == b.kind);
    out
}

fn meta(
    run_id: Option<shared_types::RunId>,
    confidence: shared_types::Confidence,
    rationale: &str,
) -> FactMeta {
    FactMeta {
        provenance: Provenance::Pass {
            name: "analysis-static.xrefs".into(),
            version: 1,
        },
        confidence,
        rationale: rationale.into(),
        run_id,
        created_at_ms: shared_types::now_ms(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use architecture_core::{FlowKind, Instruction};
    use shared_types::{AddressSpaceId, Confidence};

    #[test]
    fn unresolved_indirect_is_visible_and_direct_is_typed() {
        let image = ImageId::new();
        let space = AddressSpaceId::new();
        let at = shared_types::AddrRef::new(image, space, Rva(0x1000));
        let instructions = vec![
            Instruction {
                address: at,
                size: 5,
                mnemonic: "call".into(),
                operands: vec![Operand::RelativeBranch { target: Rva(0x2000) }],
                flow: FlowKind::Call { conditional: false },
                branch_target: Some(Rva(0x2000)),
                confidence: Confidence::High,
                rationale: "fixture".into(),
            },
            Instruction {
                address: shared_types::AddrRef::new(image, space, Rva(0x1005)),
                size: 2,
                mnemonic: "jmp".into(),
                operands: vec![Operand::Register { name: "rax".into() }],
                flow: FlowKind::IndirectJump,
                branch_target: None,
                confidence: Confidence::High,
                rationale: "fixture".into(),
            },
        ];
        let xrefs = scan_xrefs(image, &instructions, &[], &[], None);
        assert_eq!(xrefs.len(), 2);
        assert_eq!(xrefs[0].kind, "call");
        assert_eq!(xrefs[1].kind, "indirect-site");
        assert!(xrefs[1].to_rva.is_none());
    }
}
