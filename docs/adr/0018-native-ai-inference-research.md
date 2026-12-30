# ADR-0018 — Native AI inference: research outcome (no adoption yet)

- Status: Accepted (PLAN-C-CPP NCC-12.01/12.02 research outcome)
- Date: 2026-12-30
- Builds on: ADR-0013, PLAN-1 PHASE-14 (evidence-first AI gate).

## Verified upstream facts (fetched this session)

- **ONNX Runtime** (`microsoft/onnxruntime` `LICENSE`, fetched
  2026-12-30): MIT License, Microsoft Corporation.
- **llama.cpp** (`ggml-org/llama.cpp` `LICENSE`, fetched 2026-12-30):
  MIT License, The ggml authors.
- Engine licences being MIT removes the licence as the adoption
  blocker for the *engines*. It says nothing about any specific
  *model*: model weights carry their own provenance and terms, which
  must be audited per model before redistribution (NCC-14 SBOM gate).

## Evaluation against PLAN-C-CPP NCC-12 gates

| Criterion | ONNX Runtime | llama.cpp / GGUF |
|---|---|---|
| Licence (engine) | MIT (verified) | MIT (verified) |
| Fit for RE tasks | Small classification/embedding models | Local LLM chat/inference |
| Named task + eval corpus proven | **No** — no classifier/embedding task has passed the PHASE-14 evidence gate yet | **No** — no local-LLM RE task has an eval suite proving benefit over provider APIs |
| Packaging impact | Native runtime per OS/arch; sizeable binaries per target | Large; model files dominate size; GPU variants multiply matrix cells |
| Threat surface | Model files are untrusted input parsers (ONNX/protobuf parsing in native code) — needs fuzz/sanitizer gates before adoption | Same, plus tokenizer/model loaders |

## Decision

**Defer adoption of both engines.** The current AI path (provider
trait with Ollama and OpenAI-compatible adapters, evidence-validated
findings, no fabricated local capability) remains the only supported
route. No inference dependency enters the lockfile under this ADR.

## Revisit triggers (any one opens a new spike, not automatic adoption)

1. A named RE task (e.g. function-similarity embedding) with a corpus
   and an eval showing the local model beats the current path.
2. A per-model provenance + licence record suitable for the SBOM.
3. A packaging budget showing the runtime fits the per-target size
   envelope, and a fuzz/sanitizer plan for the model parser surface.

## Consequences

- UI must not claim local-model capability (current honest
  "provider not connected" state stays correct).
- NCC-15 GPU work for inference remains gated on this ADR's triggers.
